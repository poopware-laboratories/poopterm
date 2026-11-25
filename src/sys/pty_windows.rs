//! A terminal on Windows, from ConPTY: `CreatePseudoConsole` makes a pair
//! of pipes and an `HPCON` that a child started with
//! `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE` sees as its console. There is no
//! slave descriptor: the pseudoconsole holds the child's ends itself.
//!
//! The window size is cells only, as `COORD` carries no pixels; a program
//! asking for pixels gets zeroes, and the app's own grid knows the rest.
use std::{
	ffi::c_void,
	fs::File,
	io::{self, Read, Write},
	os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
	ptr,
	sync::{
		Arc,
		atomic::{AtomicBool, Ordering},
	},
};

/// A terminal's size, as ConPTY takes it. The pixel fields are always 0:
/// `COORD` has no room for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WindowSize {
	pub cols: u16,
	pub rows: u16,
	pub pixel_width: u16,
	pub pixel_height: u16,
}

impl WindowSize {
	/// A grid of `cols`×`rows` cells of `cell` pixels (width, height), each
	/// value saturated to what the ioctl carries.
	pub(crate) fn of(cols: usize, rows: usize, cell: (usize, usize)) -> Self {
		let fit = |n: usize| n.min(u16::MAX.into()) as u16;
		Self {
			cols: fit(cols),
			rows: fit(rows),
			pixel_width: fit(cols.saturating_mul(cell.0)),
			pixel_height: fit(rows.saturating_mul(cell.1)),
		}
	}
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Coord {
	x: i16,
	y: i16,
}

#[repr(C)]
struct SecurityAttributes {
	length: u32,
	descriptor: *mut c_void,
	inherit: i32,
}

type Handle = RawHandle;
pub(crate) type Hpcon = *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
	fn CreatePipe(
		read: *mut Handle,
		write: *mut Handle,
		attributes: *const SecurityAttributes,
		size: u32,
	) -> i32;
	fn SetHandleInformation(handle: Handle, mask: u32, flags: u32) -> i32;
	fn CreatePseudoConsole(
		size: Coord,
		input: Handle,
		output: Handle,
		flags: u32,
		console: *mut Hpcon,
	) -> i32;
	fn ResizePseudoConsole(console: Hpcon, size: Coord) -> i32;
	fn ClosePseudoConsole(console: Hpcon);
}

/// `HANDLE_FLAG_INHERIT`, the only handle flag we change.
const INHERIT: u32 = 0x0000_0001;

/// The pseudoconsole itself, closed once: when the child ends, or when the
/// last owner drops.
pub(crate) struct Console {
	handle: Hpcon,
	closed: AtomicBool,
}

// SAFETY: `HPCON` names a kernel object, not memory of ours; closing is
// made once by the atomic flag, and the handle is otherwise only read.
unsafe impl Send for Console {}
// SAFETY: as above; `Arc<Console>` is shared by the session and its child.
unsafe impl Sync for Console {}

impl Console {
	fn new(handle: Hpcon) -> Self {
		Self {
			handle,
			closed: AtomicBool::new(false),
		}
	}

	pub(crate) fn handle(&self) -> Hpcon {
		self.handle
	}

	/// Closes the console, once, waking the reader with end of file.
	pub(crate) fn close(&self) {
		if !self.closed.swap(true, Ordering::AcqRel) {
			// SAFETY: this is the one close of a console we own.
			unsafe { ClosePseudoConsole(self.handle) }
		}
	}
}

impl Drop for Console {
	fn drop(&mut self) {
		self.close();
	}
}

/// The side a session keeps: the pseudoconsole and both of our pipe ends.
pub(crate) struct Master {
	console: Arc<Console>,
	/// What we write the child's input to; taken by the writer thread.
	input: Option<OwnedHandle>,
	/// What we read the child's output from; taken by the reader thread.
	output: Option<OwnedHandle>,
}

impl Master {
	pub(crate) fn handle(&self) -> Hpcon {
		self.console.handle()
	}

	/// The console, shared with the child so its end closes it too.
	pub(crate) fn console(&self) -> Arc<Console> {
		Arc::clone(&self.console)
	}
}

/// The pseudoconsole a session was opened with.
pub(crate) struct Pair {
	pub(crate) master: Master,
}

impl Pair {
	pub(crate) fn reader(&mut self) -> io::Result<Box<dyn Read + Send>> {
		let output = self
			.master
			.output
			.take()
			.ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
		Ok(Box::new(File::from(output)))
	}

	pub(crate) fn writer(&mut self) -> io::Result<Box<dyn Write + Send>> {
		let input = self
			.master
			.input
			.take()
			.ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
		Ok(Box::new(File::from(input)))
	}
}

/// A new pseudoconsole of `size`, with both of our pipe ends not inherited
/// by any program we start later.
pub(crate) fn open(size: WindowSize) -> io::Result<Pair> {
	let (input_read, input_write) = pipe()?;
	let (output_read, output_write) = pipe()?;
	let mut console = ptr::null_mut();
	// SAFETY: both console ends are open and inheritable; `console` is a
	// local for the call to fill.
	let made = unsafe {
		CreatePseudoConsole(
			coord(size),
			input_read.as_raw_handle(),
			output_write.as_raw_handle(),
			0,
			&mut console,
		)
	};
	// The pseudoconsole holds the child's ends now.
	drop(input_read);
	drop(output_write);
	if made != 0 {
		return Err(io::Error::last_os_error());
	}
	let pair = Pair {
		master: Master {
			console: Arc::new(Console::new(console)),
			input: Some(input_write),
			output: Some(output_read),
		},
	};
	set_inherit(pair.master.input.as_ref().expect("input is ours"), false)?;
	set_inherit(pair.master.output.as_ref().expect("output is ours"), false)?;
	Ok(pair)
}

/// A pipe whose ends both start inheritable; the caller clears the flag on
/// its own end.
fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
	let attributes = SecurityAttributes {
		length: std::mem::size_of::<SecurityAttributes>() as u32,
		descriptor: ptr::null_mut(),
		inherit: 1,
	};
	let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());
	// SAFETY: writes the two new handles into the locals we own.
	if unsafe { CreatePipe(&mut read, &mut write, &attributes, 0) } == 0 {
		return Err(io::Error::last_os_error());
	}
	// SAFETY: the read end was just created and nothing else owns it.
	let read = unsafe { OwnedHandle::from_raw_handle(read) };
	// SAFETY: the write end was just created and nothing else owns it.
	let write = unsafe { OwnedHandle::from_raw_handle(write) };
	Ok((read, write))
}

fn set_inherit(handle: &OwnedHandle, inherit: bool) -> io::Result<()> {
	let flags = u32::from(inherit);
	// SAFETY: sets a flag on a handle we own; takes no memory.
	if unsafe { SetHandleInformation(handle.as_raw_handle(), INHERIT, flags) } == 0 {
		return Err(io::Error::last_os_error());
	}
	Ok(())
}

/// `size` as ConPTY takes it, saturating to a `SHORT`.
fn coord(size: WindowSize) -> Coord {
	let fit = |n: u16| i16::try_from(n).unwrap_or(i16::MAX);
	Coord {
		x: fit(size.cols),
		y: fit(size.rows),
	}
}

/// Sets the size of the terminal `master` is a side of.
pub(crate) fn set_size(master: &Master, size: WindowSize) -> io::Result<()> {
	// SAFETY: `master` owns the console; takes only a value.
	if unsafe { ResizePseudoConsole(master.console.handle(), coord(size)) } != 0 {
		return Err(io::Error::last_os_error());
	}
	Ok(())
}

/// ConPTY does not say which program has the console, and Windows has no
/// process groups to ask; closing a tab never asks.
pub(crate) fn foreground(_master: &Master) -> io::Result<i32> {
	Err(io::ErrorKind::NotFound.into())
}

#[cfg(test)]
#[path = "pty_windows_tests.rs"]
mod tests;
