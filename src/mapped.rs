//! Read-only mappings of whole files, so large files we only read (fonts)
//! cost shared, evictable page cache instead of a private heap copy.
//!
//! Package managers replace files by renaming a new one over the old, which
//! leaves a mapping of the old file intact. A file truncated in place while
//! mapped would make reads past its new end fault (`SIGBUS`), as it would in
//! any program that maps fonts; we accept that for files under the system's
//! and user's font directories.
//!
//! Windows has no `mmap` spelling we use yet, so there the file is read into
//! memory; the surface is the same, and moving to a section object later is
//! an implementation detail.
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
pub(crate) struct Mapped(Vec<u8>);

#[cfg(windows)]
impl Mapped {
	/// Reads the regular file at `path`, refusing other kinds of file and
	/// empty ones (`InvalidInput`), as a mapping would.
	pub(crate) fn open(path: &Path) -> io::Result<Self> {
		let metadata = std::fs::metadata(path)?;
		let refused = || io::Error::from(io::ErrorKind::InvalidInput);
		if !metadata.is_file() || metadata.len() == 0 {
			return Err(refused());
		}
		std::fs::read(path).map(Self)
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
			&self.0
		}
	}
}

#[cfg(all(test, unix))]
#[path = "mapped_tests.rs"]
mod tests;
