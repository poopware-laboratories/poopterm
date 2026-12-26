//! Kitty's graphics feature query (`a=q,e=…`, 0.50): report which keys an
//! action accepts without touching any image.

use super::kitty::MAX_CELLS;
use crate::graphics::kitty::{self, Command};

/// Whether an action understands `key` with `value`; `None` when there is no
/// such action. A key takes only the values the protocol gives a meaning and
/// we act on. `a`, `e`, `i`, `I`, `m` and `q` are never echoed.
fn supports(action: u8, key: u8, value: i64) -> Option<bool> {
	let up_to = |most: usize| (1..=most as i64).contains(&value);
	let number = up_to(u32::MAX as usize);
	let signed = i32::try_from(value).is_ok();
	let letter = |letters: &[u8]| u8::try_from(value).is_ok_and(|value| letters.contains(&value));
	let transmission = || match key {
		b'f' => matches!(value, 8 | 16 | 24 | 32 | 100),
		b't' => letter(kitty::MEDIA),
		b'o' => letter(b"z"),
		b's' | b'v' => up_to(kitty::MAX_SIDE),
		b'S' | b'O' => number,
		_ => false,
	};
	let hint = || key == b'N' && value == 1;
	let display = || match key {
		b'p' | b'x' | b'y' | b'w' | b'h' | b'X' | b'Y' | b'P' | b'Q' => number,
		b'c' | b'r' => up_to(MAX_CELLS),
		b'C' | b'U' => value == 1,
		b'z' | b'H' | b'V' => signed,
		_ => false,
	};
	Some(match action {
		b't' | b'q' => transmission() || hint(),
		b'T' => transmission() || hint() || display(),
		b'p' => display(),
		b'f' => match key {
			b'x' | b'y' | b'c' | b'r' | b'Y' => number,
			b'z' => signed,
			b'X' => value == 1,
			_ => transmission(),
		},
		b'c' => match key {
			b'c' | b'r' | b'x' | b'y' | b'w' | b'h' | b'X' | b'Y' => number,
			b'C' => value == 1,
			_ => false,
		},
		b'a' => match key {
			b's' => up_to(3),
			b'r' | b'c' | b'v' => number,
			b'z' => signed,
			_ => false,
		},
		b'd' => match key {
			b'd' => letter(b"aAcCfFnNiIpPqQrRxXyYzZ"),
			b'x' | b'y' | b'p' => number,
			b'z' => signed,
			_ => false,
		},
		_ => return None,
	})
}

fn default_value(key: u8) -> i64 {
	match key {
		b'd' => i64::from(b'a'),
		b't' => i64::from(b'd'),
		b'f' => 32,
		_ => 0,
	}
}

fn is_letter(key: u8) -> bool {
	matches!(key, b'd' | b'o' | b't')
}

impl super::Term {
	/// A feature query echoes the keys it supports for the probed action,
	/// with `e` itself, or nothing when the action is unknown.
	pub(crate) fn kitty_feature_query(&self, command: &Command) -> Option<Vec<u8>> {
		let probe = command.letter(b'e', 0);
		supports(probe, b'e', 0)?;
		let id = command.uint(b'i');
		if id == 0 {
			return None;
		}
		let mut reply = String::from("\x1b_Gi=");
		reply.push_str(&id.to_string());
		reply.push_str(",e=");
		reply.push(char::from(probe));
		for (key, value) in command.present() {
			if value == default_value(key) || supports(probe, key, value) != Some(true) {
				continue;
			}
			reply.push(',');
			reply.push(char::from(key));
			reply.push('=');
			if is_letter(key) {
				reply.push(char::from(value as u8));
			} else {
				reply.push_str(&value.to_string());
			}
		}
		reply.push_str(";OK\x1b\\");
		Some(reply.into_bytes())
	}
}
