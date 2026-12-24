//! Saved tab working directories (`sessions.txt` in the state directory).
use std::{
	env, fs,
	path::{Path, PathBuf},
};

use crate::config::{Preferences, config_path, state_dir};

/// Where tabs are saved; falls back beside the config file without `HOME`.
fn session_path() -> PathBuf {
	state_dir().map_or_else(legacy_session_path, |dir| dir.join("sessions.txt"))
}

/// Where versions before the XDG state directory saved tabs.
fn legacy_session_path() -> PathBuf {
	config_path().with_file_name("sessions.txt")
}

// Session state is separate from user settings; hex encoding preserves unusual paths.
pub(crate) fn read_session_dirs() -> Vec<PathBuf> {
	read_session_dirs_from(&[&session_path(), &legacy_session_path()])
}

/// Reads the first of `paths` that exists.
fn read_session_dirs_from(paths: &[&Path]) -> Vec<PathBuf> {
	paths
		.iter()
		.find_map(|path| fs::read_to_string(path).ok())
		.unwrap_or_default()
		.lines()
		.filter_map(decode_session_path)
		.take(12)
		.collect()
}

pub(crate) fn decode_session_path(line: &str) -> Option<PathBuf> {
	if !line.len().is_multiple_of(2) {
		return None;
	}
	let bytes = line
		.as_bytes()
		.as_chunks::<2>()
		.0
		.iter()
		.map(|pair| {
			let text = std::str::from_utf8(pair).ok()?;
			u8::from_str_radix(text, 16).ok()
		})
		.collect::<Option<Vec<_>>>()?;
	String::from_utf8(bytes).ok().map(PathBuf::from)
}

pub(crate) fn save_session_dirs(dirs: &[PathBuf]) -> std::io::Result<()> {
	let path = session_path();
	if let Some(parent) = path.parent() {
		fs::create_dir_all(parent)?;
	}
	let text = dirs
		.iter()
		.take(12)
		.map(|dir| {
			dir
				.to_string_lossy()
				.as_bytes()
				.iter()
				.map(|b| format!("{b:02x}"))
				.collect::<String>()
		})
		.collect::<Vec<_>>()
		.join("\n");
	let temp = path.with_extension(format!("{}.tmp", std::process::id()));
	fs::write(&temp, text)?;
	fs::rename(temp, path)
}

pub(crate) fn default_cwd() -> PathBuf {
	#[cfg(windows)]
	{
		if let Some(home) = crate::sys::known_folder::profile().or_else(|| {
			windows_home(
				env::var_os("USERPROFILE"),
				env::var_os("HOMEDRIVE"),
				env::var_os("HOMEPATH"),
			)
		}) {
			return home;
		}
		env::current_dir().unwrap_or_else(|_| PathBuf::from("C:\\"))
	}
	#[cfg(not(windows))]
	{
		crate::config::home_dir()
			.or_else(|| env::current_dir().ok())
			.unwrap_or_else(|| PathBuf::from("/"))
	}
}

/// The Windows home directory: the profile when known, else the drive and
/// path Windows splits it into, else none.
#[cfg(windows)]
fn windows_home(
	profile: Option<std::ffi::OsString>,
	drive: Option<std::ffi::OsString>,
	path: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
	if let Some(home) = profile
		.filter(|profile| !profile.is_empty())
		.map(PathBuf::from)
		.filter(|home| home.is_absolute())
	{
		return Some(home);
	}
	let (drive, path) = (drive?, path?);
	let mut home = PathBuf::from(drive);
	home.push(path);
	home.is_absolute().then_some(home)
}

pub(crate) fn restored_session_dirs() -> Vec<PathBuf> {
	if !Preferences::load().restore_sessions {
		return vec![default_cwd()];
	}
	let dirs: Vec<_> = read_session_dirs()
		.into_iter()
		.map(|dir| restored_dir(dir).unwrap_or_else(default_cwd))
		.collect();
	if dirs.is_empty() {
		vec![default_cwd()]
	} else {
		dirs
	}
}

/// A saved directory that is safe to open: not a UNC share or device, and
/// still a directory. The guard comes first, so checking a saved network
/// path cannot make Windows contact its server.
fn restored_dir(dir: PathBuf) -> Option<PathBuf> {
	if crate::shell_integration::is_unc_or_device_path(&dir.to_string_lossy()) {
		return None;
	}
	dir.is_dir().then_some(dir)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_saved_network_or_device_directory_is_never_checked() {
		assert_eq!(restored_dir(PathBuf::from("//server/share")), None);
		assert_eq!(restored_dir(PathBuf::from(r"\\server\share")), None);
	}

	#[test]
	fn a_saved_directory_that_still_exists_is_restored() {
		let dir = env::temp_dir();
		assert_eq!(restored_dir(dir.clone()), Some(dir));
	}

	#[test]
	fn a_saved_directory_that_is_gone_is_not_restored() {
		let missing = env::temp_dir().join("poopterm-session-does-not-exist");
		assert_eq!(restored_dir(missing), None);
	}

	#[test]
	fn session_paths_preserve_punctuation() {
		let path = "/tmp/a,b#c \"quoted\"/猫";
		let encoded = path
			.as_bytes()
			.iter()
			.map(|b| format!("{b:02x}"))
			.collect::<String>();
		assert_eq!(decode_session_path(&encoded), Some(path.into()));
		assert!(decode_session_path("xyz").is_none());
	}

	#[test]
	fn sessions_saved_beside_the_config_are_still_restored() {
		let dir = env::temp_dir().join(format!("poopterm-sessions-{}", std::process::id()));
		fs::create_dir_all(&dir).unwrap();
		let (state, legacy) = (dir.join("state.txt"), dir.join("legacy.txt"));
		fs::write(&legacy, "2f746d70").unwrap();
		assert_eq!(
			read_session_dirs_from(&[&state, &legacy]),
			[PathBuf::from("/tmp")]
		);
		fs::write(&state, "2f").unwrap();
		assert_eq!(
			read_session_dirs_from(&[&state, &legacy]),
			[PathBuf::from("/")]
		);
		fs::remove_dir_all(dir).unwrap();
	}

	/// A directory of one test, named for the process and the test so tests
	/// running together never share it, and removed with it.
	struct TempDir(PathBuf);

	impl TempDir {
		fn new(name: &str) -> Self {
			let dir = env::temp_dir().join(format!("poopterm-sessions-{}-{name}", std::process::id()));
			let _ = fs::remove_dir_all(&dir);
			fs::create_dir_all(&dir).unwrap();
			Self(dir)
		}

		/// Writes `text` to `name` here and gives its path.
		fn file(&self, name: &str, text: &str) -> PathBuf {
			let path = self.0.join(name);
			fs::write(&path, text).unwrap();
			path
		}
	}

	impl Drop for TempDir {
		fn drop(&mut self) {
			let _ = fs::remove_dir_all(&self.0);
		}
	}

	/// `text` as `save_session_dirs` writes it: its bytes as hex pairs.
	fn hex(text: &str) -> String {
		text
			.as_bytes()
			.iter()
			.map(|byte| format!("{byte:02x}"))
			.collect()
	}

	#[test]
	fn hex_decodes_in_either_case_to_utf8_text() {
		assert_eq!(decode_session_path("2f746d70"), Some(PathBuf::from("/tmp")));
		assert_eq!(decode_session_path("2F746D70"), Some(PathBuf::from("/tmp")));
		// A character outside ASCII is its whole multi-byte sequence.
		assert_eq!(decode_session_path("e78cab"), Some(PathBuf::from("猫")));
		let windows = "C:\\Users\\猫";
		assert_eq!(decode_session_path(&hex(windows)), Some(windows.into()));
	}

	#[test]
	fn odd_lengths_and_non_hex_pairs_decode_to_nothing() {
		// Half a byte, a bad digit in either position, and a stray space
		// that is not trimmed.
		for line in ["2", "2f7", "zz", "2fzz", " 2f", "2f 6d"] {
			assert_eq!(decode_session_path(line), None, "{line:?}");
		}
	}

	#[test]
	fn bytes_that_are_not_utf8_text_decode_to_nothing() {
		// 0xff starts no UTF-8 sequence, 猫's first two bytes are cut off,
		// and 0x80 is a continuation byte on its own.
		for line in ["ff", "e78c", "80"] {
			assert_eq!(decode_session_path(line), None, "{line:?}");
		}
	}

	#[test]
	fn no_saved_file_reads_as_no_directories() {
		assert!(read_session_dirs_from(&[]).is_empty());
		let missing = env::temp_dir().join("poopterm-sessions-not-written.txt");
		assert!(read_session_dirs_from(&[&missing]).is_empty());
	}

	#[test]
	fn the_first_file_that_exists_is_read_even_when_it_is_empty() {
		let dir = TempDir::new("first");
		let (state, legacy) = (
			dir.file("state.txt", ""),
			dir.file("legacy.txt", "2f746d70"),
		);
		// An empty state file means no tabs, not the old file's tabs.
		assert!(read_session_dirs_from(&[&state, &legacy]).is_empty());
	}

	#[test]
	fn a_file_that_is_not_utf8_text_falls_through_to_the_next() {
		let dir = TempDir::new("not-utf8");
		let state = dir.0.join("state.txt");
		fs::write(&state, [0x2f, 0xff, 0x74]).unwrap();
		let legacy = dir.file("legacy.txt", "2f746d70");
		assert_eq!(
			read_session_dirs_from(&[&state, &legacy]),
			[PathBuf::from("/tmp")]
		);
	}

	#[test]
	fn malformed_lines_are_skipped_and_the_good_ones_kept() {
		let dir = TempDir::new("malformed");
		// A bad digit, half a byte, and a truncated character between two
		// directories that must both survive.
		let file = dir.file("sessions.txt", "2f746d70\nzz\n2f7\ne78c\n2f686f6d65");
		assert_eq!(
			read_session_dirs_from(&[&file]),
			[PathBuf::from("/tmp"), PathBuf::from("/home")]
		);
	}

	#[test]
	fn windows_line_endings_and_a_trailing_newline_add_no_extra_tabs() {
		let dir = TempDir::new("crlf");
		let file = dir.file("sessions.txt", "2f746d70\r\n2f686f6d65\r\n");
		assert_eq!(
			read_session_dirs_from(&[&file]),
			[PathBuf::from("/tmp"), PathBuf::from("/home")]
		);
	}

	#[test]
	fn the_same_directory_may_be_saved_twice() {
		// Two tabs in one directory are two tabs, in their order.
		let dir = TempDir::new("twice");
		let file = dir.file("sessions.txt", "2f746d70\n2f\n2f746d70");
		assert_eq!(
			read_session_dirs_from(&[&file]),
			[
				PathBuf::from("/tmp"),
				PathBuf::from("/"),
				PathBuf::from("/tmp")
			]
		);
	}

	#[test]
	fn at_most_twelve_directories_are_read() {
		let dir = TempDir::new("twelve");
		let paths: Vec<String> = (0..20).map(|tab| format!("/tab{tab}")).collect();
		let text = paths
			.iter()
			.map(|path| hex(path))
			.collect::<Vec<_>>()
			.join("\n");
		let file = dir.file("sessions.txt", &text);
		let read = read_session_dirs_from(&[&file]);
		assert_eq!(read.len(), 12);
		assert_eq!(read.first(), Some(&PathBuf::from("/tab0")));
		assert_eq!(read.last(), Some(&PathBuf::from("/tab11")));
	}

	#[test]
	fn restored_dirs_refuse_every_device_and_share_spelling() {
		for path in [
			r"\\server\share",
			"//server/share",
			r"\\?\C:\dir",
			r"\\.\pipe\poopterm",
			"file://server/share",
		] {
			assert_eq!(restored_dir(PathBuf::from(path)), None, "{path}");
		}
	}

	#[test]
	fn restored_dirs_accept_a_directory_that_exists() {
		let dir = env::temp_dir();
		assert_eq!(restored_dir(dir.clone()), Some(dir));
	}

	#[test]
	fn restored_dirs_refuse_a_missing_directory() {
		let missing = env::temp_dir().join("poopterm-no-such-restored-dir");
		assert_eq!(restored_dir(missing), None);
	}

	#[cfg(windows)]
	#[test]
	fn windows_home_refuses_a_relative_profile_before_the_drive() {
		let os = |text: &str| Some(std::ffi::OsString::from(text));
		assert_eq!(
			windows_home(os("relative"), os("D:"), os(r"\Users\me")),
			Some(PathBuf::from(r"D:\Users\me"))
		);
		assert_eq!(windows_home(os(r".\me"), None, None), None);
	}

	#[cfg(windows)]
	#[test]
	fn windows_home_needs_both_halves_of_the_fallback() {
		let os = |text: &str| Some(std::ffi::OsString::from(text));
		assert_eq!(windows_home(None, os("D:"), None), None);
		assert_eq!(windows_home(None, None, os(r"\Users\me")), None);
		assert_eq!(windows_home(None, os("D:"), os("relative")), None);
	}

	#[cfg(windows)]
	#[test]
	fn the_windows_home_prefers_the_profile() {
		let os = |text: &str| Some(std::ffi::OsString::from(text));
		assert_eq!(
			windows_home(os(r"C:\Users\me"), os("D:"), os(r"\other")),
			Some(PathBuf::from(r"C:\Users\me"))
		);
		// Without it, the drive and path are joined, the drive keeping its
		// colon so the result is absolute.
		assert_eq!(
			windows_home(None, os("D:"), os(r"\other")),
			Some(PathBuf::from(r"D:\other"))
		);
		// Both halves are needed, and with neither there is no home.
		assert_eq!(windows_home(None, os("D:"), None), None);
		assert_eq!(windows_home(None, None, os(r"\other")), None);
		assert_eq!(windows_home(None, None, None), None);
	}

	#[cfg(windows)]
	#[test]
	fn a_relative_profile_or_drive_is_not_a_home() {
		let os = |text: &str| Some(std::ffi::OsString::from(text));
		// A relative profile would make the shell start wherever the
		// process happened to be, so it falls through to the absolute drive.
		assert_eq!(
			windows_home(os("relative"), os("D:"), os(r"\other")),
			Some(PathBuf::from(r"D:\other"))
		);
		// A relative drive and path are no home at all.
		assert_eq!(windows_home(None, os("relative"), os(r"\other")), None);
		assert_eq!(windows_home(os(""), os("relative"), os(r"\other")), None);
	}

	#[cfg(windows)]
	#[test]
	fn an_empty_profile_falls_through_to_the_drive_and_path() {
		let os = |text: &str| Some(std::ffi::OsString::from(text));
		// An empty variable is set but names no directory, so it must not
		// become an empty home.
		assert_eq!(
			windows_home(os(""), os("D:"), os(r"\x")),
			Some(PathBuf::from(r"D:\x"))
		);
		assert_eq!(windows_home(os(""), None, None), None);
	}

	#[cfg(windows)]
	#[test]
	fn the_default_directory_is_this_profiles_home() {
		let cwd = default_cwd();
		assert!(cwd.is_absolute(), "{cwd:?}");
		assert_eq!(
			cwd,
			crate::sys::known_folder::profile().expect("profile folder")
		);
		if let Some(profile) = env::var_os("USERPROFILE") {
			assert_eq!(cwd, PathBuf::from(profile));
		}
	}
}
