//! Who and where we run: the user ID, an account's login name and shell
//! from the account database, and the host name.
#[cfg(unix)]
use std::ffi::CStr;

/// This process's real user ID.
#[cfg(unix)]
pub(crate) fn uid() -> u32 {
	// SAFETY: `getuid` takes no arguments, touches no memory and cannot fail.
	unsafe { libc::getuid() }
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
///
/// The DNS host name, not `%COMPUTERNAME%`: that is the NetBIOS name,
/// upper-case and cut to 15 characters, while shells report the DNS name
/// in OSC 7 — a longer name would read as a remote directory.
#[cfg(windows)]
pub(crate) fn hostname() -> Option<String> {
	#[link(name = "kernel32")]
	unsafe extern "system" {
		fn GetComputerNameExW(name_type: i32, buffer: *mut u16, size: *mut u32) -> i32;
	}
	/// `ComputerNameDnsHostname`.
	const DNS_HOSTNAME: i32 = 1;
	let mut buffer = [0u16; 256];
	let mut length = buffer.len() as u32;
	// SAFETY: the buffer holds 256 UTF-16 units and `length` says so before
	// the call; it returns the count written excluding the terminator.
	let ok = unsafe { GetComputerNameExW(DNS_HOSTNAME, buffer.as_mut_ptr(), &mut length) };
	if ok != 0 {
		let name = String::from_utf16_lossy(&buffer[..length as usize]);
		if !name.is_empty() {
			return Some(name);
		}
	}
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

#[cfg(all(test, windows))]
mod tests {
	#[test]
	fn the_windows_host_name_is_the_dns_one() {
		let name = super::hostname().expect("this machine has a host name");
		assert!(!name.is_empty());
		if let Ok(netbios) = std::env::var("COMPUTERNAME") {
			// The DNS name starts with the NetBIOS name where the latter was
			// not cut at 15 characters, and may continue past it.
			let head = &netbios[..netbios.len().min(15)];
			assert!(
				name
					.to_ascii_lowercase()
					.starts_with(&head.to_ascii_lowercase()),
				"{name} vs {netbios}"
			);
		}
	}
}
