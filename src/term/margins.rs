//! Left and right margins (DECLRMM `?69`, DECSLRM `CSI Pl ; Pr s`): the
//! columns the cursor and text stay between, and scrolling the rectangle
//! they make with the top and bottom margins.
use super::{Cell, Term};

impl Term {
	/// Whether left or right margins narrow the screen.
	#[inline(always)]
	pub(crate) fn has_lr_margins(&self) -> bool {
		self.left_margin != 0 || self.right_margin + 1 != self.cols
	}

	/// Whether the cursor's column is between the margins, where line feeds
	/// at the bottom margin scroll.
	#[inline(always)]
	pub(crate) fn inside_lr_margins(&self) -> bool {
		(self.left_margin..=self.right_margin).contains(&self.cx)
	}

	/// The first column the cursor may reach moving left: the left margin
	/// from at or right of it, else the screen's edge.
	#[inline(always)]
	pub(crate) fn line_start(&self) -> usize {
		if self.cx >= self.left_margin {
			self.left_margin
		} else {
			0
		}
	}

	/// The last column the cursor may reach moving right: the right margin
	/// from at or left of it, else the screen's edge.
	#[inline(always)]
	pub(crate) fn line_end(&self) -> usize {
		let end = if self.cx <= self.right_margin {
			self.right_margin
		} else {
			self.cols - 1
		};
		if self.has_double_lines {
			end.min(self.row_end(self.cy))
		} else {
			end
		}
	}

	/// The first row the cursor may reach moving up: the top margin from
	/// at or below it, else the screen's top.
	pub(crate) fn first_row(&self) -> usize {
		if self.cy >= self.scroll_top {
			self.scroll_top
		} else {
			0
		}
	}

	/// The last row the cursor may reach moving down: the bottom margin
	/// from at or above it, else the screen's bottom.
	pub(crate) fn last_row(&self) -> usize {
		if self.cy <= self.scroll_bottom {
			self.scroll_bottom
		} else {
			self.rows - 1
		}
	}

	/// The column origin mode counts from.
	#[inline(always)]
	pub(crate) fn origin_column(&self) -> usize {
		if self.origin_mode {
			self.left_margin
		} else {
			0
		}
	}

	/// CR: to the left margin from at or right of it (always in origin
	/// mode), else to the first column. XTMARGINS changes where it goes:
	/// option 1 always uses the left margin, and option 2 uses column one
	/// from past the right margin.
	#[inline(always)]
	pub(crate) fn carriage_return(&mut self) {
		self.cx = if self.origin_mode {
			self.left_margin
		} else if self.margin_options & 2 != 0 && self.cx > self.right_margin {
			0
		} else if self.margin_options & 1 != 0 {
			self.left_margin
		} else {
			self.line_start()
		};
	}

	/// XTMARGINS: the options are the OR of their parameters; an explicit
	/// zero disables them all and unknown bits are dropped.
	pub(crate) fn set_margin_options(&mut self, options: impl Iterator<Item = u16>) {
		let mut value = 0;
		for option in options {
			if option == 0 {
				value = 0;
			} else {
				value |= option & 0b111;
			}
		}
		self.margin_options = value as u8;
	}

	/// DECSLRM, counted from 1: a left margin not left of the right one is
	/// ignored. Homes the cursor.
	pub(crate) fn set_lr_margins(&mut self, left: usize, right: usize) {
		let right = right.min(self.cols);
		if left >= right {
			return;
		}
		(self.left_margin, self.right_margin) = (left.saturating_sub(1), right - 1);
		self.wrap_pending = false;
		self.cx = self.origin_column();
		self.cy = if self.origin_mode { self.scroll_top } else { 0 };
	}

	/// Puts the margins back on the screen's edges.
	pub(crate) fn reset_lr_margins(&mut self) {
		(self.left_margin, self.right_margin) = (0, self.cols - 1);
	}

	/// Whether the cursor is inside the rectangle all four margins make.
	fn inside_margins(&self) -> bool {
		let vertical =
			self.margin_options & 4 != 0 || (self.scroll_top..=self.scroll_bottom).contains(&self.cy);
		self.inside_lr_margins() && vertical
	}

	/// ICH and DCH with left and right margins: the cells from the cursor to
	/// the right margin, and nothing from outside the margins.
	pub(crate) fn edit_characters(&mut self, count: usize, insert: bool) {
		if self.inside_lr_margins() {
			self.shift_columns(self.cy, self.cy, self.cx, count, insert);
		}
	}

	/// IL and DL with left and right margins: the rectangle from the
	/// cursor's row down, and nothing from outside it.
	pub(crate) fn edit_lines(&mut self, count: usize, insert: bool) {
		if self.inside_margins() {
			self.scroll_rectangle(self.cy, count, !insert);
		}
	}

	/// DECIC and DECDC: the columns from the cursor's to the right margin,
	/// in every row of the scroll region, and nothing from outside it.
	pub(crate) fn edit_columns(&mut self, count: usize, insert: bool) {
		if self.inside_margins() {
			self.shift_columns(self.scroll_top, self.scroll_bottom, self.cx, count, insert);
		}
	}

	/// SL and SR: shifts the rectangle inside the margins left or right,
	/// wherever the cursor is.
	pub(crate) fn shift_region(&mut self, count: usize, right: bool) {
		self.shift_columns(
			self.scroll_top,
			self.scroll_bottom,
			self.left_margin,
			count,
			right,
		);
	}

	/// DECBI: one column left, or at the left margin a column shift right
	/// of the rectangle; nothing at the screen's edge left of the margins.
	pub(crate) fn back_index(&mut self) {
		if self.cx != self.left_margin {
			self.cx = self.cx.saturating_sub(1);
		} else if self.inside_margins() {
			self.shift_region(1, true);
		}
	}

	/// DECFI: one column right, or at the right margin a column shift left
	/// of the rectangle; nothing at the screen's edge right of the margins.
	pub(crate) fn forward_index(&mut self) {
		if self.cx != self.right_margin {
			self.cx = (self.cx + 1).min(self.cols - 1);
		} else if self.inside_margins() {
			self.shift_region(1, false);
		}
	}

	/// Shifts cells `from` up to the right margin, in rows `top..=bottom`,
	/// right (`right`) or left by `count`. Cells pushed past either end are
	/// lost; the ones left behind are blanked.
	fn shift_columns(&mut self, top: usize, bottom: usize, from: usize, count: usize, right: bool) {
		let end = self.right_margin + 1;
		let count = count.min(end - from);
		let blank = self.blank();
		for y in top..=bottom {
			let base = y * self.cols;
			self.erase_images(base + from, base + end);
			self.erase_multicells_in_row(y, from, end);
			let cells = &mut self.grid.row_upto(y, end)[from..end];
			let kept = cells.len() - count;
			if right {
				cells.copy_within(..kept, count);
				Cell::fill(&mut cells[..count], blank);
			} else {
				cells.copy_within(count.., 0);
				Cell::fill(&mut cells[kept..], blank);
			}
		}
		self.repair_wide_rows(top, bottom + 1);
	}

	/// Scrolls rows `top` to the bottom margin, between the left and right
	/// margins, up (`up`) or down by `count`, blanking what they leave.
	/// Nothing goes to the scrollback.
	pub(crate) fn scroll_rectangle(&mut self, top: usize, count: usize, up: bool) {
		let bottom = self.scroll_bottom;
		let (left, end) = (self.left_margin, self.right_margin + 1);
		let count = count.min(bottom - top + 1);
		for y in top..=bottom {
			let base = y * self.cols;
			self.erase_images(base + left, base + end);
			self.erase_multicells_in_row(y, left, end);
		}
		let blank = self.blank();
		let rows: Vec<usize> = if up {
			(top..=bottom).collect()
		} else {
			(top..=bottom).rev().collect()
		};
		for (i, &y) in rows.iter().enumerate() {
			match rows.get(i + count) {
				Some(&from) => {
					let cells = self.grid[from][left..end].to_vec();
					self.grid.row_upto(y, end)[left..end].copy_from_slice(&cells);
				}
				None => self.grid.fill(y, left, end, blank),
			}
		}
		self.repair_wide_rows(top, bottom + 1);
	}
}

#[cfg(test)]
#[path = "margins_tests.rs"]
mod tests;
