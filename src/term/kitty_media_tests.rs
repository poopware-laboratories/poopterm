//! Kitty graphics data from files and shared memory: what the replies tell
//! a program, which may be on another machine or in a sandbox, about files
//! it cannot read itself.
use std::path::{Path, PathBuf};

use super::kitty_tests::{command, feed, replies, send, terminal};

/// The one reply for every file that cannot be shown.
const UNREADABLE: &str = "EBADF:Failed to read image file";

/// A file in the temporary directory, deleted at the end of the test.
struct File(PathBuf);

impl File {
	fn new(name: &str, contents: &[u8]) -> Self {
		let path = std::env::temp_dir().join(format!("poopterm-{name}-{}", std::process::id()));
		std::fs::write(&path, contents).unwrap();
		Self(path)
	}
}

impl Drop for File {
	fn drop(&mut self) {
		let _ = std::fs::remove_file(&self.0);
	}
}

/// The reply's text after sending `path` with `control`, on a terminal that
/// already holds a 4×4 image under id 1.
fn answer(control: &str, path: &Path) -> String {
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=1,q=2", 4, 4);
	feed(&mut t, &command(control, path.to_str().unwrap().as_bytes()));
	let reply = replies(&mut t).pop().unwrap();
	let text = reply.split_once(';').unwrap().1;
	text.trim_end_matches("\x1b\\").to_owned()
}

#[test]
fn every_file_that_cannot_be_shown_gets_the_same_reply() {
	let text = File::new("text", b"not an image");
	let missing = std::env::temp_dir().join("poopterm-no-such-file");
	let paths = [
		missing.as_path(),
		&text.0,
		&std::env::temp_dir(),
		Path::new("/proc/self/environ"),
		Path::new("/dev/zero"),
		Path::new("relative"),
	];
	for medium in ["f", "t"] {
		for path in paths {
			for format in [
				"f=100",
				"f=100,o=z",
				"f=24,s=9,v=9",
				"f=32,s=9,v=9,o=z",
				"f=8,s=9,v=9",
			] {
				for action in ["a=t,i=5", "a=T,i=5", "a=q,i=5", "a=f,i=1"] {
					let control = format!("{action},{format},t={medium}");
					assert_eq!(answer(&control, path), UNREADABLE, "{control} {path:?}");
				}
			}
		}
	}
}

#[cfg(unix)]
#[test]
fn an_unreadable_file_and_shared_memory_get_that_reply_too() {
	use std::os::unix::fs::PermissionsExt;
	let secret = File::new("secret", &[0; 48]);
	std::fs::set_permissions(&secret.0, std::fs::Permissions::from_mode(0o000)).unwrap();
	// Root reads it anyway, but the file is too small for this image.
	assert_eq!(answer("a=t,i=5,f=32,s=9,v=9,t=f", &secret.0), UNREADABLE);
	for name in ["/poopterm-no-such-object", "", "/", "/a/b"] {
		let found = answer("a=t,i=5,f=32,s=9,v=9,t=s", Path::new(name));
		assert_eq!(found, UNREADABLE, "{name:?}");
	}
}

#[test]
fn a_frame_from_a_file_does_not_tell_its_size() {
	// 5×5 pixels do not fit the 4×4 image, which direct data may be told.
	let pixels = File::new("frame", &[0; 75]);
	assert_eq!(answer("a=f,i=1,f=24,s=5,v=5,t=f", &pixels.0), UNREADABLE);
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=1,q=2", 4, 4);
	send(&mut t, "a=f,i=1", 5, 5);
	assert_eq!(
		replies(&mut t),
		["\x1b_Gi=1;EINVAL:frame data outside the image\x1b\\"]
	);
}

#[test]
fn a_frame_for_no_image_does_not_tell_whether_its_file_exists() {
	let there = File::new("there", &[0; 48]);
	let gone = std::env::temp_dir().join("poopterm-no-such-file");
	let control = "a=f,i=9,f=24,s=4,v=4,t=f";
	assert_eq!(answer(control, &there.0), "ENOENT:image not found");
	assert_eq!(answer(control, &gone), "ENOENT:image not found");
}

#[test]
fn a_frame_for_no_image_still_consumes_its_temporary_file() {
	let marked = File::new("tty-graphics-protocol", &[0; 48]);
	answer("a=f,i=9,f=24,s=4,v=4,t=t", &marked.0);
	assert!(!marked.0.exists());
}

#[test]
fn files_that_can_be_shown_are_and_direct_data_keeps_its_errors() {
	let pixels = File::new("pixels", &[7; 48]);
	for control in ["a=t,i=5,f=24,s=4,v=4,t=f", "a=f,i=1,f=24,s=4,v=4,t=f"] {
		assert_eq!(answer(control, &pixels.0), "OK");
	}
	let mut t = terminal(20, 10);
	let cases = [
		("a=t,i=5,f=24,s=9,v=9", "ENODATA:insufficient image data"),
		("a=t,i=5,f=7,s=1,v=1", "EINVAL:unknown image format"),
		("a=t,i=5,f=24", "EINVAL:raw pixel data needs s and v"),
		// No such medium says nothing about any file.
		(
			"a=t,i=5,f=24,s=1,v=1,t=x",
			"EINVAL:transmission medium not available",
		),
	];
	for (control, expected) in cases {
		feed(&mut t, &command(control, b"abc"));
		assert_eq!(replies(&mut t), [format!("\x1b_Gi=5;{expected}\x1b\\")]);
	}
}

#[test]
fn the_reason_is_kept_for_the_local_user() {
	let missing = std::env::temp_dir().join("poopterm-no-such-file");
	let reason = "kitty graphics: no image from a file: ENOENT:no such file";
	// Other tests share the bounded log, and may push this out of it.
	assert!((0..50).any(|_| {
		assert_eq!(answer("a=t,i=5,f=100,t=f", &missing), UNREADABLE);
		let (warnings, _) = crate::warnings::recent();
		warnings.iter().any(|warning| warning.text == reason)
	}));
}
