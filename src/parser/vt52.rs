//! VT52 mode (DECANM reset): the VT52's escapes, applied through the ANSI
//! operations that do the same, and its direct cursor addressing, whose
//! row and column arrive as printable bytes offset by 32. Everything else
//! that starts with `ESC` does nothing until `ESC <` returns to ANSI mode.
use crate::term::{Charset, Term, vt52::Address};

impl Term {
	pub(super) fn vt52_escape(&mut self, intermediates: &[u8], byte: u8) {
		self.vt52.address = Address::None;
		if !intermediates.is_empty() {
			return;
		}
		match byte {
			b'A' | b'B' | b'C' | b'D' | b'H' => {
				self.apply_csi_dispatch(&[1u16][..], b"", false, char::from(byte));
				self.wrap_pending = false;
			}
			b'J' | b'K' => self.apply_csi_dispatch(&[0u16][..], b"", false, char::from(byte)),
			b'I' => self.reverse_index(),
			b'F' => {
				self.charsets.sets[0] = Charset::DecSpecial;
				self.charsets.gl = 0;
				self.vt52.graphics = true;
			}
			b'G' => self.end_vt52_graphics(),
			b'Y' => self.vt52.address = Address::Row,
			// Identify: "I am a VT52 with no copier". VT52 replies are always
			// 7-bit.
			b'Z' => self.responses.push(b"\x1b/Z".to_vec()),
			b'=' => self.application_keypad = true,
			b'>' => self.application_keypad = false,
			b'<' => {
				self.end_vt52_graphics();
				self.vt52.on = false;
			}
			_ => {}
		}
	}

	fn end_vt52_graphics(&mut self) {
		if self.vt52.graphics {
			self.charsets.sets[0] = Charset::Ascii;
			self.vt52.graphics = false;
		}
	}

	/// Takes the row and column bytes of a pending `ESC Y` from the front of
	/// `text`; returns how many it took. A row past the bottom leaves the
	/// row alone; a column past the right edge means the last column. A
	/// character beyond ASCII cannot be an address and ends it untaken.
	pub(super) fn take_vt52_address(&mut self, text: &[u8]) -> usize {
		let mut taken = 0;
		while let Some(&byte) = text.get(taken) {
			if !byte.is_ascii() {
				self.vt52.address = Address::None;
			}
			match self.vt52.address {
				Address::None => break,
				Address::Row => self.vt52.address = Address::Column(byte),
				Address::Column(row) => {
					let row = usize::from(row.saturating_sub(32));
					if row < self.rows {
						self.cy = row;
					}
					self.cx = usize::from(byte.saturating_sub(32)).min(self.cols - 1);
					self.wrap_pending = false;
					self.vt52.address = Address::None;
				}
			}
			taken += 1;
		}
		taken
	}
}
