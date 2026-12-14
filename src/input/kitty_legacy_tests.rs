//! The legacy encoding the kitty keyboard protocol's specification lays
//! down as its baseline ("Legacy key event encoding"), checked against our
//! encoders with no flags set, and what disambiguation changes in it.
use super::keys::{KeyModes, Modifiers};
use super::kitty_key_codes::Place;
use super::kitty_keys::{DISAMBIGUATE, Kind, KittyKey, key_bytes};
use winit::keyboard::{Key, NamedKey};

const NONE: Modifiers = Modifiers {
	ctrl: false,
	shift: false,
	alt: false,
	super_key: false,
};
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
const ALT: Modifiers = Modifiers { alt: true, ..NONE };
const SHIFT: Modifiers = Modifiers {
	shift: true,
	..NONE
};
const CTRL_SHIFT: Modifiers = Modifiers {
	shift: true,
	..CTRL
};
const ALT_SHIFT: Modifiers = Modifiers { shift: true, ..ALT };
const CTRL_ALT: Modifiers = Modifiers { alt: true, ..CTRL };

fn sent(flags: u8, key: &Key, mods: Modifiers) -> Vec<u8> {
	let event = KittyKey {
		key,
		unshifted: None,
		base: None,
		place: Place::Standard,
		mods,
		kind: Kind::Press,
		text: None,
	};
	key_bytes(flags, &event, KeyModes::default()).unwrap_or_default()
}

#[test]
fn the_c0_keys_send_the_specifications_legacy_bytes() {
	// Columns: none, ctrl, alt, shift, ctrl+shift, alt+shift, ctrl+alt.
	let mods = [NONE, CTRL, ALT, SHIFT, CTRL_SHIFT, ALT_SHIFT, CTRL_ALT];
	let table: [(NamedKey, [&[u8]; 7]); 4] = [
		(
			NamedKey::Enter,
			[b"\r", b"\r", b"\x1b\r", b"\r", b"\r", b"\x1b\r", b"\x1b\r"],
		),
		(
			NamedKey::Escape,
			[
				b"\x1b",
				b"\x1b",
				b"\x1b\x1b",
				b"\x1b",
				b"\x1b",
				b"\x1b\x1b",
				b"\x1b\x1b",
			],
		),
		(
			NamedKey::Tab,
			[
				b"\t",
				b"\t",
				b"\x1b\t",
				b"\x1b[Z",
				b"\x1b[Z",
				b"\x1b\x1b[Z",
				b"\x1b\t",
			],
		),
		(
			NamedKey::Space,
			[b" ", b"\0", b"\x1b ", b" ", b"\0", b"\x1b ", b"\x1b\0"],
		),
	];
	for (key, row) in table {
		for (mods, expected) in mods.iter().zip(row) {
			// Alt+Tab (with or without Shift) is the system's on Windows:
			// nothing is sent there.
			let expected: Vec<u8> = if cfg!(windows) && key == NamedKey::Tab && mods.alt {
				Vec::new()
			} else {
				expected.to_vec()
			};
			assert_eq!(
				sent(0, &Key::Named(key), *mods),
				expected,
				"{key:?} with {mods:?}"
			);
		}
	}
}

#[test]
fn backspace_sends_del_and_alt_prefixes_escape() {
	// The specification lists Ctrl+Backspace as BS, but notes terminals
	// swap the two; ours follows xterm, which DECBKM controls instead.
	let backspace = Key::Named(NamedKey::Backspace);
	assert_eq!(sent(0, &backspace, NONE), b"\x7f");
	assert_eq!(sent(0, &backspace, SHIFT), b"\x7f");
	assert_eq!(sent(0, &backspace, ALT), b"\x1b\x7f");
	assert_eq!(sent(0, &backspace, ALT_SHIFT), b"\x1b\x7f");
}

#[test]
fn ctrl_maps_text_keys_as_the_specifications_table_says() {
	let table = [
		("a", 1),
		("m", 13),
		("z", 26),
		(" ", 0),
		("[", 27),
		("\\", 28),
		("]", 29),
		("^", 30),
		("_", 31),
		("@", 0),
		("2", 0),
		("3", 27),
		("4", 28),
		("5", 29),
		("6", 30),
		("7", 31),
		("/", 31),
	];
	for (text, byte) in table {
		let key = Key::Character(text.into());
		assert_eq!(sent(0, &key, CTRL), [byte], "ctrl+{text}");
		// Disambiguated, each is its own CSI u with the key's code point.
		let code = text.chars().next().unwrap() as u32;
		let expected = format!("\x1b[{code};5u").into_bytes();
		assert_eq!(sent(DISAMBIGUATE, &key, CTRL), expected, "ctrl+{text}");
	}
}

#[test]
fn ctrl_i_and_ctrl_m_are_tab_and_enter_only_without_the_protocol() {
	// The ambiguity the protocol exists to remove.
	let i = Key::Character("i".into());
	assert_eq!(sent(0, &i, CTRL), sent(0, &Key::Named(NamedKey::Tab), NONE));
	assert_eq!(sent(DISAMBIGUATE, &i, CTRL), b"\x1b[105;5u");
	assert_eq!(sent(DISAMBIGUATE, &Key::Named(NamedKey::Tab), NONE), b"\t");
	let m = Key::Character("m".into());
	assert_eq!(
		sent(0, &m, CTRL),
		sent(0, &Key::Named(NamedKey::Enter), NONE)
	);
	assert_eq!(sent(DISAMBIGUATE, &m, CTRL), b"\x1b[109;5u");
	let bracket = Key::Character("[".into());
	assert_eq!(
		sent(0, &bracket, CTRL),
		sent(0, &Key::Named(NamedKey::Escape), NONE)
	);
	assert_eq!(sent(DISAMBIGUATE, &bracket, CTRL), b"\x1b[91;5u");
}

#[test]
fn alt_with_text_keys_is_escape_then_the_key_until_disambiguated() {
	for text in [
		"a", "z", "0", "9", "`", "-", "=", "[", "]", "\\", ";", "'", ",", ".", "/",
	] {
		let key = Key::Character(text.into());
		let mut legacy = vec![0x1b];
		legacy.extend_from_slice(text.as_bytes());
		assert_eq!(sent(0, &key, ALT), legacy, "alt+{text}");
		let code = text.chars().next().unwrap() as u32;
		assert_eq!(
			sent(DISAMBIGUATE, &key, ALT),
			format!("\x1b[{code};3u").into_bytes(),
			"alt+{text}"
		);
	}
}

#[test]
fn the_c0_keys_under_disambiguation() {
	// Unmodified Enter, Tab and Backspace stay legacy; every modified one,
	// and Escape always, becomes CSI u.
	let cases: [(NamedKey, Modifiers, &[u8]); 12] = [
		(NamedKey::Enter, NONE, b"\r"),
		(NamedKey::Enter, SHIFT, b"\x1b[13;2u"),
		(NamedKey::Enter, ALT, b"\x1b[13;3u"),
		(NamedKey::Enter, CTRL_ALT, b"\x1b[13;7u"),
		(NamedKey::Tab, NONE, b"\t"),
		(NamedKey::Tab, ALT_SHIFT, b"\x1b[9;4u"),
		(NamedKey::Backspace, NONE, b"\x7f"),
		(NamedKey::Backspace, CTRL, b"\x1b[127;5u"),
		(NamedKey::Escape, NONE, b"\x1b[27u"),
		(NamedKey::Escape, CTRL_SHIFT, b"\x1b[27;6u"),
		(NamedKey::Space, NONE, b" "),
		(NamedKey::Space, ALT_SHIFT, b"\x1b[32;4u"),
	];
	for (key, mods, expected) in cases {
		assert_eq!(
			sent(DISAMBIGUATE, &Key::Named(key), mods),
			expected,
			"{key:?} {mods:?}"
		);
	}
}

#[test]
fn super_counts_as_a_modifier_for_text_keys() {
	let sup = Modifiers {
		super_key: true,
		..NONE
	};
	let a = Key::Character("a".into());
	assert_eq!(sent(DISAMBIGUATE, &a, sup), b"\x1b[97;9u");
	let all = Modifiers {
		super_key: true,
		..CTRL_ALT
	};
	assert_eq!(
		sent(DISAMBIGUATE, &a, Modifiers { shift: true, ..all }),
		b"\x1b[97;16u"
	);
}
