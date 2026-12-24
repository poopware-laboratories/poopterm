//! The console a release was started from. It is a windowed program, so
//! Windows gives it none, and what it prints at a prompt would be lost.
#![allow(unsafe_code, reason = "kernel32 console call")]

/// `ATTACH_PARENT_PROCESS`: the console of whatever started this program.
const PARENT: u32 = u32::MAX;

#[link(name = "kernel32")]
unsafe extern "system" {
	fn AttachConsole(process_id: u32) -> i32;
}

/// Prints to the parent's console from here on, unless output is redirected
/// to a file or a pipe, which stays. Does nothing where there is no such
/// console (Explorer) or this program has one already (debug builds).
pub(crate) fn attach_to_parent() -> bool {
	// SAFETY: takes a number and touches no memory of ours; the standard
	// library asks for the standard handles again at every write.
	unsafe { AttachConsole(PARENT) != 0 }
}

#[cfg(test)]
#[path = "console_tests.rs"]
mod tests;
