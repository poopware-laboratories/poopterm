//! Rows of double-size characters (DECDWL, DECDHL). Each cell is drawn two
//! cells wide. DECDHL halves draw glyphs twice as tall, clipped to their
//! row: the top row shows the upper half, the bottom row the lower. DECDWL
//! glyphs keep their height and sit centered in their wider cell, since
//! glyphs scale the same both ways.
use super::{
	boxdraw::Drawn,
	glyphs::FontSet,
	grid::GridView,
	pen::{Ink, Pen},
};
use crate::term::LineSize;

/// The view a row of `size` is drawn with: cells twice as wide, and for a
/// DECDHL half, text twice as large with its baseline where the half shows it.
pub(super) fn double_view<'a>(view: &GridView<'a>, size: LineSize) -> GridView<'a> {
	let (cw, ch) = view.cell;
	let mut double = GridView {
		cell: (2 * cw, ch),
		..*view
	};
	if let Some(rows_above) = rows_above(size) {
		double.px = 2.0 * view.px;
		double.ascent = 2 * view.ascent - (rows_above * ch) as i32;
	}
	double
}

/// How many rows of a DECDHL character lie above this half: none for the
/// top, one for the bottom; `None` for rows that are not DECDHL halves.
pub(super) fn rows_above(size: LineSize) -> Option<usize> {
	match size {
		LineSize::DoubleTop => Some(0),
		LineSize::DoubleBottom => Some(1),
		LineSize::Single | LineSize::DoubleWidth => None,
	}
}

/// How many of a row's cells a double row shows.
pub(super) fn double_columns(cols: usize) -> usize {
	(cols / 2).max(1)
}

/// Draws a box drawing or block character on a DECDHL half: the character
/// is two rows tall, and only the part inside this row is drawn.
pub(super) fn draw_drawn_half(
	p: &mut impl Pen,
	fonts: &mut FontSet,
	c: char,
	(x0, y0): (usize, usize),
	(span, ch): (usize, usize),
	rows_above: usize,
	fg: u32,
) {
	let top = y0 as i32 - (rows_above * ch) as i32;
	let (clip_top, clip_bottom) = (y0 as i32, (y0 + ch) as i32);
	match fonts.drawn(c, (span, 2 * ch)) {
		Some(Drawn::Rects(rects)) => {
			for &(x, y, w, h) in rects {
				let (from, to) = (top + y as i32, top + (y + h) as i32);
				let (from, to) = (from.max(clip_top), to.min(clip_bottom));
				if from < to {
					p.rect(x0 + x, from as usize, w, (to - from) as usize, fg);
				}
			}
		}
		Some(Drawn::Bitmap {
			left,
			top: dy,
			glyph,
		}) => {
			let at = ((x0 + left) as i32, top + *dy as i32);
			let clip = (x0 as i32, clip_top, (x0 + span) as i32, clip_bottom);
			p.glyph(glyph, Ink::Drawn(c, (span, 2 * ch)), at, clip, false, fg);
		}
		None => {}
	}
}

#[cfg(test)]
#[path = "double_line_tests.rs"]
mod tests;
