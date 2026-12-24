//! The main window's background blur on Wayland and X11: which of them a
//! window is on, and opening blur for it only once it is first wanted.
//! (macOS blurs through `mac_window`.)
// Calls into C or the kernel; docs/unsafe.md lists each block.
#![allow(unsafe_code)]
use std::ffi::c_void;
use winit::raw_window_handle::{RawDisplayHandle, RawWindowHandle};

/// A window as its window system names it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Target {
	Wayland {
		display: *mut c_void,
		surface: *mut c_void,
	},
	X11 {
		display: *mut c_void,
		window: u32,
	},
}

/// The window with these handles; `None` where blur has no way in.
pub(super) fn target(window: RawWindowHandle, display: RawDisplayHandle) -> Option<Target> {
	match (window, display) {
		(RawWindowHandle::Wayland(window), RawDisplayHandle::Wayland(display)) => {
			Some(Target::Wayland {
				display: display.display.as_ptr(),
				surface: window.surface.as_ptr(),
			})
		}
		(RawWindowHandle::Xlib(window), RawDisplayHandle::Xlib(display)) => {
			// X window ids are 32 bits, whatever Xlib's `long` holds.
			#[cfg(unix)]
			let id = u32::try_from(window.window).ok().filter(|&id| id != 0)?;
			#[cfg(not(unix))]
			let id = window.window;
			#[cfg(not(unix))]
			if id == 0 {
				return None;
			}
			Some(Target::X11 {
				display: display.display?.as_ptr(),
				window: id,
			})
		}
		_ => None,
	}
}

/// Brings the blur in `slot` to `on`: opened with `open` the first time it
/// is wanted, and left unopened while it is not.
pub(super) fn update<B>(
	slot: &mut Option<B>,
	on: bool,
	open: impl FnOnce() -> Option<B>,
	set: impl FnOnce(&mut B, bool),
) {
	if slot.is_none() && on {
		*slot = open();
	}
	if let Some(blur) = slot {
		set(blur, on);
	}
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(super) use compositor::Compositor;

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod compositor {
	use super::{Target, target};
	use crate::present::{wayland, x11};
	use winit::{
		raw_window_handle::{HasDisplayHandle, HasWindowHandle},
		window::Window,
	};

	/// Blur through whichever window system shows the window.
	pub(in crate::app) enum Compositor {
		Wayland(wayland::blur::Blur),
		X11(x11::blur::Blur),
	}

	impl Compositor {
		/// Blur for `window`, if its window system has a way to ask.
		// pr-check: window glue: only a real window has handles
		pub(in crate::app) fn open(window: &Window) -> Option<Self> {
			let raw = window.window_handle().ok()?.as_raw();
			let display = window.display_handle().ok()?.as_raw();
			let loaders = (wayland::client::Client::load, x11::blur::Client::load);
			// SAFETY: the app drops this before the window and its display,
			// and uses it from the UI thread alone.
			unsafe { Self::on(target(raw, display)?, loaders) }
		}
		// pr-check: end window glue

		/// Blur for `target`, through the library its window system's
		/// loader opens; the other is never loaded.
		///
		/// # Safety
		///
		/// The target's display and window are live, outlive this and are
		/// used from this thread alone.
		pub(in crate::app) unsafe fn on(
			target: Target,
			(load_wayland, load_x11): (
				impl FnOnce() -> Result<wayland::client::Client, String>,
				impl FnOnce() -> Result<x11::blur::Client, String>,
			),
		) -> Option<Self> {
			let warn = |error: &String| crate::warnings::warning!("no background blur: {error}");
			match target {
				Target::Wayland { display, surface } => {
					let client = load_wayland().inspect_err(warn).ok()?;
					// SAFETY: as the caller vouches.
					unsafe { wayland::blur::Blur::new(client, display, surface) }.map(Self::Wayland)
				}
				Target::X11 { display, window } => {
					let client = load_x11().inspect_err(warn).ok()?;
					// SAFETY: as the caller vouches.
					unsafe { x11::blur::Blur::new(client, display, window) }.map(Self::X11)
				}
			}
		}

		pub(in crate::app) fn set(&mut self, on: bool) {
			match self {
				Self::Wayland(blur) => blur.set(on),
				Self::X11(blur) => blur.set(on),
			}
		}
	}
}

#[cfg(all(test, any(target_os = "linux", target_os = "freebsd")))]
#[path = "blur_compositor_tests.rs"]
mod compositor_tests;
#[cfg(test)]
#[path = "blur_tests.rs"]
mod tests;
