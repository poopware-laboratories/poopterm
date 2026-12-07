//! Keys in VT52 mode: arrows send `ESC A`–`D` and PF1–PF4 (F1–F4) send
//! `ESC P`–`S`, whatever DECCKM says, with no modifier forms; the
//! application keypad sends `ESC ? x`. Other keys are unchanged.
use super::{
	keypad::encode_keypad,
	keys::{KeyModes, Modifiers, encode_key},
};
use winit::keyboard::{Key, NamedKey};

fn vt52() -> KeyModes {
	KeyModes {
		vt52: true,
		..KeyModes::default()
	}
}

const NONE: Modifiers = Modifiers {
	ctrl: false,
	shift: false,
	alt: false,
	super_key: false,
};

fn named(key: NamedKey, mods: Modifiers, modes: KeyModes) -> Vec<u8> {
	encode_key(&Key::Named(key), mods, modes).unwrap()
}

#[test]
fn arrows_send_the_vt52_cursor_escapes() {
	for (key, sent) in [
		(NamedKey::ArrowUp, b"\x1bA"),
		(NamedKey::ArrowDown, b"\x1bB"),
		(NamedKey::ArrowRight, b"\x1bC"),
		(NamedKey::ArrowLeft, b"\x1bD"),
	] {
		assert_eq!(named(key, NONE, vt52()), sent, "{key:?}");
		let cursor = KeyModes {
			application_cursor: true,
			..vt52()
		};
		assert_eq!(named(key, NONE, cursor), sent, "{key:?} with DECCKM");
	}
}

#[test]
fn f1_to_f4_are_the_pf_keys() {
	for (key, sent) in [
		(NamedKey::F1, b"\x1bP"),
		(NamedKey::F2, b"\x1bQ"),
		(NamedKey::F3, b"\x1bR"),
		(NamedKey::F4, b"\x1bS"),
	] {
		assert_eq!(named(key, NONE, vt52()), sent, "{key:?}");
	}
}

#[test]
fn modifiers_do_not_change_the_vt52_escapes() {
	let ctrl_shift = Modifiers {
		ctrl: true,
		shift: true,
		..NONE
	};
	assert_eq!(named(NamedKey::ArrowUp, ctrl_shift, vt52()), b"\x1bA");
	assert_eq!(named(NamedKey::F2, ctrl_shift, vt52()), b"\x1bQ");
}

#[test]
fn ansi_mode_keeps_its_forms() {
	let ansi = KeyModes {
		vt52: false,
		..vt52()
	};
	assert_eq!(named(NamedKey::ArrowUp, NONE, ansi), b"\x1b[A");
	assert_eq!(named(NamedKey::F1, NONE, ansi), b"\x1bOP");
}

#[test]
fn other_keys_are_unchanged() {
	let ansi = KeyModes {
		vt52: false,
		..vt52()
	};
	for key in [
		NamedKey::Enter,
		NamedKey::Backspace,
		NamedKey::Tab,
		NamedKey::Escape,
		NamedKey::F5,
		NamedKey::Delete,
	] {
		assert_eq!(
			encode_key(&Key::Named(key), NONE, vt52()),
			encode_key(&Key::Named(key), NONE, ansi),
			"{key:?}"
		);
	}
	let a = Key::Character("a".into());
	assert_eq!(encode_key(&a, NONE, vt52()).unwrap(), b"a");
}

#[test]
fn the_application_keypad_sends_esc_question_mark() {
	let mut keypad = KeyModes {
		application_keypad: true,
		..vt52()
	};
	// With NumLock honored the keypad types its labels in either mode.
	keypad.keyboard.numlock = false;
	let digit = |text: &str| encode_keypad(&Key::Character(text.into()), NONE, keypad).unwrap();
	for (text, sent) in [
		("0", b"\x1b?p"),
		("5", b"\x1b?u"),
		("9", b"\x1b?y"),
		("-", b"\x1b?m"),
		(",", b"\x1b?l"),
		(".", b"\x1b?n"),
	] {
		assert_eq!(digit(text), sent, "{text}");
	}
	let enter = encode_keypad(&Key::Named(NamedKey::Enter), NONE, keypad).unwrap();
	assert_eq!(enter, b"\x1b?M");
	let shift = Modifiers {
		shift: true,
		..NONE
	};
	assert_eq!(
		encode_keypad(&Key::Character("1".into()), shift, keypad).unwrap(),
		b"\x1b?q",
		"no modifier forms"
	);
}

#[test]
fn the_numeric_keypad_types_its_labels() {
	assert_eq!(
		encode_keypad(&Key::Character("5".into()), NONE, vt52()),
		None
	);
}
