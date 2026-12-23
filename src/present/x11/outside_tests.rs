//! The fake libxcb and X server for tests outside `present::x11`, as the
//! app's: a client, windows of a depth, and what the server was shown.
use super::{
	client::Client,
	fake_tests::{DISPLAY, client, server, window},
};
use std::ffi::c_void;

/// The fake's Xlib display.
pub(crate) const FAKE_DISPLAY: *mut c_void = DISPLAY;

/// A client talking to this thread's fake server.
pub(crate) fn fake_client() -> Client {
	client()
}

/// A window of `depth` and `size` in this thread's fake server.
pub(crate) fn fake_window(depth: u8, size: [usize; 2]) -> u32 {
	window(depth, size)
}

/// Lets the fake server serve every request sent so far.
pub(crate) fn fake_serve() {
	server(|server| server.serve());
}

/// The pixels the fake server shows in `window`.
pub(crate) fn fake_shown(window: u32) -> Vec<u32> {
	server(|server| server.windows[&window].pixels.clone())
}

/// The rules of the protocol the fake server saw broken.
pub(crate) fn fake_broken() -> Vec<String> {
	server(|server| server.broken.clone())
}

/// The connection to the fake server breaks.
pub(crate) fn fake_lose() {
	server(|server| server.lost = true);
}

/// The server lists only these `(depth, bits per pixel)` pixel formats.
pub(crate) fn fake_formats(formats: &[(u8, u8)]) {
	server(|server| server.setup = super::fake_tests::setup(formats));
}
