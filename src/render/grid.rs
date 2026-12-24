//! Draws the visible part of a terminal grid (cells, cursor, highlights, images).
use super::{
	blend::blend,
	boxdraw::{self, Drawn},
	cell_joins::{Join, join, may_join},
	double_line::{double_columns, double_view, draw_drawn_half, rows_above},
	fit::{fit_left, fit_scale},
	glyphs::{FontSet, Presentation, Shape, joins},
	multicell::draw_multicell,
	padding::extend_padding,
	painter::glyph_top,
	pen::{Ink, Pen},
	soft_glyphs::{UNDEFINED, draw_soft, soft_glyph},
};
use crate::{
	fonts::FontStyle,
	graphics::{Placement, Rect, kitty::PLACEHOLDER},
	term::{Cell, CursorShape, Frame, LineSize, NO_EXTRA, attr},
	ui::selection::{CellPoint, Selection},
};

/// Everything needed to draw one terminal viewport.
#[derive(Clone, Copy)]
pub(crate) struct GridView<'a> {
	pub frame: &'a Frame,
	/// Pixel position of the top-left cell.
	pub origin: (usize, usize),
	/// Cell width and height in pixels.
	pub cell: (usize, usize),
	pub px: f32,
	pub ascent: i32,
	pub scale: usize,
	/// Cells with this background are skipped; the caller already cleared to it.
	pub default_bg: u32,
	pub link_color: u32,
	pub selection_colors: (u32, u32),
	pub match_colors: (u32, u32),
	pub selection: Option<Selection>,
	pub search_match: Option<Selection>,
	/// Unfocused windows draw a hollow block cursor.
	pub focused: bool,
	/// The area around the grid that edge cell backgrounds extend into.
	pub padding: Option<Rect>,
	/// An inactive pane's colors keep this share of themselves, out of 255,
	/// and give the rest to the default background.
	pub dim: Option<u32>,
}

impl GridView<'_> {
	/// `color` as this view shows it: moved toward the default background
	/// when the view is dimmed.
	#[inline]
	pub(crate) fn dimmed(&self, color: u32) -> u32 {
		match self.dim {
			Some(weight) => blend(self.default_bg, color, weight),
			None => color,
		}
	}
}

fn contains(range: Option<Selection>, point: CellPoint) -> bool {
	range.is_some_and(|range| range.contains(point))
}

/// Images with a lower z-index are drawn under non-default cell backgrounds
/// too, not only under text (kitty graphics protocol).
const UNDER_BACKGROUNDS: i32 = i32::MIN / 2;

/// What part of a cell to draw: images can sit between backgrounds and text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
	All,
	Backgrounds,
	Text,
}

/// Draws the rows of `view` for which `rows` is true (all rows if `None`).
/// Glyphs and images are clipped to their row, so each row can be redrawn
/// alone.
pub(crate) fn draw_grid(
	p: &mut impl Pen,
	fonts: &mut FontSet,
	view: &GridView,
	rows: Option<&[bool]>,
) {
	p.use_fonts(fonts.id());
	let frame = view.frame;
	let mut images: Vec<&Placement> = frame.images.iter().collect();
	// Equal z: the lower image id is lower; Sixel images count as id 0.
	images.sort_by_key(|image| (image.z, image.kitty.map_or(0, |id| id.image)));
	let wanted = |row: usize| rows.is_none_or(|rows| rows[row]);
	for row in (0..frame.rows).filter(|&row| wanted(row)) {
		p.begin_row(row);
		extend_padding(p, view, row);
		if images.is_empty() {
			draw_row(p, fonts, view, row, Layer::All);
			draw_placeholders(p, view, row);
		} else {
			let clip = row_clip(p, view, row);
			draw_images(p, view, &images, clip, |z| z < UNDER_BACKGROUNDS);
			draw_row(p, fonts, view, row, Layer::Backgrounds);
			draw_images(p, view, &images, clip, |z| {
				(UNDER_BACKGROUNDS..0).contains(&z)
			});
			draw_row(p, fonts, view, row, Layer::Text);
			draw_placeholders(p, view, row);
			draw_images(p, view, &images, clip, |z| z >= 0);
		}
		draw_extra_cursors(p, view, row);
	}
	p.end_grid(frame.rows);
}

/// Draws the kitty extra cursors whose cell is in `row` over the text.
fn draw_extra_cursors(p: &mut impl Pen, view: &GridView, row: usize) {
	let frame = view.frame;
	let start = frame.extra_cursors.partition_point(|&(r, _, _)| r < row);
	let end = frame.extra_cursors.partition_point(|&(r, _, _)| r <= row);
	let (cw, ch) = view.cell;
	let thick = 2 * view.scale.max(1);
	for &(_, col, shape) in &frame.extra_cursors[start..end] {
		let x = view.origin.0 + col * cw;
		let y = view.origin.1 + row * ch;
		let cell = &frame.row(row)[col.min(frame.cols - 1)];
		let width = cw * usize::from(cell.width.max(1));
		let color = frame.colors.cursor.or(cell.fg, cell.fg);
		match shape {
			CursorShape::Bar => p.rect(x, y, thick, ch, color),
			CursorShape::Underline => p.rect(x, y + ch.saturating_sub(thick), width, thick, color),
			CursorShape::Block => {
				let line = view.scale.max(1);
				p.rect(x, y, width, line, color);
				p.rect(x, y + ch.saturating_sub(line), width, line, color);
				p.rect(x, y, line, ch, color);
				p.rect(x + width.saturating_sub(line), y, line, ch, color);
			}
		}
	}
}

/// Draws the image slices of the Unicode placeholder cells in `row`, where
/// their text would be.
fn draw_placeholders(p: &mut impl Pen, view: &GridView, row: usize) {
	let (cw, ch) = view.cell;
	let row_clip = row_clip(p, view, row);
	for cell in view.frame.placeholders_in(row) {
		let (x, y) = (view.origin.0 + cell.col * cw, view.origin.1 + row * ch);
		let clip = Rect {
			x,
			y,
			width: cw.min((row_clip.x + row_clip.width).saturating_sub(x)),
			height: row_clip.height,
		};
		// The image's top-left cell sits up and left of this one.
		let at = (
			x as isize - (cell.slot.1 * cw) as isize,
			y as isize - (cell.slot.0 * ch) as isize,
		);
		p.placement(clip, &cell.placement(view.cell), at, view.cell);
	}
}

fn draw_row(p: &mut impl Pen, fonts: &mut FontSet, view: &GridView, row: usize, layer: Layer) {
	let frame = view.frame;
	let absolute_row = frame.first_row + row;
	let size = frame.line_size(row);
	let double;
	let (view, cells) = if size == LineSize::Single {
		(view, frame.row(row))
	} else {
		double = double_view(view, size);
		(&double, &frame.row(row)[..double_columns(frame.cols)])
	};
	let may_join = layer != Layer::Backgrounds && may_join(cells);
	let shaped = if layer != Layer::Backgrounds && size == LineSize::Single {
		shaped_row(view, cells, row, fonts)
	} else {
		vec![None; cells.len()]
	};
	// A ligature reaches over the cells before it, whose backgrounds would
	// paint over it: they go first.
	let reaches =
		|(cell, shaped): (&Cell, &Option<_>)| shaped.is_some() && cell.bg != view.default_bg;
	if layer == Layer::All && cells.iter().zip(&shaped).any(reaches) {
		draw_row(p, fonts, view, row, Layer::Backgrounds);
		draw_row(p, fonts, view, row, Layer::Text);
		return;
	}
	// Right to left, so a wide glyph is drawn after the cell it spills into.
	for (col, cell) in cells.iter().enumerate().rev() {
		// Concealed text is drawn in its background color, cursor and
		// selection included, as if it had been printed that way.
		let concealed;
		let cell = if cell.attrs & attr::CONCEAL != 0 {
			concealed = Cell {
				fg: cell.bg,
				..*cell
			};
			&concealed
		} else {
			cell
		};
		let point = CellPoint {
			row: absolute_row,
			col,
		};
		let is_cursor = frame.cursor == Some((col, row));
		let solid_block = is_cursor && view.focused && frame.cursor_shape == CursorShape::Block;
		let colors = &frame.colors;
		let (fg, bg) = if contains(view.selection, point) {
			// Dynamic selection colors are reverse video.
			let (default_fg, default_bg) = view.selection_colors;
			(
				colors.selection_foreground.or(default_fg, cell.bg),
				colors.selection_background.or(default_bg, cell.fg),
			)
		} else if contains(view.search_match, point) {
			view.match_colors
		} else if solid_block {
			(
				colors.cursor_text.or(cell.bg, cell.bg),
				colors.cursor.or(cell.fg, cell.fg),
			)
		} else if frame.guide == Some(row) {
			(cell.fg, blend(cell.bg, cell.fg, 24))
		} else {
			(cell.fg, cell.bg)
		};
		let (fg, bg) = if view.dim.is_some() {
			(view.dimmed(fg), view.dimmed(bg))
		} else {
			(fg, bg)
		};
		let joined = if !may_join {
			Join::Alone
		} else {
			join(
				cells,
				col,
				|cell, chars| cell_chars(frame, cell, chars),
				|chars| fonts.cluster(chars, view.px).is_some(),
			)
		};
		draw_cell(
			p,
			fonts,
			view,
			cell,
			(col, row),
			(fg, bg),
			layer,
			(&joined, cells),
			size,
			shaped[col],
		);
		if is_cursor && !solid_block && layer != Layer::Backgrounds {
			draw_cursor(p, view, cell, (col, row));
		}
	}
}

/// Appends the characters of `cell` and its marks, unless it is part of a
/// block of scaled text.
fn cell_chars(frame: &Frame, cell: &Cell, chars: &mut Vec<char>) -> bool {
	if cell.extra == NO_EXTRA {
		chars.push(cell.ch);
		return true;
	}
	if frame.multicell(cell).is_some() {
		return false;
	}
	chars.push(cell.ch);
	chars.extend_from_slice(frame.marks(cell));
	true
}

/// The pixels of grid row `row` inside the surface.
fn row_clip(p: &impl Pen, view: &GridView, row: usize) -> Rect {
	let (cw, ch) = view.cell;
	let (left, top) = (view.origin.0, view.origin.1 + row * ch);
	let (width, height) = p.size();
	Rect {
		x: left,
		y: top,
		width: (view.frame.cols * cw).min(width.saturating_sub(left)),
		height: ch.min(height.saturating_sub(top)),
	}
}

/// Glyphs chosen by shaping plain cell runs, one per cell. Only runs with a
/// programming-ligature candidate are shaped, and only when every cell is
/// ordinary: no marks, links, decorations, cursor, selection or soft glyph.
/// A run ends at a blank, so how a word looks depends on nothing around it,
/// neither the rest of its line nor the window's width.
fn shaped_row(
	view: &GridView,
	cells: &[Cell],
	row: usize,
	fonts: &mut FontSet,
) -> Vec<Option<(u16, FontStyle)>> {
	let style = |cell: &Cell| FontStyle {
		bold: view.frame.bold(cell),
		italic: cell.attrs & attr::ITALIC != 0,
	};
	let singles = fonts.shape_singles();
	let mut shaped = vec![None; cells.len()];
	let mut chars = Vec::new();
	let mut start = 0;
	while start < cells.len() {
		let first = &cells[start];
		let mut end = start;
		while end < cells.len()
			&& joins_run(view, cells, row, end)
			&& style(&cells[end]) == style(first)
			&& (cells[end].fg, cells[end].bg) == (first.fg, first.bg)
		{
			end += 1;
		}
		chars.clear();
		chars.extend(cells[start..end].iter().map(|cell| cell.ch));
		if chars.len() >= 2
			&& chars
				.iter()
				.any(|&ch| ch == 'w' || ch.is_ascii_punctuation())
			&& let Some((glyphs, synth)) = fonts.shape_cells(&chars, style(first))
		{
			for (slot, &(glyph, changed)) in shaped[start..end].iter_mut().zip(glyphs) {
				*slot = changed.then_some((glyph, synth));
			}
			start = end;
			continue;
		}
		// Stylistic sets, zero, small caps and the like substitute one
		// character; runs only cover ligature candidates.
		end = end.max(start + 1);
		if singles {
			for (slot, cell) in shaped[start..end].iter_mut().zip(&cells[start..end]) {
				if has_own_glyph(view, cell) {
					*slot = fonts.shape_single(cell.ch, style(cell));
				}
			}
		}
		start = end;
	}
	shaped
}

/// Whether `cell` draws one character of the terminal's font, whatever its
/// colors and decorations: a feature that substitutes single characters
/// applies to it under the cursor or a selection too.
fn has_own_glyph(view: &GridView, cell: &Cell) -> bool {
	cell.width == 1
		&& cell.ch != ' '
		&& (cell.extra == NO_EXTRA
			|| (view.frame.marks(cell).is_empty() && view.frame.multicell(cell).is_none()))
		&& cell.ch != PLACEHOLDER
		&& !boxdraw::covers(cell.ch)
		&& soft_glyph(view.frame, cell.ch).is_none()
}

/// Whether the cell at `at` may be part of a shaped run.
fn joins_run(view: &GridView, cells: &[Cell], row: usize, at: usize) -> bool {
	let cell = &cells[at];
	let point = CellPoint {
		row: view.frame.first_row + row,
		col: at,
	};
	has_own_glyph(view, cell)
		&& !(cell.extra != NO_EXTRA && view.frame.is_link(cell))
		&& cell.attrs
			& (attr::UNDERLINE
				| attr::DOUBLE_UNDERLINE
				| attr::STRIKE
				| attr::OVERLINE
				| attr::CONCEAL
				| attr::BLINK)
			== 0
		&& view.frame.cursor != Some((at, row))
		&& view.frame.guide != Some(row)
		&& !contains(view.selection, point)
		&& !contains(view.search_match, point)
}

#[allow(clippy::too_many_arguments)]
fn draw_cell(
	p: &mut impl Pen,
	fonts: &mut FontSet,
	view: &GridView,
	cell: &Cell,
	(col, row): (usize, usize),
	(fg, bg): (u32, u32),
	layer: Layer,
	(joined, cells): (&Join, &[Cell]),
	size: LineSize,
	shaped: Option<(u16, FontStyle)>,
) {
	let (cw, ch) = view.cell;
	let line = view.scale.max(1);
	let x0 = view.origin.0 + col * cw;
	let y0 = view.origin.1 + row * ch;
	if bg != view.default_bg && layer != Layer::Text {
		p.rect(x0, y0, cw, ch, bg);
	}
	if layer == Layer::Backgrounds {
		return;
	}
	if cell.attrs & (attr::UNDERLINE | attr::DOUBLE_UNDERLINE) != 0 {
		let color = match cell.extra {
			NO_EXTRA => fg,
			_ => view
				.frame
				.underline_color(cell)
				.map_or(fg, |color| view.dimmed(color)),
		};
		if cell.attrs & attr::UNDERLINE != 0 {
			p.rect(x0, y0 + ch.saturating_sub(2 * view.scale), cw, line, color);
		}
		if cell.attrs & attr::DOUBLE_UNDERLINE != 0 {
			p.rect(x0, y0 + ch.saturating_sub(4 * view.scale), cw, line, color);
		}
	}
	if cell.attrs & attr::OVERLINE != 0 {
		p.rect(x0, y0 + view.scale, cw, line, fg);
	}
	if cell.attrs & attr::STRIKE != 0 {
		p.rect(x0, y0 + ch / 2, cw, line, fg);
	}
	if (cell.ch == ' ' && cell.extra == NO_EXTRA)
		|| cell.width == 0
		|| cell.ch == PLACEHOLDER
		|| *joined == Join::Second
	{
		return;
	}
	let style = FontStyle {
		bold: view.frame.bold(cell),
		italic: cell.attrs & attr::ITALIC != 0,
	};
	if cell.extra != NO_EXTRA
		&& let Some(part) = view.frame.multicell(cell)
	{
		// A block's first column draws its row; the other columns only
		// have backgrounds and lines.
		if part.dx == 0 {
			draw_multicell(p, fonts, view, part, (x0, y0), style, fg);
		}
		return;
	}
	let columns = match joined {
		Join::First { columns, .. } => *columns,
		_ => usize::from(cell.width),
	};
	let span = cw * columns;
	let (top, bottom) = (y0 as i32, (y0 + ch) as i32);
	let marks = match cell.extra {
		NO_EXTRA => &[][..],
		_ => view.frame.marks(cell),
	};
	let presentation = Presentation::of(marks);
	let cluster: Vec<char> = if let Join::First { chars, .. } = joined {
		chars.clone()
	} else if joins(marks) {
		std::iter::once(cell.ch)
			.chain(marks.iter().copied())
			.collect()
	} else {
		Vec::new()
	};
	let soft = soft_glyph(view.frame, cell.ch);
	let shape = if let Some((glyph, synth)) = shaped {
		Shape::Glyph(glyph, synth)
	} else if soft == Some(None) {
		Shape::Char(UNDEFINED, presentation)
	} else if !cluster.is_empty() && fonts.cluster(&cluster, view.px).is_some() {
		Shape::Cluster(&cluster)
	} else {
		Shape::Char(cell.ch, presentation)
	};
	let half = rows_above(size);
	if let Some(Some((glyph, pixels))) = soft {
		draw_soft(p, glyph, pixels, (x0, y0), (span, ch), half, fg);
	} else if boxdraw::covers(cell.ch) {
		match half {
			Some(above) => draw_drawn_half(p, fonts, cell.ch, (x0, y0), (span, ch), above, fg),
			None => draw_drawn(p, fonts, cell.ch, (x0, y0), (span, ch), fg),
		}
	} else {
		let glyph = fonts.shaped_style(shape, view.px, style);
		let m = &glyph.metrics;
		// Synthetic italic may lean past the cell by up to a sixth of the
		// glyph's height; a shaped ligature may reach into the cells before
		// it. Both overhangs are wanted, not oversized glyphs to shrink.
		let lean = if style.italic {
			m.height.div_ceil(6) as i32
		} else {
			0
		};
		let shaped = matches!(shape, Shape::Glyph(..));
		// DECDHL glyphs are two rows tall and clipped to this one.
		let tall = half.is_some();
		if shaped
			|| (m.xmin >= -lean
				&& m.xmin + m.width as i32 <= span as i32 + lean
				&& (tall || m.height <= ch + 1))
		{
			let left = if size == LineSize::DoubleWidth {
				// Centered in a cell twice its width.
				(span as i32 - m.width as i32) / 2
			} else {
				m.xmin
			};
			let origin = (x0 as i32 + left, glyph_top(glyph, y0, view.ascent));
			let left_overhang = if shaped { (-m.xmin).max(0) as i32 } else { 0 };
			let right_overhang = if shaped {
				(origin.0 + m.width as i32 - (x0 + span) as i32).max(0)
			} else {
				0
			};
			let overhang = lean.max(left_overhang).max(right_overhang);
			let clip = (
				x0 as i32 - overhang,
				top,
				(x0 + span) as i32 + overhang,
				bottom,
			);
			p.glyph(glyph, Ink::Text(shape, view.px, style), origin, clip, fg);
		} else {
			let style = (style, fg, shape);
			let next = cells.get(col + 1);
			draw_oversized(p, fonts, view, span, (x0, y0), style, next);
		}
	}
	if cell.extra == NO_EXTRA {
		return;
	}
	if view.frame.is_link(cell) {
		p.rect(
			x0,
			y0 + ch.saturating_sub(2 * view.scale),
			span,
			line,
			view.link_color,
		);
	}
	// A joined cluster drew its marks as part of its glyph.
	let marks = if let Shape::Cluster(_) = shape {
		&[][..]
	} else {
		marks
	};
	for &mark in marks {
		// Joiners, variation selectors and tags are invisible.
		if matches!(
			mark,
			'\u{200d}' | '\u{fe0e}' | '\u{fe0f}' | '\u{e0020}'..='\u{e007f}'
		) {
			continue;
		}
		let glyph = fonts.glyph_style(mark, view.px, style);
		let lean = if style.italic {
			glyph.metrics.height.div_ceil(6) as i32
		} else {
			0
		};
		let x = x0 as i32 + (cw as i32 - glyph.metrics.width as i32) / 2;
		let origin = (x, glyph_top(glyph, y0, view.ascent));
		let ink = Ink::Text(Shape::Char(mark, Presentation::Default), view.px, style);
		p.glyph(
			glyph,
			ink,
			origin,
			(x0 as i32 - lean, top, (x0 + cw) as i32 + lean, bottom),
			fg,
		);
	}
}

/// Draws a box drawing, block, Braille or Powerline character, made to fit
/// the cell exactly.
#[inline(never)]
fn draw_drawn(
	p: &mut impl Pen,
	fonts: &mut FontSet,
	ch: char,
	(x0, y0): (usize, usize),
	cell: (usize, usize),
	fg: u32,
) {
	match fonts.drawn(ch, cell) {
		Some(Drawn::Rects(rects)) => {
			for &(x, y, w, h) in rects {
				p.rect(x0 + x, y0 + y, w, h, fg);
			}
		}
		Some(Drawn::Bitmap { left, top, glyph }) => {
			let (x, y) = ((x0 + left) as i32, (y0 + top) as i32);
			let clip = (
				x0 as i32,
				y0 as i32,
				(x0 + cell.0) as i32,
				(y0 + cell.1) as i32,
			);
			p.glyph(glyph, Ink::Drawn(ch, cell), (x, y), clip, fg);
		}
		None => {}
	}
}

/// Draws a font glyph whose ink is wider or taller than its cell: it spills
/// into a blank neighbor, or else shrinks.
#[cold]
fn draw_oversized(
	p: &mut impl Pen,
	fonts: &mut FontSet,
	view: &GridView,
	span: usize,
	(x0, y0): (usize, usize),
	(style, fg, shape): (FontStyle, u32, Shape),
	next: Option<&Cell>,
) {
	let (cw, ch) = view.cell;
	let (top, bottom) = (y0 as i32, (y0 + ch) as i32);
	let next_blank =
		next.is_some_and(|next| next.ch == ' ' && next.extra == NO_EXTRA && next.width == 1);
	let glyph = fonts.shaped_style(shape, view.px, style);
	let metrics = glyph.metrics;
	let lean = if style.italic {
		metrics.height.div_ceil(6)
	} else {
		0
	};
	let overflows =
		metrics.xmin < 0 || metrics.xmin + metrics.width as i32 > span as i32 + lean as i32;
	let room = if overflows && next_blank && span == cw {
		span + cw + 2 * lean
	} else {
		span + 2 * lean
	};
	// A pixel of slack keeps ordinary letters whose ink barely pokes out
	// at full size; that pixel is clipped as before.
	let scale = fit_scale((metrics.width, metrics.height), (room + 1, ch + 1));
	let px = if scale < 1.0 {
		view.px * scale
	} else {
		view.px
	};
	let glyph = if scale < 1.0 {
		fonts.shaped_style(shape, px, style)
	} else {
		glyph
	};
	let (left, y) = if overflows || scale < 1.0 {
		let height = glyph.metrics.height as i32;
		(
			fit_left(glyph.metrics.xmin, glyph.metrics.width, room),
			glyph_top(glyph, y0, view.ascent).clamp(top, (bottom - height).max(top)),
		)
	} else {
		(glyph.metrics.xmin, glyph_top(glyph, y0, view.ascent))
	};
	p.glyph(
		glyph,
		Ink::Text(shape, px, style),
		(x0 as i32 + left, y),
		(x0 as i32, top, (x0 + room) as i32, bottom),
		fg,
	);
}

/// Underline, bar, or (when unfocused) hollow block cursors, drawn over the cell.
fn draw_cursor(p: &mut impl Pen, view: &GridView, cell: &Cell, (col, row): (usize, usize)) {
	let (cw, ch) = view.cell;
	let x = view.origin.0 + col * cw;
	let y = view.origin.1 + row * ch;
	let thick = 2 * view.scale.max(1);
	let width = cw * usize::from(cell.width.max(1));
	let color = view.frame.colors.cursor.or(cell.fg, cell.fg);
	match (view.frame.cursor_shape, view.focused) {
		(CursorShape::Bar, _) => p.rect(x, y, thick, ch, color),
		(CursorShape::Underline, _) => p.rect(x, y + ch.saturating_sub(thick), width, thick, color),
		(CursorShape::Block, _) => {
			let line = view.scale.max(1);
			p.rect(x, y, width, line, color);
			p.rect(x, y + ch.saturating_sub(line), width, line, color);
			p.rect(x, y, line, ch, color);
			p.rect(x + width.saturating_sub(line), y, line, ch, color);
		}
	}
}

/// Draws the images whose z-index is in `layer`, in order, inside `clip`.
fn draw_images(
	p: &mut impl Pen,
	view: &GridView,
	images: &[&Placement],
	clip: Rect,
	layer: impl Fn(i32) -> bool,
) {
	let frame = view.frame;
	let (cw, ch) = view.cell;
	let (left, top) = view.origin;
	for image in images.iter().filter(|image| layer(image.z)) {
		let at = (
			(left + image.col * cw) as isize,
			top as isize + (image.row + frame.scroll_offset as isize) * ch as isize,
		);
		p.placement(clip, image, at, view.cell);
	}
}

#[cfg(test)]
#[path = "decoration_tests.rs"]
mod decoration_tests;
