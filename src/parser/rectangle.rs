//! VT400 rectangle operations: DECFRA fills a rectangle with a character,
//! DECERA and DECSERA erase one (DECSERA only what is not protected), and
//! DECCRA copies one; DECSACE chooses whether DECCARA and DECRARA read
//! their rectangle as a stream of characters or as a rectangle.
use super::params::ParamList;
use crate::term::{Cell, NO_EXTRA, Term};

/// Rows `top..=bottom` and columns `left..=right` of the screen, from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
	pub(super) top: usize,
	pub(super) left: usize,
	pub(super) bottom: usize,
	pub(super) right: usize,
}

impl Term {
	/// The rectangle `Pt ; Pl ; Pb ; Pr` starting at parameter `first`,
	/// counted from 1, with 0 or none meaning the screen's edges. Origin mode
	/// counts it from the margins; otherwise the margins do not matter. Past
	/// the screen (or the margins, in origin mode) a value means the last row
	/// or column. `None` when the rectangle ends before it starts.
	pub(super) fn rectangle(&self, params: &(impl ParamList + ?Sized), first: usize) -> Option<Rect> {
		let rect = self.corners(params, first);
		(rect.top <= rect.bottom && rect.left <= rect.right).then_some(rect)
	}

	/// The corners of [`Self::rectangle`], whether or not they make one: a
	/// stream may start right of where it ends on a later row.
	pub(super) fn corners(&self, params: &(impl ParamList + ?Sized), first: usize) -> Rect {
		let value = |i: usize| params.get(first + i).map_or(0, |p| usize::from(p[0]));
		let (top, left, last_row, last_col) = if self.origin_mode {
			(
				self.scroll_top,
				self.left_margin,
				self.scroll_bottom,
				self.right_margin,
			)
		} else {
			(0, 0, self.rows - 1, self.cols - 1)
		};
		let corner = |value: usize, origin: usize, last: usize, default: usize| match value {
			0 => default,
			value => (origin + value - 1).min(last),
		};
		Rect {
			top: corner(value(0), top, last_row, top),
			left: corner(value(1), left, last_col, left),
			bottom: corner(value(2), top, last_row, last_row),
			right: corner(value(3), left, last_col, last_col),
		}
	}

	/// DECFRA: fills the rectangle with `ch` (a printable Latin-1 code; 0
	/// means a space) in the current colors and attributes.
	pub(super) fn fill_rectangle(&mut self, params: &(impl ParamList + ?Sized)) {
		let code = params.get(0).map_or(0, |p| p[0]);
		let ch = match code {
			0 => ' ',
			32..=126 | 160..=255 => char::from(code as u8),
			_ => return,
		};
		let Some(rect) = self.rectangle(params, 1) else {
			return;
		};
		let cell = Cell {
			ch,
			width: 1,
			..self.styled_cell()
		};
		for y in rect.top..=rect.bottom {
			self.clear_row(y, rect.left, rect.right + 1);
			self.grid.fill(y, rect.left, rect.right + 1, cell);
		}
		self.repair_wide_rows(rect.top, rect.bottom + 1);
	}

	/// DECERA (every character) and DECSERA (`selective`) erase the
	/// rectangle at parameter 0. DECSERA erases only the characters, sparing
	/// protected ones while DECSCA's protection is in force; after SPA, as in
	/// xterm, it spares none.
	pub(super) fn erase_rectangle(&mut self, params: &(impl ParamList + ?Sized), selective: bool) {
		let Some(rect) = self.rectangle(params, 0) else {
			return;
		};
		for y in rect.top..=rect.bottom {
			if selective {
				self.erase_characters(y, rect.left, rect.right + 1, !self.iso_guard);
			} else {
				self.clear_row(y, rect.left, rect.right + 1);
			}
		}
		self.repair_wide_rows(rect.top, rect.bottom + 1);
	}

	/// DECCRA: copies the rectangle `Pts ; Pls ; Pbs ; Prs` (page `Pps`) to
	/// `Ptd ; Pld` (page `Ppd`), as it was before the copy. There is one page,
	/// so the page numbers do not matter. The copy is clipped like a
	/// rectangle; scaled text arrives as plain characters.
	pub(super) fn copy_rectangle(&mut self, params: &(impl ParamList + ?Sized)) {
		let Some(source) = self.rectangle(params, 0) else {
			return;
		};
		// The destination's top left corner; it reaches the screen's edges.
		let corner = [5, 6].map(|i| params.get(i).map_or(0, |p| p[0]));
		let Some(to) = self.rectangle(&corner[..], 0) else {
			return;
		};
		let rows = (source.bottom - source.top).min(to.bottom - to.top) + 1;
		let cols = (source.right - source.left).min(to.right - to.left) + 1;
		let copied: Vec<Vec<Cell>> = (0..rows)
			.map(|dy| self.grid[source.top + dy][source.left..source.left + cols].to_vec())
			.collect();
		for (dy, mut cells) in copied.into_iter().enumerate() {
			let y = to.top + dy;
			for cell in &mut cells {
				if self.extras.multicell(cell.extra).is_some() {
					let plain = std::sync::Arc::make_mut(&mut self.extras).with_multicell(cell.extra, None);
					cell.extra = plain.unwrap_or(NO_EXTRA);
				}
			}
			self.clear_row(y, to.left, to.left + cols);
			self.grid.row_upto(y, to.left + cols)[to.left..to.left + cols].copy_from_slice(&cells);
		}
		self.repair_wide_rows(to.top, to.top + rows);
	}

	/// DECSACE: 0 and 1 make DECCARA and DECRARA read a stream of
	/// characters, 2 a rectangle; other values change nothing.
	pub(super) fn select_attribute_extent(&mut self, mode: u16) {
		if let Ok(mode @ 0..=2) = u8::try_from(mode) {
			self.rectangular_extent = mode == 2;
			self.attribute_extent = mode;
		}
	}
}
