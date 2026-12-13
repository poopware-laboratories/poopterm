//! The status bar: flat, in the header's colors, with text at both ends.
use super::{
	glyphs::FontSet,
	header::{Edge, Rect, Style, draw_bar},
	optical::label_top,
	scene::Scene,
	window_icons::WindowIcon,
};
use crate::ui::{
	bevel::Look,
	ui_font::{ellipsize_to_width, text_width},
};

pub(crate) struct StatusBar {
	pub rect: Rect,
	pub icon: Option<WindowIcon>,
	pub style: Style,
	/// The text at the left and its color.
	pub left: (String, u32),
	/// The text at the right and its color; it keeps its room first.
	pub right: (String, u32),
}

pub(crate) fn draw_status_bar(p: &mut Scene, fonts: &mut FontSet, bar: &StatusBar) {
	let (x, y, width, height) = bar.rect;
	let (scale, px, colors) = (bar.style.scale, bar.style.px, bar.style.colors);
	if colors.look == Look::Bevel {
		draw_bar(p, bar.rect, scale, colors.bar, Edge::Above);
	} else if colors.look == Look::Minimal {
		p.rect(x, y, width, height, colors.raised);
	} else {
		p.rect(x, y, width, height, colors.bar);
		p.rect(x, y, width, scale, colors.separator);
	}
	// Centered below the edge along the top, which is one row per scale.
	let band = (y + scale, height.saturating_sub(scale));
	let (top, ascent) = label_top(fonts, px, band);
	let (padding, gap) = (12 * scale, 24 * scale);
	let mut advance = |ch| fonts.advance(ch, px);
	let room = width.saturating_sub(2 * padding);
	let right = ellipsize_to_width(&bar.right.0, room, &mut advance);
	let right_width = text_width(&right, &mut advance);
	let left_room = room.saturating_sub(right_width + gap);
	let mut start = x + padding;
	let icon = bar
		.icon
		.filter(|_| left_room >= 36 * scale && height >= 12 * scale);
	let inset = if icon.is_some() { 18 * scale } else { 0 };
	let left = ellipsize_to_width(&bar.left.0, left_room - inset, &mut advance);
	if let Some(icon) = icon
		&& !left.is_empty()
	{
		p.icon((start, y + height / 2 - 6 * scale), icon, scale, bar.left.1);
		start += inset;
	}
	p.text(fonts, start, top, &left, px, ascent, bar.left.1);
	let right_x = (x + width).saturating_sub(padding + right_width);
	p.text(fonts, right_x, top, &right, px, ascent, bar.right.1);
}
