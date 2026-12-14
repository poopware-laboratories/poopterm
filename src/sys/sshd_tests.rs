use std::{cell::RefCell, io::pipe, ptr::null_mut};

use super::*;

/// Records what the callbacks ask for; sessions get the id `next`.
struct Fake {
	next: c_long,
	resized: RefCell<Vec<(c_long, (u16, u16))>>,
}

impl Sessions for Fake {
	fn open(
		&self,
		command: Option<&str>,
		_term: Option<&str>,
		_size: (u16, u16),
	) -> Result<(OwnedFd, OwnedFd, c_long), i32> {
		if command == Some("refused") {
			return Err(libc::EAGAIN);
		}
		let (output, input) = pipe().unwrap();
		Ok((input.into(), output.into(), self.next))
	}

	fn resize(&self, id: c_long, size: (u16, u16)) {
		self.resized.borrow_mut().push((id, size));
	}

	fn status(&self, id: c_long) -> Option<i32> {
		(id == self.next).then_some(7)
	}

	fn log(&self, _line: &str) {}
}

/// Runs `test` with the context `serve` would give the callbacks.
fn with_context(next: c_long, test: impl FnOnce(&Fake, *mut c_void)) {
	let fake = Fake {
		next,
		resized: RefCell::default(),
	};
	let sessions: &dyn Sessions = &fake;
	test(&fake, std::ptr::from_ref(&sessions).cast_mut().cast());
}

#[test]
fn an_id_comes_back_from_the_server_as_the_app_gave_it() {
	// The ends of C's `long`, whatever its width here.
	for next in [1, c_long::from(i32::MAX), c_long::MAX, c_long::MIN] {
		with_context(next, |fake, ctx| {
			let (mut input, mut output, mut id) = (-1, -1, 0);
			let opened = open(
				ctx,
				std::ptr::null(),
				std::ptr::null(),
				80,
				24,
				&mut input,
				&mut output,
				&mut id,
			);
			assert_eq!((opened, id), (0, next));
			for fd in [input, output] {
				// SAFETY: `open` handed this descriptor over, once.
				drop(unsafe { OwnedFd::from_raw_fd(fd) });
			}
			resize(ctx, id, 100, 30);
			assert_eq!(*fake.resized.borrow(), [(next, (100, 30))]);
			assert_eq!(status(ctx, id), 7);
		});
	}
}

#[test]
fn a_refused_session_is_a_negative_errno_and_writes_no_id() {
	with_context(5, |_, ctx| {
		let (mut input, mut output, mut id) = (-1, -1, -9);
		let refused = open(
			ctx,
			c"refused".as_ptr(),
			std::ptr::null(),
			80,
			24,
			&mut input,
			&mut output,
			&mut id,
		);
		assert_eq!(refused, -libc::EAGAIN);
		assert_eq!((input, output, id), (-1, -1, -9));
	});
}

#[test]
fn a_status_not_known_yet_is_minus_one() {
	with_context(5, |_, ctx| assert_eq!(status(ctx, 6), -1));
	assert_eq!(status(null_mut(), 5), -1);
}

#[test]
fn sizes_out_of_range_are_clamped() {
	with_context(5, |fake, ctx| {
		resize(ctx, 5, 0, -3);
		resize(ctx, 5, c_int::MAX, 65_536);
		let sizes: Vec<_> = fake
			.resized
			.borrow()
			.iter()
			.map(|(_, size)| *size)
			.collect();
		assert_eq!(sizes, [(1, 1), (u16::MAX, u16::MAX)]);
		// Nobody to tell: ignored.
		resize(null_mut(), 5, 80, 24);
	});
}
