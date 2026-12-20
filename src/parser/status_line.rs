//! Output while the DEC status line is active (DECSASD 1). Printing,
//! column movement and line editing go to the status line; modes,
//! renditions, character sets, queries and resets act as usual; anything
//! else that would move the cursor or edit the main display is ignored.
use super::params::ParamList;
use crate::{term::Term, vt::Text};

impl Term {
	/// Prints `text` on the status line, through the character sets.
	#[inline(never)]
	pub(super) fn print_status(&mut self, text: Text<'_>) {
		for c in text.chars().filter(|c| !c.is_control()) {
			let c = if self.charsets.translates() {
				self.charsets.translate(c, self.national_mode)
			} else {
				c
			};
			let width = crate::width::width(c);
			self.status_line.print(c, width, self.insert_mode);
		}
	}

	/// C0 and C1 controls: the carriage return, backspace and tab move on
	/// the line; the bell and shifts work as usual; line feeds are ignored.
	pub(super) fn execute_status(&mut self, byte: u8) {
		match byte {
			b'\r' => self.status_line.carriage_return(),
			0x08 => self.status_line.move_by(-1),
			b'\t' => self.status_line.tab(&self.tab_stops),
			7 | 0x0e | 0x0f | 0x8e | 0x8f => self.apply_execute(byte),
			_ => {}
		}
	}

	/// Applies a CSI sequence to the status line; whether it should then
	/// be applied as usual. DECSTR and DECSCL leave the status line first.
	pub(super) fn status_csi(
		&mut self,
		params: &(impl ParamList + ?Sized),
		intermediates: &[u8],
		action: char,
	) -> bool {
		let value = |i: usize| params.get(i).and_then(|p| p.first().copied()).unwrap_or(0);
		let count = usize::from(value(0).max(1));
		let line = &mut self.status_line;
		match (intermediates, action) {
			// Only the column of a cursor position applies.
			(b"", 'H' | 'f') => line.set_column(usize::from(value(1).max(1)) - 1),
			(b"", 'G' | '`') => line.set_column(count - 1),
			(b"", 'C' | 'a') => line.move_by(count.cast_signed()),
			(b"", 'D' | 'j') => line.move_by(-count.cast_signed()),
			(b"", 'K') => line.erase_line(value(0)),
			(b"", 'X') => line.erase_chars(count),
			(b"", '@') => line.insert(count),
			(b"", 'P') => line.delete(count),
			// DECANM is ignored on the status line.
			(b"?", 'l') if params.iter().any(|p| p.first() == Some(&2)) => {}
			(b"" | b"?", 'm' | 'h' | 'l' | 'c' | 'n' | 'g' | 't') => return true,
			(b"!" | b"\"", 'p') => {
				line.leave();
				return true;
			}
			// Rectangles, column editing and shifts edit the main display.
			(b"$", 'x' | 'z' | '{' | 'v' | 'r' | 't') | (b"'", '}' | '~') | (b" ", '@' | 'A') => {}
			(b"" | b"?", _) => {}
			_ => return true,
		}
		false
	}
}

/// Whether an escape sequence applies while the status line is active:
/// character sets, keypad modes, locking and single shifts, control
/// representations, identification and resets do; index, cursor saving,
/// tab setting and line sizes would act on the main display.
pub(super) fn status_esc(intermediates: &[u8], byte: u8) -> bool {
	match intermediates {
		[] => matches!(
			byte,
			b'c' | b'=' | b'>' | b'n' | b'o' | b'|' | b'}' | b'~' | b'N' | b'O' | b'\\' | b'Z'
		),
		[b'#', ..] => false,
		_ => true,
	}
}
