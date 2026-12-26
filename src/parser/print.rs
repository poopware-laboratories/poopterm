//! Printable characters and C0/C1 control execution.
use std::sync::Arc;

use super::{cluster::join_marks, narrow};
use crate::vt::Text;
use crate::{
	graphics::kitty::PLACEHOLDER,
	term::{Cell, NO_EXTRA, Term, attr, style},
};

impl Term {
	#[inline(always)]
	pub(super) fn apply_print(&mut self, c: char) {
		let c = if self.charsets.translates() {
			self.charsets.translate(c, self.national_mode)
		} else {
			c
		};
		let width = crate::width::width(c).min(self.cols);
		let mut template = self.styled_cell();
		if c == PLACEHOLDER {
			self.name_image(&mut template);
		}
		self.print_styled(c, width, template);
	}

	/// Kitty Unicode placeholders keep the image and placement ids as the
	/// client set them, in place of the colors they were set as.
	#[cold]
	fn name_image(&mut self, template: &mut Cell) {
		template.fg = self.fg_id;
		if self.underline_color.is_some() {
			template.extra = Arc::make_mut(&mut self.extras)
				.with_underline_color(template.extra, Some(self.underline_id))
				.unwrap_or_default();
		}
	}

	/// Auto-wrap: marks the cursor's row as continuing on the next, unless
	/// left and right margins cut it short, and moves down a line. Kept out
	/// of line: it runs once a row, the printing around it once a character.
	#[inline(never)]
	fn wrap_to_next_row(&mut self) {
		if !self.has_lr_margins() {
			self.grid.set_wrapped(self.cy, true);
		}
		self.linefeed();
	}

	#[inline(always)]
	fn print_styled(&mut self, c: char, width: usize, template: Cell) {
		if self.attach_to_previous(c, width) || width == 0 {
			return;
		}
		// A cursor addressed past a double line's half prints at its end.
		if self.has_double_lines {
			self.cx = self.cx.min(self.row_end(self.cy));
		}
		// Text wraps at the right margin, or at the screen's edge right of it.
		let mut end = self.line_end() + 1;
		if self.wrap_pending || self.cx + width > end {
			if self.auto_wrap {
				self.wrap_to_next_row();
				self.cx = self.left_margin;
				end = self.line_end() + 1;
				// A double line's half may end left of the margin.
				self.cx = self.cx.min(end.saturating_sub(width));
			} else {
				self.cx = end.saturating_sub(width);
			}
		}
		self.wrap_pending = false;
		if self.has_multicells {
			// Lower rows of scaled text are skipped; text over a top row
			// erases the whole block.
			self.skip_lower_rows(width);
			self.erase_multicells_in_row(self.cy, self.cx, self.cx + width);
			// Skipping can carry the cursor past the right margin; the line
			// then ends where the character does.
			end = (self.line_end() + 1).max(self.cx + width).min(self.cols);
		}
		let (x, y, cols) = (self.cx, self.cy, self.cols);
		let i = self.idx(x, y);
		if self.insert_mode {
			// Cells pushed past the right margin are lost.
			let count = width.min(end - x);
			self.erase_multicells_for_shift(x, y, count, true);
			self.grid[y].copy_within(x..end - count, x + count);
			self.clear_row(y, x, x + count);
			self.repair_wide_rows(y, y + 1);
		}
		self.erase_images(i, i + width);
		let blank = self.blank();
		// Other halves of wide characters are never padding, so only the new
		// cells can extend the row.
		let row = self.grid.row_upto(y, x + width);
		// Remove both halves when overwriting a wide character.
		if row[x].width == 0 && x > 0 {
			row[x - 1] = blank;
		}
		if row[x].width == 2 && x + 1 < cols {
			row[x + 1] = blank;
		}
		if width == 2 && x + 2 < cols && row[x + 1].width == 2 {
			row[x + 2] = blank;
		}
		row[x] = Cell {
			ch: c,
			width: width as u8,
			..template
		};
		if width == 2 && x + 1 < cols {
			row[x + 1] = Cell {
				width: 0,
				..template
			};
		}
		self.wrap_pending = x + width >= end;
		self.cx = (x + width).min(end - 1);
		self.last_printed = Some(c);
	}

	/// Prints text without C0 or C1 controls with one style lookup. Equivalent
	/// to calling [`Term::apply_print`] per character.
	pub(super) fn print_text(&mut self, text: Text<'_>) {
		crate::cpu::dispatch!(self.print_text_with(text));
	}

	/// The body of [`Term::print_text`], compiled into each variant.
	#[inline(always)]
	pub(super) fn print_text_with(&mut self, text: Text<'_>) {
		let template = self.styled_cell();
		let blank = self.blank();
		let general = self.charsets.translates()
			|| self.insert_mode
			|| self.has_multicells
			|| self.has_double_lines
			|| self.has_lr_margins()
			|| self.has_sixel_images();
		let mut chars = text.chars();
		while let Some(c) = chars.next() {
			debug_assert!(c >= ' ' && !('\u{80}'..='\u{9f}').contains(&c));
			let width = crate::width::width(c).min(self.cols);
			if general || c == PLACEHOLDER {
				self.apply_print(c);
				continue;
			}
			if width == 0 || self.wrap_pending || self.cx + width > self.cols {
				self.print_styled(c, width, template);
				continue;
			}
			if self.attach_to_previous(c, width) {
				continue;
			}
			// Resolve the row and style once for the whole segment. Zero-width
			// marks and margin handling return to the general path above.
			let cols = self.cols;
			let mut x = self.cx;
			let y = self.cy;
			// Marked as used once the segment's end is known.
			let row = &mut self.grid.row_unmarked(y)[..cols];
			// Cells inside the segment are all rewritten; only wide characters
			// cut by its edges need repair.
			if row[x].width == 0 && x > 0 {
				row[x - 1] = blank;
			}
			// Narrow characters in a row; the fast path is tried after a few, so
			// text with wide characters rarely pays for misses.
			let mut narrow_run = 0;
			let (mut c, mut width) = (c, width);
			// Whole cells, built once: `spacer` is the template with width 0,
			// the right half of wide characters.
			let spacer = Cell {
				width: 0,
				..template
			};
			let (narrow, wide) = (Cell { width: 1, ..spacer }, Cell { width: 2, ..spacer });
			let cells = &mut *row;
			loop {
				Cell::put(&mut cells[x], if width == 2 { wide } else { narrow }, c);
				if width == 2 {
					cells[x + 1] = spacer;
				}
				x += width;
				narrow_run = if width == 1 { narrow_run + 1 } else { 0 };
				while narrow_run >= narrow::RUN
					&& let Some(chunk) = chars.as_bytes().first_chunk()
				{
					let Some((len, used, last)) = narrow::print_chunk(chunk, &mut cells[x..], narrow) else {
						narrow_run = 0;
						break;
					};
					chars.advance(len);
					(x, c) = (x + used, last);
				}
				// Peek: a character that does not fit goes to the general path.
				let before = chars.clone();
				let Some(next) = chars.next() else {
					break;
				};
				let next_width = crate::width::width(next).min(cols);
				if next_width == 0 || x + next_width > cols || next == PLACEHOLDER {
					// Marks join the character just written, and the run goes on
					// after them without setting up the segment again.
					let rest = before.as_text();
					let (used, resumed) = join_marks(&mut self.extras, &mut cells[x - width], rest, cols - x);
					chars = rest.split_at(used).1.chars();
					let Some(resumed) = resumed else {
						break;
					};
					(c, width) = resumed;
					continue;
				}
				(c, width) = (next, next_width);
			}
			if x < cols && row[x].width == 0 {
				row[x] = blank;
			}
			self.grid.mark_used(y, x);
			self.last_printed = Some(c);
			self.wrap_pending = x >= cols;
			self.cx = x.min(cols - 1);
		}
	}

	/// Prints a run of printable ASCII (`0x20..=0x7e`). Equivalent to calling
	/// [`Term::apply_print`] per byte, but resolves the cell style once and
	/// fills each row segment in one pass.
	#[inline(always)]
	pub(crate) fn print_ascii(&mut self, mut bytes: &[u8]) {
		if self.charsets.translates()
			|| self.insert_mode
			|| self.has_multicells
			|| self.has_double_lines
			|| self.has_lr_margins()
		{
			for &byte in bytes {
				self.apply_print(byte as char);
			}
			return;
		}
		// Only the first character can join a cluster (after a ZWJ).
		if let Some((&first, rest)) = bytes.split_first()
			&& self.attach_to_previous(first as char, 1)
		{
			bytes = rest;
		}
		let template = self.styled_cell();
		while !bytes.is_empty() {
			if self.wrap_pending {
				if self.auto_wrap {
					self.cx = 0;
					self.wrap_to_next_row();
				} else {
					// Without wrap, each character overwrites the last column.
					bytes = &bytes[bytes.len() - 1..];
				}
			}
			self.wrap_pending = false;
			let (x, y, cols) = (self.cx, self.cy, self.cols);
			let count = (cols - x).min(bytes.len());
			if self.has_sixel_images() {
				let i = self.idx(x, y);
				self.erase_images(i, i + count);
			}
			let blank = self.blank();
			// The other halves are never padding: only the run extends the row.
			let row = self.grid.row_upto(y, x + count);
			// Remove the other half of wide characters cut by the run's edges.
			if row[x].width == 0 && x > 0 {
				row[x - 1] = blank;
			}
			if row[x + count - 1].width == 2 && x + count < cols {
				row[x + count] = blank;
			}
			super::ascii::write(&mut row[x..x + count], &bytes[..count], template);
			self.last_printed = Some(bytes[count - 1] as char);
			bytes = &bytes[count..];
			self.wrap_pending = x + count >= cols;
			self.cx = (x + count).min(cols - 1);
		}
	}

	/// A blank cell carrying the current colors and attributes, with bold
	/// brightening, reverse video and dim already applied, and their
	/// [`style`] bits in its extra. Concealed text keeps its colors; drawing
	/// hides it.
	#[inline]
	pub(crate) fn styled_cell(&mut self) -> Cell {
		let mut fg = self.fg;
		let mut bg = self.bg;
		let mut bits = 0;
		if self.bold {
			bits = style::BOLD;
			if let Some(index) = (0..8).find(|&index| self.indexed_color(index as u8) == fg) {
				fg = self.indexed_color((index + 8) as u8);
				bits |= style::BRIGHTENED;
			}
		}
		if self.reverse {
			std::mem::swap(&mut fg, &mut bg);
			bits |= style::INVERSE;
		}
		if bits != self.active_style {
			self.restyle(bits);
		}
		if self.attrs & attr::DIM != 0 {
			fg = crate::render::blend::blend(bg, fg, 160);
		}
		Cell {
			attrs: self.attrs,
			fg,
			bg,
			extra: self.active_extra,
			..Cell::default()
		}
	}

	/// Points the active extra at new style bits. Kept out of line: styles
	/// change once per SGR at most, cells are printed far more often.
	#[cold]
	fn restyle(&mut self, bits: u8) {
		self.active_style = bits;
		self.update_active_extra();
	}

	/// Appends zero-width marks (and anything after a ZWJ) to the previous
	/// cell's cluster. Returns true when `c` was consumed that way.
	#[inline(always)]
	fn attach_to_previous(&mut self, c: char, width: usize) -> bool {
		let mut x = if self.wrap_pending {
			self.cx
		} else if self.cx > 0 {
			self.cx - 1
		} else {
			return false;
		};
		let row = &self.grid[self.cy];
		if row[x].width == 0 {
			x = x.saturating_sub(1);
		}
		let extra = row[x].extra;
		if self.has_multicells
			&& let Some(part) = self.extras.multicell(extra)
		{
			if width != 0 && !part.text.ends_with('\u{200d}') {
				return false;
			}
			self.extend_multicell(x, self.cy, c);
			return true;
		}
		// Fast path: most cells have no marks, so nothing can join them.
		if width != 0 && (extra == NO_EXTRA || self.extras.marks(extra).last() != Some(&'\u{200d}')) {
			return false;
		}
		self.join_mark(x, extra, c);
		true
	}

	/// Adds `c` to the marks of cell `x` in the cursor row, which hold `extra`.
	/// Kept out of line so the checks above stay small enough to inline.
	#[cold]
	#[inline(never)]
	fn join_mark(&mut self, x: usize, extra: u16, c: char) {
		// Repeated marks are cached; only a miss needs the table unique.
		let id = match self.extras.remembered_mark(extra, c) {
			None => Arc::make_mut(&mut self.extras).with_mark(extra, c),
			hit => hit,
		};
		if let Some(id) = id {
			self.grid.row_upto(self.cy, x + 1)[x].extra = id;
		}
	}

	#[inline]
	pub(super) fn apply_execute(&mut self, byte: u8) {
		// A TAB leaves a pending wrap for the next character, as xterm does.
		if matches!(byte, 8 | 10..=13) {
			self.wrap_pending = false;
		}
		match byte {
			// SO and SI lock G1 or G0 into GL; SS2 and SS3 map G2 or G3
			// for one character.
			0x0e => self.charsets.gl = 1,
			0x0f => self.charsets.gl = 0,
			0x8e => self.charsets.single_shift = Some(2),
			0x8f => self.charsets.single_shift = Some(3),
			7 => self.bell = true,
			0x84 => self.linefeed(),
			// NEL: whether it scrolls depends on the column it starts from.
			0x85 => {
				self.linefeed();
				self.carriage_return();
			}
			0x88 => self.tab_stops[self.cx] = true,
			0x8d => self.reverse_index(),
			b'\n' | 0x0b | 0x0c => {
				self.linefeed();
				// LNM: line feeds also return the carriage.
				if self.newline_mode {
					self.carriage_return();
				}
			}
			b'\r' => self.carriage_return(),
			0x08 => self.backspace(),
			b'\t' => {
				if self.wrap_pending {
					if !(self.more_fix && self.auto_wrap) {
						return;
					}
					self.wrap_to_next_row();
					self.cx = self.left_margin;
					self.wrap_pending = false;
				}
				let end = self.line_end();
				self.cx = (self.cx + 1..=end)
					.find(|&col| self.tab_stops[col])
					.unwrap_or(end)
			}
			_ => {}
		}
	}
}

impl Term {
	/// BS, stopping at the left margin from inside it; with reverse
	/// wraparound the line's start leads to the right margin of the line
	/// above, stopping at the top margin as cursor up does, unless the
	/// extended mode wraps it to the bottom.
	fn backspace(&mut self) {
		let top = self.first_row();
		let start = self.line_start();
		let extended = self.reverse_wrap_extended;
		let wraps = (self.reverse_wrap || extended) && self.auto_wrap;
		if self.cx == start && wraps && (self.cy > top || extended) {
			self.cy = if self.cy > top {
				self.cy - 1
			} else {
				self.last_row()
			};
			self.cx = self.right_margin.min(self.row_end(self.cy));
		} else if self.cx > start {
			self.cx -= 1;
		}
	}
}

/// Maps ASCII to the DEC Special Graphics (line drawing) character set.
pub(crate) fn dec_graphic(c: char) -> char {
	match c {
		'_' => ' ',
		'`' => '◆',
		'a' => '▒',
		'b' => '␉',
		'c' => '␌',
		'd' => '␍',
		'e' => '␊',
		'f' => '°',
		'g' => '±',
		'h' => '␤',
		'i' => '␋',
		'j' => '┘',
		'k' => '┐',
		'l' => '┌',
		'm' => '└',
		'n' => '┼',
		'o' => '⎺',
		'p' => '⎻',
		'q' => '─',
		'r' => '⎼',
		's' => '⎽',
		't' => '├',
		'u' => '┤',
		'v' => '┴',
		'w' => '┬',
		'x' => '│',
		'y' => '≤',
		'z' => '≥',
		'{' => 'π',
		'|' => '≠',
		'}' => '£',
		'~' => '·',
		_ => c,
	}
}

#[cfg(test)]
#[path = "print_tests.rs"]
mod tests;
