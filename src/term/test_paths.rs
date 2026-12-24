//! Absolute directories for tests whose paths must be valid on the host
//! running them: `/a` on Unix, `C:\a` on Windows.
use std::path::PathBuf;

/// The absolute path `path` names.
#[cfg(unix)]
pub(crate) fn dir(path: &str) -> PathBuf {
	path.into()
}

#[cfg(windows)]
pub(crate) fn dir(path: &str) -> PathBuf {
	format!("C:{}", path.replace('/', "\\")).into()
}

/// `path` as a `file://` URI spells it after the host.
#[cfg(unix)]
pub(crate) fn uri_path(path: &str) -> String {
	path.to_owned()
}

#[cfg(windows)]
pub(crate) fn uri_path(path: &str) -> String {
	format!("/C:{path}")
}
