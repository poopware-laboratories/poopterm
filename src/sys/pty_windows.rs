//! A terminal on Windows, from ConPTY: `CreatePseudoConsole` makes a pair
//! of pipes and an `HPCON` that a child started with
//! `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE` sees as its console. There is no
//! slave descriptor: the pseudoconsole holds the child's ends itself.
//!
//! The window size given to ConPTY is cells only, as `COORD` carries no
//! pixels; [`WindowSize`] still computes the pixel size for the app.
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

/// A terminal's size: cells for ConPTY (the only thing `COORD` carries),
/// and the computed pixel size for everyone else. Each value saturates to
/// what the widest field holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WindowSize {
	pub cols: u16,
	pub rows: u16,
	pub pixel_width: u16,
	pub pixel_height: u16,
}

impl WindowSize {
	/// A grid of `cols`×`rows` cells of `cell` pixels (width, height), each
	/// value saturated to what a `u16` carries.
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
	fn PeekNamedPipe(
		pipe: Handle,
		buffer: *mut c_void,
		size: u32,
		read: *mut u32,
		available: *mut u32,
		left: *mut u32,
	) -> i32;
	fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
	#[cfg(test)]
	fn GetHandleInformation(handle: Handle, flags: *mut u32) -> i32;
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

/// `HANDLE_FLAG_INHERIT`, asked about in tests.
#[cfg(test)]
const INHERIT: u32 = 0x0000_0001;

/// The pseudoconsole itself, closed once: when the child ends, or when the
/// last owner drops.
pub(crate) struct Console {
	handle: Hpcon,
	closed: AtomicBool,
	/// Set when the child on this console ended: the reader drains what is
	/// left in the pipe, then reports end of file (see [`DrainReader`]).
	exited: AtomicBool,
	/// A duplicate of the child's process handle, so the reader can notice
	/// the child ending (a session never calls `wait` while it runs).
	process: std::sync::Mutex<Option<OwnedHandle>>,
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
			exited: AtomicBool::new(false),
			process: std::sync::Mutex::new(None),
		}
	}

	/// Keeps a duplicate of the child's process handle for the reader.
	pub(crate) fn register_process(&self, process: &OwnedHandle) {
		if let Ok(duplicate) = process.try_clone() {
			*self.process.lock().expect("console lock") = Some(duplicate);
		}
	}

	/// Whether the registered child has ended, without waiting for it.
	fn child_ended(&self) -> bool {
		let guard = self.process.lock().expect("console lock");
		let Some(process) = guard.as_ref() else {
			return false;
		};
		// SAFETY: asks, without waiting, about a handle this console keeps.
		let waited = unsafe { WaitForSingleObject(process.as_raw_handle(), 0) };
		waited == 0
	}

	pub(crate) fn handle(&self) -> Hpcon {
		self.handle
	}

	/// Marks the child as ended, so the reader finishes the pipe.
	pub(crate) fn mark_exited(&self) {
		self.exited.store(true, Ordering::Release);
	}

	fn exited(&self) -> bool {
		self.exited.load(Ordering::Acquire)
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

/// How long the reader waits, in empty polls, after the child ended
/// before believing the pipe is drained: the console may still flush its
/// last output after the process is gone.
const DRAIN_POLLS: u32 = 10;
const DRAIN_PAUSE: std::time::Duration = std::time::Duration::from_millis(5);

/// The output end, aware of the console's child. ConPTY never signals end
/// of file on its own — the pipe stays open while the pseudoconsole
/// exists — so closing the console is not how the reader learns the
/// program ended. Once the child is marked exited, this reader returns
/// what is buffered and then end of file, which keeps a fast program's
/// last output from being discarded by an early close.
pub(crate) struct DrainReader {
	inner: File,
	console: Arc<Console>,
}

impl DrainReader {
	fn available(&self) -> Option<usize> {
		let mut available = 0u32;
		// SAFETY: asks how many bytes the pipe holds; writes only into the
		// locals it is given, with no buffer to overflow.
		let peeked = unsafe {
			PeekNamedPipe(
				self.inner.as_raw_handle(),
				ptr::null_mut(),
				0,
				ptr::null_mut(),
				&mut available,
				ptr::null_mut(),
			)
		};
		(peeked != 0).then_some(available as usize)
	}
}

impl Read for DrainReader {
	fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
		let mut empty_polls = 0;
		loop {
			match self.available() {
				Some(0) => {
					if self.console.child_ended() {
						self.console.mark_exited();
					}
					if self.console.exited() {
						empty_polls += 1;
						if empty_polls >= DRAIN_POLLS {
							return Ok(0);
						}
					}
					std::thread::sleep(DRAIN_PAUSE);
				}
				Some(ready) => {
					let want = ready.min(buffer.len());
					return self.inner.read(&mut buffer[..want]);
				}
				// The pipe is gone (the console closed under us): a plain
				// read reports end of file or the error, as before.
				None => return self.inner.read(buffer),
			}
		}
	}
}

impl Pair {
	pub(crate) fn reader(&mut self) -> io::Result<Box<dyn Read + Send>> {
		let output = self
			.master
			.output
			.take()
			.ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
		Ok(Box::new(DrainReader {
			inner: File::from(output),
			console: self.master.console(),
		}))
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

/// A new pseudoconsole of `size`. Both pipes are created non-inheritable:
/// ConPTY does not need inheritable handles, and an inheritable end
/// inherited by an unrelated child would keep our reader from ever
/// seeing end of file.
pub(crate) fn open(size: WindowSize) -> io::Result<Pair> {
	let (input_read, input_write) = pipe()?;
	let (output_read, output_write) = pipe()?;
	let mut console = ptr::null_mut();
	// SAFETY: both console ends are open; `console` is a local for the
	// call to fill.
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
	Ok(Pair {
		master: Master {
			console: Arc::new(Console::new(console)),
			input: Some(input_write),
			output: Some(output_read),
		},
	})
}

/// A pipe whose ends are not inherited by any child process.
fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
	let attributes = SecurityAttributes {
		length: std::mem::size_of::<SecurityAttributes>() as u32,
		descriptor: ptr::null_mut(),
		inherit: 0,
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
