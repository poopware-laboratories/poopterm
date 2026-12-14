//! Group surfaces, theme swatches and the primary action in Minimal Settings.
use super::{SettingsEditor, settings_pen::Pen, settings_view::*};
use crate::{
	render::{
		blend::blend,
		header::centered_text,
		optical::label_top,
		painter::ButtonStyle,
		scene::{Rect, Scene},
	},
	theme::{Theme, ThemeKind},
	ui::{
		bevel::dark,
		contrast::{TEXT, ratio},
		metrics::Corner,
		settings_layout::MAIN,
	},
};

pub(super) fn swatches(p: &mut Scene, editor: &SettingsEditor, s: usize) {
	let mut theme = Theme::from_kind(editor.theme);
	if editor.theme != ThemeKind::AmoledBlack {
		theme.override_colors(|i| editor.palette_overrides.get(i).copied().flatten());
	}
	for (i, color) in theme.palette.into_iter().enumerate() {
		let x = (24 + i * 23) * s;
		p.round_rect(x, MAIN.heading * s, 16 * s, 16 * s, 8 * s, color);
	}
}

pub(super) fn layout_groups(p: &mut Scene, style: ButtonStyle, fg: u32) {
	let (s, bg) = (style.scale, style.background);
	let fill = if dark(bg) {
		blend(bg, fg, 10)
	} else {
		blend(bg, 0xffffff, 185)
	};
	let line = blend(fill, fg, 23);
	let stride = VERTICAL_TABS_ROW - SHOW_TABS_ROW;
	for (first, last) in [
		(SHOW_TABS_ROW, COMPACT_TABS_ROW),
		(PADDING_ROW, CHROME_STYLE_ROW),
	] {
		let width = p.width.saturating_sub(24 * s);
		let height = (last - first + ROW_HEIGHT) * s;
		p.round_rect(
			12 * s,
			first * s,
			width,
			height,
			Corner::Popover.radius(s),
			fill,
		);
		for row in (first..last).step_by(stride) {
			let y = (row + (ROW_HEIGHT + stride) / 2) * s;
			p.rect(24 * s, y, width.saturating_sub(24 * s), s, line);
		}
	}
}

pub(super) fn footer(
	pen: &mut Pen,
	p: &mut Scene,
	rect: Rect,
	(label, status): (&str, &str),
	accent: u32,
	hovered: bool,
) {
	let (s, (x, y, w, h)) = (pen.scale, rect);
	let face = if hovered {
		blend(accent, pen.color, 38)
	} else {
		accent
	};
	let ink = if ratio(face, 0xffffff) >= TEXT {
		0xffffff
	} else {
		0
	};
	p.focusable(rect);
	p.round_rect(x, y, w, h, Corner::Button.radius(s), face);
	let center = (x + w / 2, y + h / 2);
	centered_text(p, pen.fonts, label, center, pen.px * 0.8, ink);
	let status = pen.fit(status, x.saturating_sub(32 * s), 0.68);
	let px = pen.px * 0.68;
	let (top, ascent) = label_top(pen.fonts, px, (y, h));
	p.text(pen.fonts, 24 * s, top, &status, px, ascent, pen.color);
}
