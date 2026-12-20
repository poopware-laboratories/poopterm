//! Hiding the pointer while the user types, by XTSMPOINTER's mode.
use crate::input::kitty_key_codes::{Class, Place, named_code};
use winit::keyboard::Key;

/// Whether the pointer is hidden; each method returns the visibility to
/// give the window when it changes.
#[derive(Debug, Default)]
pub(crate) struct PointerHiding {
	hidden: bool,
}

impl PointerHiding {
	/// A key press: mode 0 never hides, 1 only while no program tracks
	/// the mouse, and 2 and 3 always do. Modifiers alone type nothing.
	pub(crate) fn typed(&mut self, mode: u8, tracking: bool, key: &Key) -> Option<bool> {
		let hide = match mode {
			0 => false,
			1 => !tracking,
			_ => true,
		};
		if !hide || self.hidden || is_modifier(key) {
			return None;
		}
		self.hidden = true;
		Some(false)
	}

	/// Moving the pointer shows it.
	pub(crate) fn moved(&mut self) -> Option<bool> {
		std::mem::take(&mut self.hidden).then_some(true)
	}

	/// Leaving the window shows it too, except in mode 3.
	pub(crate) fn left(&mut self, mode: u8) -> Option<bool> {
		if mode < 3 { self.moved() } else { None }
	}
}

/// Whether `key` is a modifier such as Shift or Caps Lock.
pub(crate) fn is_modifier(key: &Key) -> bool {
	let Key::Named(named) = key else {
		return false;
	};
	named_code(*named, Place::Standard).is_some_and(|code| code.class == Class::Modifier)
}
