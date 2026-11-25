//! The PTY benchmark stages need a POSIX PTY; on Windows they are not wired
//! to ConPTY yet, and say so instead of measuring something else.
use std::error::Error;

use super::corpus::Size;

/// Whether the terminal processes output on its way to us. Kept so the
/// report names the same stages on every platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
	Cooked,
	Raw,
}

type Outcome<T> = Result<T, Box<dyn Error>>;

pub(crate) fn rate(_data: &[u8], _size: Size, _mode: Mode, _pipeline: bool) -> Outcome<f64> {
	Err("PTY benchmark stages are not available on Windows yet".into())
}

#[cfg_attr(
	windows,
	expect(dead_code, reason = "PTY benchmark stages are not wired to ConPTY yet")
)]
pub(crate) fn collect(
	_argv: &[&str],
	_size: Size,
	_mode: Mode,
	_sink: impl FnMut(&[u8]),
) -> Outcome<f64> {
	Err("PTY benchmark stages are not available on Windows yet".into())
}
