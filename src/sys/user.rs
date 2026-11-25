//! Who and where we run: the user ID, an account's login name and shell
//! from the account database, and the host name.
#[cfg(unix)]
use std::ffi::CStr;

/// This process's real user ID. Windows has no account database entry for
/// it, so the ID is only used as a key and is always 0.
#[cfg(windows)]
#[cfg_attr(
	windows,
	expect(
		dead_code,
		reason = "Windows runtime paths do not use POSIX user ids yet"
	)
)]
pub(crate) fn uid() -> u32 {
	0
}

/// This process's real user ID.
#[cfg(unix)]
pub(crate) fn uid() -> u32 {
	// SAFETY: `getuid` takes no arguments, touches no memory and cannot fail.
	unsafe { libc::getuid() }
}

/// The login shell the account database lists for user `uid` (what `chsh`
/// sets), or None for an unknown user or a lookup error. Windows names its
/// shell in `%COMSPEC` instead, which [`login_shell`] reads.
#[cfg(windows)]
#[cfg_attr(
	windows,
	expect(
		dead_code,
		reason = "Windows uses %COMSPEC instead of the account database"
	)
)]
pub(crate) fn shell(_uid: u32) -> Option<String> {
	None
}

/// The login shell the account database lists for user `uid` (what `chsh`
/// sets), or None for an unknown user or a lookup error.
#[cfg(unix)]
pub(crate) fn shell(uid: u32) -> Option<String> {
	account(uid, |entry| entry.pw_shell)
}

/// The login name of user `uid`, or None for an unknown user or a lookup
/// error.
#[cfg(unix)]
pub(crate) fn login(uid: u32) -> Option<String> {
	account(uid, |entry| entry.pw_name)
}

/// The text field `pick` chooses of user `uid`'s account entry.
#[cfg(unix)]
fn account(uid: u32, pick: fn(&libc::passwd) -> *mut libc::c_char) -> Option<String> {
	let mut entry = std::mem::MaybeUninit::<libc::passwd>::uninit();
	let mut buffer = vec![0u8; 4096];
	let mut found: *mut libc::passwd = std::ptr::null_mut();
	let (into, room) = (buffer.as_mut_ptr().cast(), buffer.len());
	// SAFETY: `entry`, `buffer` and `found` outlive the call and the buffer's
	// length is passed with it; `getpwuid_r` writes only inside them. Never
	// plain `getpwuid`, whose one buffer other threads share.
	let status = unsafe { libc::getpwuid_r(uid, entry.as_mut_ptr(), into, room, &mut found) };
	if status != 0 || found.is_null() {
		return None;
	}
	// SAFETY: a zero status with a non-null `found` means `getpwuid_r` filled
	// in `entry`, which we own; we read it, not the pointer it handed back.
	let field = pick(unsafe { entry.assume_init_ref() });
	if field.is_null() {
		return None;
	}
	// SAFETY: the account's text fields are NUL-terminated strings inside
	// `buffer`, which is alive here; it is copied before `buffer` is dropped.
	unsafe { CStr::from_ptr(field) }
		.to_str()
		.ok()
		.map(str::to_owned)
}

/// This machine's host name, or None if the system cannot say.
#[cfg(windows)]
pub(crate) fn hostname() -> Option<String> {
	std::env::var("COMPUTERNAME")
		.ok()
		.filter(|name| !name.is_empty())
}

/// This machine's host name, or None if the system cannot say.
#[cfg(unix)]
pub(crate) fn hostname() -> Option<String> {
	// POSIX host names are at most 255 bytes; one more keeps the NUL.
	let mut buffer = [0u8; 256];
	// SAFETY: the buffer is writable for the whole length passed.
	if unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) } != 0 {
		return None;
	}
	let end = buffer
		.iter()
		.position(|&byte| byte == 0)
		.unwrap_or(buffer.len());
	Some(String::from_utf8_lossy(&buffer[..end]).into_owned())
}

#[cfg(all(test, not(windows)))]
#[path = "user_tests.rs"]
mod tests;
