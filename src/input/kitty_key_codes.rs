//! The key codes of the kitty keyboard protocol's "Functional key
//! definitions" table, and the PC-101 layout its base layout keys name.
use winit::keyboard::{Key, KeyCode, KeyLocation, NamedKey, PhysicalKey};

/// How a key is reported once the protocol's flags are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
	/// Enter, Tab and Backspace: legacy bytes unless modified or all keys
	/// are reported, so a shell stays usable after a crashed program.
	Exception,
	/// Escape: an escape code once disambiguated.
	Escape,
	/// Cursor, editing and F1–F12 keys: already escape codes in legacy
	/// mode, which presses keep using.
	LegacyForm,
	/// Keys without a legacy encoding: an escape code once disambiguated.
	Functional,
	/// Shift, Control and the other modifiers: reported only with all keys.
	Modifier,
	/// A key that types text, keypad digits included.
	Text,
}

/// A key's code and the final byte of its escape code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Code {
	pub number: u32,
	pub last: u8,
	pub class: Class,
}

const fn code(number: u32, last: u8, class: Class) -> Code {
	Code {
		number,
		last,
		class,
	}
}

/// Where a key sits, for keys that come in pairs or on the keypad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Place {
	#[default]
	Standard,
	Left,
	Right,
	Numpad,
}

impl Place {
	/// Where winit says a key is.
	pub(crate) fn of(location: KeyLocation) -> Place {
		match location {
			KeyLocation::Standard => Place::Standard,
			KeyLocation::Left => Place::Left,
			KeyLocation::Right => Place::Right,
			KeyLocation::Numpad => Place::Numpad,
		}
	}
}

/// The base layout key of a physical key, when it has one.
pub(crate) fn base_of(key: PhysicalKey) -> Option<char> {
	match key {
		PhysicalKey::Code(code) => base_layout(code),
		PhysicalKey::Unidentified(_) => None,
	}
}

/// The code of a named key; `None` for keys the protocol does not name.
pub(crate) fn named_code(key: NamedKey, place: Place) -> Option<Code> {
	use Class::*;
	if place == Place::Numpad
		&& let Some(number) = keypad_named(key)
	{
		return Some(if number == KP_BEGIN {
			code(1, b'E', Functional)
		} else {
			code(number, b'u', Functional)
		});
	}
	if let Some(offset) = modifier_offset(key) {
		let right = if place == Place::Right { 6 } else { 0 };
		return Some(code(57441 + offset + right, b'u', Modifier));
	}
	if let Some(number) = lock_or_level(key) {
		return Some(code(number, b'u', Modifier));
	}
	Some(match key {
		NamedKey::Escape => code(27, b'u', Escape),
		NamedKey::Enter => code(13, b'u', Exception),
		NamedKey::Tab => code(9, b'u', Exception),
		NamedKey::Backspace => code(127, b'u', Exception),
		NamedKey::Space => code(32, b'u', Text),
		NamedKey::Insert => code(2, b'~', LegacyForm),
		NamedKey::Delete => code(3, b'~', LegacyForm),
		NamedKey::PageUp => code(5, b'~', LegacyForm),
		NamedKey::PageDown => code(6, b'~', LegacyForm),
		NamedKey::ArrowLeft => code(1, b'D', LegacyForm),
		NamedKey::ArrowRight => code(1, b'C', LegacyForm),
		NamedKey::ArrowUp => code(1, b'A', LegacyForm),
		NamedKey::ArrowDown => code(1, b'B', LegacyForm),
		NamedKey::Home => code(1, b'H', LegacyForm),
		NamedKey::End => code(1, b'F', LegacyForm),
		NamedKey::F1 => code(1, b'P', LegacyForm),
		NamedKey::F2 => code(1, b'Q', LegacyForm),
		NamedKey::F3 => code(13, b'~', LegacyForm),
		NamedKey::F4 => code(1, b'S', LegacyForm),
		NamedKey::F5 => code(15, b'~', LegacyForm),
		NamedKey::F6 => code(17, b'~', LegacyForm),
		NamedKey::F7 => code(18, b'~', LegacyForm),
		NamedKey::F8 => code(19, b'~', LegacyForm),
		NamedKey::F9 => code(20, b'~', LegacyForm),
		NamedKey::F10 => code(21, b'~', LegacyForm),
		NamedKey::F11 => code(23, b'~', LegacyForm),
		NamedKey::F12 => code(24, b'~', LegacyForm),
		_ => code(functional_number(key)?, b'u', Functional),
	})
}

/// KP_BEGIN, the keypad's middle key, sent as `CSI E`.
const KP_BEGIN: u32 = 57427;

/// Keys with only a `CSI number u` form, in the private use area.
fn functional_number(key: NamedKey) -> Option<u32> {
	const F13: u32 = 57376;
	const FUNCTION: [NamedKey; 23] = [
		NamedKey::F13,
		NamedKey::F14,
		NamedKey::F15,
		NamedKey::F16,
		NamedKey::F17,
		NamedKey::F18,
		NamedKey::F19,
		NamedKey::F20,
		NamedKey::F21,
		NamedKey::F22,
		NamedKey::F23,
		NamedKey::F24,
		NamedKey::F25,
		NamedKey::F26,
		NamedKey::F27,
		NamedKey::F28,
		NamedKey::F29,
		NamedKey::F30,
		NamedKey::F31,
		NamedKey::F32,
		NamedKey::F33,
		NamedKey::F34,
		NamedKey::F35,
	];
	if let Some(index) = FUNCTION.iter().position(|&f| f == key) {
		return Some(F13 + index as u32);
	}
	Some(match key {
		NamedKey::PrintScreen => 57361,
		NamedKey::Pause => 57362,
		NamedKey::ContextMenu => 57363,
		NamedKey::MediaPlay => 57428,
		NamedKey::MediaPause => 57429,
		NamedKey::MediaPlayPause => 57430,
		NamedKey::MediaStop => 57432,
		NamedKey::MediaFastForward => 57433,
		NamedKey::MediaRewind => 57434,
		NamedKey::MediaTrackNext => 57435,
		NamedKey::MediaTrackPrevious => 57436,
		NamedKey::MediaRecord => 57437,
		NamedKey::AudioVolumeDown => 57438,
		NamedKey::AudioVolumeUp => 57439,
		NamedKey::AudioVolumeMute => 57440,
		_ => return None,
	})
}

/// Lock keys and AltGr (ISO_LEVEL3_SHIFT), reported like modifiers.
fn lock_or_level(key: NamedKey) -> Option<u32> {
	Some(match key {
		NamedKey::CapsLock => 57358,
		NamedKey::ScrollLock => 57359,
		NamedKey::NumLock => 57360,
		NamedKey::AltGraph => 57453,
		_ => return None,
	})
}

/// The order LEFT_SHIFT … LEFT_META follow; the right keys come 6 later.
fn modifier_offset(key: NamedKey) -> Option<u32> {
	Some(match key {
		NamedKey::Shift => 0,
		NamedKey::Control => 1,
		NamedKey::Alt => 2,
		NamedKey::Super => 3,
		NamedKey::Hyper => 4,
		NamedKey::Meta => 5,
		_ => return None,
	})
}

/// Keypad keys that type no text: with Num Lock off, and Enter.
fn keypad_named(key: NamedKey) -> Option<u32> {
	Some(match key {
		NamedKey::Enter => 57414,
		NamedKey::ArrowLeft => 57417,
		NamedKey::ArrowRight => 57418,
		NamedKey::ArrowUp => 57419,
		NamedKey::ArrowDown => 57420,
		NamedKey::PageUp => 57421,
		NamedKey::PageDown => 57422,
		NamedKey::Home => 57423,
		NamedKey::End => 57424,
		NamedKey::Insert => 57425,
		NamedKey::Delete => 57426,
		NamedKey::Clear => KP_BEGIN,
		_ => return None,
	})
}

/// The code of a keypad key that types `ch`: KP_0 … KP_SEPARATOR.
pub(crate) fn keypad_text(ch: char) -> Option<u32> {
	Some(match ch {
		'0'..='9' => 57399 + (ch as u32 - '0' as u32),
		'.' => 57409,
		'/' => 57410,
		'*' => 57411,
		'-' => 57412,
		'+' => 57413,
		'=' => 57415,
		',' => 57416,
		_ => return None,
	})
}

/// The character a key types on a US PC-101 layout without modifiers: the
/// protocol's base layout key, for shortcuts that follow physical keys.
pub(crate) fn base_layout(code: KeyCode) -> Option<char> {
	use KeyCode::*;
	const LETTERS: [KeyCode; 26] = [
		KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP,
		KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
	];
	const DIGITS: [KeyCode; 10] = [
		Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
	];
	if let Some(i) = LETTERS.iter().position(|&k| k == code) {
		return Some(char::from(b'a' + i as u8));
	}
	if let Some(i) = DIGITS.iter().position(|&k| k == code) {
		return Some(char::from(b'0' + i as u8));
	}
	Some(match code {
		Backquote => '`',
		Minus => '-',
		Equal => '=',
		BracketLeft => '[',
		BracketRight => ']',
		Backslash => '\\',
		Semicolon => ';',
		Quote => '\'',
		Comma => ',',
		Period => '.',
		Slash => '/',
		Space => ' ',
		_ => return None,
	})
}

/// The one character `key` is, if it is a character key of one.
pub(crate) fn single_char(key: &Key) -> Option<char> {
	let Key::Character(text) = key else {
		return None;
	};
	let mut chars = text.chars();
	match (chars.next(), chars.next()) {
		(Some(ch), None) => Some(ch),
		_ => None,
	}
}
