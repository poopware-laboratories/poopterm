//! What a resize does to the rows: a screen made shorter than the cursor's
//! row sends the lines above it into history, as a line feed at the
//! bottom would, and a taller screen takes them back from history, so the
//! cursor stays on its line and turning a phone (or dragging a window)
//! shorter and back leaves the screen as it was. While a full-screen
//! program runs, the same is done to the shell's saved screen.
//!
//! A new width reflows the shell's screen and history (`reflow`): lines
//! auto-wrap split are joined and wrapped again, the cursor stays on its
//! character, and prompt marks and images follow their lines. A
//! full-screen program's own screen is cut instead; it draws it again.
use super::{
	Cell, Term,
	grid::Grid,
	reflow::{Cursor, rewrap},
};

impl Term {
	/// Before the screen shrinks to `rows`: the lines above the cursor that
	/// would not fit go to history.
	pub(super) fn keep_cursor_line(&mut self, rows: usize) {
		self.on_shell_screen(|term| {
			let push = (term.cy + 1).saturating_sub(rows);
			if push > 0 {
				term.scroll_region_up(push);
				term.cy -= push;
			}
		});
	}

	/// After the screen grew from `old` rows: as many lines as there is
	/// room for come back from history, above what is on screen.
	pub(super) fn take_back_history(&mut self, old: usize) {
		self.on_shell_screen(|term| {
			let pull = term.rows.saturating_sub(old).min(term.scrollback.len());
			if pull == 0 {
				return;
			}
			let pad = term.padding();
			term.grid.scroll_down(0, term.rows - 1, pull, pad);
			for y in (0..pull).rev() {
				let wrapped = term
					.scrollback
					.wrapped(term.scrollback.len().wrapping_sub(1));
				let Some(line) = term.scrollback.pop_back() else {
					break;
				};
				term.grid.row_upto(y, line.len())[..line.len()].copy_from_slice(&line);
				term.grid.set_wrapped(y, wrapped);
			}
			term.cy += pull;
			term.scroll_images(pull as isize);
			term.scroll_offset = term.scroll_offset.min(term.scrollback.len());
		});
	}

	/// Runs `change` on the shell's screen: the one shown, or, while a
	/// full-screen program has the alternate screen, the one saved for its
	/// return, swapped in with its cursor and images for the call.
	pub(super) fn on_shell_screen(&mut self, change: impl FnOnce(&mut Term)) {
		let Some((grid, cx, cy, saved_a, saved_b)) = self.primary_screen.take() else {
			return change(self);
		};
		let alternate = std::mem::replace(&mut self.grid, grid);
		let cursor = (self.cx, self.cy);
		(self.cx, self.cy) = (cx, cy);
		std::mem::swap(&mut self.images, &mut self.primary_images);
		change(self);
		std::mem::swap(&mut self.images, &mut self.primary_images);
		let grid = std::mem::replace(&mut self.grid, alternate);
		self.primary_screen = Some((grid, self.cx, self.cy, saved_a, saved_b));
		(self.cx, self.cy) = cursor;
	}

	/// Rewraps the shell's history and screen (swapped in by
	/// [`Term::on_shell_screen`]) from the current width to `cols` columns
	/// and `rows` rows. `pending` is the shell cursor's pending wrap; the
	/// one after the reflow is returned.
	pub(super) fn reflow(&mut self, cols: usize, rows: usize, pending: bool) -> bool {
		let pad = self.padding();
		let history = self.scrollback.len();
		let last = (0..self.rows).rev().find(|&y| self.grid.used(y) > 0);
		let last = last.unwrap_or(0).max(self.cy);
		let mut old: Vec<(&[Cell], bool)> = Vec::with_capacity(history + last + 1);
		for row in 0..history {
			let cells = self.scrollback.get(row).unwrap_or_default();
			old.push((cells, self.scrollback.wrapped(row)));
		}
		for y in 0..=last {
			old.push((&self.grid[y][..self.grid.used(y)], self.grid.wrapped(y)));
		}
		let cursor = Cursor {
			row: history + self.cy,
			col: self.cx,
			pending,
		};
		let out = rewrap(&old, self.cols, cols, cursor, pad);
		drop(old);
		// The screen ends with the text, or with the cursor's row when the
		// text below it would push it off the top.
		let top = out.rows.len().saturating_sub(rows).min(out.cursor.row);
		let base = self.history_base;
		self.scrollback.clear();
		let mut full = vec![pad; cols];
		for (cells, wrapped) in &out.rows[..top] {
			if self.scrollback_limit == 0 {
				self.history_base += 1;
				continue;
			}
			full[..cells.len()].copy_from_slice(cells);
			full[cells.len()..].fill(pad);
			let (evicted, _) = self
				.scrollback
				.push(&full, cells.len(), pad, self.scrollback_limit);
			self.history_base += evicted;
			self.scrollback.set_last_wrapped(*wrapped);
		}
		let mut grid = Grid::new(cols, rows, pad);
		for (y, (cells, wrapped)) in out.rows[top..].iter().take(rows).enumerate() {
			grid.row_upto(y, cells.len())[..cells.len()].copy_from_slice(cells);
			grid.set_wrapped(y, *wrapped);
		}
		self.grid = grid;
		let old_cy = self.cy;
		(self.cx, self.cy) = (out.cursor.col, out.cursor.row - top);
		// Rows below the text keep their distance from its last row.
		let ends = out.rows.len();
		let starts = &out.starts;
		self.shell.remap_rows(|row| match row.checked_sub(base) {
			Some(old) => {
				base
					+ starts
						.get(old)
						.copied()
						.unwrap_or_else(|| ends + old - starts.len())
			}
			None => row,
		});
		self.scroll_images(self.cy as isize - old_cy as isize);
		self.scroll_offset = self.scroll_offset.min(self.scrollback.len());
		out.cursor.pending
	}
}
