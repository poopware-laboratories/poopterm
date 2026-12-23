//! Tests for the file URIs shells report as working directories, on every
//! platform: the Windows rules are pure text, so each target pins them.
use std::path::PathBuf;

use super::{decode_uri_path, decode_uri_text, is_unc_or_device_path, is_windows_path, uri_path};

#[test]
fn percent_escapes_decode_to_text_or_fail() {
	assert_eq!(
		decode_uri_text("/tmp/%E7%8C%AB%23x%25").as_deref(),
		Some("/tmp/猫#x%")
	);
	for path in ["%", "%2", "%zz", "a%00b", "a%1fb", "a%7fb", "\u{7f}"] {
		assert_eq!(decode_uri_text(path), None, "{path:?}");
	}
}

#[test]
fn windows_paths_are_drives_and_unc_shares() {
	for path in [
		r"C:\Users",
		"C:/Users",
		r"\\server\share",
		r"\\server\share\dir",
	] {
		assert!(is_windows_path(path), "{path}");
	}
	for path in [
		"C:",
		"C:Users",
		"/c/Users",
		"\\",
		"\\\\",
		"relative/path",
		"https://example.com",
	] {
		assert!(!is_windows_path(path), "{path}");
	}
}

#[test]
fn unc_and_device_spellings_are_recognised_without_resolving_them() {
	for path in [
		r"\\server\share",
		r"\\server\share\dir\file.txt",
		r"\\?\C:\Users",
		r"\\.\pipe\poopterm",
		r"\\server",
		"//server/share",
		"//server/share/dir",
	] {
		assert!(is_unc_or_device_path(path), "{path}");
	}
	for path in [
		r"C:\Users",
		"C:/Users",
		"/tmp/x",
		"/no/such/file",
		"src/main.rs",
		r"\single\leading",
		"///triple/slash",
		"https://example.com",
		"",
	] {
		assert!(!is_unc_or_device_path(path), "{path}");
	}
}

#[cfg(windows)]
#[test]
fn reserved_device_names_are_devices_on_windows() {
	for path in [
		"CON",
		"con",
		r"C:\dir\NUL",
		r"\\.\pipe\CON",
		"NUL.txt",
		"COM1",
		"com9",
		"LPT1",
		"CONIN$",
		"CONOUT$",
		"AUX",
		"PRN",
	] {
		assert!(is_unc_or_device_path(path), "{path}");
	}
	for path in [
		r"C:\Users\notes.txt",
		"COM10",
		"COM0",
		"console",
		r"C:\dir\CONx",
	] {
		assert!(!is_unc_or_device_path(path), "{path}");
	}
}

#[cfg(windows)]
#[test]
fn superscript_digits_count_in_device_names() {
	// Windows documents COM¹, COM², COM³, LPT¹, LPT² and LPT³ as reserved
	// too: they are the same devices as COM1 and friends.
	for path in ["COM¹", "com²", r"C:\dir\LPT³.txt", "COM¹.txt"] {
		assert!(is_unc_or_device_path(path), "{path}");
	}
	// The prefix still needs exactly one digit.
	for path in ["COM¹0", "COM⁰", "LPT⁴", "COM¹¹"] {
		assert!(!is_unc_or_device_path(path), "{path}");
	}
}

#[test]
fn a_windows_uri_path_drops_its_root_before_the_drive() {
	let path = uri_path("/C:/Users/me");
	#[cfg(windows)]
	assert_eq!(path, PathBuf::from(r"C:\Users\me"));
	#[cfg(unix)]
	assert_eq!(path, PathBuf::from("/C:/Users/me"));
	assert_eq!(uri_path("/tmp/x"), PathBuf::from("/tmp/x"));
}

#[test]
fn only_absolute_uri_paths_are_directories() {
	#[cfg(unix)]
	{
		assert_eq!(decode_uri_path("/tmp/x"), Some(PathBuf::from("/tmp/x")));
		assert_eq!(decode_uri_path("tmp/x"), None);
	}
	#[cfg(windows)]
	{
		assert_eq!(
			decode_uri_path("/C:/Users/me"),
			Some(PathBuf::from(r"C:\Users\me"))
		);
		assert_eq!(
			decode_uri_path(r"C:\Users\me"),
			Some(PathBuf::from(r"C:\Users\me"))
		);
		assert_eq!(decode_uri_path("/home/me"), None, "a POSIX path is not one");
		assert_eq!(decode_uri_path("Users/me"), None);
	}
}
