//! Windows known folders, asked of the shell (`SHGetKnownFolderPath`)
//! instead of trusting the `%APPDATA%` environment spellings alone: the
//! environment is how a parent process describes its own view, the known
//! folder is where this user's files actually are.
#![allow(unsafe_code, reason = "shell32 and ole32 known-folder calls")]

use std::{ffi::c_void, path::PathBuf, ptr};

#[repr(C)]
struct Guid {
	data1: u32,
	data2: u16,
	data3: u16,
	data4: [u8; 8],
}

/// `FOLDERID_RoamingAppData` (KnownFolders.h).
const ROAMING_APPDATA: Guid = Guid {
	data1: 0x3EB6_85DB,
	data2: 0x65F9,
	data3: 0x4CF6,
	data4: [0xA0, 0x3A, 0xE3, 0xEF, 0x65, 0x72, 0x9F, 0x3D],
};

/// `FOLDERID_LocalAppData` (KnownFolders.h).
const LOCAL_APPDATA: Guid = Guid {
	data1: 0xF1B3_2785,
	data2: 0x6FBA,
	data3: 0x4FCF,
	data4: [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
};

/// `FOLDERID_Profile` (KnownFolders.h).
const PROFILE: Guid = Guid {
	data1: 0x5E6C_858F,
	data2: 0x0E22,
	data3: 0x4760,
	data4: [0x9A, 0xFE, 0xEA, 0x33, 0x17, 0xB6, 0x71, 0x73],
};

#[link(name = "shell32")]
unsafe extern "system" {
	fn SHGetKnownFolderPath(
		id: *const Guid,
		flags: u32,
		token: *mut c_void,
		path: *mut *mut u16,
	) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
	fn CoTaskMemFree(memory: *mut c_void);
}

/// The roaming profile directory (`%APPDATA%`'s folder).
pub(crate) fn roaming_app_data() -> Option<PathBuf> {
	folder(&ROAMING_APPDATA)
}

/// The local profile directory (`%LOCALAPPDATA%`'s folder).
pub(crate) fn local_app_data() -> Option<PathBuf> {
	folder(&LOCAL_APPDATA)
}

/// The user's profile directory (`C:\Users\<name>`).
pub(crate) fn profile() -> Option<PathBuf> {
	folder(&PROFILE)
}

fn folder(id: &Guid) -> Option<PathBuf> {
	let mut raw: *mut u16 = ptr::null_mut();
	// SAFETY: `raw` is a local for the call to fill; the id outlives it.
	let ok = unsafe { SHGetKnownFolderPath(id, 0, ptr::null_mut(), &mut raw) };
	if ok != 0 || raw.is_null() {
		return None;
	}
	let mut length = 0;
	loop {
		// SAFETY: the returned string is NUL-terminated inside its allocation.
		let end = unsafe { raw.add(length) };
		// SAFETY: `end` is the next unit inside that allocation.
		let unit = unsafe { *end };
		if unit == 0 {
			break;
		}
		length += 1;
	}
	// SAFETY: `length` UTF-16 units were just counted inside the allocation.
	let units = unsafe { std::slice::from_raw_parts(raw, length) };
	let text = String::from_utf16_lossy(units);
	// SAFETY: frees the string the shell handed us, exactly once.
	unsafe { CoTaskMemFree(raw.cast::<c_void>()) };
	(!text.is_empty()).then(|| PathBuf::from(text))
}

#[cfg(test)]
mod tests {
	#[test]
	fn known_folders_match_the_profile_environment() {
		let roaming = super::roaming_app_data().expect("roaming folder exists");
		if let Ok(appdata) = std::env::var("APPDATA") {
			assert_eq!(
				roaming.to_string_lossy().to_ascii_lowercase(),
				appdata.to_ascii_lowercase()
			);
		}
		let local = super::local_app_data().expect("local folder exists");
		if let Ok(localappdata) = std::env::var("LOCALAPPDATA") {
			assert_eq!(
				local.to_string_lossy().to_ascii_lowercase(),
				localappdata.to_ascii_lowercase()
			);
		}
		assert_ne!(roaming, local);
	}

	#[test]
	fn an_unknown_folder_id_is_none() {
		let unknown = super::Guid {
			data1: 0,
			data2: 0,
			data3: 0,
			data4: [0; 8],
		};
		assert_eq!(super::folder(&unknown), None);
	}

	#[test]
	fn the_profile_folder_is_the_users_own_name() {
		let profile = super::profile().expect("profile folder exists");
		assert!(profile.is_dir(), "{profile:?}");
		assert_eq!(
			profile
				.parent()
				.and_then(|dir| dir.file_name())
				.map(|name| name.to_string_lossy().to_ascii_lowercase()),
			Some("users".to_owned())
		);
	}

	#[test]
	fn the_profile_folder_is_not_an_app_data_folder() {
		let profile = super::profile().expect("profile folder exists");
		let roaming = super::roaming_app_data().expect("roaming folder exists");
		let local = super::local_app_data().expect("local folder exists");
		assert_ne!(profile, roaming);
		assert_ne!(profile, local);
		assert!(!profile.ends_with("poopterm"));
	}

	#[test]
	fn the_profile_folder_has_a_name_and_no_trailing_separator() {
		let profile = super::profile().expect("profile folder exists");
		assert!(profile.file_name().is_some(), "{profile:?}");
		assert!(
			!profile.to_string_lossy().ends_with(['\\', '/']),
			"{profile:?}"
		);
	}

	#[test]
	fn the_profile_folder_matches_userprofile_and_exists() {
		let profile = super::profile().expect("profile folder exists");
		assert!(profile.is_absolute(), "{profile:?}");
		assert!(profile.is_dir(), "{profile:?}");
		assert!(!profile.to_string_lossy().contains('\0'), "{profile:?}");
		if let Ok(userprofile) = std::env::var("USERPROFILE") {
			assert_eq!(
				profile.to_string_lossy().to_ascii_lowercase(),
				userprofile.to_ascii_lowercase()
			);
		}
	}

	#[test]
	fn the_folders_are_absolute_and_carry_no_terminator() {
		for folder in [
			super::roaming_app_data(),
			super::local_app_data(),
			super::profile(),
		] {
			let folder = folder.expect("folder exists");
			assert!(folder.is_absolute(), "{folder:?}");
			assert!(!folder.to_string_lossy().contains('\0'), "{folder:?}");
		}
	}

	#[test]
	fn the_folders_exist_on_disk() {
		// The shell answers where this user's files actually are, so both
		// directories are real, not just well-formed paths.
		assert!(super::roaming_app_data().expect("roaming folder").is_dir());
		assert!(super::local_app_data().expect("local folder").is_dir());
		assert!(super::profile().expect("profile folder").is_dir());
	}

	#[test]
	fn each_lookup_returns_the_same_folder() {
		assert_eq!(super::roaming_app_data(), super::roaming_app_data());
		assert_eq!(super::local_app_data(), super::local_app_data());
		assert_eq!(super::profile(), super::profile());
	}
}
