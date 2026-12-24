//! Translating winit key events into the bytes a terminal application expects.
use super::keyboard_modes::{KeyboardModes, Meta};
use super::modify::{CURSOR_KEYS, FUNCTION_KEYS, KeyOptions, encode_other_key, with_modifiers};
use winit::keyboard::{Key, NamedKey};

/// Modifier keys held while a key was pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Modifiers {
	pub ctrl: bool,
	pub shift: bool,
	pub alt: bool,
	pub super_key: bool,
}

impl Modifiers {
	/// A desktop switcher can deliver the release to a different window.
	pub(crate) fn update(&mut self, event: &winit::event::WindowEvent) {
		use winit::event::WindowEvent;
		match event {
			WindowEvent::Focused(false) => *self = Self::default(),
			WindowEvent::ModifiersChanged(m) => {
				let state = m.state();
				self.ctrl = state.control_key();
				self.shift = state.shift_key();
				self.alt = state.alt_key();
				self.super_key = state.super_key();
			}
			_ => {}
		}
	}
}

/// The Tab that finishes an Alt+Tab switch back to this window. Observed
/// on Windows: leaving with Alt held and returning the same way delivers
/// that Tab press to the refocused window, where the shell reads it as
/// name completion (PowerShell silently picks a file). Arming on focus
/// loss with Alt held and swallowing the first Tab after the return
/// keeps the switcher's keypress out of the terminal, while the pure
/// encoder keeps encoding Alt+Tab for programs that ask for it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SwitchTab {
	armed: bool,
}

impl SwitchTab {
	/// The window lost focus: remember whether Alt was held.
	pub(crate) fn focus_lost(&mut self, alt_held: bool) {
		self.armed = alt_held;
	}

	/// Whether `key` is the switch's Tab, consuming it: only the first
	/// Tab after such a return counts, other keys leave the flag set.
	pub(crate) fn take(&mut self, key: &Key) -> bool {
		if self.armed && *key == Key::Named(NamedKey::Tab) {
			self.armed = false;
			true
		} else {
			false
		}
	}
}

/// Terminal modes that change key encoding.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KeyModes {
	/// DECCKM (`CSI ? 1 h`): arrows send `ESC O x` instead of `ESC [ x`.
	pub application_cursor: bool,
	/// DECKPAM (`ESC =`): the numeric keypad sends `SS3` sequences.
	pub application_keypad: bool,
	/// Kitty keyboard protocol disambiguation, for the keys its encoder
	/// leaves to this one: cursor and function keys always carry modifiers.
	pub kitty: bool,
	/// LNM (`CSI 20 h`): Enter sends CR LF.
	pub newline: bool,
	/// XTMODKEYS and XTFMTKEYS choices.
	pub options: KeyOptions,
	/// DECBKM and xterm's Meta, NumLock and Delete modes.
	pub keyboard: KeyboardModes,
	/// VT52 mode (DECANM reset): arrows, PF keys and the application
	/// keypad send VT52 escapes.
	pub vt52: bool,
}

/// Encodes one key press, or returns `None` when the key produces no input.
pub(crate) fn encode_key(key: &Key, mods: Modifiers, modes: KeyModes) -> Option<Vec<u8>> {
	// xterm's modifier parameter: 1 + shift + 2·alt + 4·ctrl + 8·super.
	let param = 1
		+ u8::from(mods.shift)
		+ 2 * u8::from(mods.alt)
		+ 4 * u8::from(mods.ctrl)
		+ 8 * u8::from(mods.super_key);
	// The kitty protocol always reports modifiers as the second parameter.
	let modify = modes.options.modify;
	let levels = if modes.kitty {
		(2, 2)
	} else {
		(modify[CURSOR_KEYS], modify[FUNCTION_KEYS])
	};
	let del = modes.keyboard.delete_is_del && !modes.kitty;
	if del && param == 1 && *key == Key::Named(NamedKey::Delete) {
		return Some(vec![0x7f]);
	}
	if modes.vt52
		&& let Key::Named(named) = key
		&& let Some(letter) = vt52_key(*named)
	{
		return Some(vec![0x1b, letter]);
	}
	if let Key::Named(named) = key
		&& let Some(sequence) = special_key(*named, param, modes.application_cursor, levels)
	{
		return Some(sequence);
	}
	if !modes.kitty
		&& let Some(sequence) = encode_other_key(key, mods, modes.options)
	{
		return Some(sequence);
	}
	let mut bytes = legacy_key(key, mods)?;
	match key {
		Key::Named(NamedKey::Enter) if modes.newline => bytes.push(b'\n'),
		Key::Named(NamedKey::Backspace) if modes.keyboard.backarrow_bs => bytes = vec![0x08],
		_ => {}
	}
	if mods.alt && !modes.kitty {
		match (modes.keyboard.meta(), bytes.as_slice()) {
			(Meta::Escape, _) => bytes.insert(0, 0x1b),
			// A lone byte is ASCII; characters beyond it have no free bit.
			(Meta::EightBit, &[byte]) => {
				bytes = char::from(byte | 0x80).to_string().into_bytes();
			}
			_ => {}
		}
	}
	Some(bytes)
}

/// The final of the VT52 escape an arrow or PF key (F1–F4) sends.
fn vt52_key(key: NamedKey) -> Option<u8> {
	Some(match key {
		NamedKey::ArrowUp => b'A',
		NamedKey::ArrowDown => b'B',
		NamedKey::ArrowRight => b'C',
		NamedKey::ArrowLeft => b'D',
		NamedKey::F1 => b'P',
		NamedKey::F2 => b'Q',
		NamedKey::F3 => b'R',
		NamedKey::F4 => b'S',
		_ => return None,
	})
}

/// Cursor, editing and function keys, which use the same `CSI` forms in
/// legacy xterm mode and the kitty protocol. `cursor` and `function` are the
/// modifyCursorKeys and modifyFunctionKeys levels.
fn special_key(
	key: NamedKey,
	param: u8,
	application_cursor: bool,
	(cursor, function): (i8, i8),
) -> Option<Vec<u8>> {
	let letter = match key {
		NamedKey::ArrowUp => Some('A'),
		NamedKey::ArrowDown => Some('B'),
		NamedKey::ArrowRight => Some('C'),
		NamedKey::ArrowLeft => Some('D'),
		NamedKey::Home => Some('H'),
		NamedKey::End => Some('F'),
		_ => None,
	};
	if let Some(letter) = letter {
		let plain = format!("\x1b{}{letter}", if application_cursor { 'O' } else { '[' });
		return Some(with_modifiers(cursor, None, param, letter, plain.into()));
	}
	if let Some(letter) = match key {
		NamedKey::F1 => Some('P'),
		NamedKey::F2 => Some('Q'),
		NamedKey::F3 => Some('R'),
		NamedKey::F4 => Some('S'),
		_ => None,
	} {
		let plain = format!("\x1bO{letter}").into_bytes();
		return Some(with_modifiers(function, None, param, letter, plain));
	}
	let number = match key {
		NamedKey::Insert => 2,
		NamedKey::Delete => 3,
		NamedKey::PageUp => 5,
		NamedKey::PageDown => 6,
		NamedKey::F5 => 15,
		NamedKey::F6 => 17,
		NamedKey::F7 => 18,
		NamedKey::F8 => 19,
		NamedKey::F9 => 20,
		NamedKey::F10 => 21,
		NamedKey::F11 => 23,
		NamedKey::F12 => 24,
		_ => return None,
	};
	let plain = format!("\x1b[{number}~").into_bytes();
	Some(with_modifiers(function, Some(number), param, '~', plain))
}

/// Keys that produce plain characters or C0 controls.
fn legacy_key(key: &Key, mods: Modifiers) -> Option<Vec<u8>> {
	match key {
		Key::Named(NamedKey::Enter) => Some(b"\r".to_vec()),
		Key::Named(NamedKey::Backspace) => Some(vec![0x7f]),
		Key::Named(NamedKey::Tab) if mods.shift => Some(b"\x1b[Z".to_vec()),
		Key::Named(NamedKey::Tab) => Some(b"\t".to_vec()),
		Key::Named(NamedKey::Escape) => Some(vec![0x1b]),
		Key::Named(NamedKey::Space) => Some(vec![if mods.ctrl { 0 } else { b' ' }]),
		Key::Character(text) if mods.ctrl && text.len() == 1 => {
			control_byte(text.as_bytes()[0]).map(|b| vec![b])
		}
		Key::Character(text) => Some(text.as_bytes().to_vec()),
		_ => None,
	}
}

/// The C0 control a Ctrl+key chord produces, following xterm's mapping.
fn control_byte(key: u8) -> Option<u8> {
	if key.is_ascii_alphabetic() {
		return Some(key.to_ascii_lowercase() & 0x1f);
	}
	match key {
		b' ' | b'@' | b'2' => Some(0),
		b'[' | b'3' => Some(27),
		b'\\' | b'4' => Some(28),
		b']' | b'5' => Some(29),
		b'^' | b'6' => Some(30),
		b'_' | b'/' | b'7' => Some(31),
		b'?' | b'8' => Some(127),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn named(key: NamedKey) -> Key {
		Key::Named(key)
	}

	fn legacy(key: Key, mods: Modifiers) -> Vec<u8> {
		encode_key(&key, mods, KeyModes::default()).unwrap()
	}

	const CTRL: Modifiers = Modifiers {
		ctrl: true,
		shift: false,
		alt: false,
		super_key: false,
	};
	const ALT: Modifiers = Modifiers {
		ctrl: false,
		shift: false,
		alt: true,
		super_key: false,
	};

	#[test]
	fn alt_tab_still_encodes_in_the_pure_encoder() {
		// The encoder knows nothing of window switching: Alt+Tab is the
		// shell's Escape+Tab here. The switch Tab is swallowed at the
		// focus layer instead (see `the_switch_tab_is_swallowed_once`).
		assert_eq!(legacy(named(NamedKey::Tab), ALT), b"\x1b\t");
		let alt_shift = Modifiers {
			alt: true,
			shift: true,
			..Default::default()
		};
		assert_eq!(legacy(named(NamedKey::Tab), alt_shift), b"\x1b\x1b[Z");
		let kitty = KeyModes {
			kitty: true,
			..KeyModes::default()
		};
		assert!(encode_key(&named(NamedKey::Tab), ALT, kitty).is_some());
	}

	#[test]
	fn the_switch_tab_is_swallowed_once_after_refocus() {
		let mut guard = SwitchTab::default();
		// The switch Tab is not swallowed before any switch.
		assert!(!guard.take(&named(NamedKey::Tab)));
		guard.focus_lost(true);
		// Another key first does not consume the switch Tab.
		assert!(!guard.take(&named(NamedKey::Enter)));
		assert!(guard.take(&named(NamedKey::Tab)));
		assert!(!guard.take(&named(NamedKey::Tab)));
		// Leaving without Alt arms nothing.
		guard.focus_lost(false);
		assert!(!guard.take(&named(NamedKey::Tab)));
	}

	#[test]
	fn a_second_alt_tab_arms_the_switch_again() {
		let mut guard = SwitchTab::default();
		guard.focus_lost(true);
		assert!(guard.take(&named(NamedKey::Tab)));
		// Coming back without Alt leaves the next Tab alone.
		guard.focus_lost(true);
		guard.focus_lost(false);
		assert!(!guard.take(&named(NamedKey::Tab)));
		// Only the named Tab is the switcher's key, not a typed tab.
		guard.focus_lost(true);
		assert!(!guard.take(&Key::Character("\t".into())));
		assert!(guard.take(&named(NamedKey::Tab)));
	}

	#[test]
	fn alt_prefixes_characters_with_escape() {
		assert_eq!(legacy(Key::Character("b".into()), ALT), b"\x1bb");
		assert_eq!(legacy(named(NamedKey::Backspace), ALT), b"\x1b\x7f");
		let ctrl_alt = Modifiers { alt: true, ..CTRL };
		assert_eq!(legacy(Key::Character("c".into()), ctrl_alt), b"\x1b\x03");
	}

	#[test]
	fn modified_cursor_keys_use_xterm_parameters() {
		assert_eq!(legacy(named(NamedKey::ArrowLeft), CTRL), b"\x1b[1;5D");
		assert_eq!(legacy(named(NamedKey::End), ALT), b"\x1b[1;3F");
		assert_eq!(legacy(named(NamedKey::Delete), CTRL), b"\x1b[3;5~");
		assert_eq!(legacy(named(NamedKey::F5), CTRL), b"\x1b[15;5~");
	}

	#[test]
	fn application_cursor_mode_applies_to_home_and_end() {
		let modes = KeyModes {
			application_cursor: true,
			..KeyModes::default()
		};
		let none = Modifiers::default();
		assert_eq!(
			encode_key(&named(NamedKey::Home), none, modes).unwrap(),
			b"\x1bOH"
		);
		assert_eq!(
			encode_key(&named(NamedKey::ArrowUp), none, modes).unwrap(),
			b"\x1bOA"
		);
	}

	#[test]
	fn newline_mode_makes_enter_send_cr_lf() {
		let newline = KeyModes {
			newline: true,
			..KeyModes::default()
		};
		let none = Modifiers::default();
		let enter = named(NamedKey::Enter);
		assert_eq!(encode_key(&enter, none, newline).unwrap(), b"\r\n");
		assert_eq!(
			encode_key(&enter, ALT, newline).unwrap(),
			b"\x1b\r\n",
			"Alt still prefixes ESC"
		);
		assert_eq!(
			encode_key(&Key::Character("m".into()), CTRL, newline).unwrap(),
			b"\r",
			"Ctrl+M is a carriage return, not Enter"
		);
		assert_eq!(legacy(enter, none), b"\r", "without LNM");
	}

	const SHIFT: Modifiers = Modifiers {
		ctrl: false,
		shift: true,
		alt: false,
		super_key: false,
	};
	const ALL: Modifiers = Modifiers {
		ctrl: true,
		shift: true,
		alt: true,
		super_key: true,
	};

	#[test]
	fn control_chords_follow_xterms_mapping() {
		let text = |text: &str| Key::Character(text.into());
		for (key, byte) in [
			("a", 0x01),
			("z", 0x1a),
			("@", 0x00),
			("2", 0x00),
			(" ", 0x00),
			("[", 0x1b),
			("3", 0x1b),
			("\\", 0x1c),
			("]", 0x1d),
			("^", 0x1e),
			("_", 0x1f),
			("/", 0x1f),
			("?", 0x7f),
			("8", 0x7f),
		] {
			assert_eq!(legacy(text(key), CTRL), [byte], "ctrl+{key}");
		}
		// Chords with no C0 control send nothing.
		for key in ["-", "=", ";", "'", ",", ".", "`", "0", "1", "9"] {
			assert_eq!(
				encode_key(&text(key), CTRL, KeyModes::default()),
				None,
				"ctrl+{key}"
			);
		}
		// Shift does not change the legacy control byte.
		assert_eq!(
			legacy(
				text("A"),
				Modifiers {
					shift: true,
					..CTRL
				}
			),
			[0x01]
		);
	}

	#[test]
	fn plain_navigation_and_function_keys_use_xterm_defaults() {
		let cases: [(NamedKey, &[u8]); 11] = [
			(NamedKey::Home, b"\x1b[H"),
			(NamedKey::End, b"\x1b[F"),
			(NamedKey::Insert, b"\x1b[2~"),
			(NamedKey::Delete, b"\x1b[3~"),
			(NamedKey::PageUp, b"\x1b[5~"),
			(NamedKey::PageDown, b"\x1b[6~"),
			(NamedKey::F5, b"\x1b[15~"),
			(NamedKey::F10, b"\x1b[21~"),
			(NamedKey::F12, b"\x1b[24~"),
			(NamedKey::F1, b"\x1bOP"),
			(NamedKey::F4, b"\x1bOS"),
		];
		for (key, sent) in cases {
			assert_eq!(legacy(named(key), Modifiers::default()), sent, "{key:?}");
		}
	}

	#[test]
	fn all_modifiers_set_the_parameter_bits() {
		// 1 + shift + 2·alt + 4·ctrl + 8·super.
		assert_eq!(legacy(named(NamedKey::ArrowUp), ALL), b"\x1b[1;16A");
		assert_eq!(legacy(named(NamedKey::F1), ALL), b"\x1b[1;16P");
		assert_eq!(legacy(named(NamedKey::F5), ALL), b"\x1b[15;16~");
		assert_eq!(
			legacy(named(NamedKey::ArrowUp), Modifiers { alt: true, ..SHIFT }),
			b"\x1b[1;4A"
		);
	}

	#[test]
	fn modify_levels_shape_cursor_and_function_keys() {
		let cursor = |level: i8| {
			let mut modes = KeyModes::default();
			modes.options.modify[CURSOR_KEYS] = level;
			encode_key(&named(NamedKey::ArrowUp), CTRL, modes).unwrap()
		};
		assert_eq!(cursor(0), b"\x1bO5A");
		assert_eq!(cursor(1), b"\x1b[5A");
		assert_eq!(cursor(2), b"\x1b[1;5A");
		assert_eq!(cursor(3), b"\x1b[>1;5A");
		assert_eq!(cursor(-1), b"\x1b[A", "disabled");
		let function = |level: i8| {
			let mut modes = KeyModes::default();
			modes.options.modify[FUNCTION_KEYS] = level;
			encode_key(&named(NamedKey::F1), SHIFT, modes).unwrap()
		};
		assert_eq!(function(0), b"\x1bO2P");
		assert_eq!(function(1), b"\x1b[2P");
		assert_eq!(function(2), b"\x1b[1;2P");
		assert_eq!(function(3), b"\x1b[>1;2P");
		assert_eq!(function(-1), b"\x1bOP", "disabled");
	}

	#[test]
	fn kitty_mode_forces_modifier_parameters() {
		let mut kitty = KeyModes {
			kitty: true,
			..KeyModes::default()
		};
		kitty.options.modify[CURSOR_KEYS] = -1;
		kitty.options.modify[FUNCTION_KEYS] = -1;
		assert_eq!(
			encode_key(&named(NamedKey::ArrowLeft), CTRL, kitty).unwrap(),
			b"\x1b[1;5D"
		);
		assert_eq!(
			encode_key(&named(NamedKey::F5), SHIFT, kitty).unwrap(),
			b"\x1b[15;2~"
		);
		// Alt is left to the protocol encoder, which has its own flags.
		assert_eq!(
			encode_key(&Key::Character("a".into()), ALT, kitty).unwrap(),
			b"a"
		);
	}

	#[test]
	fn delete_mode_only_changes_the_unmodified_legacy_delete() {
		let modes = KeyModes {
			keyboard: KeyboardModes {
				delete_is_del: true,
				..Default::default()
			},
			..KeyModes::default()
		};
		let delete = named(NamedKey::Delete);
		assert_eq!(
			encode_key(&delete, Modifiers::default(), modes).unwrap(),
			[0x7f]
		);
		assert_eq!(encode_key(&delete, SHIFT, modes).unwrap(), b"\x1b[3;2~");
		assert_eq!(encode_key(&delete, CTRL, modes).unwrap(), b"\x1b[3;5~");
		let kitty = KeyModes {
			kitty: true,
			..modes
		};
		assert_eq!(
			encode_key(&delete, Modifiers::default(), kitty).unwrap(),
			b"\x1b[3~"
		);
	}

	#[test]
	fn meta_modes_decide_the_alt_prefix() {
		let modes = |eight_bit: bool, meta_escape: bool, alt_escape: bool| KeyModes {
			keyboard: KeyboardModes {
				eight_bit_meta: eight_bit,
				meta_escape,
				alt_escape,
				..Default::default()
			},
			..KeyModes::default()
		};
		let a = || Key::Character("a".into());
		// ESC when either escape mode is set, even with the eighth bit on.
		for (meta, alt) in [(true, false), (false, true)] {
			assert_eq!(
				encode_key(&a(), ALT, modes(true, meta, alt)).unwrap(),
				b"\x1ba"
			);
		}
		// The eighth bit is set on a lone byte, then encoded as UTF-8.
		let eight_bit = modes(true, false, false);
		assert_eq!(encode_key(&a(), ALT, eight_bit).unwrap(), "á".as_bytes());
		assert_eq!(
			encode_key(&named(NamedKey::Backspace), ALT, eight_bit).unwrap(),
			"ÿ".as_bytes()
		);
		// A character of several bytes keeps them: there is no free bit.
		assert_eq!(
			encode_key(&Key::Character("é".into()), ALT, eight_bit).unwrap(),
			"é".as_bytes()
		);
		// Neither: Alt changes nothing.
		assert_eq!(
			encode_key(&a(), ALT, modes(false, false, false)).unwrap(),
			b"a"
		);
	}

	#[test]
	fn shifted_tab_and_ctrl_space_are_control_bytes() {
		let none = Modifiers::default();
		assert_eq!(legacy(named(NamedKey::Tab), none), b"\t");
		assert_eq!(legacy(named(NamedKey::Tab), SHIFT), b"\x1b[Z");
		assert_eq!(legacy(named(NamedKey::Space), none), b" ");
		assert_eq!(legacy(named(NamedKey::Space), CTRL), b"\0");
		assert_eq!(legacy(named(NamedKey::Escape), none), b"\x1b");
		assert_eq!(legacy(named(NamedKey::Escape), ALT), b"\x1b\x1b");
	}

	#[test]
	fn multi_byte_characters_are_sent_as_text() {
		let none = Modifiers::default();
		// Ctrl only maps one-byte keys.
		assert_eq!(legacy(Key::Character("é".into()), CTRL), "é".as_bytes());
		assert_eq!(legacy(Key::Character("漢".into()), CTRL), "漢".as_bytes());
		// Super is not a terminal modifier.
		assert_eq!(
			legacy(
				Key::Character("a".into()),
				Modifiers {
					super_key: true,
					..none
				}
			),
			b"a"
		);
	}

	#[test]
	fn keys_without_an_encoding_send_nothing() {
		for key in [
			NamedKey::Shift,
			NamedKey::Control,
			NamedKey::Alt,
			NamedKey::Super,
			NamedKey::CapsLock,
			NamedKey::NumLock,
			NamedKey::F13,
		] {
			assert_eq!(
				encode_key(&named(key), Modifiers::default(), KeyModes::default()),
				None,
				"{key:?}"
			);
		}
	}

	#[test]
	fn focus_loss_clears_held_modifiers() {
		use winit::event::WindowEvent;
		let mut mods = ALL;
		mods.update(&WindowEvent::Focused(false));
		assert_eq!(mods, Modifiers::default());
		let mut mods = CTRL;
		mods.update(&WindowEvent::Focused(true));
		mods.update(&WindowEvent::RedrawRequested);
		assert_eq!(mods, CTRL);
	}

	#[test]
	fn plain_keys_are_unchanged() {
		let none = Modifiers::default();
		assert_eq!(legacy(Key::Character("x".into()), none), b"x");
		assert_eq!(legacy(Key::Character("c".into()), CTRL), b"\x03");
		assert_eq!(legacy(named(NamedKey::ArrowLeft), none), b"\x1b[D");
		assert_eq!(legacy(named(NamedKey::Enter), none), b"\r");
	}
}
