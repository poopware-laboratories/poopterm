//! The windows' software frames on X11, shown through our own presenter
//! rather than softbuffer: which windows it shows frames in, opening it,
//! and what each frame shown leads to.
// Calls into C or the kernel; docs/unsafe.md lists each block.
#![allow(unsafe_code)]
use super::{Window, renderer::Shown};
use crate::present::x11::{
	client::Client,
	presenter::{Error, Presented, Presenter},
};
use std::ffi::c_void;
use winit::raw_window_handle::{
	HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};

/// The Xlib display and window id of an X11 window.
pub(super) fn handles(
	window: RawWindowHandle,
	display: RawDisplayHandle,
) -> Option<(*mut c_void, u32)> {
	match (window, display) {
		(RawWindowHandle::Xlib(window), RawDisplayHandle::Xlib(display)) => {
			// X window ids are 32 bits, whatever Xlib's `long` holds.
			let id = u32::try_from(window.window).ok().filter(|&id| id != 0)?;
			Some((display.display?.as_ptr(), id))
		}
		_ => None,
	}
}

/// Our presenter for `window`, if it is an X11 window and the presenter
/// opens.
// pr-check: window glue: only a real window has handles
pub(super) fn open_for(window: &Window) -> Option<Presenter> {
	let raw = window.window_handle().ok()?.as_raw();
	let display = window.display_handle().ok()?.as_raw();
	// SAFETY: a window's display lives while it does, and its `Software`
	// keeps it until the presenter is gone; both are used from the UI
	// thread alone.
	unsafe { open(handles(raw, display), Client::load) }
}
// pr-check: end window glue

/// A presenter for the window with `handles`: none for other windows, or
/// when the library or the presenter fails to open, which is said.
///
/// # Safety
///
/// The handles are of a live display and a window on it, which outlive the
/// presenter and are used from this thread alone.
pub(super) unsafe fn open(
	handles: Option<(*mut c_void, u32)>,
	load: impl FnOnce() -> Result<Client, String>,
) -> Option<Presenter> {
	let (display, window) = handles?;
	let client = load()
		.inspect_err(|error| crate::warnings::warning!("no X11 presenter: {error}"))
		.ok()?;
	// SAFETY: as the caller vouches.
	unsafe { Presenter::new(client, display, window) }
		.inspect_err(|error| crate::warnings::warning!("no X11 presenter: {}", describe(error)))
		.ok()
}

/// Shows `pixels`, rows `width` wide, in the window: all of them, or only
/// `bands` of pixel rows, reported as the only damage.
pub(super) fn present(
	presenter: &mut Presenter,
	pixels: &[u32],
	width: usize,
	bands: Option<&[(usize, usize)]>,
) -> Shown {
	let height = pixels.len().checked_div(width).unwrap_or(0);
	if height == 0 {
		return Shown::Done;
	}
	// Window sizes come as u32s.
	match presenter.present(pixels, [width as u32, height as u32], bands) {
		Ok(Presented::Shown) => Shown::Done,
		Ok(Presented::Busy) => Shown::Retry,
		Err(error) => Shown::Failed(describe(&error)),
	}
}

fn describe(error: &Error) -> String {
	match error {
		Error::Lost => "the connection to the X server broke".to_owned(),
		Error::Format => "the X server takes no 32-bit pixels in our byte order".to_owned(),
		Error::Memory(error) => format!("no X11 memory for {error}"),
	}
}

#[cfg(test)]
#[path = "x11_tests.rs"]
mod tests;
