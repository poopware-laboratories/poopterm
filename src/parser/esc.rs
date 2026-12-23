//! Two-byte `ESC` sequences: charsets, index, reset and cursor save.
use crate::term::{Cell, LineSize, Term};

impl Term {
	pub(super) fn apply_esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
		if ignore {
			return;
		}
		if self.vt52.on {
			self.vt52_escape(intermediates, byte);
			return;
		}
		if self
			.charsets
			.designate(intermediates, byte, self.soft_font.as_deref())
		{
			return;
		}
		if intermediates == b"#" {
			match byte {
				b'3' => self.set_line_size(LineSize::DoubleTop),
				b'4' => self.set_line_size(LineSize::DoubleBottom),
				b'5' => self.set_line_size(LineSize::Single),
				b'6' => self.set_line_size(LineSize::DoubleWidth),
				b'8' => self.screen_alignment(),
				_ => {}
			}
			return;
		}
		// S7C1T and S8C1T.
		if intermediates == b" " {
			match byte {
				b'F' => self.eight_bit_controls = false,
				// A VT100 (level 1) has no 8-bit controls.
				b'G' => self.eight_bit_controls = self.conformance >= 2,
				_ => {}
			}
			return;
		}
		if !intermediates.is_empty() {
			return;
		}
		// ST (`ESC \`) only ends a string, so it keeps a pending wrap.
		// Shifts change only what the next characters show.
		if !matches!(
			byte,
			b'7' | b'8' | b'=' | b'>' | b'\\' | b'n' | b'o' | b'~' | b'}' | b'|' | b'N' | b'O' | b'Z'
		) {
			self.wrap_pending = false;
		}
		match byte {
			b'H' => self.tab_stops[self.cx] = true,
			// DECID, the old form of primary DA.
			b'Z' => self.reply(super::csi::PRIMARY_DA.to_vec()),
			b'c' => {
				let theme = self.theme();
				let (cw, ch, scale) = (self.cell_width, self.cell_height, self.scale);
				let (limit, checksums) = (self.scrollback_limit, self.screen_checksums);
				let contexts = std::mem::take(&mut self.contexts);
				let generation = self.screen_generation + 1;
				*self = Self::new(self.cols, self.rows, theme, self.cwd.clone());
				self.contexts = contexts;
				self.screen_generation = generation;
				self.cell_width = cw;
				self.cell_height = ch;
				self.scale = scale;
				self.scrollback_limit = limit;
				self.screen_checksums = checksums;
			}
			b'M' => self.reverse_index(),
			// HP memory lock: the lines above the cursor stop scrolling.
			b'l' if self.cy < self.scroll_bottom => {
				self.scroll_top = self.cy;
				self.memory_locked = true;
			}
			b'm' if self.memory_locked => {
				self.scroll_top = 0;
				self.memory_locked = false;
			}
			b'D' => self.linefeed(),
			b'E' => {
				self.linefeed();
				self.carriage_return();
			}
			// DECKPAM and DECKPNM.
			b'=' => self.application_keypad = true,
			b'>' => self.application_keypad = false,
			b'6' => self.back_index(),
			b'9' => self.forward_index(),
			// SPA and EPA: start and end an ISO guarded area.
			b'V' => self.start_guarded_area(),
			b'W' => self.end_guarded_area(),
			// LS2 and LS3 lock G2 or G3 into GL; LS1R, LS2R and LS3R lock
			// G1–G3 into GR; SS2 and SS3 map G2 or G3 for one character.
			b'n' => self.charsets.gl = 2,
			b'o' => self.charsets.gl = 3,
			b'~' => self.charsets.gr = 1,
			b'}' => self.charsets.gr = 2,
			b'|' => self.charsets.gr = 3,
			b'N' => self.charsets.single_shift = Some(2),
			b'O' => self.charsets.single_shift = Some(3),
			b'7' => self.save_cursor(),
			b'8' => self.restore_cursor(),
			_ => {}
		}
	}
}

impl Term {
	/// DECALN: fills the screen with `E` in the default rendition, resets the
	/// margins and homes the cursor.
	fn screen_alignment(&mut self) {
		self.erase_images(0, self.rows * self.cols);
		self.clear_kitty_placements(false);
		let cell = Cell {
			ch: 'E',
			fg: self.default_fg,
			bg: self.default_bg,
			..Cell::default()
		};
		for row in self.grid.iter_mut() {
			Cell::fill(row, cell);
		}
		self.grid.clear_wrapped();
		self.grid.clear_line_sizes(0, self.rows);
		self.scroll_top = 0;
		self.scroll_bottom = self.rows - 1;
		self.reset_lr_margins();
		self.cx = 0;
		self.cy = 0;
		self.wrap_pending = false;
	}
}
