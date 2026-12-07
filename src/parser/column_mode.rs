//! DECCOLM (`CSI ? 3 h/l`): selecting 80 or 132 columns. Poopterm keeps
//! the window's size, as it does for XTWINOPS resizes, and applies the
//! rest of what the VT510 manual describes: the screen is erased (unless
//! DECNCSM is set), the margins reset and the cursor goes home. Only with
//! `?40` set, as in xterm.
use crate::term::Term;

impl Term {
	pub(super) fn select_columns(&mut self, wide: bool) {
		if !self.column_switching {
			return;
		}
		self.wide_columns = wide;
		// DECNCSM came with the VT510.
		if !(self.keep_text_on_columns && self.conformance >= 5) {
			self.clear_range(0, self.rows * self.cols);
			self.clear_kitty_placements(false);
		}
		self.scroll_top = 0;
		self.scroll_bottom = self.rows - 1;
		self.reset_lr_margins();
		(self.cx, self.cy) = (0, 0);
		self.wrap_pending = false;
	}
}
