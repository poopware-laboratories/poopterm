//! Text and widgets shared by the Settings window's pages.
use super::settings_view::ROW_HEIGHT;
use crate::render::{
	bevel, bevel_controls,
	blend::blend,
	header::centered_text,
	optical::label_top,
	painter::ButtonStyle,
	scene::{Rect, Scene},
};
use crate::ui::{
	bevel::Look,
	bevel_controls::Palette,
	metrics::Corner,
	settings_layout::{FOOTER, controls},
	ui_font::ellipsize_to_width,
};

/// The switch of `row` in a window `width` physical pixels wide: 34 by 20,
/// 24 from the right edge, centered on the row's 40 pixels.
pub(super) fn switch_rect(width: usize, row: usize, s: usize) -> Rect {
	(width.saturating_sub(58 * s), (row + 10) * s, 34 * s, 20 * s)
}

/// The knob of a switch whose track is `track`: 16 across, two pixels in
/// from the track's left end, or from its right end when `on`.
pub(super) fn knob_rect((x, y, w, _): Rect, on: bool, s: usize) -> Rect {
	let knob = 16 * s;
	let left = if on { x + w - 2 * s - knob } else { x + 2 * s };
	(left, y + 2 * s, knob, knob)
}

/// Where a click flips the switch of `row`: the switch with eight pixels
/// either side, across the whole row.
pub(super) fn switch_hit(width: usize, row: usize, s: usize) -> Rect {
	hit_around(switch_rect(width, row, s), row, s)
}

/// The click area of the switch drawn at `rect` in `row`.
pub(super) fn hit_around((x, _, w, _): Rect, row: usize, s: usize) -> Rect {
	(x.saturating_sub(8 * s), row * s, w + 16 * s, ROW_HEIGHT * s)
}

/// The blur switch of `row`: as [`switch_rect`], but ending 16 pixels
/// left of the stepper's minus button on the same row.
pub(super) fn blur_switch_rect(width: usize, row: usize, s: usize) -> Rect {
	let from_right = controls(width / s.max(1)) + 16 + 34;
	let (_, y, w, h) = switch_rect(width, row, s);
	(width.saturating_sub(from_right * s), y, w, h)
}

/// The segmented control of `row` in a window `width` physical pixels
/// wide: 156 by 28, 24 from the right edge, centered on the row's 40.
pub(super) fn segmented_rect(width: usize, row: usize, s: usize) -> Rect {
	(
		width.saturating_sub(180 * s),
		(row + 6) * s,
		156 * s,
		28 * s,
	)
}

/// Segment `index` of `count` in the control of `row`: the track inside a
/// two pixel inset, split evenly.
pub(super) fn segment_rect(width: usize, row: usize, s: usize, index: usize, count: usize) -> Rect {
	let (x, y, w, h) = segmented_rect(width, row, s);
	let each = (w - 4 * s) / count.max(1);
	(x + 2 * s + index * each, y + 2 * s, each, h - 4 * s)
}

/// The segment of `count` holding physical `(px, py)`, if the point is on
/// the control at all.
pub(super) fn segment_at(
	width: usize,
	row: usize,
	s: usize,
	(px, py): (usize, usize),
	count: usize,
) -> Option<usize> {
	let (x, y, w, h) = segmented_rect(width, row, s);
	if !((x..x + w).contains(&px) && (y..y + h).contains(&py)) {
		return None;
	}
	let each = (w - 4 * s) / count.max(1);
	Some((px.saturating_sub(x + 2 * s) / each.max(1)).min(count.saturating_sub(1)))
}

/// The footer's button, `button_w` logical pixels wide, in a window
/// `(width, height)` physical pixels large: 20 from the right edge.
pub(super) fn footer_rect((width, height): (usize, usize), button_w: usize, s: usize) -> Rect {
	let w = button_w * s;
	(
		width.saturating_sub(w + 20 * s),
		height.saturating_sub(FOOTER * s),
		w,
		36 * s,
	)
}

/// Text drawing for one Settings frame; every label shares the base ascent.
pub(super) struct Pen<'a> {
	pub(super) fonts: &'a mut crate::render::glyphs::FontSet,
	pub(super) px: f32,
	pub(super) ascent: i32,
	pub(super) color: u32,
	pub(super) scale: usize,
}

impl Pen<'_> {
	/// Draws `text` at logical `(x, y)` scaled by `size` relative to the base px.
	pub(super) fn text(&mut self, p: &mut Scene, x: usize, y: usize, text: &str, size: f32) {
		p.text(
			self.fonts,
			x,
			y * self.scale,
			text,
			self.px * size,
			self.ascent,
			self.color,
		);
	}

	/// Draws `text` as [`Self::text`] does, in `color`.
	#[allow(clippy::too_many_arguments)]
	pub(super) fn tinted(
		&mut self,
		p: &mut Scene,
		x: usize,
		y: usize,
		text: &str,
		size: f32,
		color: u32,
	) {
		let own = std::mem::replace(&mut self.color, color);
		self.text(p, x, y, text, size);
		self.color = own;
	}

	/// Draws `text` in the monospace face, as [`Self::tinted`] does.
	#[allow(clippy::too_many_arguments)]
	pub(super) fn mono(
		&mut self,
		p: &mut Scene,
		x: usize,
		y: usize,
		text: &str,
		size: f32,
		color: u32,
	) {
		let (px, ascent) = (self.px * size, self.ascent);
		p.mono_text(x, y * self.scale, text, px, ascent, color);
	}

	/// How wide `text` is in the monospace face at `size`, in physical
	/// pixels: the sum of its advances, as drawing moves.
	pub(super) fn mono_width(&mut self, text: &str, size: f32) -> usize {
		let px = self.px * size;
		text.chars().map(|c| self.fonts.mono_advance(c, px)).sum()
	}

	/// `text` cut with an ellipsis to fit `width` physical pixels in the
	/// monospace face at `size`.
	pub(super) fn mono_fit(&mut self, text: &str, width: usize, size: f32) -> String {
		let px = self.px * size;
		ellipsize_to_width(text, width, |c| self.fonts.mono_advance(c, px))
	}

	/// How wide `text` is at `size` times the base size, in physical
	/// pixels: the sum of the primary font's advances.
	pub(super) fn width(&mut self, text: &str, size: f32) -> usize {
		let (font, px) = (self.fonts.primary(), self.px * size);
		let advances = text.chars().map(|c| font.metrics(c, px).advance_width);
		advances.sum::<f32>().ceil() as usize
	}

	/// Draws `text` centered in the physical rectangle `rect`.
	pub(super) fn centered(
		&mut self,
		p: &mut Scene,
		rect: (usize, usize, usize, usize),
		text: &str,
		size: f32,
	) {
		let text_w = self.width(text, size);
		let y = (rect.1 + rect.3.saturating_sub((self.px * 1.2) as usize) / 2) / self.scale;
		self.text(p, rect.0 + rect.2.saturating_sub(text_w) / 2, y, text, size);
	}

	/// Draws `text` in the middle of `rect` by its capitals, so labels with
	/// and without descenders share a baseline.
	fn label(&mut self, p: &mut Scene, rect: Rect, text: &str, size: f32, color: u32) {
		let (x, y, w, h) = rect;
		let left = x + w.saturating_sub(self.width(text, size)) / 2;
		let px = self.px * size;
		let (top, ascent) = label_top(self.fonts, px, (y, h));
		p.text(self.fonts, left, top, text, px, ascent, color);
	}

	/// Draws `text` at logical row `row`, centered across a window `width`
	/// physical pixels wide, in `color`.
	pub(super) fn centered_row(
		&mut self,
		p: &mut Scene,
		(row, size, color): (usize, f32, u32),
		text: &str,
	) {
		let x = p.width.saturating_sub(self.width(text, size)) / 2;
		self.tinted(p, x, row, text, size, color);
	}

	/// A wide button at the right of `row` labelled `label`.
	pub(super) fn wide_button(
		&mut self,
		p: &mut Scene,
		style: ButtonStyle,
		row: usize,
		label: &str,
		active: bool,
		hovered: &dyn Fn(usize, usize, usize, usize) -> bool,
	) {
		let s = self.scale;
		let from_right = controls(p.width / s.max(1));
		let x = p.width.saturating_sub(from_right * s);
		let (y, w, h) = (row * s, (from_right - 24) * s, ROW_HEIGHT * s);
		p.button((x, y, w, h), style, active || hovered(x, y, w, h));
		self.text(p, x + 12 * s, row + 10, label, 0.76);
	}

	/// `−` and `+` buttons at the right of `row` with `value` between them.
	pub(super) fn stepper(&mut self, p: &mut Scene, style: ButtonStyle, row: usize, value: &str) {
		let s = self.scale;
		let from_right = controls(p.width / s.max(1));
		if style.look == Look::Minimal {
			let left = p.width.saturating_sub(from_right * s);
			let right = p.width.saturating_sub(72 * s);
			let cy = (row + ROW_HEIGHT / 2) * s;
			for (x, sign) in [(left, "−"), (right, "+")] {
				p.button((x + 4 * s, (row + 6) * s, 40 * s, 28 * s), style, false);
				centered_text(p, self.fonts, sign, (x + 24 * s, cy), self.px, self.color);
			}
			let (from, top) = (left + 48 * s, (row + 6) * s);
			let rect = (from, top, right.saturating_sub(from), 28 * s);
			return self.label(p, rect, value, 0.78, self.color);
		}
		for (offset, sign) in [(from_right, "−"), (72, "+")] {
			let x = p.width.saturating_sub(offset * s);
			p.button((x, row * s, 48 * s, ROW_HEIGHT * s), style, false);
			self.text(p, x + 16 * s, row + 7, sign, 1.0);
		}
		// The value sits in the middle of the gap between the buttons, not
		// against the minus button.
		let left = p.width.saturating_sub((from_right - 48) * s);
		let right = p.width.saturating_sub(72 * s);
		self.label(
			p,
			(left, row * s, right.saturating_sub(left), ROW_HEIGHT * s),
			value,
			0.82,
			self.color,
		);
	}

	/// A switch at the right of `row`: a pill track and a round knob that
	/// sits at the track's right end when `on`. Bevelled, the track is a
	/// well, glossy in the accent when on, and the knob is raised.
	pub(super) fn switch(&mut self, p: &mut Scene, style: ButtonStyle, row: usize, on: bool) {
		let rect = switch_rect(p.width, row, self.scale);
		self.switch_at(p, style, (rect, row), on);
	}

	/// A switch drawn at `rect`, in `row`.
	pub(super) fn switch_at(
		&mut self,
		p: &mut Scene,
		style: ButtonStyle,
		(rect, row): (Rect, usize),
		on: bool,
	) {
		let s = self.scale;
		let (x, y, w, h) = rect;
		if style.look == Look::Bevel {
			p.focusable(hit_around(rect, row, s));
			let look = crate::ui::bevel_controls::switch(self.palette(style), on);
			let knob = knob_rect((x, y, w, h), on, s);
			return bevel_controls::switch(p, ((x, y, w, h), knob), &look, s);
		}
		let track = if on {
			style.accent
		} else if style.look == Look::Minimal {
			blend(style.background, self.color, 54)
		} else {
			blend(style.background, style.border, 120)
		};
		p.round_rect(x, y, w, h, h / 2, track);
		p.focusable(hit_around(rect, row, s));
		let (kx, ky, knob, _) = knob_rect((x, y, w, h), on, s);
		p.round_rect(kx, ky, knob, knob, knob / 2, 0xffffff);
	}

	/// The colors the bevelled controls are drawn from: `style`'s and the
	/// pen's text color.
	fn palette(&self, style: ButtonStyle) -> Palette {
		Palette {
			background: style.background,
			border: style.border,
			accent: style.accent,
			fg: self.color,
		}
	}

	/// A segmented control at the right of `row`: a track of `labels`, the
	/// `selected` one filled and in full strength, the others muted.
	/// Bevelled, the track is a well and the selected segment glossy. An
	/// index past the labels selects none: the config can hold a value the
	/// control does not offer.
	pub(super) fn segmented(
		&mut self,
		p: &mut Scene,
		style: ButtonStyle,
		row: usize,
		labels: &[&str],
		selected: usize,
	) {
		let s = self.scale;
		let track = blend(style.background, style.border, 70);
		let (x, y, w, h) = segmented_rect(p.width, row, s);
		let (mut fg, mut muted) = (self.color, blend(self.color, style.background, 70));
		let bevel = style.look == Look::Bevel;
		if bevel {
			let look = crate::ui::bevel_controls::segmented(self.palette(style));
			if selected < labels.len() {
				let chosen = segment_rect(p.width, row, s, selected, labels.len());
				bevel_controls::segmented(p, ((x, y, w, h), chosen), &look, s);
			} else {
				bevel::relief(p, (x, y, w, h), Corner::Control.radius(s), look.track, s);
			}
			(fg, muted) = (look.chosen_ink, look.ink);
		} else {
			p.round_rect(x, y, w, h, Corner::Control.radius(s), track);
		}
		for (index, label) in labels.iter().enumerate() {
			let rect = segment_rect(p.width, row, s, index, labels.len());
			p.focusable(rect);
			let color = if index == selected && bevel {
				fg
			} else if index == selected {
				let lit = if style.look == Look::Minimal {
					blend(track, style.accent, 48)
				} else {
					blend(track, fg, 40)
				};
				p.round_rect(rect.0, rect.1, rect.2, rect.3, Corner::Chip.radius(s), lit);
				fg
			} else {
				muted
			};
			if style.look == Look::Minimal {
				self.label(p, rect, label, 0.74, color);
				continue;
			}
			let size = 0.76;
			let text_x = rect.0 + rect.2.saturating_sub(self.width(label, size)) / 2;
			self.tinted(p, text_x, rect.1 / s + 4, label, size, color);
		}
	}

	/// `text` cut with an ellipsis to fit `width` physical pixels at `size`
	/// times the base size, measured with the primary font's advances.
	pub(super) fn fit(&mut self, text: &str, width: usize, size: f32) -> String {
		let (font, px) = (self.fonts.primary(), self.px * size);
		ellipsize_to_width(text, width, |c| {
			font.metrics(c, px).advance_width.ceil() as usize
		})
	}

	/// A page's hint under its title: one line, or on a page too narrow for
	/// it, wrapped at a word onto a second line, cut with an ellipsis when
	/// two lines are not enough.
	pub(super) fn hint(&mut self, p: &mut Scene, text: &str) {
		const SIZE: f32 = 0.72;
		let (s, x) = (self.scale, 24 * self.scale);
		let room = p.width.saturating_sub(48 * s);
		if self.width(text, SIZE) <= room {
			return self.text(p, x, 68, text, SIZE);
		}
		let mut split = None;
		for (at, _) in text.match_indices(' ') {
			if self.width(&text[..at], SIZE) > room {
				break;
			}
			split = Some(at);
		}
		let Some(split) = split else {
			let line = self.fit(text, room, SIZE);
			return self.text(p, x, 68, &line, SIZE);
		};
		self.text(p, x, 68, &text[..split], SIZE);
		let rest = self.fit(&text[split + 1..], room, SIZE);
		self.text(p, x, 85, &rest, SIZE);
	}

	/// The footer at the bottom of every page: its `button`, labelled and
	/// as wide as given, at the right, and the status line at the left.
	pub(super) fn footer(
		&mut self,
		p: &mut Scene,
		style: ButtonStyle,
		(label, width): (&str, usize),
		status: &str,
		hovered: &dyn Fn(usize, usize, usize, usize) -> bool,
	) {
		let s = self.scale;
		let rect @ (save_x, save_y, save_w, save_h) = footer_rect((p.width, p.height), width, s);
		let under = hovered(save_x, save_y, save_w, save_h);
		if style.look == Look::Minimal {
			return super::settings_minimal::footer(self, p, rect, (label, status), style.accent, under);
		}
		p.button(rect, style, under);
		let label_w = self.width(label, 1.0);
		let save_text_x = save_x + save_w.saturating_sub(label_w) / 2;
		p.text(
			self.fonts,
			save_text_x,
			save_y + 6 * s,
			label,
			self.px,
			self.ascent,
			self.color,
		);
		let status_y = p.height.saturating_sub(40 * s);
		let status = self.fit(status, save_x.saturating_sub(32 * s), 0.68);
		p.text(
			self.fonts,
			24 * s,
			status_y,
			&status,
			self.px * 0.68,
			self.ascent,
			self.color,
		);
	}
}
