//! Keys under the kitty keyboard protocol's flags, checked against the
//! examples and rules of its specification.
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
const ALT: Modifiers = Modifiers { alt: true, ..NONE };
const CTRL_SHIFT: Modifiers = Modifiers {
	ctrl: true,
	shift: true,
	..NONE
};

fn ch(text: &str) -> Key {
	Key::Character(text.into())
}

fn named(key: NamedKey) -> Key {
	Key::Named(key)
}

/// A press of `key` that types `text`, on a US layout.
fn press<'a>(key: &'a Key, mods: Modifiers, text: Option<&'a str>) -> KittyKey<'a> {
	KittyKey {
		key,
		unshifted: None,
		base: None,
		place: Place::Standard,
		mods,
		kind: Kind::Press,
		text,
	}
}

fn bytes(flags: u8, event: &KittyKey) -> String {
	match encode(flags, event) {
		Encoded::Bytes(bytes) => String::from_utf8(bytes).unwrap(),
		other => panic!("expected bytes, got {other:?}"),
	}
}

#[test]
fn disambiguate_sends_escape_and_modified_text_keys_as_csi_u() {
	let escape = named(NamedKey::Escape);
	assert_eq!(bytes(DISAMBIGUATE, &press(&escape, NONE, None)), "\x1b[27u");
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&escape, SHIFT, None)),
		"\x1b[27;2u"
	);
	let c = ch("c");
	assert_eq!(bytes(DISAMBIGUATE, &press(&c, CTRL, None)), "\x1b[99;5u");
	let x = ch("x");
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&x, ALT, Some("x"))),
		"\x1b[120;3u"
	);
	// The code is the unshifted key: Ctrl+Shift+A is 97, not 65.
	let a = ch("A");
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&a, CTRL_SHIFT, None)),
		"\x1b[97;6u"
	);
	let i = ch("I");
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&i, CTRL_SHIFT, None)),
		"\x1b[105;6u"
	);
}

#[test]
fn disambiguate_leaves_plain_and_shifted_text_to_the_legacy_encoder() {
	for (key, mods) in [
		(ch("a"), NONE),
		(ch("A"), SHIFT),
		(named(NamedKey::Space), NONE),
	] {
		assert_eq!(
			encode(DISAMBIGUATE, &press(&key, mods, None)),
			Encoded::Legacy
		);
	}
}

#[test]
fn enter_tab_and_backspace_stay_legacy_unless_modified() {
	for key in [NamedKey::Enter, NamedKey::Tab, NamedKey::Backspace] {
		let key = named(key);
		assert_eq!(
			encode(DISAMBIGUATE, &press(&key, NONE, None)),
			Encoded::Legacy
		);
	}
	let enter = named(NamedKey::Enter);
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&enter, CTRL, None)),
		"\x1b[13;5u"
	);
	let tab = named(NamedKey::Tab);
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&tab, CTRL_SHIFT, None)),
		"\x1b[9;6u"
	);
	assert_eq!(bytes(DISAMBIGUATE, &press(&tab, SHIFT, None)), "\x1b[9;2u");
	let backspace = named(NamedKey::Backspace);
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&backspace, ALT, None)),
		"\x1b[127;3u"
	);
}

#[test]
fn cursor_and_function_key_presses_keep_their_legacy_forms() {
	for key in [
		NamedKey::ArrowUp,
		NamedKey::F1,
		NamedKey::F5,
		NamedKey::Delete,
		NamedKey::Home,
	] {
		let key = named(key);
		for flags in [DISAMBIGUATE, ALL_KEYS, 31] {
			assert_eq!(
				encode(flags, &press(&key, CTRL, None)),
				Encoded::Legacy,
				"{key:?}"
			);
		}
	}
}

#[test]
fn keys_without_a_legacy_form_get_their_private_codes() {
	let cases = [
		(NamedKey::F13, "\x1b[57376u"),
		(NamedKey::F35, "\x1b[57398u"),
		(NamedKey::PrintScreen, "\x1b[57361u"),
		(NamedKey::Pause, "\x1b[57362u"),
		(NamedKey::ContextMenu, "\x1b[57363u"),
		(NamedKey::MediaPlayPause, "\x1b[57430u"),
		(NamedKey::AudioVolumeMute, "\x1b[57440u"),
	];
	for (key, expected) in cases {
		let key = named(key);
		assert_eq!(bytes(DISAMBIGUATE, &press(&key, NONE, None)), expected);
	}
	let f13 = named(NamedKey::F13);
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&f13, ALT, None)),
		"\x1b[57376;3u"
	);
	// Keys the protocol does not name are the legacy encoder's.
	let help = named(NamedKey::Help);
	assert_eq!(encode(31, &press(&help, NONE, None)), Encoded::Legacy);
}

#[test]
fn keypad_keys_get_distinct_codes() {
	let at = |key: &'static Key, mods| KittyKey {
		place: Place::Numpad,
		..press(key, mods, None)
	};
	static ENTER: Key = Key::Named(NamedKey::Enter);
	static LEFT: Key = Key::Named(NamedKey::ArrowLeft);
	static CLEAR: Key = Key::Named(NamedKey::Clear);
	assert_eq!(bytes(DISAMBIGUATE, &at(&ENTER, NONE)), "\x1b[57414u");
	assert_eq!(bytes(DISAMBIGUATE, &at(&LEFT, NONE)), "\x1b[57417u");
	// KP_BEGIN is `CSI E`, its 1 dropped without modifiers.
	assert_eq!(bytes(DISAMBIGUATE, &at(&CLEAR, NONE)), "\x1b[E");
	assert_eq!(bytes(DISAMBIGUATE, &at(&CLEAR, CTRL)), "\x1b[1;5E");
	// Digits type text: legacy unless modified or all keys are reported.
	let seven = ch("7");
	let seven = KittyKey {
		place: Place::Numpad,
		..press(&seven, NONE, Some("7"))
	};
	assert_eq!(encode(DISAMBIGUATE, &seven), Encoded::Legacy);
	assert_eq!(bytes(ALL_KEYS, &seven), "\x1b[57406u");
	let plus = ch("+");
	let plus = KittyKey {
		place: Place::Numpad,
		..press(&plus, CTRL, None)
	};
	assert_eq!(bytes(DISAMBIGUATE, &plus), "\x1b[57413;5u");
}

#[test]
fn releases_need_the_event_types_flag() {
	let c = ch("c");
	let release = KittyKey {
		kind: Kind::Release,
		..press(&c, CTRL, None)
	};
	assert_eq!(encode(DISAMBIGUATE, &release), Encoded::Nothing);
	assert_eq!(bytes(DISAMBIGUATE | EVENT_TYPES, &release), "\x1b[99;5:3u");
	let up = named(NamedKey::ArrowUp);
	let release = KittyKey {
		kind: Kind::Release,
		..press(&up, NONE, None)
	};
	assert_eq!(encode(DISAMBIGUATE, &release), Encoded::Nothing);
	assert_eq!(bytes(DISAMBIGUATE | EVENT_TYPES, &release), "\x1b[1;1:3A");
	let f5 = named(NamedKey::F5);
	let release = KittyKey {
		kind: Kind::Release,
		..press(&f5, SHIFT, None)
	};
	assert_eq!(bytes(EVENT_TYPES, &release), "\x1b[15;2:3~");
}

#[test]
fn repeats_are_presses_unless_event_types_are_reported() {
	let a = ch("a");
	let repeat = KittyKey {
		kind: Kind::Repeat,
		..press(&a, ALT, None)
	};
	assert_eq!(bytes(DISAMBIGUATE, &repeat), "\x1b[97;3u");
	assert_eq!(bytes(DISAMBIGUATE | EVENT_TYPES, &repeat), "\x1b[97;3:2u");
	let up = named(NamedKey::ArrowUp);
	let repeat = KittyKey {
		kind: Kind::Repeat,
		..press(&up, NONE, None)
	};
	assert_eq!(encode(DISAMBIGUATE, &repeat), Encoded::Legacy);
	assert_eq!(bytes(DISAMBIGUATE | EVENT_TYPES, &repeat), "\x1b[1;1:2A");
}

#[test]
fn legacy_keys_send_no_releases_even_with_event_types() {
	let flags = DISAMBIGUATE | EVENT_TYPES;
	for (key, mods) in [
		(ch("a"), NONE),
		(ch("A"), SHIFT),
		(named(NamedKey::Enter), NONE),
		(named(NamedKey::Tab), NONE),
		(named(NamedKey::Backspace), NONE),
	] {
		let release = KittyKey {
			kind: Kind::Release,
			..press(&key, mods, None)
		};
		assert_eq!(encode(flags, &release), Encoded::Nothing, "{key:?}");
		let repeat = KittyKey {
			kind: Kind::Repeat,
			..release
		};
		assert_eq!(encode(flags, &repeat), Encoded::Legacy, "{key:?}");
	}
	// Modified Enter is an escape code, but still sends no release.
	let enter = named(NamedKey::Enter);
	let release = KittyKey {
		kind: Kind::Release,
		..press(&enter, CTRL, None)
	};
	assert_eq!(encode(flags, &release), Encoded::Nothing);
	assert_eq!(bytes(flags | ALL_KEYS, &release), "\x1b[13;5:3u");
}

#[test]
fn all_keys_reports_text_keys_and_enter_as_escape_codes() {
	let a = ch("a");
	assert_eq!(bytes(ALL_KEYS, &press(&a, NONE, Some("a"))), "\x1b[97u");
	let shifted = ch("A");
	assert_eq!(
		bytes(ALL_KEYS, &press(&shifted, SHIFT, Some("A"))),
		"\x1b[97;2u"
	);
	let enter = named(NamedKey::Enter);
	assert_eq!(bytes(ALL_KEYS, &press(&enter, NONE, None)), "\x1b[13u");
	let space = named(NamedKey::Space);
	assert_eq!(bytes(ALL_KEYS, &press(&space, NONE, Some(" "))), "\x1b[32u");
	let escape = named(NamedKey::Escape);
	assert_eq!(
		bytes(ALL_KEYS, &press(&escape, NONE, None)),
		"\x1b[27u",
		"implies flag 1"
	);
	let release = KittyKey {
		kind: Kind::Release,
		..press(&a, NONE, Some("a"))
	};
	assert_eq!(bytes(ALL_KEYS | EVENT_TYPES, &release), "\x1b[97;1:3u");
}

#[test]
fn modifier_keys_are_reported_only_with_all_keys() {
	let shift = named(NamedKey::Shift);
	let left = press(&shift, SHIFT, None);
	assert_eq!(encode(DISAMBIGUATE, &left), Encoded::Legacy);
	assert_eq!(bytes(ALL_KEYS, &left), "\x1b[57441;2u");
	let right = KittyKey {
		place: Place::Right,
		..left
	};
	assert_eq!(bytes(ALL_KEYS, &right), "\x1b[57447;2u");
	for (key, left, right) in [
		(NamedKey::Control, 57442, 57448),
		(NamedKey::Alt, 57443, 57449),
		(NamedKey::Super, 57444, 57450),
		(NamedKey::Hyper, 57445, 57451),
		(NamedKey::Meta, 57446, 57452),
	] {
		let key = named(key);
		let event = KittyKey {
			place: Place::Left,
			..press(&key, NONE, None)
		};
		assert!(bytes(ALL_KEYS, &event).starts_with(&format!("\x1b[{left};")));
		let event = KittyKey {
			place: Place::Right,
			..event
		};
		assert!(bytes(ALL_KEYS, &event).starts_with(&format!("\x1b[{right};")));
	}
	for (key, code) in [
		(NamedKey::CapsLock, "\x1b[57358u"),
		(NamedKey::ScrollLock, "\x1b[57359u"),
		(NamedKey::NumLock, "\x1b[57360u"),
		(NamedKey::AltGraph, "\x1b[57453u"),
	] {
		let key = named(key);
		assert_eq!(
			encode(DISAMBIGUATE, &press(&key, NONE, None)),
			Encoded::Legacy
		);
		assert_eq!(bytes(ALL_KEYS, &press(&key, NONE, None)), code);
	}
}

#[test]
fn a_modifier_keys_own_bit_is_the_state_after_its_event() {
	// The window may report the modifiers before or after the key event:
	// pressing sets the key's own bit, releasing clears it, either way.
	let ctrl = named(NamedKey::Control);
	for held in [NONE, CTRL] {
		let down = press(&ctrl, held, None);
		assert_eq!(bytes(ALL_KEYS, &down), "\x1b[57442;5u");
		let up = KittyKey {
			kind: Kind::Release,
			..down
		};
		assert_eq!(bytes(ALL_KEYS | EVENT_TYPES, &up), "\x1b[57442;1:3u");
	}
	// Other modifiers held stay reported.
	let up = KittyKey {
		kind: Kind::Release,
		..press(&ctrl, CTRL_SHIFT, None)
	};
	assert_eq!(bytes(ALL_KEYS | EVENT_TYPES, &up), "\x1b[57442;2:3u");
	let meta = named(NamedKey::Meta);
	assert_eq!(bytes(ALL_KEYS, &press(&meta, NONE, None)), "\x1b[57446;33u");
	let hyper = named(NamedKey::Hyper);
	assert_eq!(bytes(ALL_KEYS, &press(&hyper, ALT, None)), "\x1b[57445;19u");
}

#[test]
fn associated_text_follows_the_modifiers() {
	let flags = ALL_KEYS | ASSOCIATED_TEXT;
	let shifted = ch("A");
	assert_eq!(
		bytes(flags, &press(&shifted, SHIFT, Some("A"))),
		"\x1b[97;2;65u"
	);
	let a = ch("a");
	assert_eq!(bytes(flags, &press(&a, NONE, Some("a"))), "\x1b[97;;97u");
	// Several code points are joined with colons.
	let e = ch("é");
	assert_eq!(
		bytes(flags, &press(&e, NONE, Some("e\u{301}"))),
		"\x1b[233;;101:769u"
	);
	// Control characters are never text.
	let c = ch("c");
	assert_eq!(bytes(flags, &press(&c, CTRL, Some("\x03"))), "\x1b[99;5u");
	// Releases carry no text.
	let release = KittyKey {
		kind: Kind::Release,
		..press(&a, NONE, Some("a"))
	};
	assert_eq!(bytes(flags | EVENT_TYPES, &release), "\x1b[97;1:3u");
}

#[test]
fn associated_text_needs_all_keys() {
	let c = ch("c");
	let event = press(&c, ALT, Some("c"));
	assert_eq!(bytes(DISAMBIGUATE | ASSOCIATED_TEXT, &event), "\x1b[99;3u");
	assert_eq!(
		encode(ASSOCIATED_TEXT, &press(&c, NONE, Some("c"))),
		Encoded::Legacy
	);
}

#[test]
fn alternate_keys_add_the_shifted_and_base_layout_keys() {
	let flags = DISAMBIGUATE | ALTERNATE_KEYS;
	let shifted = ch("A");
	assert_eq!(
		bytes(flags, &press(&shifted, CTRL_SHIFT, None)),
		"\x1b[97:65;6u"
	);
	// Shift+1 types `!`: the unshifted key in the layout is the code.
	let bang = ch("!");
	let unshifted = ch("1");
	let event = KittyKey {
		unshifted: Some(&unshifted),
		..press(&bang, CTRL_SHIFT, None)
	};
	assert_eq!(bytes(flags, &event), "\x1b[49:33;6u");
	// A Cyrillic layout: Ctrl+С on the key a US layout calls c.
	let es = ch("с");
	let event = KittyKey {
		base: Some('c'),
		..press(&es, CTRL, None)
	};
	assert_eq!(bytes(flags, &event), "\x1b[1089::99;5u");
	let big_es = ch("С");
	let small_es = ch("с");
	let event = KittyKey {
		unshifted: Some(&small_es),
		base: Some('c'),
		..press(&big_es, CTRL_SHIFT, None)
	};
	assert_eq!(bytes(flags, &event), "\x1b[1089:1057:99;6u");
	// Nothing to add when both match the code.
	let a = ch("a");
	let event = KittyKey {
		base: Some('a'),
		..press(&a, CTRL, None)
	};
	assert_eq!(bytes(flags, &event), "\x1b[97;5u");
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&shifted, CTRL_SHIFT, None)),
		"\x1b[97;6u"
	);
}

#[test]
fn alternate_keys_are_only_for_keys_that_type_text() {
	let flags = DISAMBIGUATE | ALTERNATE_KEYS;
	let escape = named(NamedKey::Escape);
	let event = KittyKey {
		base: Some('x'),
		..press(&escape, SHIFT, None)
	};
	assert_eq!(bytes(flags, &event), "\x1b[27;2u");
}

#[test]
fn every_flag_together() {
	let shifted = ch("A");
	let event = KittyKey {
		kind: Kind::Repeat,
		base: Some('a'),
		..press(&shifted, SHIFT, Some("A"))
	};
	assert_eq!(bytes(31, &event), "\x1b[97:65;2:2;65u");
}

#[test]
fn keys_that_are_not_one_character_go_to_the_legacy_encoder() {
	let dead = Key::Dead(Some('`'));
	assert_eq!(encode(31, &press(&dead, NONE, None)), Encoded::Legacy);
	let composed = ch("ab");
	assert_eq!(encode(31, &press(&composed, CTRL, None)), Encoded::Legacy);
	let release = KittyKey {
		kind: Kind::Release,
		..press(&composed, CTRL, None)
	};
	assert_eq!(encode(31, &release), Encoded::Nothing);
}

#[test]
fn a_letter_without_a_single_lower_case_keeps_its_own_code() {
	// İ lower-cases to two code points; the key keeps its own.
	let dotted = ch("İ");
	assert_eq!(
		bytes(DISAMBIGUATE, &press(&dotted, CTRL, None)),
		"\x1b[304;5u"
	);
}

#[test]
fn caps_lock_capitals_have_no_shifted_key() {
	// With Caps Lock on, `a` types `A` without Shift: the shifted key is
	// reported only when Shift is held.
	let capital = ch("A");
	let event = press(&capital, CTRL, Some("A"));
	assert_eq!(bytes(DISAMBIGUATE | ALTERNATE_KEYS, &event), "\x1b[97;5u");
	let event = KittyKey {
		unshifted: Some(&capital),
		..event
	};
	assert_eq!(bytes(ALL_KEYS | ALTERNATE_KEYS, &event), "\x1b[65;5u");
}

#[test]
fn without_flags_every_press_is_legacy_and_every_release_silent() {
	let keys = [
		ch("a"),
		ch("A"),
		named(NamedKey::Escape),
		named(NamedKey::Enter),
		named(NamedKey::ArrowUp),
		named(NamedKey::F13),
		named(NamedKey::Shift),
		named(NamedKey::CapsLock),
		named(NamedKey::Space),
	];
	for key in &keys {
		for mods in [NONE, SHIFT, CTRL, ALT, CTRL_SHIFT] {
			for place in [Place::Standard, Place::Left, Place::Right, Place::Numpad] {
				let event = KittyKey {
					place,
					..press(key, mods, Some("a"))
				};
				assert_eq!(encode(0, &event), Encoded::Legacy, "{key:?} {mods:?}");
				let repeat = KittyKey {
					kind: Kind::Repeat,
					..event
				};
				assert_eq!(encode(0, &repeat), Encoded::Legacy, "{key:?} {mods:?}");
				let release = KittyKey {
					kind: Kind::Release,
					..event
				};
				assert_eq!(encode(0, &release), Encoded::Nothing, "{key:?} {mods:?}");
			}
		}
	}
}
