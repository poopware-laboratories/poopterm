//! Text from the on-screen keyboard and input methods as the keys and bytes
//! a terminal gets: its Return arrives as the character `\n`, but a
//! terminal's Enter is a carriage return, which a program in raw mode
//! (nano, vim) tells apart from a line feed, and which the line discipline
//! turns back into `\n` for programs reading lines.
use winit::keyboard::{Key, NamedKey};

/// `key` as a keyboard would report it: on iOS, winit reports every
/// on-screen keystroke as a character, so Return comes as `"\n"`; it is
/// the Enter key.
pub(crate) fn soft_key(key: Key) -> Key {
	match &key {
		Key::Character(text) if matches!(text.as_str(), "\n" | "\r" | "\r\n") => {
			Key::Named(NamedKey::Enter)
		}
		_ => key,
	}
}

/// The bytes for committed `text`: each line break, `\n` or `\r\n`, as `\r`.
pub(crate) fn commit_bytes(text: &str) -> Vec<u8> {
	let mut bytes = Vec::with_capacity(text.len());
	let mut chars = text.bytes().peekable();
	while let Some(byte) = chars.next() {
		match byte {
			b'\r' if chars.peek() == Some(&b'\n') => {}
			b'\n' => bytes.push(b'\r'),
			other => bytes.push(other),
		}
	}
	bytes
}

/// The most characters of one commit typed key by key; an overlay's field
/// holds far fewer.
pub(crate) const MAX_KEYS: usize = 256;

/// Where committed text goes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Commit {
	/// To the terminal, as these bytes.
	Bytes(Vec<u8>),
	/// Typed as these keys, one by one.
	Keys(Vec<Key>),
}

/// Committed `text` as bytes for the terminal, or, `as_keys` (an overlay
/// takes typing, or the key bar's Ctrl holds), as keys: on Wayland the
/// on-screen keyboard commits each letter as text, not as a key.
pub(crate) fn route(text: &str, as_keys: bool) -> Commit {
	if !as_keys {
		return Commit::Bytes(commit_bytes(text));
	}
	let mut keys = Vec::new();
	let mut chars = text.chars().peekable();
	while let Some(ch) = chars.next() {
		if keys.len() == MAX_KEYS {
			break;
		}
		if ch == '\r' && chars.peek() == Some(&'\n') {
			continue;
		}
		keys.push(soft_key(Key::Character(ch.to_string().into())));
	}
	Commit::Keys(keys)
}

#[cfg(test)]
#[path = "commit_tests.rs"]
mod tests;
