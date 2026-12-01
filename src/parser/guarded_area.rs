//! ISO guarded areas (ECMA-48 SPA and EPA, `ESC V` and `ESC W`): the
//! characters printed between them are protected, and while that protection
//! is in force ED, EL and ECH erase around them. DECSCA's protection guards
//! only against DECSED and DECSEL, so it switches this back off.
use crate::term::Term;

impl Term {
	/// SPA: protects what is printed next, from ED, EL and ECH too.
	pub(super) fn start_guarded_area(&mut self) {
		self.iso_guard = true;
		self.protected = true;
		self.update_active_extra();
	}

	/// EPA: what is printed next is no longer protected.
	pub(super) fn end_guarded_area(&mut self) {
		self.protected = false;
		self.update_active_extra();
	}

	/// ED around guarded characters: below (0), above (1) or all (2).
	pub(super) fn guarded_erase_display(&mut self, mode: u16) {
		let (x, y, rows, cols) = (self.cx.min(self.cols - 1), self.cy, self.rows, self.cols);
		match mode {
			0 => {
				self.erase_unguarded(y, x, cols);
				(y + 1..rows).for_each(|row| self.erase_unguarded(row, 0, cols));
			}
			1 => {
				(0..y).for_each(|row| self.erase_unguarded(row, 0, cols));
				self.erase_unguarded(y, 0, x + 1);
			}
			2 => {
				(0..rows).for_each(|row| self.erase_unguarded(row, 0, cols));
				self.clear_kitty_placements(false);
			}
			_ => return,
		}
		self.repair_wide_rows(0, rows);
	}

	/// EL around guarded characters: from the cursor (0), up to it (1), or
	/// the whole line (2).
	pub(super) fn guarded_erase_line(&mut self, mode: u16) {
		let (x, y, cols) = (self.cx.min(self.cols - 1), self.cy, self.cols);
		match mode {
			0 => self.erase_unguarded(y, x, cols),
			1 => self.erase_unguarded(y, 0, x + 1),
			2 => self.erase_unguarded(y, 0, cols),
			_ => return,
		}
		self.repair_wide_rows(y, y + 1);
	}

	/// ECH around guarded characters: `count` cells from the cursor, guarded
	/// ones included in the count.
	pub(super) fn guarded_erase_chars(&mut self, count: usize) {
		let (x, y) = (self.cx, self.cy);
		self.erase_unguarded(y, x, x + count);
	}

	/// Blanks the cells in columns `from..to` of row `y` as ED does, run by
	/// run, leaving the guarded ones.
	fn erase_unguarded(&mut self, y: usize, from: usize, to: usize) {
		let to = to.min(self.cols);
		let mut x = from;
		while x < to {
			if self.guarded(x, y) {
				x += 1;
				continue;
			}
			let start = x;
			while x < to && !self.guarded(x, y) {
				x += 1;
			}
			self.clear_row(y, start, x);
		}
	}

	/// Whether the cell is protected; a wide character's spacer is when the
	/// character is. Cells past the row's used end hold nothing to guard.
	fn guarded(&self, x: usize, y: usize) -> bool {
		if x >= self.grid.used(y) {
			return false;
		}
		let x = if x > 0 && self.grid[y][x].width == 0 {
			x - 1
		} else {
			x
		};
		self.extras.protected(self.grid[y][x].extra)
	}
}
