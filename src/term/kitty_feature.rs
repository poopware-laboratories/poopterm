//! Kitty's graphics feature query (`a=q,e=…`, 0.50): report which keys an
//! action accepts without touching any image.

use crate::graphics::kitty::Command;

/// Keys each action accepts. `a`, `i`, `I`, `m` and `q` are never echoed.
fn supported(action: u8) -> Option<&'static [u8]> {
	Some(match action {
		b't' | b'T' => b"tfoisvcrdwxyzCPUXYN",
		b'p' => b"poncrdwxyzCPUXY",
		b'f' => b"rcsvwxyzXYCN",
		b'c' => b"rcwxyzXYC",
		b'a' => b"svcrz",
		b'd' => b"dfprnqxyz",
		_ => return None,
	})
}

fn default_value(key: u8) -> i64 {
	match key {
		b'a' => i64::from(b't'),
		b't' => i64::from(b'd'),
		b'f' => 32,
		_ => 0,
	}
}

fn is_letter(key: u8) -> bool {
	matches!(key, b'a' | b'd' | b'e' | b'o' | b't')
}

impl super::Term {
	/// A feature query echoes the keys it supports for the probed action,
	/// with `e` itself, or nothing when the action is unknown.
	pub(crate) fn kitty_feature_query(&self, command: &Command) -> Option<Vec<u8>> {
		let probe = command.letter(b'e', 0);
		let keys = supported(probe)?;
		let id = command.uint(b'i');
		if id == 0 {
			return None;
		}
		let mut reply = String::from("\x1b_Gi=");
		reply.push_str(&id.to_string());
		reply.push_str(",e=");
		reply.push(char::from(probe));
		for (key, value) in command.present() {
			if matches!(key, b'a' | b'i' | b'I' | b'm' | b'q' | b'e')
				|| !keys.contains(&key)
				|| value == default_value(key)
			{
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
