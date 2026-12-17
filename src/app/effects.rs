//! What the main window asks the window system for beyond its pixels: its
//! opacity, and blur behind it.
use super::{App, Window};
use crate::config::Preferences;

impl App {
	/// Applies the opacity and blur of `preferences` to `window`.
	// pr-check: window glue: only a real window can be faded or blurred
	pub(super) fn apply_window_effects(&mut self, window: &Window, preferences: Preferences) {
		#[cfg(target_os = "macos")]
		crate::platform::set_window_opacity(window, preferences.opacity, preferences.blur);
		#[cfg(any(
			target_os = "linux",
			target_os = "dragonfly",
			target_os = "freebsd",
			target_os = "netbsd",
			target_os = "openbsd"
		))]
		crate::platform::set_window_opacity(window, preferences.opacity);
		// pr-check: end window glue
		// pr-check: window glue: asks the real window system for the tested decision
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		{
			let on = crate::blur::wanted(preferences.blur, preferences.opacity);
			let open = || super::blur::Compositor::open(window);
			super::blur::update(&mut self.blur, on, open, super::blur::Compositor::set);
		}
		// pr-check: end window glue
		#[cfg(any(target_os = "ios", windows))]
		let _ = (window, preferences);
	}
}
