//! Draws characters of a DEC soft character set (DECDLD), scaling each
//! glyph's pixels to the cell.
use super::pen::Pen;
use crate::term::{
	Frame,
	soft_font::{Glyph, soft_position},
};

/// What a soft character with no loaded glyph shows: a reversed question
/// mark, as DEC terminals show one.
pub(crate) const UNDEFINED: char = '\u{2e2e}';

/// What `c` draws as: `None` for any other character, else the loaded
/// glyph with its size, or `None` inside for an undefined one.
pub(super) fn soft_glyph(frame: &Frame, c: char) -> Option<Option<(&Glyph, (usize, usize))>> {
	let position = soft_position(c)?;
	let font = frame.soft_font.as_deref();
	Some(font.and_then(|font| Some((font.glyph(position)?, font.size()))))
}

/// Draws `glyph`, `width`×`height` pixels, into the cell at `(x0, y0)`,
/// `span`×`ch` pixels; on a double-height row, as the half with
/// `rows_above` rows of the glyph's two above it.
pub(super) fn draw_soft(
	p: &mut impl Pen,
	glyph: &Glyph,
	(width, height): (usize, usize),
	(x0, y0): (usize, usize),
	(span, ch): (usize, usize),
	rows_above: Option<usize>,
	fg: u32,
) {
	let above = rows_above.unwrap_or(0);
	let total = ch * if rows_above.is_some() { 2 } else { 1 };
	let (clip_top, clip_bottom) = (above * ch, (above + 1) * ch);
	for (y, &bits) in glyph.iter().enumerate() {
		let top = (y * total / height).max(clip_top);
		let bottom = ((y + 1) * total / height).min(clip_bottom);
		let mut x = 0;
		while top < bottom && x < width {
			if bits & 1 << x == 0 {
				x += 1;
				continue;
			}
			let start = x;
			while x < width && bits & 1 << x != 0 {
				x += 1;
			}
			let left = start * span / width;
			let w = x * span / width - left;
			p.rect(x0 + left, y0 + top - clip_top, w, bottom - top, fg);
		}
	}
}
