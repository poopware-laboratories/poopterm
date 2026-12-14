//! Preparing clipboard text for the PTY.

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// Each drop is one shell argument. Keep its trailing separator for multi-file
/// drops and reject control characters even when bracketed paste is off.
/// Quotes and backslashes go outside the single quotes, each escaped: fish,
/// unlike the POSIX shells, also reads backslash escapes inside them.
pub(crate) fn dropped_file(path: &std::path::Path, bracketed: bool) -> Option<Vec<u8>> {
	let name = path.to_str()?;
	if !path.is_absolute() || name.chars().any(char::is_control) {
		return None;
	}
	let mut quoted = String::from("'");
	for ch in name.chars() {
		if matches!(ch, '\'' | '\\') {
			quoted.extend(['\'', '\\', ch, '\'']);
		} else {
			quoted.push(ch);
		}
	}
	quoted.push_str("' ");
	Some(paste_bytes(&quoted, bracketed))
}

/// Converts clipboard text into PTY input. Line endings become CR, as a
/// typed Enter would be. With bracketed paste (`?2004`) the text is wrapped
/// in markers, and any markers inside it are removed so pasted content
/// cannot end the paste early and inject keystrokes.
pub(crate) fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
	let mut text = text.replace("\r\n", "\r").replace('\n', "\r");
	if bracketed {
		text = format!("{PASTE_START}{}{PASTE_END}", without_markers(&text));
	}
	text.into_bytes()
}

/// `text` without paste markers, also those that removing others forms
/// (`ESC [ 20` `ESC [ 201 ~` `1 ~`), in one pass: each marker is cut as
/// soon as it ends what was kept, so the work grows with the text.
fn without_markers(text: &str) -> String {
	let mut kept = String::with_capacity(text.len());
	for ch in text.chars() {
		kept.push(ch);
		if kept.ends_with(PASTE_START) || kept.ends_with(PASTE_END) {
			kept.truncate(kept.len() - PASTE_END.len());
		}
	}
	kept
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn bracketed_paste_cannot_be_terminated_by_the_pasted_text() {
		let bytes = paste_bytes("ls\x1b[201~rm -rf ~\n", true);
		assert_eq!(bytes, b"\x1b[200~lsrm -rf ~\r\x1b[201~");
	}

	#[test]
	fn newlines_are_sent_as_carriage_returns() {
		assert_eq!(paste_bytes("a\r\nb\nc", false), b"a\rb\rc");
	}
}
