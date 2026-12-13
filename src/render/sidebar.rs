//! The vertical tab sidebar: tabs drawn like the header's, one per row, or
//! numbered on the narrow rail, and flat buttons below them.
use super::{
	bevel::{glossy, relief},
	blend::blend,
	glyphs::FontSet,
	header::{
		Badge, Finish, HeaderButton, HeaderTab, Rect, Style, centered_text, draw_button, draw_progress,
		draw_tab, edge_of, finish,
	},
	scene::Scene,
};
use crate::ui::{
	bevel::{Look, bar_light, dark, ink_on, raised},
	metrics::{Corner, pill_radius},
};

pub(crate) struct SidebarRow<'a> {
	/// The tab's number, from 1, which the rail shows instead of its title.
	pub number: usize,
	pub rect: Rect,
	pub tab: HeaderTab<'a>,
}

pub(crate) struct Sidebar<'a> {
	pub area: Rect,
	pub style: Style,
	/// Whether the tabs show as numbers on the narrow rail.
	pub rail: bool,
	pub rows: Vec<SidebarRow<'a>>,
	pub buttons: Vec<HeaderButton>,
}

/// The close button of a tab on the rail, in its top right corner, clear of
/// the number.
pub(crate) fn rail_close_rect((x, y, width, _): Rect, scale: usize) -> Rect {
	let size = 16 * scale;
	(
		(x + width).saturating_sub(size + 2 * scale),
		y + 2 * scale,
		size,
		size,
	)
}

/// Draws the whole sidebar. Its background is opaque, so nothing under it
/// needs restoring first.
pub(crate) fn draw_sidebar(p: &mut Scene, fonts: &mut FontSet, sidebar: &Sidebar) {
	let (x, y, width, height) = sidebar.area;
	let (style, scale) = (sidebar.style, sidebar.style.scale);
	p.rect(x, y, width, height, style.colors.bar);
	let edge = (x + width).saturating_sub(scale);
	if style.colors.look == Look::Bevel {
		// Lit from above and the left: a light line inside the dark edge.
		let light = bar_light(style.colors.bar, dark(style.colors.bar));
		p.rect(x, y, width, scale, light.highlight);
		p.rect(
			edge.saturating_sub(scale),
			y,
			scale,
			height,
			light.highlight,
		);
		p.rect(edge, y, scale, height, light.edge);
	} else {
		p.rect(edge, y, scale, height, style.colors.separator);
	}
	for row in &sidebar.rows {
		if sidebar.rail {
			draw_rail_tab(p, fonts, style, row);
		} else {
			draw_tab(p, fonts, style, row.rect, &row.tab);
		}
	}
	for button in &sidebar.buttons {
		draw_button(p, fonts, style, button);
	}
}

fn draw_rail_tab(p: &mut Scene, fonts: &mut FontSet, style: Style, row: &SidebarRow) {
	let (scale, colors, tab) = (style.scale, style.colors, &row.tab);
	let (x, y, width, height) = row.rect;
	let fill = super::minimal::tab_fill(colors, tab);
	let surface = fill.unwrap_or(colors.bar);
	let ink = match fill {
		Some(fill) if colors.look == Look::Bevel => rail_bevel(p, style, row.rect, (tab, fill)),
		Some(fill) => {
			p.round_rect(x, y, width, height, Corner::Control.radius(scale), fill);
			colors.fg
		}
		None => colors.fg,
	};
	let center = (x + width / 2, y + height / 2);
	centered_text(p, fonts, &row.number.to_string(), center, style.px, ink);
	// No room for a bell's mark: every badge is a dot left of the number.
	if let Some(Badge::Dot(color) | Badge::Bell(color)) = tab.badge {
		let size = 6 * scale;
		let top = y + height.saturating_sub(size) / 2;
		p.round_rect(x + 8 * scale, top, size, size, pill_radius(size), color);
	}
	if let Some(hovered) = tab.close {
		let (cx, cy, size, _) = rail_close_rect(row.rect, scale);
		if hovered {
			let fill = blend(surface, colors.fg, 40);
			p.round_rect(cx, cy, size, size, pill_radius(size), fill);
		}
		let center = (cx + size / 2, cy + size / 2);
		centered_text(p, fonts, "×", center, style.px * 0.8, ink);
	}
	if let Some(progress) = tab.progress {
		draw_progress(p, scale, row.rect, surface, progress);
	}
}

/// Draws a rail tab's `fill` in the bevelled look, glossy when active and
/// raised otherwise, and returns the color its number reads in.
fn rail_bevel(p: &mut Scene, style: Style, rect: Rect, (tab, fill): (&HeaderTab, u32)) -> u32 {
	let (scale, colors) = (style.scale, style.colors);
	let radius = Corner::Tab.radius(scale);
	match finish(colors, tab.active, fill) {
		Finish::Glossy(base) => {
			glossy(p, rect, radius, (base, edge_of(base)), scale);
			ink_on(base)
		}
		Finish::Raised => {
			relief(p, rect, radius, raised(fill, dark(colors.bar)), scale);
			colors.fg
		}
	}
}
