//! Key events in the kitty keyboard protocol, under the flags a program
//! set: which keys become escape codes, and the code each one sends,
//! `CSI code:shifted:base ; modifiers:event ; text u`. Keys the flags leave
//! alone go to the legacy encoder.
use super::keypad::encode_keypad;
use super::keys::{KeyModes, Modifiers, encode_key};
use super::kitty_key_codes::{Class, Code, Place, keypad_text, named_code, single_char};
use winit::keyboard::{Key, NamedKey};

/// The progressive enhancement flags.
pub(crate) const DISAMBIGUATE: u8 = 1;
pub(crate) const EVENT_TYPES: u8 = 2;
pub(crate) const ALTERNATE_KEYS: u8 = 4;
pub(crate) const ALL_KEYS: u8 = 8;
pub(crate) const ASSOCIATED_TEXT: u8 = 16;

/// What happened to the key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
	#[default]
	Press,
	Repeat,
	Release,
}

/// One key event, as the window reported it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KittyKey<'a> {
	/// The key with the modifiers held applied (`A` with Shift).
	pub key: &'a Key,
	/// The key without modifiers in the current layout, where known.
	pub unshifted: Option<&'a Key>,
	/// What the key types on a US PC-101 layout.
	pub base: Option<char>,
	pub place: Place,
	pub mods: Modifiers,
	pub kind: Kind,
	/// The text the event types.
	pub text: Option<&'a str>,
}

/// What a key event sends.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Encoded {
	Bytes(Vec<u8>),
	/// Nothing at all: a release no flag asks for.
	Nothing,
	/// What the legacy encoder sends for a press.
	Legacy,
}

/// Encodes `event` under `flags`.
pub(crate) fn encode(flags: u8, event: &KittyKey) -> Encoded {
	let all = flags & ALL_KEYS != 0;
	let mut kind = event.kind;
	if flags & EVENT_TYPES == 0 && kind != Kind::Press {
		if kind == Kind::Release {
			return Encoded::Nothing;
		}
		kind = Kind::Press;
	}
	let Some(code) = identify(event) else {
		return legacy(kind);
	};
	let disambiguate = all || flags & DISAMBIGUATE != 0;
	let mods = event.mods;
	let chord = mods.ctrl || mods.alt || mods.super_key;
	let escape = match code.class {
		Class::Exception => all || (disambiguate && (chord || mods.shift)),
		Class::Escape | Class::Functional => disambiguate,
		Class::LegacyForm => true,
		Class::Modifier => all,
		Class::Text => all || (disambiguate && chord),
	};
	// Enter, Tab and Backspace send no release unless all keys are reported.
	let quiet_release = code.class == Class::Exception && !all && kind == Kind::Release;
	if !escape || quiet_release {
		return legacy(kind);
	}
	// Presses of cursor and function keys keep their legacy forms, which
	// already carry modifiers,
	// except modified F3, whose legacy `CSI 1 ; m R` reads as a cursor
	// position report: the protocol sends it as `CSI 13 ; m ~`.
	let f3 = *event.key == Key::Named(NamedKey::F3);
	if code.class == Class::LegacyForm
		&& kind == Kind::Press
		&& !(f3 && modifier_bits(event, code.class, kind) != 0)
	{
		return Encoded::Legacy;
	}
	Encoded::Bytes(sequence(flags, event, code, kind))
}

/// A key the flags leave to the legacy encoder: its presses and repeats
/// send what they always did, its releases nothing.
fn legacy(kind: Kind) -> Encoded {
	if kind == Kind::Release {
		Encoded::Nothing
	} else {
		Encoded::Legacy
	}
}

/// The key's code: the named key's, or the unshifted character's.
fn identify(event: &KittyKey) -> Option<Code> {
	if let Key::Named(named) = event.key {
		return named_code(*named, event.place);
	}
	let typed = single_char(event.key)?;
	if event.place == Place::Numpad
		&& let Some(number) = keypad_text(typed)
	{
		return Some(Code {
			number,
			last: b'u',
			class: Class::Text,
		});
	}
	let unshifted = event.unshifted.and_then(single_char);
	let ch = unshifted.unwrap_or_else(|| lower(typed));
	Some(Code {
		number: ch as u32,
		last: b'u',
		class: Class::Text,
	})
}

/// `ch` in lower case when that is one character, else `ch`.
fn lower(ch: char) -> char {
	let mut lower = ch.to_lowercase();
	match (lower.next(), lower.next()) {
		(Some(one), None) => one,
		_ => ch,
	}
}

/// `CSI code[:shifted[:base]] [; modifiers[:event] [; text]] final`.
fn sequence(flags: u8, event: &KittyKey, code: Code, kind: Kind) -> Vec<u8> {
	let mut out = format!("\x1b[{}", code.number);
	// Alternate keys are layout keys; the keypad has none.
	if flags & ALTERNATE_KEYS != 0 && code.class == Class::Text && event.place != Place::Numpad {
		out.push_str(&alternates(event, code.number));
	}
	let bits = modifier_bits(event, code.class, kind);
	let event_type = match kind {
		Kind::Press => None,
		Kind::Repeat => Some(2),
		Kind::Release => Some(3),
	};
	let text = (flags & ASSOCIATED_TEXT != 0 && flags & ALL_KEYS != 0 && kind != Kind::Release)
		.then(|| associated_text(event.text))
		.flatten();
	if bits != 0 || event_type.is_some() || text.is_some() {
		out.push(';');
	}
	if bits != 0 || event_type.is_some() {
		out.push_str(&(1 + bits).to_string());
	}
	if let Some(event_type) = event_type {
		out.push_str(&format!(":{event_type}"));
	}
	if let Some(text) = text {
		out.push(';');
		out.push_str(&text);
	}
	// `CSI 1 A` drops its 1 when nothing follows it.
	if code.number == 1 && code.last != b'~' && !out.contains(';') {
		out.truncate(2);
	}
	out.push(char::from(code.last));
	out.into_bytes()
}

/// `:shifted:base`, `:shifted` or `::base`; empty when neither differs.
fn alternates(event: &KittyKey, number: u32) -> String {
	let shifted = (event.mods.shift)
		.then(|| single_char(event.key))
		.flatten()
		.map(|ch| ch as u32)
		.filter(|&ch| ch != number);
	let base = event.base.map(|ch| ch as u32).filter(|&ch| ch != number);
	match (shifted, base) {
		(None, None) => String::new(),
		(Some(shifted), None) => format!(":{shifted}"),
		(shifted, Some(base)) => {
			format!(
				":{}:{base}",
				shifted.map(|s| s.to_string()).unwrap_or_default()
			)
		}
	}
}

/// Shift 1, Alt 2, Ctrl 4, Super 8. A modifier key's own bit is the state
/// after its event: set by its press, cleared by its release.
fn modifier_bits(event: &KittyKey, class: Class, kind: Kind) -> u32 {
	let mods = event.mods;
	let mut bits = u32::from(mods.shift)
		| u32::from(mods.alt) << 1
		| u32::from(mods.ctrl) << 2
		| u32::from(mods.super_key) << 3;
	if class == Class::Modifier
		&& let Key::Named(named) = event.key
	{
		let own = match named {
			NamedKey::Shift => 1,
			NamedKey::Alt => 2,
			NamedKey::Control => 4,
			NamedKey::Super => 8,
			NamedKey::Hyper => 16,
			NamedKey::Meta => 32,
			_ => 0,
		};
		if kind == Kind::Release {
			bits &= !own;
		} else {
			bits |= own;
		}
	}
	bits
}

/// The text field: code points joined by `:`, without control characters.
fn associated_text(text: Option<&str>) -> Option<String> {
	let points: Vec<String> = (text?.chars())
		.filter(|ch| !ch.is_control())
		.map(|ch| (ch as u32).to_string())
		.collect();
	(!points.is_empty()).then(|| points.join(":"))
}

/// What a key event sends under `flags`: the kitty encoding, or the keypad
/// and legacy encodings for keys the flags leave alone; `None` for nothing.
/// VT52 mode knows no `CSI`, so it turns the protocol off; the legacy
/// encoder's disambiguation follows the flags.
pub(crate) fn key_bytes(flags: u8, event: &KittyKey, modes: KeyModes) -> Option<Vec<u8>> {
	let flags = if modes.vt52 { 0 } else { flags };
	let modes = KeyModes {
		kitty: flags & (DISAMBIGUATE | ALL_KEYS) != 0,
		..modes
	};
	match encode(flags, event) {
		Encoded::Bytes(bytes) => Some(bytes),
		Encoded::Nothing => None,
		Encoded::Legacy => (event.place == Place::Numpad)
			.then(|| encode_keypad(event.key, event.mods, modes))
			.flatten()
			.or_else(|| encode_key(event.key, event.mods, modes)),
	}
}
