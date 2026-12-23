//! DECUDK (`DCS Pc ; Pl | Ky/St ; … ST`): the strings shifted function
//! keys send, and their bounded table.

use std::sync::Arc;

use super::Term;
use winit::keyboard::{Key, NamedKey};

/// Most bytes one key's string may hold.
const MAX_KEY_BYTES: usize = 1024;

impl Term {
	/// Loads the definitions in `data`; `clear_all` empties the table first.
	/// The lock parameter is ignored, as xterm ignores it: keys stay
	/// unlocked and DECDSR 25 answers so.
	pub(crate) fn apply_user_keys(&mut self, clear_all: bool, data: &[u8]) {
		if clear_all {
			self.user_keys = std::array::from_fn(|_| None);
		}
		for definition in data.split(|&byte| byte == b';') {
			let Some(slash) = definition.iter().position(|&byte| byte == b'/') else {
				continue;
			};
			let (number, hex) = definition.split_at(slash);
			let number = std::str::from_utf8(number)
				.ok()
				.and_then(|number| number.parse::<usize>().ok());
			let Some(index) = number.filter(|&number| is_key_number(number)) else {
				continue;
			};
			let Some(bytes) = decode_hex(&hex[1..]) else {
				continue;
			};
			if bytes.len() <= MAX_KEY_BYTES {
				self.user_keys[index] = Some(Arc::from(bytes));
			}
		}
	}

	/// The string a shifted function key sends, when DECUDK defined one.
	pub(crate) fn user_key(&self, key: &Key, mods: crate::input::keys::Modifiers) -> Option<Vec<u8>> {
		if !mods.shift || mods.ctrl || mods.alt || mods.super_key {
			return None;
		}
		let Key::Named(named) = key else {
			return None;
		};
		let number = match named {
			NamedKey::F1 => 11,
			NamedKey::F2 => 12,
			NamedKey::F3 => 13,
			NamedKey::F4 => 14,
			NamedKey::F5 => 15,
			NamedKey::F6 => 17,
			NamedKey::F7 => 18,
			NamedKey::F8 => 19,
			NamedKey::F9 => 20,
			NamedKey::F10 => 21,
			NamedKey::F11 => 23,
			NamedKey::F12 => 24,
			NamedKey::F13 => 25,
			NamedKey::F14 => 26,
			NamedKey::F15 => 28,
			NamedKey::F16 => 29,
			NamedKey::F17 => 31,
			NamedKey::F18 => 32,
			NamedKey::F19 => 33,
			NamedKey::F20 => 34,
			_ => return None,
		};
		self.user_keys[number].as_ref().map(|bytes| bytes.to_vec())
	}
}

/// The key numbers DECUDK defines: 11–15, 17–21, 23–26, 28, 29 and 31–34.
fn is_key_number(number: usize) -> bool {
	matches!(number, 11..=15 | 17..=21 | 23..=26 | 28 | 29 | 31..=34)
}

/// Two hex digits per byte; an odd length or a non-hex digit is invalid.
fn decode_hex(hex: &[u8]) -> Option<Vec<u8>> {
	let (pairs, rest) = hex.as_chunks::<2>();
	if !rest.is_empty() {
		return None;
	}
	pairs
		.iter()
		.map(|&[high, low]| {
			let digit = |byte: u8| char::from(byte).to_digit(16).map(|digit| digit as u8);
			Some(digit(high)? << 4 | digit(low)?)
		})
		.collect()
}
