//! The chrome's lighting: one light above the window, so raised surfaces
//! have a bright top edge and a dark bottom edge, sunken ones the reverse,
//! and faces shade from top to bottom. Pure colors and geometry; drawing is
//! `render::bevel`.
use crate::{render::blend::blend, ui::contrast::ratio};

/// `(x, y, width, height)` in pixels.
pub(crate) type Rect = (usize, usize, usize, usize);

/// How the chrome is drawn, as `chrome_style` in `config.toml` says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Look {
	/// Flat surfaces told apart by color alone.
	#[default]
	Flat,
	/// Lit from above: bevelled bars and buttons, glossy active tabs,
	/// sunken fields and popovers with shadows.
	Bevel,
	/// Low-contrast surfaces with a single accent for the current item.
	Minimal,
}

impl Look {
	/// Base text size for tabs, overlays and the status bar.
	pub(crate) fn toolbar_px(self, scale: usize) -> f32 {
		let points = if self == Self::Minimal { 16.2 } else { 18.0 };
		points * scale as f32
	}

	/// The look saved as `name`, ignoring case and spaces.
	pub(crate) fn named(name: &str) -> Option<Self> {
		match name.trim().to_ascii_lowercase().as_str() {
			"flat" => Some(Self::Flat),
			"bevel" => Some(Self::Bevel),
			"minimal" => Some(Self::Minimal),
			_ => None,
		}
	}

	/// The name [`Self::named`] reads back.
	pub(crate) const fn name(self) -> &'static str {
		match self {
			Self::Flat => "flat",
			Self::Bevel => "bevel",
			Self::Minimal => "minimal",
		}
	}
}

const WHITE: u32 = 0xffffff;
const BLACK: u32 = 0x000000;
/// Text on a light face: not quite black, as on the rest of the chrome.
const INK: u32 = 0x101010;

/// The colors of a lit surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Relief {
	/// The outline around it.
	pub edge: u32,
	/// The line just inside the outline where the light falls.
	pub light: u32,
	/// The line just inside the outline facing away from the light.
	pub shade: u32,
	/// The face's color at its top and at its bottom.
	pub top: u32,
	pub bottom: u32,
}

/// `share` percent as a [`blend`] weight out of 255.
fn percent(share: u32) -> u32 {
	share.min(100) * 255 / 100
}

fn toward(from: u32, to: u32, share: u32) -> u32 {
	blend(from, to, percent(share))
}

/// A surface standing out of the chrome, `face` colored. Dark themes light
/// it less, so it glows rather than glares.
pub(crate) fn raised(face: u32, dark: bool) -> Relief {
	let (light, top, bottom, shade, edge) = if dark {
		(16, 7, 6, 30, 52)
	} else {
		(70, 40, 5, 16, 30)
	};
	Relief {
		edge: toward(face, BLACK, edge),
		light: toward(face, WHITE, light),
		shade: toward(face, BLACK, shade),
		top: toward(face, WHITE, top),
		bottom: toward(face, BLACK, bottom),
	}
}

/// A well sunk into the chrome, such as a text field: the light falls on
/// its far rim, and the near rim's shadow darkens its top.
pub(crate) fn sunken(face: u32, dark: bool) -> Relief {
	let up = raised(face, dark);
	Relief {
		light: up.shade,
		shade: up.light,
		top: toward(face, BLACK, if dark { 12 } else { 6 }),
		bottom: face,
		..up
	}
}

/// The color `row` rows down a ramp `rows` tall from `top` to `bottom`.
pub(crate) fn linear(top: u32, bottom: u32, row: usize, rows: usize) -> u32 {
	if rows < 2 || row + 1 >= rows {
		return bottom;
	}
	let share = row * 255 / (rows - 1);
	blend(top, bottom, share as u32)
}

/// The color `row` rows down a glossy face `rows` tall over `base`: a sheen
/// fading down its upper half, then the base glowing toward the bottom.
pub(crate) fn gloss(base: u32, row: usize, rows: usize) -> u32 {
	if rows < 2 {
		return base;
	}
	let half = rows / 2;
	if row < half {
		let sheen = linear(toward(base, WHITE, 30), toward(base, WHITE, 12), row, half);
		return sheen;
	}
	linear(base, toward(base, WHITE, 22), row - half, rows - half)
}

/// How far row `row` of a shape `height` tall, rounded by `radius`, is cut
/// in from each side, so a ramp drawn in rows stays inside its curves.
pub(crate) fn corner_inset(radius: usize, row: usize, height: usize) -> usize {
	let radius = radius.min(height / 2);
	let from_edge = row.min(height.saturating_sub(row + 1));
	if from_edge >= radius {
		return 0;
	}
	let r = radius as f64;
	let dy = r - (from_edge as f64 + 0.5);
	(r - (r * r - dy * dy).max(0.0).sqrt()).ceil() as usize
}

/// The rows of `rect`, rounded by `radius`, in the colors `shade` gives
/// each row (from 0) of the rect's height, merged into bands where
/// neighboring rows match.
pub(crate) fn bands(
	(x, y, width, height): Rect,
	radius: usize,
	shade: impl Fn(usize, usize) -> u32,
) -> Vec<(Rect, u32)> {
	let mut bands: Vec<(Rect, u32)> = Vec::new();
	for row in 0..height {
		let inset = corner_inset(radius, row, height);
		let Some(room) = width.checked_sub(2 * inset).filter(|&room| room > 0) else {
			continue;
		};
		let color = shade(row, height);
		let rect = (x + inset, y + row, room, 1);
		match bands.last_mut() {
			Some(((bx, by, bw, bh), last))
				if *last == color && (*bx, *bw) == (rect.0, room) && *by + *bh == y + row =>
			{
				*bh += 1;
			}
			_ => bands.push((rect, color)),
		}
	}
	bands
}

/// White or near-black, whichever reads better on `face`.
pub(crate) fn ink_on(face: u32) -> u32 {
	if ratio(WHITE, face) >= ratio(INK, face) {
		WHITE
	} else {
		INK
	}
}

/// How many layers a popover's shadow has.
const SHADOW_LAYERS: usize = 3;

/// The panel of a popover whose frame is `rect`: inset at the sides and
/// raised off the bottom, leaving room inside the frame for its shadow.
pub(crate) fn panel((x, y, width, height): Rect, scale: usize) -> Rect {
	let (side, drop) = (SHADOW_LAYERS * scale, (SHADOW_LAYERS + 2) * scale);
	(
		x + side,
		y,
		width.saturating_sub(2 * side),
		height.saturating_sub(drop),
	)
}

/// The soft shadow a popover framed by `rect` casts on `ground`, as rounded
/// rects to draw outermost first, each darker and tighter, all inside the
/// frame and dropping below the [`panel`].
pub(crate) fn shadow_layers(
	ground: u32,
	(x, y, width, height): Rect,
	scale: usize,
) -> Vec<(Rect, u32)> {
	(0..SHADOW_LAYERS)
		.map(|layer| {
			let (side, top) = (layer * scale, (2 + layer) * scale);
			let rect = (
				x + side,
				y + top,
				width.saturating_sub(2 * side),
				height.saturating_sub(top),
			);
			(rect, toward(ground, BLACK, 14 + 14 * layer as u32))
		})
		.collect()
}

/// Whether `ground` is a dark theme's chrome, which reliefs light less.
pub(crate) fn dark(ground: u32) -> bool {
	crate::ui::contrast::luminance(ground) < 0.2
}

/// How a bar of the chrome is lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarLight {
	/// The line along its top.
	pub highlight: u32,
	/// Its face at the top and at the bottom.
	pub top: u32,
	pub bottom: u32,
	/// The line where it meets the terminal.
	pub edge: u32,
}

/// The lighting of a bar of the chrome in `bar`. Its face shades only away
/// from its text, darker down a dark bar and lighter up a light one, so
/// text keeps at least the contrast it has on the flat bar.
pub(crate) fn bar_light(bar: u32, dark: bool) -> BarLight {
	let (highlight, top, bottom, edge) = if dark {
		(18, 0, 12, 55)
	} else {
		(75, 45, 0, 22)
	};
	BarLight {
		highlight: toward(bar, WHITE, highlight),
		top: toward(bar, WHITE, top),
		bottom: toward(bar, BLACK, bottom),
		edge: toward(bar, BLACK, edge),
	}
}

/// The base of a glossy face in `accent` on chrome `bar`: mostly the accent,
/// deepened until white text reads even on its sheen, as on a lit Aqua
/// button. Light accents are deepened more.
pub(crate) fn gloss_base(bar: u32, accent: u32) -> u32 {
	let tint = toward(bar, accent, 85);
	(22..=100)
		.step_by(4)
		.map(|share| toward(tint, BLACK, share))
		.find(|&base| ratio(WHITE, gloss(base, 0, 100)) >= 3.0 && ratio(WHITE, base) >= 4.5)
		.unwrap_or(BLACK)
}
