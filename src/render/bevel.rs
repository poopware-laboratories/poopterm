//! Lit surfaces drawn on a [`Scene`]: raised and sunken reliefs, glossy
//! faces and popover shadows, from the colors and rows `ui::bevel` works
//! out.
use super::scene::Scene;
use crate::ui::{
	bevel::{Rect, Relief, bands, gloss, linear, shadow_layers},
	metrics::concentric,
};

/// Fills `rect`, rounded by `radius`, row by row in the colors `shade`
/// gives, over a round rect in the middle row's color that smooths the
/// curves.
pub(crate) fn ramp(p: &mut Scene, rect: Rect, radius: usize, shade: impl Fn(usize, usize) -> u32) {
	let (x, y, width, height) = rect;
	if width == 0 || height == 0 {
		return;
	}
	p.round_rect(x, y, width, height, radius, shade(height / 2, height));
	for ((x, y, w, h), color) in bands(rect, radius, shade) {
		p.rect(x, y, w, h, color);
	}
}

/// Draws `relief` over `rect`: its outline, a line of light along the top
/// and of shade along the bottom, each `scale` thick, and its face shading
/// down between them.
pub(crate) fn relief(p: &mut Scene, rect: Rect, radius: usize, relief: Relief, scale: usize) {
	let (x, y, width, height) = rect;
	if width <= 2 * scale || height <= 3 * scale {
		return;
	}
	p.round_rect(x, y, width, height, radius, relief.edge);
	let inner = concentric(radius, scale);
	let (ix, iy, iw, ih) = (x + scale, y + scale, width - 2 * scale, height - 2 * scale);
	p.round_rect(ix, iy, iw, ih, inner, relief.shade);
	p.round_rect(ix, iy, iw, ih - scale, inner, relief.light);
	let face = (ix, iy + scale, iw, ih - 2 * scale);
	let (top, bottom) = (relief.top, relief.bottom);
	ramp(p, face, inner, |row, rows| linear(top, bottom, row, rows));
}

/// Draws a glossy face over `base` on `rect`, outlined in `edge`.
pub(crate) fn glossy(
	p: &mut Scene,
	rect: Rect,
	radius: usize,
	(base, edge): (u32, u32),
	scale: usize,
) {
	let (x, y, width, height) = rect;
	if width <= 2 * scale || height <= 2 * scale {
		return;
	}
	p.round_rect(x, y, width, height, radius, edge);
	let face = (x + scale, y + scale, width - 2 * scale, height - 2 * scale);
	ramp(p, face, concentric(radius, scale), |row, rows| {
		gloss(base, row, rows)
	});
}

/// Draws the soft shadow a popover framed by `frame` casts on `ground`.
pub(crate) fn shadow(p: &mut Scene, frame: Rect, radius: usize, ground: u32, scale: usize) {
	for ((x, y, w, h), color) in shadow_layers(ground, frame, scale) {
		p.round_rect(x, y, w, h, radius, color);
	}
}
