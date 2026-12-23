//! DECUDK (`DCS Pc ; Pl | Ky/St ; … ST`) and its DECDSR status.

use crate::{
	input::keys::Modifiers,
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};
use winit::keyboard::{Key, NamedKey};

fn terminal() -> Term {
	Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &[u8]) {
	Parser::new().advance(term, bytes);
}

fn shifted() -> Modifiers {
	Modifiers {
		shift: true,
		..Modifiers::default()
	}
}

#[test]
fn shifted_function_keys_send_their_definition() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/414243;21/6869\x1b\\");
	if t.user_key(&Key::Named(NamedKey::F6), shifted()).as_deref() != Some(&b"ABC"[..]) {
		return Err("F6 was defined as ABC");
	}
	if t.user_key(&Key::Named(NamedKey::F10), shifted()).as_deref() != Some(&b"hi"[..]) {
		return Err("F10 was defined as hi");
	}
	// Unshifted and modified keys keep their normal encodings.
	if t
		.user_key(&Key::Named(NamedKey::F6), Modifiers::default())
		.is_some()
	{
		return Err("only shifted keys are programmed");
	}
	let ctrl = Modifiers {
		ctrl: true,
		..shifted()
	};
	if t.user_key(&Key::Named(NamedKey::F6), ctrl).is_some() {
		return Err("a key with ctrl is not the shifted key");
	}
	Ok(())
}

#[test]
fn loading_without_clearing_keeps_other_keys_directly() -> Result<(), &'static str> {
	let mut t = terminal();
	t.apply_user_keys(false, b"17/41");
	t.apply_user_keys(false, b"18/42");
	if t.user_keys[17].is_none() || t.user_keys[18].is_none() {
		return Err("the second load keeps the first");
	}
	Ok(())
}

#[test]
fn clearing_all_replaces_the_table_and_locking_is_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\");
	if t.user_keys[17].is_none() {
		return Err("the first definition did not load");
	}
	feed(&mut t, b"\x1bP1;1|18/42\x1b\\");
	if t.user_keys[17].is_none() {
		return Err("a second definition without clearing keeps the first");
	}
	if t.user_keys[18].as_deref() != Some(&b"B"[..]) {
		return Err("the new definition is kept");
	}
	feed(&mut t, b"\x1bP0;1|21/43\x1b\\");
	if t.user_keys.iter().flatten().count() != 1 || t.user_keys[21].is_none() {
		return Err("clear-all empties the other keys");
	}
	Ok(())
}

#[test]
fn malformed_definitions_are_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/4;18/zz;99/41;16/41\x1b\\");
	if t.user_keys.iter().flatten().count() != 0 {
		return Err("odd hex, non-hex, and out-of-range keys are dropped");
	}
	Ok(())
}

#[test]
fn the_status_report_says_unlocked() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b[?25n");
	if std::mem::take(&mut t.responses) != [b"\x1b[?20n".to_vec()] {
		return Err("xterm reports UDKs as always unlocked");
	}
	Ok(())
}

#[test]
fn a_hard_reset_clears_the_table() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\\x1bc");
	if t.user_keys.iter().any(Option::is_some) {
		return Err("RIS clears the definitions");
	}
	Ok(())
}

/// The key numbers and named keys DECUDK defines.
const KEYS: [(usize, NamedKey); 20] = [
	(11, NamedKey::F1),
	(12, NamedKey::F2),
	(13, NamedKey::F3),
	(14, NamedKey::F4),
	(15, NamedKey::F5),
	(17, NamedKey::F6),
	(18, NamedKey::F7),
	(19, NamedKey::F8),
	(20, NamedKey::F9),
	(21, NamedKey::F10),
	(23, NamedKey::F11),
	(24, NamedKey::F12),
	(25, NamedKey::F13),
	(26, NamedKey::F14),
	(28, NamedKey::F15),
	(29, NamedKey::F16),
	(31, NamedKey::F17),
	(32, NamedKey::F18),
	(33, NamedKey::F19),
	(34, NamedKey::F20),
];

#[test]
fn every_defined_number_maps_to_its_function_key() -> Result<(), &'static str> {
	for (number, key) in KEYS {
		let mut t = terminal();
		let mut definition = String::from("\x1bP1;1|");
		definition.push_str(&number.to_string());
		definition.push_str("/41\x1b\\");
		feed(&mut t, definition.as_bytes());
		let found = t.user_key(&Key::Named(key), shifted());
		if found.as_deref() != Some(&b"A"[..]) {
			return Err("each key number maps to the documented function key");
		}
	}
	Ok(())
}

#[test]
fn keys_without_udk_numbers_are_never_programmed() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		b"\x1bP1;1|16/41;22/41;27/41;30/41;35/41;0/41;1/41\x1b\\",
	);
	if t.user_keys.iter().any(Option::is_some) {
		return Err("16, 22, 27, 30, 35 and 0 are not key numbers");
	}
	for key in [NamedKey::F1, NamedKey::F2, NamedKey::F3, NamedKey::F4] {
		if t.user_key(&Key::Named(key), shifted()).is_some() {
			return Err("undefined F1-F4 keep their normal encoding");
		}
	}
	Ok(())
}

#[test]
fn hex_is_case_insensitive() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/4a4B4c\x1b\\");
	if t.user_keys[17].as_deref() != Some(&b"JKL"[..]) {
		return Err("both hex cases decode");
	}
	Ok(())
}

#[test]
fn a_key_string_is_bounded() -> Result<(), &'static str> {
	let mut t = terminal();
	let long = "41".repeat(1024);
	let longer = "41".repeat(1025);
	let build = |hex: &str| {
		let mut d = String::from("\x1bP1;1|17/");
		d.push_str(hex);
		d.push_str("\x1b\\");
		d.into_bytes()
	};
	feed(&mut t, &build(&long));
	if t.user_keys[17].as_ref().map(|key| key.len()) != Some(1024) {
		return Err("1024 bytes fit");
	}
	feed(&mut t, &build(&longer));
	if t.user_keys[17].as_ref().map(|key| key.len()) != Some(1024) {
		return Err("an oversized definition is ignored, not truncated");
	}
	Ok(())
}

#[test]
fn redefining_a_key_replaces_it() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\");
	feed(&mut t, b"\x1bP1;1|17/4243\x1b\\");
	if t.user_keys[17].as_deref() != Some(&b"BC"[..]) {
		return Err("the newest definition wins");
	}
	Ok(())
}

#[test]
fn definitions_without_a_slash_or_a_number_are_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17;abc/41;x/41;/41\x1b\\");
	if t.user_keys.iter().any(Option::is_some) {
		return Err("none of these is a definition");
	}
	Ok(())
}

#[test]
fn empty_data_with_clear_clears_everything() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41;18/42\x1b\\");
	feed(&mut t, b"\x1bP0;1|\x1b\\");
	if t.user_keys.iter().any(Option::is_some) {
		return Err("clear all with no definitions empties the table");
	}
	Ok(())
}

#[test]
fn clear_zero_also_clears_when_definitions_follow() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41;18/42\x1b\\");
	feed(&mut t, b"\x1bP0;0|19/43\x1b\\");
	if t.user_keys[17].is_some() || t.user_keys[19].as_deref() != Some(&b"C"[..]) {
		return Err("the old keys go and the new one stays");
	}
	Ok(())
}

#[test]
fn the_lock_parameter_is_accepted_and_ignored() -> Result<(), &'static str> {
	for lock in [0, 1] {
		let mut t = terminal();
		let mut definition = String::from("\x1bP1;");
		definition.push_str(&lock.to_string());
		definition.push_str("|17/41\x1b\\");
		feed(&mut t, definition.as_bytes());
		feed(&mut t, b"\x1bP1;1|18/42\x1b\\");
		if t.user_keys[17].is_none() || t.user_keys[18].is_none() {
			return Err("locking does not prevent later definitions");
		}
	}
	Ok(())
}

#[test]
fn a_key_string_can_hold_control_bytes() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/031b0d\x1b\\");
	if t.user_keys[17].as_deref() != Some(&[3, 27, 13][..]) {
		return Err("hex is raw bytes");
	}
	Ok(())
}

#[test]
fn soft_reset_leaves_the_keys_alone() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\\x1b[!p");
	if t.user_keys[17].as_deref() != Some(&b"A"[..]) {
		return Err("DECSTR is not RIS");
	}
	Ok(())
}

#[test]
fn the_user_key_lookup_requires_exactly_shift() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\");
	let key = Key::Named(NamedKey::F6);
	for mods in [
		Modifiers::default(),
		Modifiers {
			ctrl: true,
			..shifted()
		},
		Modifiers {
			alt: true,
			..shifted()
		},
		Modifiers {
			super_key: true,
			..shifted()
		},
	] {
		if t.user_key(&key, mods).is_some() {
			return Err("only the shifted key uses the definition");
		}
	}
	if t.user_key(&Key::Named(NamedKey::F5), shifted()).is_some() {
		return Err("an undefined key keeps its normal encoding");
	}
	Ok(())
}

#[test]
fn the_status_reply_is_a_private_report() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b[?25n");
	let reply = std::mem::take(&mut t.responses);
	if reply != [b"\x1b[?20n".to_vec()] {
		return Err("unlocked is 20");
	}
	Ok(())
}

#[test]
fn an_empty_definition_clears_that_key() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\");
	feed(&mut t, b"\x1bP1;1|17/\x1b\\");
	if t.user_keys[17].as_deref() != Some(&b""[..]) {
		return Err("an empty string is a definition");
	}
	if t.user_key(&Key::Named(NamedKey::F6), shifted()).as_deref() != Some(&b""[..]) {
		return Err("and it sends nothing");
	}
	Ok(())
}

#[test]
fn a_definition_too_long_for_the_request_is_dropped() -> Result<(), &'static str> {
	let mut t = terminal();
	let mut request = String::from("\x1bP1;1|");
	request.push_str(&"41".repeat(3000));
	request.push_str("\x1b\\");
	feed(&mut t, request.as_bytes());
	if t.user_keys.iter().any(Option::is_some) {
		return Err("the DCS request has a 4 KiB cap");
	}
	Ok(())
}

#[test]
fn several_requests_accumulate_definitions() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/41\x1b\\");
	feed(&mut t, b"\x1bP1;1|18/42\x1b\\");
	feed(&mut t, b"\x1bP1;1|19/43\x1b\\");
	if t.user_keys[17].as_deref() != Some(&b"A"[..])
		|| t.user_keys[18].as_deref() != Some(&b"B"[..])
		|| t.user_keys[19].as_deref() != Some(&b"C"[..])
	{
		return Err("each request adds its own keys");
	}
	Ok(())
}

#[test]
fn a_definition_with_only_a_key_number_is_empty() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1;1|17/\x1b\\");
	if t.user_keys[17].as_deref() != Some(&b""[..]) {
		return Err("key/ means an empty string");
	}
	Ok(())
}

#[test]
fn the_status_report_follows_eight_bit_controls() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b G\x1b[?25n");
	let reply = std::mem::take(&mut t.responses);
	if reply != ["\u{9b}?20n".as_bytes().to_vec()] {
		return Err("S8C1T");
	}
	Ok(())
}

#[test]
fn a_missing_lock_parameter_defaults_to_zero() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1bP1|17/41\x1b\\");
	if t.user_key(&Key::Named(NamedKey::F6), shifted()).as_deref() != Some(&b"A"[..]) {
		return Err("clear-only still loads, with the lock defaulted");
	}
	Ok(())
}
