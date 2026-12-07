//! A key typed, from the keyboard, the key bar or an input method: what
//! the app routes to shortcuts, overlays and the encoders.
use super::keys::Modifiers;
use super::kitty_key_codes::Place;
use super::kitty_keys::{Kind, KittyKey};
use winit::keyboard::{Key, SmolStr};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Typed {
	pub key: Key,
	pub repeat: bool,
	/// The key without modifiers, where the platform tells it.
	pub unshifted: Option<Key>,
	/// What the key types on a US PC-101 layout.
	pub base: Option<char>,
	/// Where the key is; the numeric keypad is encoded apart.
	pub place: Place,
	/// The text the key types.
	pub text: Option<SmolStr>,
}

impl Typed {
	/// A key pressed on a keyboard, as the window described it.
	pub(crate) fn new(
		key: Key,
		unshifted: Option<Key>,
		base: Option<char>,
		place: Place,
		text: Option<SmolStr>,
	) -> Typed {
		Typed {
			key,
			repeat: false,
			unshifted,
			base,
			place,
			text,
		}
	}

	/// A key typed by the key bar or an input method: no layout behind it.
	pub(crate) fn plain(key: Key) -> Typed {
		Typed::new(key, None, None, Place::Standard, None)
	}

	/// The key as the kitty keyboard encoder sees it, with `mods` held.
	pub(crate) fn kitty(&self, mods: Modifiers, kind: Kind) -> KittyKey<'_> {
		KittyKey {
			key: &self.key,
			unshifted: self.unshifted.as_ref(),
			base: self.base,
			place: self.place,
			mods,
			kind,
			text: self.text.as_deref(),
		}
	}
}
