//! What the terminal grid draws with: a [`Painter`] puts the pixels down at
//! once, and a GPU renderer takes the same calls to draw them itself.
use super::{
	glyphs::{Glyph, Shape},
	images::draw_placement,
	painter::Painter,
};
use crate::{
	fonts::FontStyle,
	graphics::{Placement, Rect},
};

/// What a glyph bitmap shows, for a renderer that draws glyphs itself.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
	not(test),
	expect(dead_code, reason = "the GPU renderer reads it next (#22)")
)]
pub(crate) enum Ink<'a> {
	/// Font text at a pixel size and style: one character, or a cluster a
	/// font joins.
	Text(Shape<'a>, f32, FontStyle),
	/// A box drawing, block, Braille or Powerline character made to fill a
	/// cell of this size.
	Drawn(char, (usize, usize)),
	/// A character of window chrome text, from the UI fonts, at a pixel size.
	Ui(char, f32),
	/// A character of monospace chrome text, from the UI fonts' mono face.
	Mono(char, f32),
	/// A window button's icon at a scale.
	Icon(super::window_icons::WindowIcon, usize),
}

pub(crate) trait Pen {
	/// The surface's width and height in pixels.
	fn size(&self) -> (usize, usize);

	fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32);

	/// Fills `(x, y, w, h)` with `color`, its corners rounded to `radius`
	/// and antialiased as [`super::shapes::round_rect`] paints them.
	fn round_rect(&mut self, rect: (usize, usize, usize, usize), radius: usize, color: u32);

	/// Draws `glyph`, the bitmap of `ink`, with its top-left corner at
	/// `origin`, clipped to `clip` (left, top, right, bottom).
	#[allow(clippy::too_many_arguments)]
	fn glyph(
		&mut self,
		glyph: &Glyph,
		ink: Ink,
		origin: (i32, i32),
		clip: (i32, i32, i32, i32),
		color: u32,
	);

	/// Draws the part of an image inside `clip`, its top-left corner at `at`.
	fn placement(
		&mut self,
		clip: Rect,
		placement: &Placement,
		at: (isize, isize),
		cell: (usize, usize),
	);

	/// The [`Ink::Text`] from here on comes from the fonts with this
	/// [`super::glyphs::FontSet::id`].
	fn use_fonts(&mut self, _id: u32) {}

	/// Grid row `row` is drawn next, until the next row or the grid's end.
	fn begin_row(&mut self, _row: usize) {}

	/// The grid, of `rows` rows, is drawn.
	fn end_grid(&mut self, _rows: usize) {}
}

impl Pen for Painter<'_> {
	fn size(&self) -> (usize, usize) {
		(self.width, self.height)
	}

	fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
		Painter::rect(self, x, y, w, h, color);
	}

	fn round_rect(&mut self, (x, y, w, h): (usize, usize, usize, usize), radius: usize, color: u32) {
		Painter::round_rect(self, x, y, w, h, radius, color);
	}

	#[inline]
	fn glyph(
		&mut self,
		glyph: &Glyph,
		_: Ink,
		origin: (i32, i32),
		clip: (i32, i32, i32, i32),
		color: u32,
	) {
		Painter::glyph(self, glyph, origin, clip, color);
	}

	fn placement(
		&mut self,
		clip: Rect,
		placement: &Placement,
		at: (isize, isize),
		cell: (usize, usize),
	) {
		draw_placement(self.pixels, self.width, clip, placement, at, cell);
	}
}

/// Forwards drawing to a pen but not where grid rows begin and end: for
/// grids the pen must not keep rows of, as a split tab draws several.
pub(crate) struct Untracked<'a, P: Pen>(pub &'a mut P);

impl<P: Pen> Pen for Untracked<'_, P> {
	fn size(&self) -> (usize, usize) {
		self.0.size()
	}

	fn use_fonts(&mut self, id: u32) {
		self.0.use_fonts(id);
	}

	fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
		self.0.rect(x, y, w, h, color);
	}

	fn round_rect(&mut self, rect: (usize, usize, usize, usize), radius: usize, color: u32) {
		self.0.round_rect(rect, radius, color);
	}

	fn glyph(
		&mut self,
		glyph: &Glyph,
		ink: Ink,
		origin: (i32, i32),
		clip: (i32, i32, i32, i32),
		color: u32,
	) {
		self.0.glyph(glyph, ink, origin, clip, color);
	}

	fn placement(
		&mut self,
		clip: Rect,
		placement: &Placement,
		at: (isize, isize),
		cell: (usize, usize),
	) {
		self.0.placement(clip, placement, at, cell);
	}
}
