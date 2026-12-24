//! What a modifier-click on a link or path does.
//!
//! Link targets come from program output, and an OSC 8 hyperlink's text can
//! differ from its target, so a link labelled `https://…` may point at a
//! local file. Opening a `.desktop` file or an executable through the
//! desktop's opener can run it, so those are copied instead of opened.
use std::path::{Path, PathBuf};

#[cfg(windows)]
use crate::shell_integration::is_windows_path;
use crate::shell_integration::{decode_uri_text, is_unc_or_device_path, uri_path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkAction {
	OpenUrl(String),
	OpenPath(PathBuf),
	CopyPath(String),
}

/// File extensions that desktop openers may treat as programs to launch.
const LAUNCHABLE: &[&str] = &[
	"action",
	"app",
	"appimage",
	"bat",
	"cmd",
	"command",
	"desktop",
	"dmg",
	"exe",
	"fileloc",
	"inetloc",
	"jar",
	"jnlp",
	"mpkg",
	"msi",
	"pkg",
	"prefpane",
	"ps1",
	"run",
	"scpt",
	"scptd",
	"sh",
	"terminal",
	"tool",
	"url",
	"webloc",
	"workflow",
	// Extensions Windows runs when a file is opened.
	"application",
	"appref-ms",
	"com",
	"cpl",
	"hta",
	"js",
	"jse",
	"lnk",
	"msc",
	"pif",
	"psm1",
	"reg",
	"scr",
	"settingcontent-ms",
	"vbe",
	"vbs",
	"wsf",
	"wsh",
	// Interpreters whose file associations run the file, not a viewer.
	"py",
	"pyc",
	"pyd",
	"pyo",
	"pyw",
	"pl",
	"pm",
	"rb",
	"rbw",
	"php",
	"phtml",
	"lua",
	"luac",
	"tcl",
	"tk",
	"psd1",
	"msp",
	"msix",
	"msixbundle",
	"appx",
	"appxbundle",
	"scf",
	"sct",
	"shb",
	"shs",
	"website",
	"diagcab",
];

/// Decides what a modifier-click on `target` (a hyperlink URI or a word
/// under the pointer) should do, or `None` if it is not a link or path.
pub(crate) fn link_action(target: &str) -> Option<LinkAction> {
	if target.starts_with("https://") || target.starts_with("http://") {
		return Some(LinkAction::OpenUrl(target.to_owned()));
	}
	if let Some(uri) = target.strip_prefix("file://") {
		let uri = uri.strip_prefix("localhost").unwrap_or(uri);
		// The text as the URI spelled it: a missing file is copied as such,
		// not as an error or a path that never existed.
		let text = decode_uri_text(uri).filter(|text| !text.is_empty())?;
		// A UNC or device target is copied as text: resolving it would make
		// Windows contact that server with the user's credentials.
		if is_unc_or_device_path(&text) {
			return Some(LinkAction::CopyPath(text));
		}
		let path = uri_path(&text);
		// Checked and opened as what it resolves to: a link's own name may
		// say nothing of its target (`readme.txt` to an app bundle).
		let real = path
			.is_absolute()
			.then(|| path.canonicalize().ok())
			.flatten()
			.filter(|real| safe_to_open(real));
		return Some(real.map_or(LinkAction::CopyPath(text), LinkAction::OpenPath));
	}
	if is_unc_or_device_path(target) {
		return Some(LinkAction::CopyPath(target.to_owned()));
	}
	#[cfg(windows)]
	if is_windows_path(target) {
		let real = Path::new(target)
			.canonicalize()
			.ok()
			.filter(|real| safe_to_open(real));
		return Some(real.map_or_else(
			|| LinkAction::CopyPath(target.to_owned()),
			LinkAction::OpenPath,
		));
	}
	target
		.contains('/')
		.then(|| LinkAction::CopyPath(target.to_owned()))
}

/// Directories and ordinary documents; never executables or launchers.
/// `path` is resolved: no symlink stands between the check and its target.
fn safe_to_open(path: &Path) -> bool {
	let Ok(metadata) = path.metadata() else {
		return false;
	};
	if metadata.is_dir() {
		return !has_launchable_extension(path);
	}
	metadata.is_file() && !has_launchable_extension(path) && !is_executable(path, &metadata)
}

fn has_launchable_extension(path: &Path) -> bool {
	let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
		return false;
	};
	if LAUNCHABLE
		.iter()
		.any(|known| ext.eq_ignore_ascii_case(known))
	{
		return true;
	}
	// Whatever this Windows installation launches by PATHEXT counts too.
	#[cfg(windows)]
	if let Ok(pathext) = std::env::var("PATHEXT") {
		return pathext_contains(&pathext, ext);
	}
	false
}

/// Whether a `PATHEXT` value (`".COM;.EXE;.BAT"`) names `ext`.
#[cfg(any(windows, test))]
fn pathext_contains(pathext: &str, ext: &str) -> bool {
	pathext.split(';').any(|known| {
		let known = known.trim().trim_start_matches('.');
		known.eq_ignore_ascii_case(ext)
	})
}

#[cfg(unix)]
fn is_executable(_: &Path, metadata: &std::fs::Metadata) -> bool {
	use std::os::unix::fs::PermissionsExt;
	metadata.permissions().mode() & 0o111 != 0
}

/// Windows has no executable mode bit, and a PE image may be named anything:
/// read its DOS and PE headers rather than trusting the extension alone.
#[cfg(windows)]
fn is_executable(path: &Path, _: &std::fs::Metadata) -> bool {
	use std::io::{Read, Seek, SeekFrom};

	let Ok(mut file) = std::fs::File::open(path) else {
		return false;
	};
	let mut dos = [0u8; 64];
	if file.read_exact(&mut dos).is_err() {
		return false;
	}
	let Some(offset) = pe_offset(&dos) else {
		return false;
	};
	if file.seek(SeekFrom::Start(offset)).is_err() {
		return false;
	}
	let mut signature = [0u8; 4];
	if file.read_exact(&mut signature).is_err() {
		return false;
	}
	pe_signature(&signature)
}

#[cfg(not(any(unix, windows)))]
fn is_executable(_: &Path, _: &std::fs::Metadata) -> bool {
	false
}

/// Whether `signature` is the PE header magic.
#[cfg(any(windows, test))]
fn pe_signature(signature: &[u8; 4]) -> bool {
	signature == b"PE\0\0"
}

/// The offset of a PE signature in a DOS header, when `dos` starts with `MZ`.
#[cfg(any(windows, test))]
fn pe_offset(dos: &[u8]) -> Option<u64> {
	if dos.len() < 64 || dos[..2] != *b"MZ" {
		return None;
	}
	Some(u64::from(u32::from_le_bytes([
		dos[0x3c], dos[0x3d], dos[0x3e], dos[0x3f],
	])))
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;

	/// A scratch directory removed when the guard drops.
	struct TempDir(PathBuf);

	impl Drop for TempDir {
		fn drop(&mut self) {
			let _ = fs::remove_dir_all(&self.0);
		}
	}

	fn temp_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("poopterm-links-{}-{name}", std::process::id()));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	#[test]
	fn web_links_open_in_the_browser() {
		assert_eq!(
			link_action("https://example.com/a"),
			Some(LinkAction::OpenUrl("https://example.com/a".into()))
		);
	}

	#[test]
	fn local_documents_and_folders_open() {
		let guard = TempDir(temp_dir("docs"));
		let dir = guard.0.clone();
		let doc = dir.join("notes.txt");
		fs::write(&doc, "hi").unwrap();
		// What opens is the resolved path (macOS's /var is /private/var).
		let uri = format!("file://{}", doc.display());
		let real = |path: &PathBuf| path.canonicalize().unwrap();
		assert_eq!(link_action(&uri), Some(LinkAction::OpenPath(real(&doc))));
		#[cfg(unix)]
		let uri = format!("file://localhost{}", dir.display());
		#[cfg(windows)]
		let uri = format!(
			"file://localhost/{}",
			dir.display().to_string().replace('\\', "/")
		);
		assert_eq!(link_action(&uri), Some(LinkAction::OpenPath(real(&dir))));
	}

	#[cfg(windows)]
	#[test]
	fn windows_drive_paths_open_documents_and_copy_programs() {
		let guard = TempDir(temp_dir("drive"));
		let dir = guard.0.clone();
		let doc = dir.join("notes.txt");
		fs::write(&doc, "hi").unwrap();
		let real = doc.canonicalize().unwrap();
		let plain = doc.display().to_string();
		assert_eq!(
			link_action(&plain),
			Some(LinkAction::OpenPath(real.clone()))
		);
		let uri = format!("file:///{}", plain.replace('\\', "/"));
		assert_eq!(link_action(&uri), Some(LinkAction::OpenPath(real)));
		let script = dir.join("run.cmd");
		fs::write(&script, "echo").unwrap();
		assert_eq!(
			link_action(&script.display().to_string()),
			Some(LinkAction::CopyPath(script.display().to_string()))
		);
	}

	#[test]
	fn launchable_files_are_copied_instead_of_opened() {
		let guard = TempDir(temp_dir("launch"));
		let dir = guard.0.clone();
		for name in ["evil.desktop", "run.command", "x.sh", "app.jar"] {
			let path = dir.join(name);
			fs::write(&path, "x").unwrap();
			let uri = format!("file://{}", path.display());
			assert_eq!(
				link_action(&uri),
				Some(LinkAction::CopyPath(path.display().to_string())),
				"{name}"
			);
		}
	}

	#[cfg(unix)]
	#[test]
	fn executable_files_are_copied_instead_of_opened() {
		use std::os::unix::fs::PermissionsExt;
		let guard = TempDir(temp_dir("exec"));
		let dir = guard.0.clone();
		let path = dir.join("tool");
		fs::write(&path, "#!/bin/sh\n").unwrap();
		fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
		let uri = format!("file://{}", path.display());
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::CopyPath(path.display().to_string()))
		);
	}

	#[test]
	fn windows_script_and_package_associations_are_copied() {
		let guard = TempDir(temp_dir("launchwin-more"));
		let dir = guard.0.clone();
		for ext in [
			"py",
			"pyc",
			"pyd",
			"pyo",
			"pyw",
			"pl",
			"pm",
			"rb",
			"rbw",
			"php",
			"phtml",
			"lua",
			"luac",
			"tcl",
			"tk",
			"psd1",
			"msp",
			"msix",
			"msixbundle",
			"appx",
			"appxbundle",
			"scf",
			"sct",
			"shb",
			"shs",
			"website",
			"diagcab",
		] {
			let path = dir.join(format!("evil.{ext}"));
			fs::write(&path, "x").unwrap();
			let uri = format!("file://{}", path.display());
			assert_eq!(
				link_action(&uri),
				Some(LinkAction::CopyPath(path.display().to_string())),
				"{ext}"
			);
		}
	}

	#[test]
	fn a_pe_signature_is_found_only_at_the_dos_offset() {
		let mut dos = [0u8; 64];
		dos[..2].copy_from_slice(b"MZ");
		dos[0x3c..0x40].copy_from_slice(&128u32.to_le_bytes());
		assert_eq!(pe_offset(&dos), Some(128));
		assert_eq!(pe_offset(&[0u8; 64]), None);
		assert_eq!(pe_offset(&dos[..63]), None);
	}

	#[test]
	fn a_pe_header_is_not_just_the_letters_at_the_start() {
		let dos = |offset: u32| {
			let mut bytes = [0u8; 64];
			bytes[..2].copy_from_slice(b"MZ");
			bytes[0x3c..0x40].copy_from_slice(&offset.to_le_bytes());
			bytes
		};
		assert_eq!(pe_offset(&dos(0)), Some(0));
		assert_eq!(pe_offset(&dos(u32::MAX)), Some(u64::from(u32::MAX)));
	}

	#[cfg(windows)]
	#[test]
	fn a_pe_image_named_like_a_text_file_is_copied_not_opened() {
		let guard = TempDir(temp_dir("pe"));
		let path = guard.0.join("notes.txt");
		let mut image = vec![0u8; 64];
		image[..2].copy_from_slice(b"MZ");
		image[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
		image.extend_from_slice(b"PE\0\0");
		fs::write(&path, image).unwrap();
		assert_eq!(
			link_action(&format!("file://{}", path.display())),
			Some(LinkAction::CopyPath(path.display().to_string()))
		);
	}

	#[test]
	fn windows_launchable_extensions_are_copied_instead_of_opened() {
		let guard = TempDir(temp_dir("launchwin"));
		let dir = guard.0.clone();
		for ext in [
			"lnk",
			"hta",
			"vbs",
			"vbe",
			"js",
			"jse",
			"wsf",
			"wsh",
			"scr",
			"com",
			"pif",
			"cpl",
			"msc",
			"reg",
			"appref-ms",
			"psm1",
			"application",
			"settingcontent-ms",
		] {
			let path = dir.join(format!("evil.{ext}"));
			fs::write(&path, "x").unwrap();
			let uri = format!("file://{}", path.display());
			assert_eq!(
				link_action(&uri),
				Some(LinkAction::CopyPath(path.display().to_string())),
				"{ext}"
			);
		}
	}

	#[test]
	fn pathext_names_match_case_insensitively() {
		assert!(pathext_contains(".COM;.EXE;.BAT;.cmd", "exe"));
		assert!(pathext_contains(".COM;.EXE;.BAT;.cmd", "CMD"));
		assert!(!pathext_contains(".COM;.EXE;.BAT;.cmd", "txt"));
		assert!(!pathext_contains("", "exe"));
		assert!(pathext_contains(" .scr ; .hta", "hta"));
	}

	#[test]
	fn unc_and_device_targets_are_copied_without_being_resolved() {
		for target in [
			r"\\server\share\doc.txt",
			r"\\?\C:\doc.txt",
			r"\\.\pipe\x",
			"file:////server/share/doc.txt",
			"file://server/share/doc.txt",
		] {
			assert_eq!(
				link_action(target).map(|action| matches!(action, LinkAction::CopyPath(_))),
				Some(true),
				"{target}"
			);
		}
	}

	#[test]
	fn only_web_schemes_open_as_urls() {
		for target in ["http://example.com", "https://example.com/x?y=1#z"] {
			assert_eq!(
				link_action(target),
				Some(LinkAction::OpenUrl(target.into())),
				"{target}"
			);
		}
		// Other schemes with a slash are text, copied rather than opened.
		for target in ["ftp://example.com/x", "ssh://git@host/repo"] {
			assert_eq!(
				link_action(target),
				Some(LinkAction::CopyPath(target.into())),
				"{target}"
			);
		}
		assert_eq!(link_action("mailto:a@b.c"), None, "no slash to copy");
		assert_eq!(link_action("https:"), None, "a scheme without its slashes");
	}

	#[test]
	fn file_uris_are_percent_decoded() {
		let guard = TempDir(temp_dir("percent"));
		let dir = guard.0.clone();
		let spaced = dir.join("notes one.txt");
		fs::write(&spaced, "hi").unwrap();
		let plain = spaced.display().to_string().replace('\\', "/");
		let prefix = if plain.starts_with('/') {
			"file://"
		} else {
			"file:///"
		};
		let uri = format!("{prefix}{}", plain.replace(' ', "%20"));
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::OpenPath(spaced.canonicalize().unwrap()))
		);
		// Escapes spell UTF-8 bytes, in either case.
		let unicode = dir.join("é.txt");
		fs::write(&unicode, "hi").unwrap();
		let plain = unicode.display().to_string().replace('\\', "/");
		let prefix = if plain.starts_with('/') {
			"file://"
		} else {
			"file:///"
		};
		assert_eq!(
			link_action(&format!("{prefix}{}", plain.replace('é', "%c3%a9"))),
			Some(LinkAction::OpenPath(unicode.canonicalize().unwrap()))
		);
	}

	#[test]
	fn malformed_or_control_encoded_file_uris_are_not_links() {
		for target in [
			"file:///x%2",
			"file:///x%zz",
			"file:///x%00y",
			"file:///x%0Ay",
			"file:///x%7Fy",
			"file:///x%C3",
			"file://",
			"file://localhost",
		] {
			assert_eq!(link_action(target), None, "{target}");
		}
	}

	#[test]
	fn unc_targets_are_copied_as_decoded_text() {
		assert_eq!(
			link_action("file://%5C%5Cserver%5Cshare%5Cdoc.txt"),
			Some(LinkAction::CopyPath(r"\\server\share\doc.txt".into()))
		);
		#[cfg(windows)]
		{
			// Reserved device names never reach an opener either.
			for target in ["NUL", "nul", "COM1", r"C:\dir\CON.txt"] {
				assert_eq!(
					link_action(target),
					Some(LinkAction::CopyPath(target.into())),
					"{target}"
				);
			}
		}
	}

	#[test]
	fn directories_named_like_launchers_are_copied() {
		let guard = TempDir(temp_dir("dirlaunch"));
		let dir = guard.0.clone();
		for name in ["Tool.app", "page.desktop", "folder.exe"] {
			let path = dir.join(name);
			fs::create_dir(&path).unwrap();
			let uri = format!("file://{}", path.display());
			assert_eq!(
				link_action(&uri),
				Some(LinkAction::CopyPath(path.display().to_string())),
				"{name}"
			);
		}
		// A dot in a directory name is not an extension it can launch.
		let plain = dir.join("v1.2");
		fs::create_dir(&plain).unwrap();
		let uri = format!("file://{}", plain.display());
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::OpenPath(plain.canonicalize().unwrap()))
		);
	}

	#[test]
	fn launchable_extensions_ignore_case() {
		let guard = TempDir(temp_dir("case"));
		let dir = guard.0.clone();
		for name in ["EVIL.EXE", "Run.CmD", "page.DeSkToP", "x.Ps1"] {
			let path = dir.join(name);
			fs::write(&path, "x").unwrap();
			let uri = format!("file://{}", path.display());
			assert_eq!(
				link_action(&uri),
				Some(LinkAction::CopyPath(path.display().to_string())),
				"{name}"
			);
		}
	}

	#[test]
	fn a_file_without_an_extension_opens() {
		let guard = TempDir(temp_dir("noext"));
		let path = guard.0.join("plainfile");
		fs::write(&path, "x").unwrap();
		let uri = format!("file://{}", path.display());
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::OpenPath(path.canonicalize().unwrap()))
		);
	}

	#[cfg(windows)]
	#[test]
	fn windows_path_spellings_resolve_to_the_same_file() {
		let guard = TempDir(temp_dir("spellings"));
		let dir = guard.0.clone();
		let doc = dir.join("notes.txt");
		fs::write(&doc, "hi").unwrap();
		let real = doc.canonicalize().unwrap();
		let plain = doc.display().to_string();
		let forward = plain.replace('\\', "/");
		assert_eq!(
			link_action(&forward),
			Some(LinkAction::OpenPath(real.clone())),
			"forward slashes"
		);
		let localhost = format!("file://localhost/{forward}");
		assert_eq!(
			link_action(&localhost),
			Some(LinkAction::OpenPath(real.clone())),
			"localhost"
		);
		let encoded = format!("file:///{}", forward.replace(':', "%3A"));
		assert_eq!(
			link_action(&encoded),
			Some(LinkAction::OpenPath(real)),
			"an encoded drive colon"
		);
	}

	#[cfg(windows)]
	#[test]
	fn windows_paths_need_a_drive_or_a_share() {
		// Relative paths spelled with backslashes are not links.
		assert_eq!(link_action(r"src\main.rs"), None);
		assert_eq!(link_action("C:"), None);
		assert_eq!(link_action("C:foo"), None);
		// A drive path that does not exist is still spelled out for copying.
		for target in [r"C:\no\such\poopterm\file.txt", "C:/no/such/file.txt"] {
			assert_eq!(
				link_action(target),
				Some(LinkAction::CopyPath(target.into())),
				"{target}"
			);
		}
	}

	#[cfg(windows)]
	#[test]
	fn a_file_uri_with_a_trailing_separator_opens_the_directory() {
		let guard = TempDir(temp_dir("trailing"));
		let dir = guard.0.clone();
		let uri = format!("file:///{}/", dir.display().to_string().replace('\\', "/"));
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::OpenPath(dir.canonicalize().unwrap()))
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_launcher_named_with_a_trailing_dot_is_still_copied() {
		// Windows ignores a trailing dot: "evil.exe." opens as "evil.exe",
		// so resolving the name must still catch the launcher.
		let guard = TempDir(temp_dir("trailing-dot"));
		let path = guard.0.join("evil.exe.");
		fs::write(&path, "x").unwrap();
		assert_eq!(
			link_action(&path.display().to_string()),
			Some(LinkAction::CopyPath(path.display().to_string()))
		);
	}

	#[test]
	fn pathext_entries_may_lack_their_dots_and_be_empty() {
		assert!(pathext_contains("COM;EXE;BAT", "bat"));
		assert!(pathext_contains(";.EXE;;", "exe"));
		assert!(!pathext_contains(";;", "exe"));
		assert!(!pathext_contains(".EXE", "exe2"));
	}

	#[test]
	fn missing_files_and_plain_paths_are_copied() {
		assert_eq!(
			link_action("file:///no/such/file"),
			Some(LinkAction::CopyPath("/no/such/file".into()))
		);
		// A host or relative `file://` target is not opened, but is copied
		// as the text it was spelled with.
		assert_eq!(
			link_action("file://somehost/x"),
			Some(LinkAction::CopyPath("somehost/x".into()))
		);
		assert_eq!(
			link_action("file://relative"),
			Some(LinkAction::CopyPath("relative".into()))
		);
		assert_eq!(
			link_action("src/main.rs"),
			Some(LinkAction::CopyPath("src/main.rs".into()))
		);
		assert_eq!(link_action("word"), None);
		assert_eq!(link_action("javascript:alert(1)"), None);
	}

	#[test]
	fn an_encoded_space_does_not_hide_a_launcher() {
		let guard = TempDir(temp_dir("space-launch"));
		let path = guard.0.join("my tool.cmd");
		fs::write(&path, "x").unwrap();
		let uri = format!("file://{}", path.display().to_string().replace(' ', "%20"));
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::CopyPath(path.display().to_string()))
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_device_name_in_the_middle_of_a_path_is_copied() {
		// A device is a device in any segment, not only in the file name.
		for target in [
			r"C:\dir\CON\file.txt",
			r"C:\dir\NUL\notes.txt",
			"C:/dir/COM1/file.txt",
		] {
			assert_eq!(
				link_action(target),
				Some(LinkAction::CopyPath(target.into())),
				"{target}"
			);
		}
	}

	#[test]
	fn a_launcher_directory_with_a_trailing_separator_is_copied() {
		let guard = TempDir(temp_dir("trailing-launch"));
		let dir = guard.0.join("Tool.app");
		fs::create_dir(&dir).unwrap();
		let uri = format!("file://{}/", dir.display());
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::CopyPath(format!("{}/", dir.display())))
		);
	}

	#[test]
	fn a_forward_slash_share_path_is_copied() {
		// A share spelled with forward slashes, as a URI prints it, is never
		// resolved: that would contact the server.
		for target in ["//server/share", "//server/share/doc.txt"] {
			assert_eq!(
				link_action(target),
				Some(LinkAction::CopyPath(target.into())),
				"{target}"
			);
		}
	}

	#[test]
	fn only_the_pe_magic_counts_as_the_signature() {
		assert!(pe_signature(b"PE\0\0"));
		assert!(!pe_signature(b"PE\0\x01"));
		assert!(!pe_signature(b"MZ\0\0"));
		assert!(!pe_signature(b"PE  "));
	}

	#[test]
	fn a_dos_header_needs_mz_and_the_full_four_bytes_of_offset() {
		let mut dos = [0u8; 64];
		dos[..2].copy_from_slice(b"MZ");
		dos[0x3c..0x40].copy_from_slice(&0x1234u32.to_le_bytes());
		assert_eq!(pe_offset(&dos), Some(0x1234));
		assert_eq!(&dos[0x3c..0x40], &[0x34, 0x12, 0, 0]);
		for short in 0..64 {
			assert_eq!(pe_offset(&dos[..short]), None, "{short}");
		}
	}

	#[test]
	fn a_pe_offset_can_point_anywhere_in_the_file() {
		let dos = |offset: u32| {
			let mut bytes = [0u8; 64];
			bytes[..2].copy_from_slice(b"MZ");
			bytes[0x3c..0x40].copy_from_slice(&offset.to_le_bytes());
			bytes
		};
		for offset in [0, 64, 4096, u32::MAX] {
			assert_eq!(pe_offset(&dos(offset)), Some(u64::from(offset)), "{offset}");
		}
	}

	#[test]
	fn a_new_windows_package_is_copied_too() {
		let guard = TempDir(temp_dir("packages"));
		let dir = guard.0.clone();
		for ext in ["msixbundle", "appxbundle", "msp", "diagcab", "scf", "shs"] {
			let path = dir.join(format!("update.{ext}"));
			fs::write(&path, "x").unwrap();
			assert_eq!(
				link_action(&format!("file://{}", path.display())),
				Some(LinkAction::CopyPath(path.display().to_string())),
				"{ext}"
			);
		}
	}

	#[cfg(windows)]
	#[test]
	fn a_mz_file_without_the_pe_magic_is_not_treated_as_an_executable() {
		let guard = TempDir(temp_dir("mz-not-pe"));
		let path = guard.0.join("notes.txt");
		let mut image = vec![0u8; 128];
		image[..2].copy_from_slice(b"MZ");
		image[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
		image[64..68].copy_from_slice(b"MZ\0\0");
		fs::write(&path, image).unwrap();
		assert_eq!(
			link_action(&format!("file://{}", path.display())),
			Some(LinkAction::OpenPath(path.canonicalize().unwrap()))
		);
	}

	#[test]
	fn a_file_uri_to_a_missing_launcher_is_copied() {
		let guard = TempDir(temp_dir("missing-launch"));
		let path = guard.0.join("gone.exe");
		let uri = format!("file://{}", path.display());
		assert_eq!(
			link_action(&uri),
			Some(LinkAction::CopyPath(path.display().to_string()))
		);
	}
}
