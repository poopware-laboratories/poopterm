//! Other processes: whether one exists, hanging one up, and waiting for a
//! child to end. Process IDs of 0 or below name process groups to `kill`
//! (0 is our own), so they are refused rather than passed on.
#[cfg(unix)]
use std::io;

/// How a program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Exit {
	/// It exited with this status.
	Code(i32),
	/// A signal killed it. Windows reports fatal NTSTATUS codes here too
	/// (see `spawn_windows::exit_of`).
	Signal(i32),
}

/// Whether process `pid` exists, a zombie included, and we may signal it;
/// false for IDs of 0 or below.
#[cfg(any(not(target_os = "linux"), test))]
#[cfg(unix)]
pub(crate) fn exists(pid: i32) -> bool {
	// SAFETY: signal 0 sends nothing; it only checks the pid.
	pid > 0 && unsafe { libc::kill(pid, 0) } == 0
}

/// Process `pid`'s command name, as `ps -o comm` shows it without its
/// directory; `None` when it has ended, or the system does not say.
pub(crate) fn name(pid: i32) -> Option<String> {
	command_name(pid).as_deref().and_then(short_name)
}

/// A command name as the system gave it, without a directory or the
/// newline `/proc` ends it with; `None` when nothing is left.
pub(crate) fn short_name(raw: &str) -> Option<String> {
	// Windows command lines name the full path (`C:\…\powershell.exe`), so
	// both separators strip there. Elsewhere a backslash is a legitimate
	// name character and only `/` separates.
	#[cfg(windows)]
	let name = raw.rsplit(['/', '\\']).next().unwrap_or_default();
	#[cfg(not(windows))]
	let name = raw.rsplit('/').next().unwrap_or_default();
	let name = name.trim();
	(!name.is_empty()).then(|| name.to_owned())
}

#[cfg(target_os = "linux")]
fn command_name(pid: i32) -> Option<String> {
	std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()
}

#[cfg(target_os = "macos")]
fn command_name(pid: i32) -> Option<String> {
	let mut name = [0u8; 256];
	// SAFETY: writes at most `name.len()` bytes into `name`, returning how
	// many; 0 or less is an error.
	let length = unsafe { libc::proc_name(pid, name.as_mut_ptr().cast(), name.len() as u32) };
	let length = usize::try_from(length).ok().filter(|&n| n > 0)?;
	Some(String::from_utf8_lossy(&name[..length.min(name.len())]).into_owned())
}

#[cfg(windows)]
fn command_name(pid: i32) -> Option<String> {
	use std::{ffi::c_void, os::windows::ffi::OsStringExt};
	type Handle = *mut c_void;
	#[link(name = "kernel32")]
	unsafe extern "system" {
		fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
		fn QueryFullProcessImageNameW(
			process: Handle,
			flags: u32,
			name: *mut u16,
			size: *mut u32,
		) -> i32;
		fn CloseHandle(handle: Handle) -> i32;
	}
	/// `PROCESS_QUERY_LIMITED_INFORMATION`: enough to ask for the name.
	const ACCESS: u32 = 0x1000;
	if pid <= 0 {
		return None;
	}
	// SAFETY: opens the process read-only; a null result is an error.
	let process = unsafe { OpenProcess(ACCESS, 0, pid as u32) };
	if process.is_null() {
		return None;
	}
	let mut buffer = vec![0u16; 1024];
	let mut length = buffer.len() as u32;
	// SAFETY: writes at most `length` UTF-16 units into `buffer`.
	let found = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) };
	// SAFETY: closes the handle opened above.
	unsafe { CloseHandle(process) };
	(found != 0).then(|| {
		std::ffi::OsString::from_wide(&buffer[..length as usize])
			.to_string_lossy()
			.into_owned()
	})
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn command_name(_pid: i32) -> Option<String> {
	None
}

/// Sends `SIGHUP` to process `pid`, as a terminal does when it closes.
#[cfg(unix)]
pub(crate) fn hang_up(pid: i32) -> io::Result<()> {
	if pid <= 0 {
		return Err(io::ErrorKind::InvalidInput.into());
	}
	// SAFETY: sends a signal to one process; takes no memory.
	check(unsafe { libc::kill(pid, libc::SIGHUP) }).map(drop)
}

/// Waits for child `pid` to end, through interruptions, and says how.
#[cfg(unix)]
pub(crate) fn wait(pid: i32) -> io::Result<Exit> {
	loop {
		match wait_once(pid, 0) {
			Ok(Some(exit)) => return Ok(exit),
			Err(error) if error.kind() != io::ErrorKind::Interrupted => return Err(error),
			// Stopped or interrupted: still running.
			_ => {}
		}
	}
}

/// How child `pid` ended, or None while it runs; never blocks.
#[cfg(unix)]
pub(crate) fn try_wait(pid: i32) -> io::Result<Option<Exit>> {
	wait_once(pid, libc::WNOHANG)
}

#[cfg(unix)]
fn wait_once(pid: i32, flags: i32) -> io::Result<Option<Exit>> {
	let mut status = 0;
	// SAFETY: writes the status into the integer we own.
	let reaped = check(unsafe { libc::waitpid(pid, &mut status, flags) })?;
	Ok(if reaped == 0 { None } else { exit_of(status) })
}

/// How a `waitpid` status says the program ended, if it did.
#[cfg(unix)]
fn exit_of(status: i32) -> Option<Exit> {
	if libc::WIFEXITED(status) {
		Some(Exit::Code(libc::WEXITSTATUS(status)))
	} else if libc::WIFSIGNALED(status) {
		Some(Exit::Signal(libc::WTERMSIG(status)))
	} else {
		None
	}
}

/// A call's result, or the error it left in `errno` when it returned -1.
#[cfg(unix)]
fn check(result: i32) -> io::Result<i32> {
	if result == -1 {
		Err(io::Error::last_os_error())
	} else {
		Ok(result)
	}
}

#[cfg(all(test, unix))]
#[path = "process_tests.rs"]
mod tests;

#[cfg(test)]
mod name_tests {
	use super::short_name;

	#[test]
	fn directories_and_newlines_are_stripped() {
		assert_eq!(short_name("/usr/bin/tool\n").as_deref(), Some("tool"));
		assert_eq!(short_name("tool"), Some("tool".to_owned()));
		assert_eq!(short_name(""), None);
		assert_eq!(short_name("/"), None);
		assert_eq!(short_name("  \n"), None);
	}

	#[cfg(windows)]
	#[test]
	fn windows_paths_strip_both_separators() {
		assert_eq!(
			short_name(r"C:\Windows\System32\cmd.exe").as_deref(),
			Some("cmd.exe")
		);
		assert_eq!(short_name(r"C:\tools\run").as_deref(), Some("run"));
	}

	#[cfg(not(windows))]
	#[test]
	fn a_backslash_is_a_name_character_off_windows() {
		assert_eq!(short_name(r"/opt/a\b").as_deref(), Some(r"a\b"));
	}

	#[cfg(windows)]
	#[test]
	fn this_process_is_named_by_its_executable() {
		let exe = std::env::current_exe().unwrap();
		let expected = exe.file_name().unwrap().to_string_lossy().into_owned();
		assert_eq!(
			super::name(std::process::id() as i32).as_deref(),
			Some(expected.as_str())
		);
	}

	#[cfg(windows)]
	#[test]
	fn ids_that_name_no_process_give_no_name() {
		assert_eq!(super::name(0), None);
		assert_eq!(super::name(-1), None);
	}
}
