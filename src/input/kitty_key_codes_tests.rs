//! The kitty keyboard protocol's key code tables, against its
//! specification's "Functional key definitions" and the PC-101 layout.
use super::kitty_key_codes::{Class, Place, base_layout, keypad_text, named_code};
use winit::keyboard::{KeyCode, NamedKey};

fn number(key: NamedKey, place: Place) -> Option<(u32, u8)> {
	named_code(key, place).map(|code| (code.number, code.last))
}

#[test]
fn legacy_form_keys_have_the_specifications_numbers_and_finals() {
	let cases = [
		(NamedKey::Insert, 2, b'~'),
		(NamedKey::Delete, 3, b'~'),
		(NamedKey::PageUp, 5, b'~'),
		(NamedKey::PageDown, 6, b'~'),
		(NamedKey::ArrowLeft, 1, b'D'),
		(NamedKey::ArrowRight, 1, b'C'),
		(NamedKey::ArrowUp, 1, b'A'),
		(NamedKey::ArrowDown, 1, b'B'),
		(NamedKey::Home, 1, b'H'),
		(NamedKey::End, 1, b'F'),
		(NamedKey::F1, 1, b'P'),
		(NamedKey::F2, 1, b'Q'),
		(NamedKey::F3, 13, b'~'),
		(NamedKey::F4, 1, b'S'),
		(NamedKey::F5, 15, b'~'),
		(NamedKey::F6, 17, b'~'),
		(NamedKey::F7, 18, b'~'),
		(NamedKey::F8, 19, b'~'),
		(NamedKey::F9, 20, b'~'),
		(NamedKey::F10, 21, b'~'),
		(NamedKey::F11, 23, b'~'),
		(NamedKey::F12, 24, b'~'),
	];
	for (key, n, last) in cases {
		assert_eq!(number(key, Place::Standard), Some((n, last)), "{key:?}");
		assert_eq!(
			named_code(key, Place::Standard).unwrap().class,
			Class::LegacyForm
		);
	}
}

#[test]
fn f13_to_f35_are_consecutive() {
	let keys = [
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
	for (i, key) in keys.into_iter().enumerate() {
		assert_eq!(number(key, Place::Standard), Some((57376 + i as u32, b'u')));
	}
}

#[test]
fn media_and_system_keys_have_their_private_codes() {
	let cases = [
		(NamedKey::PrintScreen, 57361),
		(NamedKey::Pause, 57362),
		(NamedKey::ContextMenu, 57363),
		(NamedKey::MediaPlay, 57428),
		(NamedKey::MediaPause, 57429),
		(NamedKey::MediaPlayPause, 57430),
		(NamedKey::MediaStop, 57432),
		(NamedKey::MediaFastForward, 57433),
		(NamedKey::MediaRewind, 57434),
		(NamedKey::MediaTrackNext, 57435),
		(NamedKey::MediaTrackPrevious, 57436),
		(NamedKey::MediaRecord, 57437),
		(NamedKey::AudioVolumeDown, 57438),
		(NamedKey::AudioVolumeUp, 57439),
		(NamedKey::AudioVolumeMute, 57440),
	];
	for (key, n) in cases {
		assert_eq!(number(key, Place::Standard), Some((n, b'u')), "{key:?}");
		assert_eq!(
			named_code(key, Place::Standard).unwrap().class,
			Class::Functional
		);
	}
}

#[test]
fn the_keypad_has_its_own_codes_and_only_there() {
	let cases = [
		(NamedKey::Enter, 57414),
		(NamedKey::ArrowLeft, 57417),
		(NamedKey::ArrowRight, 57418),
		(NamedKey::ArrowUp, 57419),
		(NamedKey::ArrowDown, 57420),
		(NamedKey::PageUp, 57421),
		(NamedKey::PageDown, 57422),
		(NamedKey::Home, 57423),
		(NamedKey::End, 57424),
		(NamedKey::Insert, 57425),
		(NamedKey::Delete, 57426),
	];
	for (key, n) in cases {
		assert_eq!(number(key, Place::Numpad), Some((n, b'u')), "{key:?}");
		assert_ne!(number(key, Place::Standard), Some((n, b'u')), "{key:?}");
	}
	assert_eq!(number(NamedKey::Clear, Place::Numpad), Some((1, b'E')));
	assert_eq!(number(NamedKey::Clear, Place::Standard), None);
	// Keys the keypad lacks keep their usual codes there.
	assert_eq!(number(NamedKey::Escape, Place::Numpad), Some((27, b'u')));
}

#[test]
fn keypad_text_keys_follow_kp_0() {
	for (i, digit) in ('0'..='9').enumerate() {
		assert_eq!(keypad_text(digit), Some(57399 + i as u32));
	}
	let cases = [
		('.', 57409),
		('/', 57410),
		('*', 57411),
		('-', 57412),
		('+', 57413),
		('=', 57415),
		(',', 57416),
	];
	for (ch, n) in cases {
		assert_eq!(keypad_text(ch), Some(n), "{ch}");
	}
	assert_eq!(keypad_text('a'), None);
}

#[test]
fn enter_tab_backspace_and_escape_have_their_c0_codes() {
	let cases = [
		(NamedKey::Escape, 27, Class::Escape),
		(NamedKey::Enter, 13, Class::Exception),
		(NamedKey::Tab, 9, Class::Exception),
		(NamedKey::Backspace, 127, Class::Exception),
		(NamedKey::Space, 32, Class::Text),
	];
	for (key, n, class) in cases {
		let code = named_code(key, Place::Standard).unwrap();
		assert_eq!(
			(code.number, code.last, code.class),
			(n, b'u', class),
			"{key:?}"
		);
	}
}

#[test]
fn modifiers_count_as_left_unless_the_window_says_right() {
	assert_eq!(
		number(NamedKey::Shift, Place::Standard),
		Some((57441, b'u'))
	);
	assert_eq!(number(NamedKey::Shift, Place::Left), Some((57441, b'u')));
	assert_eq!(number(NamedKey::Shift, Place::Right), Some((57447, b'u')));
	let code = named_code(NamedKey::Control, Place::Right).unwrap();
	assert_eq!((code.number, code.class), (57448, Class::Modifier));
}

#[test]
fn the_base_layout_is_us_pc_101() {
	assert_eq!(base_layout(KeyCode::KeyA), Some('a'));
	assert_eq!(base_layout(KeyCode::KeyC), Some('c'));
	assert_eq!(base_layout(KeyCode::KeyZ), Some('z'));
	assert_eq!(base_layout(KeyCode::Digit0), Some('0'));
	assert_eq!(base_layout(KeyCode::Digit9), Some('9'));
	let punctuation = [
		(KeyCode::Backquote, '`'),
		(KeyCode::Minus, '-'),
		(KeyCode::Equal, '='),
		(KeyCode::BracketLeft, '['),
		(KeyCode::BracketRight, ']'),
		(KeyCode::Backslash, '\\'),
		(KeyCode::Semicolon, ';'),
		(KeyCode::Quote, '\''),
		(KeyCode::Comma, ','),
		(KeyCode::Period, '.'),
		(KeyCode::Slash, '/'),
		(KeyCode::Space, ' '),
	];
	for (code, ch) in punctuation {
		assert_eq!(base_layout(code), Some(ch), "{code:?}");
	}
	// Keys that type no text on that layout, and the keypad, have none.
	for code in [
		KeyCode::Enter,
		KeyCode::F1,
		KeyCode::Numpad1,
		KeyCode::ShiftLeft,
	] {
		assert_eq!(base_layout(code), None, "{code:?}");
	}
}

#[test]
fn winit_locations_map_to_places() {
	use winit::keyboard::KeyLocation;
	assert_eq!(Place::of(KeyLocation::Standard), Place::Standard);
	assert_eq!(Place::of(KeyLocation::Left), Place::Left);
	assert_eq!(Place::of(KeyLocation::Right), Place::Right);
	assert_eq!(Place::of(KeyLocation::Numpad), Place::Numpad);
}

#[test]
fn physical_keys_give_their_base_layout_key() {
	use super::kitty_key_codes::base_of;
	use winit::keyboard::{NativeKeyCode, PhysicalKey};
	assert_eq!(base_of(PhysicalKey::Code(KeyCode::KeyQ)), Some('q'));
	assert_eq!(base_of(PhysicalKey::Code(KeyCode::Slash)), Some('/'));
	assert_eq!(base_of(PhysicalKey::Code(KeyCode::ArrowUp)), None);
	assert_eq!(
		base_of(PhysicalKey::Unidentified(NativeKeyCode::Xkb(42))),
		None
	);
}
