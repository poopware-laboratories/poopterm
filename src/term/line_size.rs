//! Double-size lines (DECDHL, DECDWL, DECSWL): a row drawn with
//! characters twice as wide, and for DECDHL twice as tall, split into a top
//! and a bottom half on two rows. Such a row holds half the columns.
use super::Term;

/// How a row's characters are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LineSize {
	#[default]
	Single,
	/// DECDWL (`ESC # 6`).
	DoubleWidth,
	/// DECDHL top half (`ESC # 3`).
	DoubleTop,
	/// DECDHL bottom half (`ESC # 4`).
	DoubleBottom,
}

impl Term {
	/// `ESC # 3`, `4`, `5` or `6` on the cursor's row. A row turning double
	/// loses its second half, and the cursor stays on the first.
	pub(crate) fn set_line_size(&mut self, size: LineSize) {
		let y = self.cy;
		self.grid.set_line_size(y, size);
		if size != LineSize::Single {
			self.has_double_lines = true;
			let half = self.double_line_end() + 1;
			self.erase_images(self.idx(half, y), self.idx(0, y + 1));
			self.clear_row(y, half, self.cols);
			self.repair_wide_rows(y, y + 1);
			self.cx = self.cx.min(half - 1);
		}
	}

	/// After a resize: double lines lose what lies past their new half.
	pub(crate) fn cut_double_lines(&mut self) {
		if !self.has_double_lines {
			return;
		}
		let half = self.double_line_end() + 1;
		for y in 0..self.rows {
			if self.grid.line_size(y) != LineSize::Single {
				self.clear_row(y, half, self.cols);
				self.repair_wide_rows(y, y + 1);
			}
		}
	}

	/// The last column a double line holds.
	#[inline]
	pub(crate) fn double_line_end(&self) -> usize {
		(self.cols / 2).max(1) - 1
	}

	/// The last column row `y` holds: half the screen on double lines.
	#[inline(always)]
	pub(crate) fn row_end(&self, y: usize) -> usize {
		if self.has_double_lines {
			self.double_row_end(y)
		} else {
			self.cols - 1
		}
	}

	/// [`Term::row_end`] once some row is double: kept out of line, since
	/// most terminals never see one.
	#[cold]
	#[inline(never)]
	fn double_row_end(&self, y: usize) -> usize {
		if self.grid.line_size(y) == LineSize::Single {
			self.cols - 1
		} else {
			self.double_line_end()
		}
	}
}
