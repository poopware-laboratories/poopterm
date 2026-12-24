//! The console a release was started from. It is a windowed program, so
//! Windows gives it none, and what it prints at a prompt would be lost.
#![allow(unsafe_code, reason = "kernel32 console calls")]

use std::io::{stderr, stdout};
use std::os::windows::io::{AsRawHandle, RawHandle};

/// `ATTACH_PARENT_PROCESS`: the console of whatever started this program.
const PARENT: u32 = u32::MAX;
/// `STD_OUTPUT_HANDLE` and `STD_ERROR_HANDLE`.
const OUTPUT: u32 = -11i32 as u32;
const ERROR: u32 = -12i32 as u32;
/// `FILE_TYPE_UNKNOWN`: also what a handle that is not open answers.
const UNKNOWN: u32 = 0;

#[link(name = "kernel32")]
unsafe extern "system" {
	fn AttachConsole(process_id: u32) -> i32;
	fn GetFileType(file: RawHandle) -> u32;
	fn SetStdHandle(which: u32, handle: RawHandle) -> i32;
}

/// Prints to the parent's console from here on, unless output is redirected
/// to a file or a pipe, which stays. Does nothing where there is no such
/// console (Explorer) or this program has one already (debug builds).
pub(crate) fn attach_to_parent() -> bool {
	// Attaching points both at the console, even when they were redirected.
	let (output, error) = (stdout().as_raw_handle(), stderr().as_raw_handle());
	// SAFETY: takes a number and touches no memory of ours; the standard
	// library asks for the standard handles again at every write.
	let attached = unsafe { AttachConsole(PARENT) != 0 };
	if attached {
		put_back(OUTPUT, output);
		put_back(ERROR, error);
	}
	attached
}

/// Whether `handle` is a file, a pipe or a device that can be written to.
/// Started without redirection, a windowed program has none.
fn is_open(handle: RawHandle) -> bool {
	// SAFETY: only asks; a null or closed handle answers `UNKNOWN`.
	unsafe { GetFileType(handle) != UNKNOWN }
}

/// Makes `handle` the standard one again if it was redirected.
fn put_back(which: u32, handle: RawHandle) {
	if is_open(handle) {
		// SAFETY: stores the handle this process was started with, which
		// stays open until it ends.
		unsafe { SetStdHandle(which, handle) };
	}
}

#[cfg(test)]
#[path = "console_tests.rs"]
mod tests;
