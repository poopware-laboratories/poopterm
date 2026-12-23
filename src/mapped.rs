//! Read-only mappings of whole files, so large files we only read (fonts)
//! cost shared, evictable page cache instead of a private heap copy.
//!
//! Package managers replace files by renaming a new one over the old, which
//! leaves a mapping of the old file intact. A file truncated in place while
//! mapped would make reads past its new end fault (`SIGBUS`), as it would in
//! any program that maps fonts; we accept that for files under the system's
//! and user's font directories.
//!
//! Windows maps through `CreateFileMappingW` + `MapViewOfFile`, the same
//! section-object mechanism, so the surface is the same on both.
#![cfg_attr(windows, allow(unsafe_code, reason = "file mapping calls"))]

use std::{io, ops::Deref, path::Path};

#[cfg(unix)]
use crate::sys::mem::Map;
#[cfg(unix)]
use std::{fs::OpenOptions, os::fd::AsFd, os::unix::fs::OpenOptionsExt};

#[cfg(unix)]
pub(crate) struct Mapped(Map);

#[cfg(unix)]
impl Mapped {
	/// Maps the regular file at `path`. Refuses other kinds of file and
	/// empty ones (`InvalidInput`), as `mmap` cannot map nothing; procfs
	/// files report a size of 0 and are refused too.
	pub(crate) fn open(path: &Path) -> io::Result<Self> {
		// Non-blocking, so opening a FIFO does not wait for a writer.
		let file = OpenOptions::new()
			.read(true)
			.custom_flags(libc::O_NONBLOCK)
			.open(path)?;
		let metadata = file.metadata()?;
		let refused = || io::Error::from(io::ErrorKind::InvalidInput);
		if !metadata.is_file() {
			return Err(refused());
		}
		// `mmap` refuses an empty file (`EINVAL`) as `InvalidInput` too.
		let len = usize::try_from(metadata.len()).map_err(|_| refused())?;
		// The mapping holds its own reference to the file; `file` closes here.
		Map::read(file.as_fd(), len, false).map(Self)
	}
}

#[cfg(windows)]
pub(crate) struct Mapped {
	bytes: *const u8,
	length: usize,
	mapping: *mut std::ffi::c_void,
}

// SAFETY: a read-only view; sharing it only ever reads the mapped bytes,
// and the view lives as long as this value.
#[cfg(windows)]
unsafe impl Send for Mapped {}
// SAFETY: as above.
#[cfg(windows)]
unsafe impl Sync for Mapped {}

#[cfg(windows)]
impl Mapped {
	/// Maps the regular file at `path`, refusing other kinds of file and
	/// empty ones (`InvalidInput`), as `mmap` does.
	pub(crate) fn open(path: &Path) -> io::Result<Self> {
		use std::os::windows::ffi::OsStrExt;

		#[link(name = "kernel32")]
		unsafe extern "system" {
			fn CreateFileW(
				name: *const u16,
				access: u32,
				share: u32,
				security: *const std::ffi::c_void,
				creation: u32,
				flags: u32,
				template: *mut std::ffi::c_void,
			) -> *mut std::ffi::c_void;
			fn CreateFileMappingW(
				file: *mut std::ffi::c_void,
				attributes: *const std::ffi::c_void,
				protect: u32,
				max_high: u32,
				max_low: u32,
				name: *const u16,
			) -> *mut std::ffi::c_void;
			fn MapViewOfFile(
				mapping: *mut std::ffi::c_void,
				access: u32,
				off_high: u32,
				off_low: u32,
				bytes: usize,
			) -> *mut std::ffi::c_void;
			fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
		}
		const GENERIC_READ: u32 = 0x8000_0000;
		const FILE_SHARE_READ: u32 = 0x0000_0001;
		const OPEN_EXISTING: u32 = 3;
		const PAGE_READONLY: u32 = 0x02;
		const FILE_MAP_READ: u32 = 0x0004;

		let metadata = std::fs::metadata(path)?;
		let refused = || io::Error::from(io::ErrorKind::InvalidInput);
		if !metadata.is_file() {
			return Err(refused());
		}
		let length = usize::try_from(metadata.len()).map_err(|_| refused())?;
		if length == 0 {
			return Err(refused());
		}
		let wide: Vec<u16> = path
			.as_os_str()
			.encode_wide()
			.chain(std::iter::once(0))
			.collect();
		// SAFETY: opens the named file read-only; the path is NUL-terminated.
		let file = unsafe {
			CreateFileW(
				wide.as_ptr(),
				GENERIC_READ,
				FILE_SHARE_READ,
				std::ptr::null(),
				OPEN_EXISTING,
				0,
				std::ptr::null_mut(),
			)
		};
		if file.is_null() || file as isize == -1 {
			return Err(io::Error::last_os_error());
		}
		// SAFETY: the file was just opened; the mapping keeps it alive.
		let mapping = unsafe {
			CreateFileMappingW(
				file,
				std::ptr::null(),
				PAGE_READONLY,
				0,
				0,
				std::ptr::null(),
			)
		};
		if mapping.is_null() {
			let error = io::Error::last_os_error();
			// SAFETY: closes the file opened just above.
			unsafe { CloseHandle(file) };
			return Err(error);
		}
		// The mapping holds its own reference to the file; ours closes here.
		// SAFETY: closes the file opened just above.
		unsafe { CloseHandle(file) };
		// SAFETY: views the whole mapping we just made, read-only.
		let view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, length) };
		if view.is_null() {
			let error = io::Error::last_os_error();
			// SAFETY: closes the mapping made just above.
			unsafe { CloseHandle(mapping) };
			return Err(error);
		}
		Ok(Self {
			bytes: view.cast::<u8>(),
			length,
			mapping,
		})
	}
}

#[cfg(windows)]
impl Drop for Mapped {
	fn drop(&mut self) {
		#[link(name = "kernel32")]
		unsafe extern "system" {
			fn UnmapViewOfFile(address: *const std::ffi::c_void) -> i32;
			fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
		}
		// SAFETY: unmaps the view this mapping made.
		unsafe { UnmapViewOfFile(self.bytes.cast::<std::ffi::c_void>()) };
		// SAFETY: closes the mapping this value owns.
		unsafe { CloseHandle(self.mapping) };
	}
}

impl Deref for Mapped {
	type Target = [u8];

	fn deref(&self) -> &[u8] {
		#[cfg(unix)]
		{
			self.0.bytes()
		}
		#[cfg(windows)]
		{
			// SAFETY: the view holds `length` bytes for this value's life.
			unsafe { std::slice::from_raw_parts(self.bytes, self.length) }
		}
	}
}

#[cfg(all(test, unix))]
#[path = "mapped_tests.rs"]
mod tests;

#[cfg(all(test, windows))]
mod tests {
	use super::Mapped;
	use std::io;

	fn scratch(name: &str, bytes: &[u8]) -> std::path::PathBuf {
		let path = std::env::temp_dir().join(format!("poopterm-mapped-{}-{name}", std::process::id()));
		std::fs::write(&path, bytes).unwrap();
		path
	}

	#[test]
	fn a_mapped_file_reads_back_its_bytes() {
		let path = scratch("font.bin", b"a mapped font file");
		let mapped = Mapped::open(&path).unwrap();
		assert_eq!(&*mapped, b"a mapped font file");
		drop(mapped);
		std::fs::remove_file(path).unwrap();
	}

	#[test]
	fn empty_missing_and_directory_paths_are_refused() {
		let empty = scratch("empty.bin", b"");
		assert_eq!(
			Mapped::open(&empty).err().expect("empty refused").kind(),
			io::ErrorKind::InvalidInput
		);
		let missing = std::env::temp_dir().join("poopterm-mapped-no-such-file.bin");
		assert!(Mapped::open(&missing).is_err());
		assert_eq!(
			Mapped::open(&std::env::temp_dir())
				.err()
				.expect("directory refused")
				.kind(),
			io::ErrorKind::InvalidInput
		);
		std::fs::remove_file(empty).unwrap();
	}
}
