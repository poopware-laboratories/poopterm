//! Every key path together: the kitty keyboard encoder, and the keypad and
//! legacy encoders it leaves keys to, under the modes a program set.
use super::keys::{KeyModes, Modifiers};
use super::kitty_key_codes::Place;
use super::kitty_keys::{
	ALL_KEYS, ALTERNATE_KEYS, ASSOCIATED_TEXT, DISAMBIGUATE, EVENT_TYPES, Kind, KittyKey, key_bytes,
};
use super::modify::OTHER_KEYS;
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

fn ch(text: &str) -> Key {
	Key::Character(text.into())
}

fn named(key: NamedKey) -> Key {
	Key::Named(key)
}

fn event<'a>(key: &'a Key, mods: Modifiers) -> KittyKey<'a> {
	KittyKey {
		key,
		unshifted: None,
		base: None,
		place: Place::Standard,
		mods,
		kind: Kind::Press,
		text: None,
	}
}

/// What `key` with `mods` sends under `flags` and `modes`, as text.
fn sent(flags: u8, key: &KittyKey, modes: KeyModes) -> Option<String> {
	key_bytes(flags, key, modes).map(|bytes| String::from_utf8(bytes).unwrap())
}

fn plain(flags: u8, key: &Key, mods: Modifiers) -> Option<String> {
	sent(flags, &event(key, mods), KeyModes::default())
}

#[test]
fn without_flags_keys_send_what_they_always_did() {
	assert_eq!(plain(0, &ch("a"), NONE).as_deref(), Some("a"));
	assert_eq!(plain(0, &ch("c"), CTRL).as_deref(), Some("\x03"));
	assert_eq!(plain(0, &ch("a"), ALT).as_deref(), Some("\x1ba"));
	assert_eq!(
		plain(0, &named(NamedKey::Escape), NONE).as_deref(),
		Some("\x1b")
	);
	assert_eq!(
		plain(0, &named(NamedKey::Space), CTRL).as_deref(),
		Some("\0")
	);
	assert_eq!(
		plain(0, &named(NamedKey::ArrowUp), CTRL).as_deref(),
		Some("\x1b[1;5A")
	);
	assert_eq!(
		plain(0, &named(NamedKey::F3), NONE).as_deref(),
		Some("\x1bOR")
	);
	let a = ch("a");
	let release = KittyKey {
		kind: Kind::Release,
		..event(&a, NONE)
	};
	assert_eq!(
		sent(0, &release, KeyModes::default()),
		None,
		"releases send nothing"
	);
}

#[test]
fn disambiguation_replaces_the_ambiguous_legacy_bytes() {
	let f = DISAMBIGUATE;
	assert_eq!(plain(f, &ch("a"), NONE).as_deref(), Some("a"));
	assert_eq!(plain(f, &ch("c"), CTRL).as_deref(), Some("\x1b[99;5u"));
	assert_eq!(
		plain(f, &ch("a"), ALT).as_deref(),
		Some("\x1b[97;3u"),
		"no ESC prefix"
	);
	assert_eq!(
		plain(f, &named(NamedKey::Escape), NONE).as_deref(),
		Some("\x1b[27u")
	);
	assert_eq!(
		plain(f, &named(NamedKey::Space), CTRL).as_deref(),
		Some("\x1b[32;5u")
	);
	assert_eq!(
		plain(f, &named(NamedKey::Enter), NONE).as_deref(),
		Some("\r")
	);
	assert_eq!(plain(f, &named(NamedKey::Tab), NONE).as_deref(), Some("\t"));
	assert_eq!(
		plain(f, &named(NamedKey::Backspace), NONE).as_deref(),
		Some("\x7f")
	);
}

#[test]
fn modified_f3_is_never_read_as_a_cursor_position_report() {
	// `CSI 1 ; 5 R` is also what a cursor position report looks like.
	let f3 = named(NamedKey::F3);
	assert_eq!(
		plain(DISAMBIGUATE, &f3, CTRL).as_deref(),
		Some("\x1b[13;5~")
	);
	assert_eq!(
		plain(DISAMBIGUATE, &f3, SHIFT).as_deref(),
		Some("\x1b[13;2~")
	);
	assert_eq!(plain(DISAMBIGUATE, &f3, NONE).as_deref(), Some("\x1bOR"));
	let release = KittyKey {
		kind: Kind::Release,
		..event(&f3, NONE)
	};
	let modes = KeyModes::default();
	assert_eq!(
		sent(EVENT_TYPES, &release, modes).as_deref(),
		Some("\x1b[13;1:3~")
	);
	// Other F1–F4 keep their letters, which no report uses.
	assert_eq!(
		plain(DISAMBIGUATE, &named(NamedKey::F1), CTRL).as_deref(),
		Some("\x1b[1;5P")
	);
	assert_eq!(
		plain(DISAMBIGUATE, &named(NamedKey::F4), ALT).as_deref(),
		Some("\x1b[1;3S")
	);
}

#[test]
fn cursor_key_mode_still_applies_to_unmodified_arrows() {
	let modes = KeyModes {
		application_cursor: true,
		..KeyModes::default()
	};
	let up = named(NamedKey::ArrowUp);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&up, NONE), modes).as_deref(),
		Some("\x1bOA")
	);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&up, CTRL), modes).as_deref(),
		Some("\x1b[1;5A")
	);
	let release = KittyKey {
		kind: Kind::Release,
		..event(&up, NONE)
	};
	assert_eq!(
		sent(DISAMBIGUATE | EVENT_TYPES, &release, modes).as_deref(),
		Some("\x1b[1;1:3A"),
		"events beyond a press need the CSI form"
	);
}

#[test]
fn the_keypad_follows_its_modes_until_the_flags_take_it() {
	let modes = KeyModes {
		application_keypad: true,
		keyboard: super::keyboard_modes::KeyboardModes {
			numlock: false,
			..Default::default()
		},
		..KeyModes::default()
	};
	let one = ch("1");
	let on_keypad = |key| KittyKey {
		place: Place::Numpad,
		..event(key, NONE)
	};
	assert_eq!(sent(0, &on_keypad(&one), modes).as_deref(), Some("\x1bOq"));
	assert_eq!(
		sent(DISAMBIGUATE, &on_keypad(&one), modes).as_deref(),
		Some("\x1bOq")
	);
	assert_eq!(
		sent(ALL_KEYS, &on_keypad(&one), modes).as_deref(),
		Some("\x1b[57400u")
	);
	// Keypad keys that type no text get their own codes once disambiguated.
	let enter = named(NamedKey::Enter);
	assert_eq!(
		sent(0, &on_keypad(&enter), modes).as_deref(),
		Some("\x1bOM")
	);
	assert_eq!(
		sent(DISAMBIGUATE, &on_keypad(&enter), modes).as_deref(),
		Some("\x1b[57414u")
	);
	let up = named(NamedKey::ArrowUp);
	assert_eq!(
		sent(DISAMBIGUATE, &on_keypad(&up), modes).as_deref(),
		Some("\x1b[57419u")
	);
}

#[test]
fn enter_keeps_newline_mode_and_backspace_backarrow_mode_while_legacy() {
	let newline = KeyModes {
		newline: true,
		..KeyModes::default()
	};
	let enter = named(NamedKey::Enter);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&enter, NONE), newline).as_deref(),
		Some("\r\n")
	);
	assert_eq!(
		sent(ALL_KEYS, &event(&enter, NONE), newline).as_deref(),
		Some("\x1b[13u")
	);
	let backarrow = KeyModes {
		keyboard: super::keyboard_modes::KeyboardModes {
			backarrow_bs: true,
			..Default::default()
		},
		..KeyModes::default()
	};
	let backspace = named(NamedKey::Backspace);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&backspace, NONE), backarrow).as_deref(),
		Some("\x08")
	);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&backspace, ALT), backarrow).as_deref(),
		Some("\x1b[127;3u")
	);
}

#[test]
fn delete_sends_its_escape_code_once_disambiguated() {
	let modes = KeyModes {
		keyboard: super::keyboard_modes::KeyboardModes {
			delete_is_del: true,
			..Default::default()
		},
		..KeyModes::default()
	};
	let delete = named(NamedKey::Delete);
	assert_eq!(
		sent(0, &event(&delete, NONE), modes).as_deref(),
		Some("\x7f")
	);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&delete, NONE), modes).as_deref(),
		Some("\x1b[3~")
	);
	assert_eq!(
		sent(ALL_KEYS, &event(&delete, NONE), modes).as_deref(),
		Some("\x1b[3~")
	);
}

#[test]
fn the_legacy_encoder_follows_the_flags_not_a_stale_mode() {
	// The app's own disambiguation switch may lag; the flags decide.
	let stale = KeyModes {
		kitty: true,
		..KeyModes::default()
	};
	assert_eq!(
		sent(0, &event(&ch("a"), ALT), stale).as_deref(),
		Some("\x1ba")
	);
	let unset = KeyModes::default();
	let up = named(NamedKey::ArrowUp);
	assert_eq!(
		sent(ALL_KEYS, &event(&up, CTRL), unset).as_deref(),
		Some("\x1b[1;5A")
	);
}

#[test]
fn modify_other_keys_gives_way_to_the_protocol() {
	let mut modes = KeyModes::default();
	modes.options.modify[OTHER_KEYS] = 2;
	let c = ch("c");
	let legacy = sent(0, &event(&c, CTRL), modes).unwrap();
	assert_ne!(
		legacy, "\x1b[99;5u",
		"xterm's own form without the protocol"
	);
	assert_eq!(
		sent(DISAMBIGUATE, &event(&c, CTRL), modes).as_deref(),
		Some("\x1b[99;5u")
	);
}

#[test]
fn vt52_mode_turns_the_protocol_off() {
	let vt52 = KeyModes {
		vt52: true,
		..KeyModes::default()
	};
	let up = named(NamedKey::ArrowUp);
	assert_eq!(sent(31, &event(&up, NONE), vt52).as_deref(), Some("\x1bA"));
	assert_eq!(sent(31, &event(&ch("a"), NONE), vt52).as_deref(), Some("a"));
	let escape = named(NamedKey::Escape);
	assert_eq!(
		sent(31, &event(&escape, NONE), vt52).as_deref(),
		Some("\x1b")
	);
	let release = KittyKey {
		kind: Kind::Release,
		..event(&up, NONE)
	};
	assert_eq!(sent(31, &release, vt52), None);
}

#[test]
fn all_keys_with_text_and_events_end_to_end() {
	let flags = ALL_KEYS | ASSOCIATED_TEXT | EVENT_TYPES | ALTERNATE_KEYS;
	let modes = KeyModes::default();
	let shifted = ch("A");
	let press = KittyKey {
		text: Some("A"),
		base: Some('a'),
		..event(&shifted, SHIFT)
	};
	assert_eq!(
		sent(flags, &press, modes).as_deref(),
		Some("\x1b[97:65;2;65u")
	);
	let repeat = KittyKey {
		kind: Kind::Repeat,
		..press
	};
	assert_eq!(
		sent(flags, &repeat, modes).as_deref(),
		Some("\x1b[97:65;2:2;65u")
	);
	let release = KittyKey {
		kind: Kind::Release,
		..press
	};
	assert_eq!(
		sent(flags, &release, modes).as_deref(),
		Some("\x1b[97:65;2:3u")
	);
	let shift = named(NamedKey::Shift);
	let down = KittyKey {
		place: Place::Left,
		..event(&shift, NONE)
	};
	assert_eq!(sent(flags, &down, modes).as_deref(), Some("\x1b[57441;2u"));
}

#[test]
fn only_releases_wait_for_event_types() {
	let modes = KeyModes::default();
	let a = ch("a");
	let release = KittyKey {
		kind: Kind::Release,
		..event(&a, CTRL)
	};
	assert_eq!(sent(DISAMBIGUATE, &release, modes), None);
	assert_eq!(sent(ALL_KEYS, &release, modes), None);
	assert_eq!(
		sent(ALL_KEYS | EVENT_TYPES, &release, modes).as_deref(),
		Some("\x1b[97;5:3u")
	);
}
