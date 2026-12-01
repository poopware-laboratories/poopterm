//! The header bar: flat tabs, the active one raised, and flat icon buttons,
//! drawn from a plain model.
use super::{
	bevel::{glossy, ramp, relief},
	blend::blend,
	glyphs::FontSet,
	label::{Label, draw_label},
	scene::Scene,
	window_icons::{self, WindowIcon},
};
use crate::ui::{
	bevel::{Look, bar_light, dark, gloss_base, ink_on, linear, raised, sunken},
	metrics::{Corner, pill_radius},
	ui_font::text_width,
};

/// `(x, y, width, height)` in pixels.
pub(crate) type Rect = (usize, usize, usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeaderColors {
	pub bar: u32,
	pub separator: u32,
	/// Under a hovered tab or button.
	pub hover: u32,
	/// Under the active tab.
	pub raised: u32,
	pub fg: u32,
	/// Disabled icons.
	pub dim: u32,
	/// What the bevelled look's active tab and selected rows are glossed in.
	pub accent: u32,
	/// Flat, or lit from above.
	pub look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
	Plus,
	Menu,
	Left,
	Right,
	Window(WindowIcon),
}

/// Under a hovered close button, drawn with white: 5.5:1.
pub(crate) const CLOSE_HOVER: u32 = 0xc42b1c;
/// Under a pressed close button: 7.2:1 with white.
pub(crate) const CLOSE_PRESSED: u32 = 0xa32418;

/// Under any other pressed button: a step past hover toward the text.
pub(crate) fn pressed_fill(colors: HeaderColors) -> u32 {
	blend(colors.hover, colors.fg, 32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeaderButton {
	pub rect: Rect,
	pub icon: Icon,
	pub hovered: bool,
	pub enabled: bool,
	/// Held down with the pointer still on it.
	pub pressed: bool,
}

/// The sign before a tab's title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Badge {
	Dot(u32),
	Bell(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct HeaderTab<'a> {
	pub x: usize,
	pub width: usize,
	pub label: Label<'a>,
	/// The tab's background, when it has one.
	pub fill: Option<u32>,
	pub badge: Option<Badge>,
	pub shape: TabShape,
	/// The color of the panes icon, `Some` while the tab holds split panes.
	pub panes: Option<u32>,
	/// The share done, `None` when unknown, and the bar's color.
	pub progress: Option<(Option<u8>, u32)>,
	/// `Some(hovered)` when the close button shows.
	pub close: Option<bool>,
}

/// What every part of the chrome is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Style {
	pub scale: usize,
	/// The text size.
	pub px: f32,
	pub colors: HeaderColors,
}

pub(crate) struct Header<'a> {
	pub y: usize,
	pub height: usize,
	pub scale: usize,
	/// The text size.
	pub px: f32,
	pub colors: HeaderColors,
	pub tabs: Vec<HeaderTab<'a>>,
	pub buttons: Vec<HeaderButton>,
	/// Lines between the window buttons and the tabs.
	pub dividers: Vec<Rect>,
}

/// How a tab's fill is shaped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabShape {
	/// Fills the whole rectangle: a row of the tab sidebar.
	Row,
	/// Fills an inset of its body when lit: a tab at rest or hovered.
	Floating,
	/// Rounded on top, outlined by the separator and open at the bottom,
	/// so it runs into the terminal below: the active tab.
	Joined,
}

/// A tab's height in the header, before scaling.
const TAB_HEIGHT: usize = 32;

/// The body of a tab `width` wide at `x`: the bottom of a header at `y`,
/// its separator included, which the active tab covers.
pub(crate) fn body(x: usize, width: usize, (y, height): (usize, usize), scale: usize) -> Rect {
	let tall = (TAB_HEIGHT * scale).min(height);
	(x, y + height - tall, width, tall)
}

/// The fill of a hovered tab inside its body `rect`: 3 pixels in from its
/// top and 4 from its bottom, so it floats clear of the separator.
pub(crate) fn inset((x, y, width, height): Rect, scale: usize) -> Rect {
	(x, y + 3 * scale, width, height.saturating_sub(7 * scale))
}

/// The fill of a hovered tab `width` wide at `x`, inside a header at `y`.
#[cfg(test)]
pub(crate) fn pill(x: usize, width: usize, bounds: (usize, usize), scale: usize) -> Rect {
	inset(body(x, width, bounds, scale), scale)
}

/// The close button of a tab `width` wide at `x`, inside a header at `y`:
/// 18 pixels square, centered on the tab's body, 6 in from its end.
pub(crate) fn close_rect(x: usize, width: usize, bounds: (usize, usize), scale: usize) -> Rect {
	let (_, y, _, height) = body(x, width, bounds, scale);
	let size = 18 * scale;
	let left = (x + width).saturating_sub(size + 6 * scale);
	(left, y + height.saturating_sub(size) / 2, size, size)
}

/// The panes icon of a tab `width` wide at `x`, inside a header at `y`.
#[cfg(test)]
pub(crate) fn panes_rect(
	x: usize,
	width: usize,
	bounds: (usize, usize),
	scale: usize,
	close: bool,
) -> Rect {
	panes_in(body(x, width, bounds, scale), scale, close)
}

/// The panes icon in a tab body `rect`: 14 by 12 pixels, centered on the
/// body, 6 pixels left of the close button when it shows and at the right
/// padding when not.
fn panes_in((x, y, width, height): Rect, scale: usize, close: bool) -> Rect {
	let right = if close { 30 } else { 12 } * scale;
	let (w, h) = (14 * scale, 12 * scale);
	(
		(x + width).saturating_sub(right + w),
		y + height.saturating_sub(h) / 2,
		w,
		h,
	)
}

/// Draws the panes icon in `rect`: a rounded box in `color` cut by a
/// vertical line, with a line across its right half, over `ground`.
fn draw_panes(p: &mut Scene, (x, y, w, h): Rect, scale: usize, (color, ground): (u32, u32)) {
	p.round_rect(x, y, w, h, 3 * scale, color);
	let (ix, iy) = (x + scale, y + scale);
	let (iw, ih) = (w.saturating_sub(2 * scale), h.saturating_sub(2 * scale));
	p.round_rect(ix, iy, iw, ih, 2 * scale, ground);
	let middle = x + 6 * scale;
	p.rect(middle, iy, scale, ih, color);
	p.rect(middle, y + h / 2, w - 7 * scale, scale, color);
}

/// Draws the active tab's surface `rect` in `fill`: rounded on top and
/// square at the bottom, outlined in `line` on its top and sides.
fn joined(p: &mut Scene, (x, y, width, height): Rect, scale: usize, (fill, line): (u32, u32)) {
	let radius = Corner::Tab.radius(scale);
	let (outer_x, outer_y) = (x.saturating_sub(scale), y.saturating_sub(scale));
	let (outer_w, outer_h) = (width + (x - outer_x) * 2, height + (y - outer_y));
	let square = height.saturating_sub(radius);
	p.round_rect(outer_x, outer_y, outer_w, outer_h, radius + scale, line);
	// The outline's own bottom corners start `scale` rows above the fill's.
	let patch = square.saturating_sub(scale);
	p.rect(outer_x, y + patch, outer_w, height - patch, line);
	p.round_rect(x, y, width, height, radius, fill);
	p.rect(x, y + square, width, height - square, fill);
}

pub(crate) fn draw_header(p: &mut Scene, fonts: &mut FontSet, header: &Header) {
	let (y, height, scale) = (header.y, header.height, header.scale);
	let separator = (y + height).saturating_sub(scale);
	if header.colors.look == Look::Bevel {
		draw_bar(
			p,
			(0, y, p.width, height),
			scale,
			header.colors.bar,
			Edge::Below,
		);
	} else {
		p.rect(0, y, p.width, height, header.colors.bar);
		p.rect(0, separator, p.width, scale, header.colors.separator);
	}
	for &(x, y, w, h) in &header.dividers {
		p.rect(x, y, w, h, header.colors.separator);
	}
	let style = Style {
		scale,
		px: header.px,
		colors: header.colors,
	};
	for tab in &header.tabs {
		draw_tab(
			p,
			fonts,
			style,
			body(tab.x, tab.width, (y, height), scale),
			tab,
		);
	}
	for button in &header.buttons {
		draw_button(p, fonts, style, button);
	}
}

/// Draws `tab` on its surface `(x, y, width, height)`, its parts centered
/// across it.
pub(crate) fn draw_tab(
	p: &mut Scene,
	fonts: &mut FontSet,
	style: Style,
	rect: Rect,
	tab: &HeaderTab,
) {
	let (scale, colors, px) = (style.scale, style.colors, style.px);
	let (x, y, width, height) = rect;
	if colors.look == Look::Bevel {
		return draw_bevel_tab(p, fonts, style, rect, tab);
	}
	let surface = tab.fill.unwrap_or(colors.bar);
	if let Some(fill) = tab.fill {
		let control = Corner::Control.radius(scale);
		match tab.shape {
			TabShape::Row => p.round_rect(x, y, width, height, control, fill),
			TabShape::Floating => {
				let (x, y, width, height) = inset(rect, scale);
				p.round_rect(x, y, width, height, control, fill);
			}
			TabShape::Joined => joined(p, rect, scale, (fill, colors.separator)),
		}
	}
	let mut left = x + 12 * scale;
	let (line_height, ascent) = line(fonts, px);
	let top = y + height.saturating_sub(line_height) / 2;
	match tab.badge {
		Some(Badge::Dot(color)) => {
			let size = 6 * scale;
			let dot_y = y + height.saturating_sub(size) / 2;
			p.round_rect(left, dot_y, size, size, pill_radius(size), color);
			left += size + 8 * scale;
		}
		Some(Badge::Bell(color)) => {
			p.text(fonts, left, top, "!", px, ascent, color);
			left += fonts.advance('!', px) + 6 * scale;
		}
		None => {}
	}
	let right = if tab.close.is_some() { 28 } else { 12 } * scale;
	let icon = panes_in(rect, scale, tab.close.is_some());
	// The title ends 8 pixels before the icon, when there is one.
	let end = match tab.panes {
		Some(_) => icon.0.saturating_sub(8 * scale),
		None => (x + width).saturating_sub(right),
	};
	let room = end.saturating_sub(left);
	let font = (px, ascent);
	draw_label(p, fonts, &tab.label, top, font, (left, y, room, height));
	if let Some(color) = tab.panes {
		draw_panes(p, icon, scale, (color, surface));
	}
	if let Some(hovered) = tab.close {
		let (cx, cy, size, _) = close_rect(x, width, (y, height), scale);
		if hovered {
			let fill = blend(surface, colors.fg, 40);
			p.round_rect(cx, cy, size, size, Corner::Chip.radius(scale), fill);
		}
		let center = (cx + size / 2, cy + size / 2);
		centered_text(p, fonts, "×", center, px, colors.fg);
	}
	if let Some(progress) = tab.progress {
		let track = if tab.shape == TabShape::Floating {
			inset(rect, scale)
		} else {
			rect
		};
		draw_progress(p, scale, track, surface, progress);
	}
}

/// Draws a progress bar of `share`, or a dimmer full one when the share is
/// unknown, along the bottom of the tab surface `rect`.
pub(crate) fn draw_progress(
	p: &mut Scene,
	scale: usize,
	(x, y, width, height): Rect,
	surface: u32,
	(share, color): (Option<u8>, u32),
) {
	let (left, track) = (x + 12 * scale, width.saturating_sub(24 * scale));
	let row = (y + height).saturating_sub(3 * scale);
	p.rect(left, row, track, 2 * scale, blend(surface, color, 60));
	let done = share.map_or(track, |share| track * usize::from(share.min(100)) / 100);
	let shade = if share.is_some() { 255 } else { 140 };
	p.rect(left, row, done, 2 * scale, blend(surface, color, shade));
}

pub(crate) fn draw_button(p: &mut Scene, fonts: &mut FontSet, style: Style, button: &HeaderButton) {
	let (scale, colors) = (style.scale, style.colors);
	let (x, y, width, height) = button.rect;
	let lit = button.hovered && button.enabled;
	let close = button.icon == Icon::Window(WindowIcon::Close);
	if lit && colors.look == Look::Bevel {
		bevel_button(p, style, button.rect, (close, button.pressed));
	} else if lit {
		let fill = match (close, button.pressed) {
			(true, true) => CLOSE_PRESSED,
			(true, false) => CLOSE_HOVER,
			(false, true) => pressed_fill(colors),
			(false, false) => colors.hover,
		};
		p.round_rect(x, y, width, height, Corner::Control.radius(scale), fill);
	}
	let color = match (button.enabled, lit && close) {
		(true, true) => 0xffffff,
		(true, false) => colors.fg,
		(false, _) => colors.dim,
	};
	let (cx, cy) = (x + width / 2, y + height / 2);
	// Strokes 2 pixels wide at 1x, 3 at 2x.
	let stroke = scale + scale.div_ceil(2);
	let bar = |p: &mut Scene, (x, y): (usize, usize), (w, h): (usize, usize)| {
		p.rect(x, y, w, h, color);
	};
	match button.icon {
		Icon::Plus => {
			let length = 12 * scale;
			bar(p, (cx - length / 2, cy - stroke / 2), (length, stroke));
			bar(p, (cx - stroke / 2, cy - length / 2), (stroke, length));
		}
		Icon::Menu => {
			for row in [cy - 5 * scale, cy, cy + 5 * scale] {
				bar(p, (cx - 7 * scale, row - stroke / 2), (14 * scale, stroke));
			}
		}
		Icon::Left => centered_text(p, fonts, "‹", (cx, cy), style.px * 1.3, color),
		Icon::Right => centered_text(p, fonts, "›", (cx, cy), style.px * 1.3, color),
		Icon::Window(icon) => {
			let half = window_icons::SIZE * scale / 2;
			p.icon((cx - half, cy - half), icon, scale, color);
		}
	}
}

/// The height of a line of text at `px`, and its ascent.
pub(crate) fn line(fonts: &FontSet, px: f32) -> (usize, i32) {
	let metrics = fonts.primary().horizontal_line_metrics(px);
	metrics.map_or((0, 0), |metrics| {
		let line = (metrics.ascent - metrics.descent).round() as usize;
		(line, metrics.ascent.round() as i32)
	})
}

/// Draws `text` with its advance and line centered on `(x, y)`.
pub(crate) fn centered_text(
	p: &mut Scene,
	fonts: &mut FontSet,
	text: &str,
	(x, y): (usize, usize),
	px: f32,
	color: u32,
) {
	let width = text_width(text, |ch| fonts.advance(ch, px));
	let (height, ascent) = line(fonts, px);
	let (left, top) = (x.saturating_sub(width / 2), y.saturating_sub(height / 2));
	p.text(fonts, left, top, text, px, ascent, color);
}

/// How a tab's fill is finished in the bevelled look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Finish {
	/// Raised off the bar: a hovered tab or row.
	Raised,
	/// Glossy, over this base: the active tab.
	Glossy(u32),
}

/// How the bevelled look finishes a tab whose model gave it `fill` in
/// `shape`: the active tab, joined or a row in the terminal's own color, or
/// in its own tint, is glossy; any other fill is raised.
pub(crate) fn finish(colors: HeaderColors, shape: TabShape, fill: u32) -> Finish {
	let active = shape == TabShape::Joined || (shape == TabShape::Row && fill == colors.raised);
	if !active {
		return Finish::Raised;
	}
	let tint = if fill == colors.raised {
		colors.accent
	} else {
		fill
	};
	Finish::Glossy(gloss_base(colors.bar, tint))
}

/// Where the bevelled look draws a tab's surface in its body `rect`: a
/// pill floating clear of the bar's edges in the header, the whole row in
/// the sidebar.
pub(crate) fn bevel_surface(rect: Rect, shape: TabShape, scale: usize) -> Rect {
	match shape {
		TabShape::Row => rect,
		TabShape::Floating | TabShape::Joined => inset(rect, scale),
	}
}

/// The outline of a glossy face over `base`.
pub(crate) fn edge_of(base: u32) -> u32 {
	blend(base, 0x000000, 110)
}

/// Draws `tab` in the bevelled look: its surface raised or glossy, and its
/// title, marks and close button in a color that reads on it.
fn draw_bevel_tab(p: &mut Scene, fonts: &mut FontSet, style: Style, rect: Rect, tab: &HeaderTab) {
	let (scale, colors) = (style.scale, style.colors);
	let surface = bevel_surface(rect, tab.shape, scale);
	let radius = Corner::Tab.radius(scale);
	let finish = tab.fill.map(|fill| finish(colors, tab.shape, fill));
	match (finish, tab.fill) {
		(Some(Finish::Glossy(base)), _) => glossy(p, surface, radius, (base, edge_of(base)), scale),
		(Some(Finish::Raised), Some(fill)) => {
			relief(p, surface, radius, raised(fill, dark(colors.bar)), scale);
		}
		_ => {}
	}
	let mut lit = HeaderTab { fill: None, ..*tab };
	if let Some(Finish::Glossy(base)) = finish {
		let ink = ink_on(base);
		lit.label.colors = (ink, ink);
		lit.panes = tab.panes.map(|_| ink);
	}
	// The flat drawing, with no fill of its own, lays out the rest; the
	// panes icon's frame is filled with the gloss's middle.
	let flat = Style {
		colors: HeaderColors {
			look: Look::Flat,
			bar: match finish {
				Some(Finish::Glossy(base)) => base,
				_ => tab.fill.unwrap_or(colors.bar),
			},
			fg: lit.label.colors.0,
			..colors
		},
		..style
	};
	let progress = lit.progress.take();
	draw_tab(p, fonts, flat, rect, &lit);
	if let Some(progress) = progress {
		draw_progress(p, scale, surface, colors.bar, progress);
	}
}

/// Draws a lit header button's face in the bevelled look: raised when
/// hovered, sunken when pressed, and the close button glossy red.
fn bevel_button(p: &mut Scene, style: Style, rect: Rect, (close, pressed): (bool, bool)) {
	let (scale, colors) = (style.scale, style.colors);
	let (radius, shade) = (Corner::Control.radius(scale), dark(colors.bar));
	match (close, pressed) {
		(true, true) => {
			let (x, y, w, h) = rect;
			p.round_rect(x, y, w, h, radius, CLOSE_PRESSED);
		}
		(true, false) => glossy(p, rect, radius, (CLOSE_HOVER, edge_of(CLOSE_HOVER)), scale),
		(false, true) => relief(p, rect, radius, sunken(pressed_fill(colors), shade), scale),
		(false, false) => relief(p, rect, radius, raised(colors.hover, shade), scale),
	}
}

/// Which side of a bar faces the terminal and gets the dark edge line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
	Below,
	Above,
}

/// Draws a bar of the chrome over `rect` in `bar`, lit from above: a light
/// line along its top, its face shading downward, and a dark line on the
/// `edge` side where it meets the terminal.
pub(crate) fn draw_bar(p: &mut Scene, rect: Rect, scale: usize, bar: u32, edge: Edge) {
	let (x, y, width, height) = rect;
	let light = bar_light(bar, dark(bar));
	let (top, bottom) = (light.top, light.bottom);
	ramp(p, rect, 0, |row, rows| linear(top, bottom, row, rows));
	match edge {
		Edge::Below => {
			p.rect(x, y, width, scale, light.highlight);
			p.rect(
				x,
				(y + height).saturating_sub(scale),
				width,
				scale,
				light.edge,
			);
		}
		Edge::Above => {
			p.rect(x, y, width, scale, light.edge);
			p.rect(x, y + scale, width, scale, light.highlight);
		}
	}
}
