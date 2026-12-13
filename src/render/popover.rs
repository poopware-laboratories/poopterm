//! Popovers floating over the terminal: a panel with a text field, and rows
//! below it of which one may be selected.
use super::{
	bevel::{glossy, relief, shadow},
	blend::blend,
	glyphs::FontSet,
	header::{Rect, Style, centered_text, edge_of, line, pressed_fill},
	optical::label_top,
	scene::Scene,
};
use crate::ui::{
	bevel::{Look, dark, gloss_base, ink_on, panel, raised, sunken},
	metrics::{Corner, concentric},
	ui_font::{ellipsize_start_to_width, ellipsize_to_width, text_width},
};

pub(crate) struct Field<'a> {
	/// A filter or search, as opposed to a rename or confirmation.
	pub search: bool,
	pub rect: Rect,
	pub text: &'a str,
	/// Shown dim while the text is empty.
	pub placeholder: &'a str,
	/// Dim text at the field's right end, such as a count.
	pub trailing: Option<String>,
}

pub(crate) struct PopoverRow<'a> {
	pub rect: Rect,
	pub text: &'a str,
	/// Dim text at the row's right end, such as the command's shortcut.
	pub hint: Option<String>,
	pub selected: bool,
}

/// A square button in a popover: a glyph, lit when hovered, brighter when
/// on.
pub(crate) struct PopoverButton<'a> {
	pub rect: Rect,
	pub glyph: &'a str,
	pub hovered: bool,
	pub active: bool,
}

pub(crate) struct Popover<'a> {
	pub rect: Rect,
	pub style: Style,
	pub field: Field<'a>,
	pub rows: Vec<PopoverRow<'a>>,
	/// A dim line under the field, where rows would go.
	pub note: Option<(Rect, &'a str)>,
	/// Buttons beside the field.
	pub buttons: Vec<PopoverButton<'a>>,
}

impl Popover<'_> {
	/// The row hit by a point, if any; field taps and gaps are not rows.
	pub(crate) fn row_at(&self, (x, y): (usize, usize)) -> Option<usize> {
		self.rows.iter().position(|row| {
			let (left, top, width, height) = row.rect;
			(left..left.saturating_add(width)).contains(&x)
				&& (top..top.saturating_add(height)).contains(&y)
		})
	}
}

/// Inside a field or row, the room left of the text.
pub(super) const PADDING: usize = 12;

pub(crate) fn draw_popover(p: &mut Scene, fonts: &mut FontSet, popover: &Popover) {
	let (x, y, width, height) = popover.rect;
	let mut style = popover.style;
	if style.colors.look == Look::Minimal {
		let base = style.colors.raised;
		style.colors.bar = if dark(base) {
			blend(base, style.colors.fg, 16)
		} else {
			blend(base, 0xffffff, 182)
		};
		style.colors.separator = blend(style.colors.bar, style.colors.fg, 42);
		let colors = &mut style.colors;
		let keycap = blend(colors.bar, colors.fg, 15);
		colors.dim =
			crate::ui::contrast::readable(colors.dim, colors.fg, &[keycap], crate::ui::contrast::TEXT);
	}
	let (scale, colors) = (style.scale, style.colors);
	let radius = Corner::Popover.radius(scale);
	if colors.look == Look::Bevel {
		return draw_bevel_popover(p, fonts, popover);
	}
	p.round_rect(x, y, width, height, radius, colors.separator);
	// The fill, a pixel in, leaves the outline.
	let (inner_width, inner_height) = (
		width.saturating_sub(2 * scale),
		height.saturating_sub(2 * scale),
	);
	p.round_rect(
		x + scale,
		y + scale,
		inner_width,
		inner_height,
		concentric(radius, scale),
		colors.bar,
	);
	draw_field(p, fonts, style, &popover.field);
	let control = Corner::Control.radius(scale);
	for row in &popover.rows {
		let (x, y, width, height) = row.rect;
		if row.selected {
			let fill = if colors.look == Look::Minimal {
				super::minimal::selection(colors)
			} else {
				pressed_fill(colors)
			};
			p.round_rect(x, y, width, height, control, fill);
		}
		let taken = row_hint(p, fonts, style, row);
		let mut text_rect = row.rect;
		text_rect.2 = text_rect.2.saturating_sub(taken);
		row_text(p, fonts, style, text_rect, row.text, colors.fg);
	}
	for button in &popover.buttons {
		draw_button(p, fonts, style, button);
	}
	if let Some((rect, note)) = popover.note {
		row_text(p, fonts, style, rect, note, colors.dim);
	}
}

impl PopoverRow<'_> {
	/// Gives the row the hint `hints` has for its text.
	fn hinted(&mut self, hints: &impl Fn(&str) -> Option<String>) {
		self.hint = hints(self.text);
	}
}

impl Popover<'_> {
	/// Sets each row's hint from its text; the note row takes none.
	pub(crate) fn add_hints(&mut self, hints: impl Fn(&str) -> Option<String>) {
		for row in &mut self.rows {
			row.hinted(&hints);
		}
	}
}

/// Draws a row's hint against its right padding, cut to half the row, and
/// returns the width it takes, gap included, from the row's text.
fn row_hint(p: &mut Scene, fonts: &mut FontSet, style: Style, row: &PopoverRow) -> usize {
	if style.colors.look == Look::Minimal && row.selected {
		return row_hint_in(p, fonts, style, row, style.colors.fg);
	}
	row_hint_in(p, fonts, style, row, style.colors.dim)
}

/// Draws a row's hint in `color` as [`row_hint`] does.
fn row_hint_in(
	p: &mut Scene,
	fonts: &mut FontSet,
	mut style: Style,
	row: &PopoverRow,
	color: u32,
) -> usize {
	let Some(hint) = &row.hint else {
		return 0;
	};
	let (x, _, width, _) = row.rect;
	let keycap = style.colors.look == Look::Minimal;
	if keycap {
		style.px *= 0.86;
	}
	let px = style.px;
	let room = (width / 2).saturating_sub(2 * PADDING * style.scale);
	let shown = ellipsize_to_width(hint, room, |ch| fonts.advance(ch, px));
	let shown_width = text_width(&shown, |ch| fonts.advance(ch, px));
	let left = (x + width).saturating_sub(PADDING * style.scale + shown_width);
	if keycap && !shown.is_empty() {
		let s = style.scale;
		let y = row.rect.1 + row.rect.3.saturating_sub(20 * s) / 2;
		let colors = style.colors;
		let fill = if row.selected {
			blend(super::minimal::selection(colors), colors.bar, 100)
		} else {
			blend(colors.bar, colors.fg, 15)
		};
		p.round_rect(
			left - 5 * s,
			y,
			shown_width + 10 * s,
			20 * s,
			Corner::Chip.radius(s),
			fill,
		);
	}
	text_line(p, fonts, style, (left, row.rect), &shown, color);
	shown_width + PADDING * style.scale
}

/// Draws `button`: a rounded light under it when hovered or on, and its
/// glyph centered, dim until then.
fn draw_button(p: &mut Scene, fonts: &mut FontSet, style: Style, button: &PopoverButton) {
	let (scale, colors) = (style.scale, style.colors);
	let (x, y, width, height) = button.rect;
	let lit = button.hovered || button.active;
	if lit && colors.look == Look::Bevel {
		let (radius, shade) = (Corner::Control.radius(scale), dark(colors.bar));
		let face = if button.active {
			sunken(pressed_fill(colors), shade)
		} else {
			raised(colors.hover, shade)
		};
		relief(p, button.rect, radius, face, scale);
	} else if lit {
		let fill = if button.active {
			pressed_fill(colors)
		} else {
			colors.hover
		};
		p.round_rect(x, y, width, height, Corner::Control.radius(scale), fill);
	}
	let color = if lit { colors.fg } else { colors.dim };
	let center = (x + width / 2, y + height / 2);
	centered_text(p, fonts, button.glyph, center, style.px, color);
}

/// Draws `text` across a row, cut to fit inside its padding.
fn row_text(p: &mut Scene, fonts: &mut FontSet, style: Style, rect: Rect, text: &str, color: u32) {
	let room = rect.2.saturating_sub(2 * PADDING * style.scale);
	let text = ellipsize_to_width(text, room, |ch| fonts.advance(ch, style.px));
	let x = rect.0 + PADDING * style.scale;
	text_line(p, fonts, style, (x, rect), &text, color);
}

fn draw_field(p: &mut Scene, fonts: &mut FontSet, style: Style, field: &Field) {
	let (scale, px, colors) = (style.scale, style.px, style.colors);
	let (mut x, y, mut width, height) = field.rect;
	let control = Corner::Control.radius(scale);
	if colors.look == Look::Bevel {
		let well = sunken(field_face(colors.bar), dark(colors.bar));
		relief(p, field.rect, control, well, scale);
	} else if colors.look == Look::Minimal {
		if field.search && width >= 80 * scale {
			let at = (x + 10 * scale, y + height.saturating_sub(12 * scale) / 2);
			p.icon(
				at,
				super::window_icons::WindowIcon::Search,
				scale,
				colors.dim,
			);
			x += 18 * scale;
			width -= 18 * scale;
		}
	} else {
		p.round_rect(x, y, width, height, control, colors.hover);
	}
	let padding = PADDING * scale;
	let mut room = width.saturating_sub(2 * padding);
	if let Some(trailing) = &field.trailing {
		let shown = ellipsize_to_width(trailing, room / 2, |ch| fonts.advance(ch, px));
		let shown_width = text_width(&shown, |ch| fonts.advance(ch, px));
		let right = (x + width).saturating_sub(padding + shown_width);
		text_line(p, fonts, style, (right, field.rect), &shown, colors.dim);
		room = room.saturating_sub(shown_width + padding);
	}
	let caret = 2 * scale;
	if field.text.is_empty() {
		// Past the caret, which stands at the start.
		let (left, room) = (x + padding + 2 * caret, room.saturating_sub(2 * caret));
		let placeholder = ellipsize_to_width(field.placeholder, room, |ch| fonts.advance(ch, px));
		text_line(
			p,
			fonts,
			style,
			(left, field.rect),
			&placeholder,
			colors.dim,
		);
	}
	// The end of the text, where the caret is, stays in view.
	let text = ellipsize_start_to_width(field.text, room.saturating_sub(caret), |ch| {
		fonts.advance(ch, px)
	});
	text_line(p, fonts, style, (x + padding, field.rect), &text, colors.fg);
	let after = x + padding + text_width(&text, |ch| fonts.advance(ch, px));
	let (line_height, _) = line(fonts, px);
	let top = y + height.saturating_sub(line_height) / 2;
	let ink = if colors.look == Look::Minimal {
		super::minimal::accent(colors, colors.bar)
	} else {
		colors.fg
	};
	p.rect(after, top, caret, line_height, ink);
}

/// Draws `text` from `x`, centered down `rect`.
fn text_line(
	p: &mut Scene,
	fonts: &mut FontSet,
	style: Style,
	(x, (_, y, _, height)): (usize, Rect),
	text: &str,
	color: u32,
) {
	let (top, ascent) = label_top(fonts, style.px, (y, height));
	p.text(fonts, x, top, text, style.px, ascent, color);
}

/// Draws `popover` in the bevelled look: a raised panel casting a shadow
/// inside its frame, a sunken field, and the selected row glossy.
fn draw_bevel_popover(p: &mut Scene, fonts: &mut FontSet, popover: &Popover) {
	let (style, scale, colors) = (popover.style, popover.style.scale, popover.style.colors);
	let radius = Corner::Popover.radius(scale);
	shadow(p, popover.rect, radius, colors.raised, scale);
	let face = raised(colors.bar, dark(colors.bar));
	relief(p, panel(popover.rect, scale), radius, face, scale);
	draw_field(p, fonts, style, &popover.field);
	let control = Corner::Control.radius(scale);
	let selection = gloss_base(colors.bar, colors.accent);
	for row in &popover.rows {
		let (ink, hint) = if row.selected {
			glossy(p, row.rect, control, (selection, edge_of(selection)), scale);
			(ink_on(selection), ink_on(selection))
		} else {
			(colors.fg, colors.dim)
		};
		let taken = row_hint_in(p, fonts, style, row, hint);
		let mut text_rect = row.rect;
		text_rect.2 = text_rect.2.saturating_sub(taken);
		row_text(p, fonts, style, text_rect, row.text, ink);
	}
	for button in &popover.buttons {
		draw_button(p, fonts, style, button);
	}
	if let Some((rect, note)) = popover.note {
		row_text(p, fonts, style, rect, note, colors.dim);
	}
}

/// The face of a text field sunk into a popover over `bar`: darker than
/// the bar on a dark theme, near white on a light one.
pub(crate) fn field_face(bar: u32) -> u32 {
	if dark(bar) {
		blend(bar, 0x000000, 90)
	} else {
		blend(bar, 0xffffff, 200)
	}
}
