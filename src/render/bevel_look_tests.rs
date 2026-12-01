//! Pixel tests of the bevelled look: lit bars, raised and glossy tabs,
//! sunken and raised buttons, popovers with shadows, and Settings buttons,
//! each against the flat look it switches from.
use super::{
	bevel::{glossy, ramp, relief, shadow},
	glyphs::FontSet,
	header::{
		Edge, Finish, Header, HeaderButton, HeaderColors, HeaderTab, Icon, Rect, Style, TabShape,
		bevel_surface, body, draw_bar, draw_header, edge_of, finish, inset,
	},
	label::Label,
	painter::{ButtonStyle, Painter},
	popover::{Field, Popover, PopoverButton, PopoverRow, draw_popover, field_face},
	scene::{Scene, paint},
	sidebar::{Sidebar, SidebarRow, draw_sidebar},
	status_bar::{StatusBar, draw_status_bar},
	window_icons::WindowIcon,
};
use crate::{
	fonts::{BUNDLED, Font},
	ui::{
		bevel::{Look, bar_light, gloss_base, linear, panel, raised},
		contrast::luminance,
	},
};

const WIDTH: usize = 400;
const HEIGHT: usize = 220;
const GROUND: u32 = 0x000000;
const COLORS: HeaderColors = HeaderColors {
	bar: 0x303030,
	separator: 0x505050,
	hover: 0x404040,
	raised: 0x181818,
	fg: 0xffffff,
	dim: 0x808080,
	accent: 0x3060ff,
	look: Look::Bevel,
};

fn style() -> Style {
	Style {
		scale: 1,
		px: 13.0,
		colors: COLORS,
	}
}

struct Drawn(Vec<u32>);

impl Drawn {
	fn at(&self, x: usize, y: usize) -> u32 {
		self.0[y * WIDTH + x]
	}

	fn light(&self, x: usize, y: usize) -> f64 {
		luminance(self.at(x, y))
	}

	/// Whether any pixel of `rect` is near white, as glossy titles are.
	fn white_ink(&self, (x, y, w, h): Rect) -> bool {
		(y..y + h).any(|row| {
			(x..x + w).any(|col| self.at(col, row) & 0xff > 0xe0 && self.at(col, row) >> 16 > 0xe0)
		})
	}
}

fn draw(scene: impl FnOnce(&mut Scene, &mut FontSet)) -> Drawn {
	let mut fonts = FontSet::new(Font::from_bytes(BUNDLED, 0).unwrap(), Vec::new());
	let mut pixels = vec![GROUND; WIDTH * HEIGHT];
	let p = &mut Painter::new(&mut pixels, WIDTH, HEIGHT);
	paint(p, &mut fonts, scene);
	Drawn(pixels)
}

fn tab(x: usize, width: usize, fill: Option<u32>, shape: TabShape) -> HeaderTab<'static> {
	HeaderTab {
		x,
		width,
		label: Label {
			title: "zsh",
			status: None,
			colors: (COLORS.fg, COLORS.dim),
		},
		fill,
		badge: None,
		shape,
		panes: None,
		progress: None,
		close: None,
		active: shape == TabShape::Joined,
	}
}

fn header(
	colors: HeaderColors,
	tabs: Vec<HeaderTab<'static>>,
	buttons: Vec<HeaderButton>,
) -> Header<'static> {
	Header {
		y: 0,
		height: 40,
		scale: 1,
		px: 13.0,
		colors,
		tabs,
		buttons,
		dividers: Vec::new(),
	}
}

#[test]
fn the_bevelled_bar_is_lit_on_top_and_edged_toward_the_terminal() {
	let drawn = draw(|p, f| draw_header(p, f, &header(COLORS, Vec::new(), Vec::new())));
	let light = bar_light(COLORS.bar, true);
	assert_eq!(drawn.at(10, 0), light.highlight);
	assert_eq!(drawn.at(10, 39), light.edge);
	assert_eq!(drawn.at(10, 40), GROUND, "nothing below the header");
	// The face shades downward between the two lines.
	for row in 2..38 {
		assert!(
			drawn.light(10, row) >= drawn.light(10, row + 1),
			"row {row}"
		);
	}
	assert!(drawn.light(10, 1) > drawn.light(10, 38));
}

#[test]
fn the_flat_look_keeps_its_flat_bar() {
	let flat = HeaderColors {
		look: Look::Flat,
		..COLORS
	};
	let drawn = draw(|p, f| draw_header(p, f, &header(flat, Vec::new(), Vec::new())));
	assert_eq!(
		(drawn.at(10, 0), drawn.at(10, 20)),
		(COLORS.bar, COLORS.bar)
	);
	assert_eq!(drawn.at(10, 39), COLORS.separator);
}

#[test]
fn draw_bar_with_its_edge_above_puts_the_dark_line_first() {
	let drawn = draw(|p, _| draw_bar(p, (0, 100, WIDTH, 26), 1, COLORS.bar, Edge::Above));
	let light = bar_light(COLORS.bar, true);
	assert_eq!(drawn.at(5, 100), light.edge);
	assert_eq!(drawn.at(5, 101), light.highlight);
	assert_ne!(drawn.at(5, 125), light.edge, "no edge at the bottom");
}

#[test]
fn the_active_tab_is_glossy_in_the_accent_with_white_text() {
	let active = tab(60, 160, Some(COLORS.raised), TabShape::Joined);
	let drawn = draw(|p, f| draw_header(p, f, &header(COLORS, vec![active], Vec::new())));
	let (x, y, w, h) = inset(body(60, 160, (0, 40), 1), 1);
	let middle = drawn.at(x + w - 20, y + h / 2);
	assert!(
		middle & 0xff > ((middle >> 16) & 0xff) + 0x30,
		"{middle:06x} not blue"
	);
	// The upper half shines brighter than the lower half's start.
	assert!(drawn.light(x + w - 20, y + 3) > drawn.light(x + w - 20, y + h / 2 + 1));
	assert!(drawn.white_ink((x, y, w, h)), "the title is drawn in white");
	assert_eq!(
		drawn.at(x + w / 2, y),
		edge_of(gloss_base(COLORS.bar, COLORS.accent))
	);
}

#[test]
fn a_hovered_tab_is_raised_with_a_light_top_and_dark_outline() {
	let hovered = tab(60, 160, Some(COLORS.hover), TabShape::Floating);
	let drawn = draw(|p, f| draw_header(p, f, &header(COLORS, vec![hovered], Vec::new())));
	let (x, y, w, h) = inset(body(60, 160, (0, 40), 1), 1);
	let lit = raised(COLORS.hover, true);
	let column = x + w - 10;
	assert_eq!(drawn.at(column, y), lit.edge);
	assert_eq!(drawn.at(column, y + 1), lit.light);
	assert_eq!(drawn.at(column, y + h - 2), lit.shade);
	assert_eq!(drawn.at(column, y + 2), lit.top);
}

#[test]
fn a_tab_at_rest_draws_no_surface() {
	let quiet = tab(60, 160, None, TabShape::Floating);
	let with = draw(|p, f| draw_header(p, f, &header(COLORS, vec![quiet], Vec::new())));
	let without = draw(|p, f| draw_header(p, f, &header(COLORS, Vec::new(), Vec::new())));
	let (x, y, _, _) = inset(body(60, 160, (0, 40), 1), 1);
	assert_eq!(with.at(x + 150, y + 2), without.at(x + 150, y + 2));
}

#[test]
fn a_progress_bar_runs_along_the_pill_not_the_body() {
	let mut busy = tab(60, 160, Some(COLORS.raised), TabShape::Joined);
	busy.progress = Some((Some(100), 0x00ff00));
	let drawn = draw(|p, f| draw_header(p, f, &header(COLORS, vec![busy], Vec::new())));
	let (_, y, _, h) = inset(body(60, 160, (0, 40), 1), 1);
	assert_eq!(drawn.at(100, y + h - 3), 0x00ff00);
}

#[test]
fn active_tabs_gloss_and_others_rise() {
	let accent = Finish::Glossy(gloss_base(COLORS.bar, COLORS.accent));
	assert_eq!(finish(COLORS, true, COLORS.raised), accent);
	// A tab tinted by its program glosses in its own color, in the header
	// and the sidebar alike.
	let tint = 0xc04020;
	assert_eq!(
		finish(COLORS, true, tint),
		Finish::Glossy(gloss_base(COLORS.bar, tint))
	);
	assert_eq!(finish(COLORS, false, COLORS.hover), Finish::Raised);
	assert_eq!(finish(COLORS, false, tint), Finish::Raised);
}

#[test]
fn only_the_active_flag_makes_a_tab_glossy_whatever_its_fill() {
	// An inactive tab whose tint happens to match the terminal's color is
	// still only raised.
	assert_eq!(finish(COLORS, false, COLORS.raised), Finish::Raised);
}

#[test]
fn an_active_sidebar_row_in_its_own_tint_glosses_in_that_tint() {
	let tint = 0x20a040;
	let mut row = sidebar(false, true);
	row.rows[0].tab.fill = Some(tint);
	let drawn = draw(|p, f| draw_sidebar(p, f, &row));
	assert_eq!(drawn.at(80, 10), edge_of(gloss_base(COLORS.bar, tint)));
}

#[test]
fn header_tabs_float_in_their_inset_and_rows_fill_their_rect() {
	let rect = (10, 8, 100, 32);
	assert_eq!(bevel_surface(rect, TabShape::Row, 1), rect);
	assert_eq!(bevel_surface(rect, TabShape::Joined, 2), inset(rect, 2));
	assert_eq!(bevel_surface(rect, TabShape::Floating, 1), inset(rect, 1));
}

fn button(icon: Icon, (hovered, pressed): (bool, bool)) -> HeaderButton {
	HeaderButton {
		rect: (300, 4, 32, 32),
		icon,
		hovered,
		enabled: true,
		pressed,
	}
}

#[test]
fn a_hovered_button_rises_and_a_pressed_one_sinks() {
	let up = draw(|p, f| {
		draw_header(
			p,
			f,
			&header(COLORS, Vec::new(), vec![button(Icon::Plus, (true, false))]),
		)
	});
	let down = draw(|p, f| {
		draw_header(
			p,
			f,
			&header(COLORS, Vec::new(), vec![button(Icon::Plus, (true, true))]),
		)
	});
	let column = 304;
	// Raised: lit along the top. Sunk: shaded there instead.
	assert!(up.light(column, 5) > up.light(column, 34), "raised");
	assert!(down.light(column, 5) < down.light(column, 34), "sunken");
}

#[test]
fn the_hovered_close_button_is_glossy_red_and_pressed_flat_red() {
	let close = Icon::Window(WindowIcon::Close);
	let hovered = draw(|p, f| {
		draw_header(
			p,
			f,
			&header(COLORS, Vec::new(), vec![button(close, (true, false))]),
		)
	});
	let pixel = hovered.at(306, 25);
	assert!(
		pixel >> 16 > (pixel >> 8 & 0xff) + 0x40,
		"{pixel:06x} not red"
	);
	let pressed = draw(|p, f| {
		draw_header(
			p,
			f,
			&header(COLORS, Vec::new(), vec![button(close, (true, true))]),
		)
	});
	assert_eq!(pressed.at(306, 25), super::header::CLOSE_PRESSED);
}

#[test]
fn a_button_at_rest_draws_no_face() {
	let rest = draw(|p, f| {
		draw_header(
			p,
			f,
			&header(COLORS, Vec::new(), vec![button(Icon::Plus, (false, false))]),
		)
	});
	let bare = draw(|p, f| draw_header(p, f, &header(COLORS, Vec::new(), Vec::new())));
	assert_eq!(rest.at(303, 6), bare.at(303, 6));
}

#[test]
fn the_bevelled_status_bar_has_its_edge_toward_the_terminal_above() {
	let bar = StatusBar {
		rect: (0, 100, WIDTH, 26),
		style: style(),
		left: ("left".to_owned(), 0xffffff),
		right: ("right".to_owned(), 0xffffff),
	};
	let drawn = draw(|p, f| draw_status_bar(p, f, &bar));
	let light = bar_light(COLORS.bar, true);
	assert_eq!(drawn.at(200, 100), light.edge);
	assert_eq!(drawn.at(200, 101), light.highlight);
	assert_eq!(drawn.at(200, 99), GROUND);
}

fn sidebar(rail: bool, active: bool) -> Sidebar<'static> {
	let fill = if active { COLORS.raised } else { COLORS.hover };
	Sidebar {
		area: (0, 0, 160, 200),
		style: style(),
		rail,
		rows: vec![SidebarRow {
			number: 1,
			rect: (6, 10, 148, 32),
			tab: HeaderTab {
				active,
				..tab(6, 148, Some(fill), TabShape::Row)
			},
		}],
		buttons: Vec::new(),
	}
}

#[test]
fn the_bevelled_sidebar_is_edged_dark_with_a_light_line_inside() {
	let drawn = draw(|p, f| draw_sidebar(p, f, &sidebar(false, false)));
	let light = bar_light(COLORS.bar, true);
	assert_eq!(drawn.at(159, 100), light.edge);
	assert_eq!(drawn.at(158, 100), light.highlight);
	assert_eq!(drawn.at(80, 0), light.highlight, "lit along its top");
	assert_eq!(drawn.at(80, 150), COLORS.bar);
}

#[test]
fn the_active_sidebar_row_is_glossy_and_a_hovered_one_raised() {
	let active = draw(|p, f| draw_sidebar(p, f, &sidebar(false, true)));
	let base = gloss_base(COLORS.bar, COLORS.accent);
	assert_eq!(active.at(80, 10), edge_of(base));
	assert!(active.white_ink((6, 10, 148, 32)));
	let hovered = draw(|p, f| draw_sidebar(p, f, &sidebar(false, false)));
	assert_eq!(hovered.at(80, 10), raised(COLORS.hover, true).edge);
}

#[test]
fn rail_tabs_gloss_when_active_with_their_number_in_white() {
	let active = draw(|p, f| draw_sidebar(p, f, &sidebar(true, true)));
	assert_eq!(
		active.at(80, 10),
		edge_of(gloss_base(COLORS.bar, COLORS.accent))
	);
	assert!(active.white_ink((6, 10, 148, 32)));
	let hovered = draw(|p, f| draw_sidebar(p, f, &sidebar(true, false)));
	assert_eq!(hovered.at(80, 11), raised(COLORS.hover, true).light);
	assert!(
		!hovered.white_ink((6, 10, 40, 8)),
		"nothing white at its top left"
	);
}

const FRAME: Rect = (20, 20, 300, 150);

fn popover(
	rows: Vec<PopoverRow<'static>>,
	buttons: Vec<PopoverButton<'static>>,
) -> Popover<'static> {
	Popover {
		rect: FRAME,
		style: Style {
			colors: HeaderColors {
				raised: 0x606060,
				..COLORS
			},
			..style()
		},
		field: Field {
			rect: (31, 28, 278, 34),
			text: "",
			placeholder: "Search",
			trailing: None,
		},
		rows,
		note: None,
		buttons,
	}
}

fn row(selected: bool) -> PopoverRow<'static> {
	PopoverRow {
		rect: (31, 70, 278, 30),
		text: "New tab",
		hint: Some("⌘T".to_owned()),
		selected,
	}
}

#[test]
fn a_bevelled_popover_casts_a_shadow_below_its_panel() {
	let drawn = draw(|p, f| draw_popover(p, f, &popover(Vec::new(), Vec::new())));
	let (_, y, _, h) = panel(FRAME, 1);
	// Under the panel's bottom, inside the frame: the shadow, darker than
	// the terminal it falls on.
	let under = drawn.at(170, y + h + 2);
	assert!(luminance(under) < luminance(0x606060), "{under:06x}");
	assert_ne!(under, GROUND, "the shadow is drawn");
	assert_eq!(drawn.at(170, 171), GROUND, "nothing past the frame");
	assert_eq!(
		drawn.at(170, y),
		raised(COLORS.bar, true).edge,
		"the panel's outline"
	);
}

#[test]
fn the_bevelled_field_is_sunk_into_the_panel() {
	let drawn = draw(|p, f| draw_popover(p, f, &popover(Vec::new(), Vec::new())));
	let column = 300;
	assert!(
		drawn.light(column, 29) < drawn.light(column, 60),
		"shaded on top, lit below"
	);
}

#[test]
fn the_selected_row_is_glossy_with_white_text_and_hint() {
	let drawn = draw(|p, f| draw_popover(p, f, &popover(vec![row(true)], Vec::new())));
	let middle = drawn.at(200, 85);
	assert!(
		middle & 0xff > (middle >> 16) + 0x30,
		"{middle:06x} not blue"
	);
	assert!(drawn.white_ink((31, 70, 120, 30)), "the text");
	assert!(drawn.white_ink((250, 70, 59, 30)), "the hint");
	let plain = draw(|p, f| draw_popover(p, f, &popover(vec![row(false)], Vec::new())));
	let face = plain.at(200, 85);
	assert!(
		face & 0xff <= (face >> 16) + 8,
		"{face:06x}: unselected rows are not tinted"
	);
}

#[test]
fn popover_buttons_rise_when_hovered_and_sink_when_on() {
	let button = |hovered, active| PopoverButton {
		rect: (250, 120, 30, 30),
		glyph: "Aa",
		hovered,
		active,
	};
	let up = draw(|p, f| draw_popover(p, f, &popover(Vec::new(), vec![button(true, false)])));
	let on = draw(|p, f| draw_popover(p, f, &popover(Vec::new(), vec![button(false, true)])));
	assert!(up.light(253, 121) > up.light(253, 148));
	assert!(on.light(253, 121) < on.light(253, 148));
}

#[test]
fn fields_are_darker_than_a_dark_bar_and_lighter_than_a_light_one() {
	assert!(luminance(field_face(0x303030)) < luminance(0x303030));
	assert!(luminance(field_face(0xe0e0e0)) > luminance(0xe0e0e0));
}

fn settings_button(look: Look, rect: Rect, hovered: bool) -> Drawn {
	let style = ButtonStyle {
		scale: 1,
		background: 0x202020,
		border: 0x808080,
		accent: 0x3060ff,
		look,
	};
	draw(|p, _| p.button(rect, style, hovered))
}

#[test]
fn bevelled_settings_buttons_are_lit_from_above() {
	let drawn = settings_button(Look::Bevel, (20, 20, 80, 32), false);
	assert!(
		drawn.light(60, 21) > drawn.light(60, 50),
		"lit top, shaded bottom"
	);
	assert!(
		drawn.light(60, 22) >= drawn.light(60, 48),
		"the face shades down"
	);
	let flat = settings_button(Look::Flat, (20, 20, 80, 32), false);
	assert_eq!(flat.at(60, 22), flat.at(60, 48), "the flat face is even");
}

#[test]
fn a_hovered_bevelled_settings_button_takes_the_accent() {
	let drawn = settings_button(Look::Bevel, (20, 20, 80, 32), true);
	let pixel = drawn.at(60, 36);
	assert!(pixel & 0xff > (pixel >> 16) + 0x10, "{pixel:06x}");
}

#[test]
fn a_settings_button_too_small_for_its_bevel_is_only_its_outline() {
	let drawn = settings_button(Look::Bevel, (20, 20, 6, 3), false);
	let edge = raised(super::blend::blend(0x202020, 0x808080, 38), true).edge;
	// Its middle is the outline's color, with no light or face inside.
	assert_eq!(drawn.at(23, 21), edge);
	for (x, y) in [(19, 21), (26, 21), (23, 19), (23, 23)] {
		assert_eq!(drawn.at(x, y), GROUND, "({x}, {y}) is outside the button");
	}
}

#[test]
fn ramps_fill_inside_their_corners_and_shade_row_by_row() {
	let drawn = draw(|p, _| {
		ramp(p, (10, 10, 60, 20), 6, |row, rows| {
			linear(0x000000, 0xffffff, row, rows)
		})
	});
	assert_eq!(drawn.at(10, 10), GROUND, "the corner stays clear");
	assert!(drawn.light(40, 12) < drawn.light(40, 27));
	let empty = draw(|p, _| ramp(p, (10, 10, 0, 20), 6, |_, _| 0xffffff));
	assert_eq!(empty.at(10, 15), GROUND);
}

#[test]
fn reliefs_and_glosses_too_small_to_light_draw_nothing() {
	let drawn = draw(|p, _| {
		relief(p, (10, 10, 2, 2), 1, raised(0x808080, true), 1);
		glossy(p, (30, 10, 2, 2), 1, (0x3060ff, 0x000000), 1);
	});
	assert_eq!((drawn.at(10, 10), drawn.at(30, 10)), (GROUND, GROUND));
}

#[test]
fn shadows_stay_inside_their_frame() {
	let drawn = draw(|p, _| shadow(p, (50, 50, 100, 60), 10, 0x808080, 2));
	for (x, y) in [(49, 80), (150, 80), (100, 49), (100, 110)] {
		assert_eq!(drawn.at(x, y), GROUND, "({x}, {y})");
	}
	assert_ne!(drawn.at(100, 105), GROUND);
}
