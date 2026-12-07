//! Repeat and release events, alternate keys and text for every kind of
//! key under the kitty keyboard protocol, as its specification forms them.
use super::keys::Modifiers;
use super::kitty_key_codes::Place;
use super::kitty_keys::{
	ALL_KEYS, ALTERNATE_KEYS, ASSOCIATED_TEXT, DISAMBIGUATE, EVENT_TYPES, Encoded, Kind, KittyKey,
	encode,
};
use winit::keyboard::{Key, NamedKey};

const NONE: Modifiers = Modifiers {
	ctrl: false,
	shift: false,
	alt: false,
	super_key: false,
};
const SHIFT: Modifiers = Modifiers {
	shift: true,
	..NONE
};
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

fn event(key: &Key, mods: Modifiers, kind: Kind) -> KittyKey<'_> {
	KittyKey {
		key,
		unshifted: None,
		base: None,
		place: Place::Standard,
		mods,
		kind,
		text: None,
	}
}

fn bytes(flags: u8, event: &KittyKey) -> String {
	match encode(flags, event) {
		Encoded::Bytes(bytes) => String::from_utf8(bytes).unwrap(),
		other => panic!("expected bytes, got {other:?}"),
	}
}

#[test]
fn every_cursor_and_function_key_releases_in_its_own_form() {
	// The 1 of `CSI 1 A` stays once fields follow it.
	let table = [
		(NamedKey::Insert, "2;1:3~"),
		(NamedKey::Delete, "3;1:3~"),
		(NamedKey::PageUp, "5;1:3~"),
		(NamedKey::PageDown, "6;1:3~"),
		(NamedKey::ArrowLeft, "1;1:3D"),
		(NamedKey::ArrowRight, "1;1:3C"),
		(NamedKey::ArrowUp, "1;1:3A"),
		(NamedKey::ArrowDown, "1;1:3B"),
		(NamedKey::Home, "1;1:3H"),
		(NamedKey::End, "1;1:3F"),
		(NamedKey::F1, "1;1:3P"),
		(NamedKey::F2, "1;1:3Q"),
		(NamedKey::F3, "13;1:3~"),
		(NamedKey::F4, "1;1:3S"),
		(NamedKey::F5, "15;1:3~"),
		(NamedKey::F6, "17;1:3~"),
		(NamedKey::F7, "18;1:3~"),
		(NamedKey::F8, "19;1:3~"),
		(NamedKey::F9, "20;1:3~"),
		(NamedKey::F10, "21;1:3~"),
		(NamedKey::F11, "23;1:3~"),
		(NamedKey::F12, "24;1:3~"),
	];
	for (key, tail) in table {
		let key = Key::Named(key);
		let release = event(&key, NONE, Kind::Release);
		assert_eq!(
			bytes(EVENT_TYPES, &release),
			format!("\x1b[{tail}"),
			"{key:?}"
		);
	}
}

#[test]
fn repeats_carry_their_modifiers_and_event_type() {
	let flags = DISAMBIGUATE | EVENT_TYPES;
	let f13 = Key::Named(NamedKey::F13);
	assert_eq!(
		bytes(flags, &event(&f13, CTRL, Kind::Repeat)),
		"\x1b[57376;5:2u"
	);
	let home = Key::Named(NamedKey::Home);
	assert_eq!(
		bytes(flags, &event(&home, SHIFT, Kind::Repeat)),
		"\x1b[1;2:2H"
	);
	let escape = Key::Named(NamedKey::Escape);
	assert_eq!(
		bytes(flags, &event(&escape, NONE, Kind::Repeat)),
		"\x1b[27;1:2u"
	);
	assert_eq!(
		bytes(flags, &event(&escape, NONE, Kind::Release)),
		"\x1b[27;1:3u"
	);
}

#[test]
fn keypad_keys_repeat_and_release_with_their_codes() {
	let flags = DISAMBIGUATE | EVENT_TYPES;
	let up = Key::Named(NamedKey::ArrowUp);
	let on_keypad = |kind| KittyKey {
		place: Place::Numpad,
		..event(&up, NONE, kind)
	};
	assert_eq!(bytes(flags, &on_keypad(Kind::Repeat)), "\x1b[57419;1:2u");
	assert_eq!(bytes(flags, &on_keypad(Kind::Release)), "\x1b[57419;1:3u");
	let clear = Key::Named(NamedKey::Clear);
	let begin = KittyKey {
		place: Place::Numpad,
		..event(&clear, NONE, Kind::Release)
	};
	assert_eq!(bytes(flags, &begin), "\x1b[1;1:3E");
}

#[test]
fn a_held_modifier_key_repeats_with_its_own_bit_set() {
	let shift = Key::Named(NamedKey::Shift);
	let repeat = event(&shift, NONE, Kind::Repeat);
	assert_eq!(bytes(ALL_KEYS | EVENT_TYPES, &repeat), "\x1b[57441;2:2u");
	let caps = Key::Named(NamedKey::CapsLock);
	let release = event(&caps, SHIFT, Kind::Release);
	assert_eq!(
		bytes(ALL_KEYS | EVENT_TYPES, &release),
		"\x1b[57358;2:3u",
		"lock keys own no modifier bit here"
	);
	assert_eq!(encode(ALL_KEYS, &release), Encoded::Nothing);
}

#[test]
fn keypad_text_keys_have_no_alternate_keys() {
	// Shift with a keypad digit that still types it: no shifted key, and
	// the keypad has no base layout key.
	let one = Key::Character("1".into());
	let keypad = KittyKey {
		place: Place::Numpad,
		base: Some('1'),
		..event(&one, SHIFT, Kind::Press)
	};
	assert_eq!(bytes(ALL_KEYS | ALTERNATE_KEYS, &keypad), "\x1b[57400;2u");
	// The same character on the main keyboard is a layout key.
	let main = KittyKey {
		place: Place::Standard,
		base: Some('2'),
		..keypad
	};
	assert_eq!(bytes(ALL_KEYS | ALTERNATE_KEYS, &main), "\x1b[49::50;2u");
}

#[test]
fn an_unshifted_key_that_is_not_one_character_falls_back_to_lower_case() {
	let capital = Key::Character("Q".into());
	let named = Key::Named(NamedKey::Enter);
	let event = KittyKey {
		unshifted: Some(&named),
		..event(&capital, CTRL, Kind::Press)
	};
	assert_eq!(bytes(DISAMBIGUATE, &event), "\x1b[113;5u");
}

#[test]
fn text_fields_never_end_empty() {
	let flags = ALL_KEYS | ASSOCIATED_TEXT;
	let tab = Key::Named(NamedKey::Tab);
	let with_control = KittyKey {
		text: Some("\t"),
		..event(&tab, NONE, Kind::Press)
	};
	assert_eq!(bytes(flags, &with_control), "\x1b[9u");
	let space = Key::Named(NamedKey::Space);
	let spaced = KittyKey {
		text: Some(" "),
		..event(&space, NONE, Kind::Press)
	};
	assert_eq!(bytes(flags, &spaced), "\x1b[32;;32u");
	let empty = KittyKey {
		text: Some(""),
		..spaced
	};
	assert_eq!(bytes(flags, &empty), "\x1b[32u");
	// Text with a repeat follows the event type.
	let repeat = KittyKey {
		kind: Kind::Repeat,
		..spaced
	};
	assert_eq!(bytes(flags | EVENT_TYPES, &repeat), "\x1b[32;1:2;32u");
}

#[test]
fn enter_tab_and_backspace_release_only_with_all_keys_and_event_types() {
	for key in [NamedKey::Enter, NamedKey::Tab, NamedKey::Backspace] {
		let key = Key::Named(key);
		let release = event(&key, NONE, Kind::Release);
		assert_eq!(encode(ALL_KEYS, &release), Encoded::Nothing, "{key:?}");
		assert_eq!(
			encode(EVENT_TYPES | DISAMBIGUATE, &release),
			Encoded::Nothing,
			"{key:?}"
		);
		assert!(
			bytes(ALL_KEYS | EVENT_TYPES, &release).ends_with(";1:3u"),
			"{key:?}"
		);
	}
}

#[test]
fn hyper_and_meta_releases_clear_their_own_bits() {
	let flags = ALL_KEYS | EVENT_TYPES;
	let hyper = Key::Named(NamedKey::Hyper);
	assert_eq!(
		bytes(flags, &event(&hyper, CTRL, Kind::Release)),
		"\x1b[57445;5:3u"
	);
	assert_eq!(
		bytes(flags, &event(&hyper, CTRL, Kind::Press)),
		"\x1b[57445;21u"
	);
	let meta = KittyKey {
		place: Place::Right,
		..event(&Key::Named(NamedKey::Meta), NONE, Kind::Release)
	};
	assert_eq!(bytes(flags, &meta), "\x1b[57452;1:3u");
}
