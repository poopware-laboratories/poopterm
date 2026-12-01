//! Whether the window shows the phone UI (the key bar, the on-screen
//! keyboard on a tap): by the `touch_ui` setting, or, left on `auto`, for a
//! phone system, a narrow output, or a touch screen used without a mouse.
//! Decided at run time, so one Linux build serves a desktop and a phone
//! (postmarketOS, Mobian, Phosh, Plasma Mobile, Sxmo) alike.

/// The `touch_ui` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TouchUi {
	/// On for a phone, as [`active`] decides.
	#[default]
	Auto,
	On,
	Off,
}

impl TouchUi {
	/// The setting saved as `name`, ignoring case and spaces around it.
	pub(crate) fn named(name: &str) -> Option<Self> {
		match name.trim().to_ascii_lowercase().as_str() {
			"auto" => Some(Self::Auto),
			"on" => Some(Self::On),
			"off" => Some(Self::Off),
			_ => None,
		}
	}
}

/// The input devices used in this window so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
	/// A finger touched the screen.
	pub(crate) touch: bool,
	/// A mouse or touchpad moved the pointer.
	pub(crate) pointer: bool,
}

/// What is known of the device the window is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Device {
	/// A system that only runs on phones and tablets (iOS).
	pub(crate) phone_os: bool,
	/// Every output is phone-sized ([`all_narrow`]).
	pub(crate) narrow: bool,
	pub(crate) seen: Seen,
}

/// Whether the phone UI shows: always on a phone system, whose only
/// keyboard is on screen. Elsewhere on `auto`, on a narrow output, or once
/// a finger touched the window while no pointer has moved in it (a tablet;
/// a laptop's touch screen keeps the desktop UI).
pub(crate) fn active(setting: TouchUi, device: Device) -> bool {
	device.phone_os
		|| match setting {
			TouchUi::On => true,
			TouchUi::Off => false,
			TouchUi::Auto => device.narrow || (device.seen.touch && !device.seen.pointer),
		}
}

/// The touch UI's state in a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Phone {
	pub(crate) setting: TouchUi,
	pub(crate) device: Device,
	/// The terminal asked for the on-screen keyboard: it was tapped, and
	/// neither the key bar's hide key nor Settings sent it away since.
	pub(crate) asked: bool,
}

impl Phone {
	pub(crate) fn active(&self) -> bool {
		active(self.setting, self.device)
	}

	/// Whether the key bar shows, with the system's bottom and home
	/// indicator `insets`: a phone system reports its keyboard by them.
	pub(crate) fn bar_shown(&self, insets: (usize, usize)) -> bool {
		let keyboard = crate::ui::key_bar::Keyboard::of(self.device.phone_os, insets, self.asked);
		crate::ui::key_bar::shown(self.active(), keyboard)
	}

	/// Whether the window allows the input method, which raises the
	/// on-screen keyboard (Wayland's text-input: squeekboard, Maliit).
	pub(crate) fn ime(&self) -> bool {
		self.active() && self.asked
	}

	/// A tap on the grid asks for the keyboard in the touch UI; whether it
	/// was asked for already, and should be raised again (the user may
	/// have swiped it away).
	pub(crate) fn tapped_grid(&mut self) -> bool {
		if !self.active() {
			return false;
		}
		std::mem::replace(&mut self.asked, true)
	}
}

/// What the window does when its touch UI goes from `before` to `after`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Effects {
	/// Allow the input method, or stop.
	pub(crate) ime: Option<bool>,
	/// Lay the window out again: the key bar came or went.
	pub(crate) relayout: bool,
	/// Drop the desktop's minimum window size.
	pub(crate) free_size: bool,
}

/// What changing from `before` to `after` does, with `insets` as in
/// [`Phone::bar_shown`].
pub(crate) fn effects(before: Phone, after: Phone, insets: (usize, usize)) -> Effects {
	Effects {
		ime: (before.ime() != after.ime()).then_some(after.ime()),
		relayout: before.active() != after.active()
			|| before.bar_shown(insets) != after.bar_shown(insets),
		free_size: after.active() && !before.active(),
	}
}

/// The smallest a window may be, in logical pixels: none in the touch UI,
/// as a phone is narrower than the desktop's minimum, and Phosh scales a
/// window down to fit rather than make it smaller than it asks.
#[cfg_attr(
	all(target_os = "ios", not(test)),
	expect(dead_code, reason = "on iOS the screen sets the window's size")
)]
pub(crate) fn min_window_size(touch_ui: bool) -> Option<(f64, f64)> {
	(!touch_ui).then_some((480.0, 240.0))
}

/// Logical pixels on an output's short side below which it is a phone's:
/// phones are 320 to 480 wide, the smallest tablets 600.
pub(crate) const NARROW: f64 = 600.0;

/// Whether an output `size` pixels large at scale `factor` is a phone's,
/// in either orientation. One of unknown size or scale is not.
pub(crate) fn narrow((width, height): (u32, u32), factor: f64) -> bool {
	let short = f64::from(width.min(height));
	factor.is_finite() && factor > 0.0 && short > 0.0 && short / factor < NARROW
}

/// Whether every output is narrow: a phone docked to a monitor is not; no
/// output known is not either.
pub(crate) fn all_narrow(outputs: impl IntoIterator<Item = ((u32, u32), f64)>) -> bool {
	let mut any = false;
	for (size, factor) in outputs {
		if !narrow(size, factor) {
			return false;
		}
		any = true;
	}
	any
}

#[cfg(test)]
#[path = "touch_ui_tests.rs"]
mod tests;
