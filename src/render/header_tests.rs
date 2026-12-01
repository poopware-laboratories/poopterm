//! Pixel tests of the header bar: tabs, their parts and the icon buttons.
use super::{
	blend::blend,
	glyphs::FontSet,
	header::{
		Badge, Header, HeaderButton, HeaderColors, HeaderTab, Icon, Rect, TabShape, body, close_rect,
		draw_header, inset, panes_rect, pill,
	},
	label::Label,
};
use crate::{
	fonts::{BUNDLED, Font},
	render::{painter::Painter, scene::paint},
};

pub(super) const WIDTH: usize = 400;
const HEIGHT: usize = 100;
pub(super) const COLORS: HeaderColors = HeaderColors {
	bar: 0x202020,
	separator: 0x505050,
	hover: 0x303030,
	raised: 0x404040,
	fg: 0xffffff,
	dim: 0x808080,
	accent: 0x3060ff,
	look: crate::ui::bevel::Look::Flat,
};

fn tab(x: usize, width: usize, title: &str) -> HeaderTab<'_> {
	HeaderTab {
		x,
		width,
		label: Label {
			title,
			status: None,
			colors: (COLORS.fg, COLORS.dim),
		},
		fill: None,
		badge: None,
		shape: TabShape::Floating,
		panes: None,
		progress: None,
		close: None,
		active: false,
	}
}

pub(super) fn header<'a>(
	scale: usize,
	tabs: Vec<HeaderTab<'a>>,
	buttons: Vec<HeaderButton>,
) -> Header<'a> {
	Header {
		y: 4,
		height: 44 * scale,
		scale,
		px: 15.0 * scale as f32,
		colors: COLORS,
		tabs,
		buttons,
		dividers: Vec::new(),
	}
}

pub(super) struct Drawn(Vec<u32>);

impl Drawn {
	pub(super) fn at(&self, x: usize, y: usize) -> u32 {
		self.0[y * WIDTH + x]
	}

	/// Whether any pixel of `rect` is `color`.
	pub(super) fn any(&self, (x, y, w, h): Rect, color: u32) -> bool {
		(y..y + h).any(|row| (x..x + w).any(|column| self.at(column, row) == color))
	}

	/// Whether any pixel of `rect` is tinted toward white, as text is.
	fn inked(&self, (x, y, w, h): Rect) -> bool {
		let light = |pixel: u32| (pixel & 0xff) > 0x50 && pixel != COLORS.dim;
		(y..y + h).any(|row| (x..x + w).any(|column| light(self.at(column, row))))
	}

	/// The first and last rows holding text ink.
	fn ink_rows(&self, (x, y, w, h): Rect) -> (usize, usize) {
		let rows: Vec<_> = (y..y + h)
			.filter(|&row| self.inked((x, row, w, 1)))
			.collect();
		(rows[0], *rows.last().unwrap())
	}
}

pub(super) fn draw(header: &Header) -> Drawn {
	let mut fonts = FontSet::new(Font::from_bytes(BUNDLED, 0).unwrap(), Vec::new());
	let mut pixels = vec![0; WIDTH * HEIGHT];
	let p = &mut Painter::new(&mut pixels, WIDTH, HEIGHT);
	paint(p, &mut fonts, |scene, fonts| {
		draw_header(scene, fonts, header)
	});
	Drawn(pixels)
}

#[test]
fn the_bar_fills_the_header_above_a_separator() {
	let drawn = draw(&header(1, Vec::new(), Vec::new()));
	assert_eq!(drawn.at(0, 3), 0, "nothing above the header");
	assert_eq!(drawn.at(0, 4), COLORS.bar);
	assert_eq!(drawn.at(WIDTH - 1, 46), COLORS.bar);
	assert_eq!(drawn.at(0, 47), COLORS.separator);
	assert_eq!(drawn.at(WIDTH - 1, 47), COLORS.separator);
	assert_eq!(drawn.at(0, 48), 0, "nothing below the header");
}

#[test]
fn a_lit_tab_fills_an_inset_of_its_body() {
	let mut raised = tab(20, 160, "");
	raised.fill = Some(COLORS.raised);
	let drawn = draw(&header(1, vec![raised], Vec::new()));
	assert_eq!(body(20, 160, (4, 44), 1), (20, 16, 160, 32));
	let (x, y, w, h) = pill(20, 160, (4, 44), 1);
	assert_eq!((x, y, w, h), (20, 19, 160, 25));
	assert_eq!(drawn.at(x + w / 2, y), COLORS.raised);
	assert_eq!(drawn.at(x + w / 2, y + h - 1), COLORS.raised);
	assert_eq!(drawn.at(x + w / 2, y - 1), COLORS.bar);
	assert_eq!(drawn.at(x + w / 2, y + h), COLORS.bar);
	// Rounded: the corner pixel stays the bar's.
	assert_eq!(drawn.at(x, y), COLORS.bar);
	assert_eq!(drawn.at(x + w - 1, y + h - 1), COLORS.bar);
}

#[test]
fn the_active_tab_opens_into_the_terminal_below() {
	let mut active = tab(20, 160, "");
	active.fill = Some(COLORS.raised);
	active.shape = TabShape::Joined;
	let drawn = draw(&header(1, vec![active], Vec::new()));
	// It covers the separator under it and nowhere else.
	assert_eq!(drawn.at(100, 47), COLORS.raised);
	assert_eq!(drawn.at(10, 47), COLORS.separator);
	assert_eq!(drawn.at(200, 47), COLORS.separator);
	// The separator outlines its sides and top, one pixel out.
	assert_eq!(drawn.at(19, 32), COLORS.separator);
	assert_eq!(drawn.at(180, 32), COLORS.separator);
	assert_eq!(drawn.at(100, 15), COLORS.separator);
	assert_eq!(
		(drawn.at(100, 16), drawn.at(18, 32)),
		(COLORS.raised, COLORS.bar)
	);
	// Square at the bottom, rounded on top.
	assert_eq!(
		(drawn.at(20, 47), drawn.at(179, 47)),
		(COLORS.raised, COLORS.raised)
	);
	assert_ne!(drawn.at(20, 16), COLORS.raised);
	assert_ne!(drawn.at(179, 16), COLORS.raised);
}

#[test]
fn the_joined_tab_doubles_at_twice_the_scale() {
	let mut active = tab(20, 300, "");
	active.fill = Some(COLORS.raised);
	active.shape = TabShape::Joined;
	let drawn = draw(&header(2, vec![active], Vec::new()));
	let (x, y, w, h) = body(20, 300, (4, 88), 2);
	assert_eq!((x, y, w, h), (20, 28, 300, 64));
	assert_eq!(
		drawn.at(170, y - 2),
		COLORS.separator,
		"a two-pixel outline"
	);
	assert_eq!(drawn.at(170, y - 3), COLORS.bar);
	assert_eq!(drawn.at(170, y + h - 1), COLORS.raised);
	// Three pixels in from the corner: inside an 8-pixel arc, outside a 16.
	assert_ne!(drawn.at(x + 3, y + 3), COLORS.raised);
}

#[test]
fn a_joined_tab_without_fill_draws_nothing_of_its_own() {
	let mut bare = tab(20, 160, "");
	bare.shape = TabShape::Joined;
	let drawn = draw(&header(1, vec![bare], Vec::new()));
	assert_eq!(drawn.at(100, 47), COLORS.separator);
	assert_eq!(drawn.at(19, 32), COLORS.bar);
}

#[test]
fn a_tab_without_fill_shows_the_bar() {
	let drawn = draw(&header(1, vec![tab(20, 160, "")], Vec::new()));
	assert!(!drawn.any((0, 4, WIDTH, 43), COLORS.raised));
	assert_eq!(drawn.at(100, 25), COLORS.bar);
}

#[test]
fn titles_are_centered_vertically_in_the_tab_body() {
	// "Hg" reaches from the cap height to the descender.
	for scale in [1, 2] {
		let drawn = draw(&header(scale, vec![tab(10, 180, "Hg")], Vec::new()));
		let (_, y, _, height) = body(10, 180, (4, 44 * scale), scale);
		let (top, bottom) = drawn.ink_rows((10, y, 180, height));
		let (above, below) = (top - y, y + height - 1 - bottom);
		assert!(
			above.abs_diff(below) <= 3 * scale,
			"{above} above, {below} below at {scale}x"
		);
	}
}

#[test]
fn titles_start_after_the_padding_and_never_reach_the_close_button() {
	let mut closable = tab(10, 120, "cargo build --release --all-targets");
	closable.close = Some(false);
	let drawn = draw(&header(1, vec![closable], Vec::new()));
	let (cx, ..) = close_rect(10, 120, (4, 44), 1);
	assert!(!drawn.inked((10, 10, 12, 32)), "ink in the left padding");
	assert!(drawn.inked((22, 10, 20, 32)));
	// Between the title's room and the close button's glyph.
	assert!(
		!drawn.inked((cx - 2, 10, 4, 32)),
		"the title runs into the close button"
	);
}

#[test]
fn the_close_button_shows_only_when_asked_and_lights_up_when_hovered() {
	let rect = close_rect(10, 160, (4, 44), 1);
	assert_eq!(rect, (10 + 160 - 24, 23, 18, 18));
	let mut shown = tab(10, 160, "");
	shown.close = Some(false);
	let drawn = draw(&header(1, vec![shown], Vec::new()));
	assert!(drawn.inked(rect));
	assert!(!drawn.any(rect, COLORS.hover) && drawn.at(rect.0 + 9, rect.1 + 1) == COLORS.bar);
	let drawn = draw(&header(1, vec![tab(10, 160, "")], Vec::new()));
	assert!(!drawn.inked(rect));
	let mut hovered = tab(10, 160, "");
	hovered.close = Some(true);
	let drawn = draw(&header(1, vec![hovered], Vec::new()));
	// A rounded square of light: lit just inside its top, not in its corner.
	assert_ne!(drawn.at(rect.0 + 9, rect.1 + 1), COLORS.bar);
	assert_ne!(drawn.at(rect.0 + 3, rect.1 + 3), COLORS.bar);
	assert_eq!(drawn.at(rect.0, rect.1), COLORS.bar);
}

#[test]
fn a_dot_badge_comes_before_the_title_which_moves_right() {
	let mut dotted = tab(10, 200, "Hg");
	dotted.badge = Some(Badge::Dot(0x00ff00));
	let drawn = draw(&header(1, vec![dotted], Vec::new()));
	// A 6-pixel dot 12 pixels in, centered on the tab's body.
	assert_eq!(drawn.at(22 + 3, 16 + 16), 0x00ff00);
	assert!(!drawn.any((40, 4, 170, 44), 0x00ff00));
	assert!(!drawn.inked((10, 10, 26, 32)), "the title overlaps the dot");
	assert!(drawn.inked((36, 10, 30, 32)));
}

#[test]
fn a_bell_badge_is_a_mark_in_its_color() {
	let mut ringing = tab(10, 200, "");
	ringing.badge = Some(Badge::Bell(0xff0000));
	let drawn = draw(&header(1, vec![ringing], Vec::new()));
	let red = |pixel: u32| pixel >> 16 > 0x80 && pixel & 0xff < 0x40;
	let columns: Vec<_> = (10..210)
		.filter(|&x| (4..48).any(|y| red(drawn.at(x, y))))
		.collect();
	assert!(!columns.is_empty() && columns[0] >= 22 && *columns.last().unwrap() < 36);
}

#[test]
fn progress_fills_its_share_of_a_track_along_the_tab_bottom() {
	let mut busy = tab(10, 224, "");
	busy.fill = Some(COLORS.raised);
	busy.progress = Some((Some(50), 0x0000ff));
	let drawn = draw(&header(1, vec![busy], Vec::new()));
	// The track runs 12 pixels in from each side, 3 above the tab's bottom.
	let (x, y, w, h) = pill(10, 224, (4, 44), 1);
	let row = y + h - 3;
	let blue = |x| drawn.at(x, row) == 0x0000ff;
	assert!(blue(x + 12) && blue(x + 12 + 99));
	assert!(!blue(x + 12 + 101) && drawn.at(x + 12 + 101, row) != COLORS.raised);
	assert_eq!(
		drawn.at(x + w - 12, row),
		COLORS.raised,
		"the track ends 12 in"
	);
	assert_eq!(drawn.at(x + 11, row), COLORS.raised);
	// An unknown share is a full, dimmer bar.
	let mut unknown = tab(10, 224, "");
	unknown.fill = Some(COLORS.raised);
	unknown.progress = Some((None, 0x0000ff));
	let drawn = draw(&header(1, vec![unknown], Vec::new()));
	let end = drawn.at(x + w - 13, row);
	assert!(end != COLORS.raised && end != 0x0000ff && end & 0xff > 0x40);
}

pub(super) fn button(icon: Icon, hovered: bool, enabled: bool) -> HeaderButton {
	HeaderButton {
		rect: (300, 10, 36, 32),
		icon,
		hovered,
		enabled,
		pressed: false,
	}
}

#[test]
fn the_plus_icon_is_a_cross_of_two_bars() {
	let drawn = draw(&header(
		1,
		Vec::new(),
		vec![button(Icon::Plus, false, true)],
	));
	let (cx, cy) = (318, 26);
	for (x, y) in [
		(cx, cy),
		(cx - 5, cy),
		(cx + 5, cy),
		(cx, cy - 5),
		(cx, cy + 5),
	] {
		assert_eq!(drawn.at(x, y), COLORS.fg, "({x}, {y})");
	}
	for (x, y) in [
		(cx - 4, cy - 4),
		(cx + 4, cy + 4),
		(cx - 8, cy),
		(cx, cy + 8),
	] {
		assert_eq!(drawn.at(x, y), COLORS.bar, "({x}, {y})");
	}
}

#[test]
fn the_menu_icon_is_three_bars() {
	let drawn = draw(&header(
		1,
		Vec::new(),
		vec![button(Icon::Menu, false, true)],
	));
	let (cx, cy) = (318, 26);
	for y in [cy - 5, cy, cy + 5] {
		assert_eq!(drawn.at(cx - 6, y), COLORS.fg, "row {y}");
		assert_eq!(drawn.at(cx + 6, y), COLORS.fg, "row {y}");
	}
	for y in [cy - 3, cy + 3, cy - 8, cy + 8] {
		assert_eq!(drawn.at(cx, y), COLORS.bar, "row {y}");
	}
}

#[test]
fn hovered_buttons_get_a_rounded_light_and_flat_ones_none() {
	let drawn = draw(&header(
		1,
		Vec::new(),
		vec![button(Icon::Plus, false, true)],
	));
	assert!(!drawn.any((300, 10, 36, 32), COLORS.hover));
	let drawn = draw(&header(1, Vec::new(), vec![button(Icon::Plus, true, true)]));
	assert_eq!(drawn.at(302, 26), COLORS.hover);
	assert_eq!(drawn.at(300, 10), COLORS.bar, "rounded corner");
	// A disabled button does not light up.
	let drawn = draw(&header(
		1,
		Vec::new(),
		vec![button(Icon::Plus, true, false)],
	));
	assert!(!drawn.any((300, 10, 36, 32), COLORS.hover));
}

#[test]
fn arrows_are_centered_and_dim_when_disabled() {
	for icon in [Icon::Left, Icon::Right] {
		let drawn = draw(&header(1, Vec::new(), vec![button(icon, false, true)]));
		assert!(drawn.inked((310, 16, 16, 20)), "{icon:?}");
		assert!(!drawn.inked((300, 10, 8, 32)) && !drawn.inked((328, 10, 8, 32)));
		// Disabled: drawn, but no brighter than the dim color.
		let drawn = draw(&header(1, Vec::new(), vec![button(icon, false, false)]));
		let pixels = (300..336).flat_map(|x| (10..42).map(move |y| (x, y)));
		let shades: Vec<_> = pixels.map(|(x, y)| drawn.at(x, y) & 0xff).collect();
		assert!(
			shades.iter().any(|&shade| shade > 0x20),
			"{icon:?} not drawn"
		);
		assert!(
			shades.iter().all(|&shade| shade <= 0x80),
			"{icon:?} bright while disabled"
		);
	}
}

#[test]
fn every_size_doubles_at_twice_the_scale() {
	assert_eq!(pill(20, 300, (8, 88), 2), (20, 38, 300, 50));
	assert_eq!(close_rect(20, 300, (8, 88), 2), (20 + 300 - 48, 46, 36, 36));
	let mut raised = tab(20, 300, "");
	raised.fill = Some(COLORS.raised);
	let drawn = draw(&header(2, vec![raised], Vec::new()));
	assert_eq!(drawn.at(170, 4 + 30), COLORS.raised);
	assert_eq!(drawn.at(170, 4 + 29), COLORS.bar);
	assert_eq!(drawn.at(0, 4 + 86), COLORS.separator);
	assert_eq!(drawn.at(0, 4 + 85), COLORS.bar);
	// The dot doubles too: 12 pixels 24 in (solid in the 10 inside, blended
	// at its edge), and the title 16 after it.
	let mut dotted = tab(20, 300, "Hg");
	dotted.badge = Some(Badge::Dot(0x00ff00));
	let drawn = draw(&header(2, vec![dotted], Vec::new()));
	let green: Vec<_> = (20..320)
		.flat_map(|x| (4..92).map(move |y| (x, y)))
		.filter(|&(x, y)| drawn.at(x, y) == 0x00ff00)
		.collect();
	let span = |values: Vec<usize>| (*values.iter().min().unwrap(), *values.iter().max().unwrap());
	assert_eq!(span(green.iter().map(|&(x, _)| x).collect()), (45, 54));
	let rows = span(green.iter().map(|&(_, y)| y).collect());
	assert_eq!(rows, (4 + 51, 4 + 60), "centered on the tab's body");
	assert!(!drawn.inked((20, 4, 52, 88)) && drawn.inked((72, 4, 40, 88)));
}

/// The first column holding text ink.
fn first_ink(drawn: &Drawn) -> usize {
	(0..WIDTH).find(|&x| drawn.inked((x, 4, 1, 88))).unwrap()
}

#[test]
fn a_bell_badge_moves_the_title_right_past_its_mark() {
	for scale in [1, 2] {
		let px = 15.0 * scale as f32;
		let plain = draw(&header(scale, vec![tab(10, 200, "Hg")], Vec::new()));
		let mut ringing = tab(10, 200, "Hg");
		ringing.badge = Some(Badge::Bell(0xff0000));
		let rung = draw(&header(scale, vec![ringing], Vec::new()));
		// The mark's advance and a 6-pixel gap.
		let mut fonts = FontSet::new(Font::from_bytes(BUNDLED, 0).unwrap(), Vec::new());
		let shift = fonts.advance('!', px) + 6 * scale;
		assert_eq!(first_ink(&rung), first_ink(&plain) + shift, "{scale}x");
	}
}

#[test]
fn without_a_close_button_the_title_runs_to_the_padding() {
	let long = "cargo build --release --all-targets";
	for scale in [1, 2] {
		let (width, height) = (180 * scale, 44 * scale);
		let drawn = draw(&header(scale, vec![tab(10, width, long)], Vec::new()));
		let end = 10 + width;
		// Into the room a close button would take, never into the last 12.
		let close_room = (end - 28 * scale, 4, 16 * scale, height);
		assert!(drawn.inked(close_room), "{scale}x");
		assert!(
			!drawn.inked((end - 12 * scale, 4, 12 * scale, height)),
			"{scale}x"
		);
	}
}

#[test]
fn a_hovered_close_button_lights_up_from_the_tab_beneath() {
	let mut raised = tab(10, 160, "");
	raised.fill = Some(COLORS.raised);
	raised.close = Some(true);
	let drawn = draw(&header(1, vec![raised], Vec::new()));
	let (x, y, ..) = close_rect(10, 160, (4, 44), 1);
	let light = drawn.at(x + 11, y + 1);
	assert_eq!(light, blend(COLORS.raised, COLORS.fg, 40));
}

#[test]
fn progress_over_a_hundred_fills_the_track_and_no_more() {
	let mut busy = tab(10, 224, "");
	busy.fill = Some(COLORS.raised);
	busy.progress = Some((Some(250), 0x0000ff));
	let drawn = draw(&header(1, vec![busy], Vec::new()));
	let (x, y, w, h) = pill(10, 224, (4, 44), 1);
	let row = y + h - 3;
	assert_eq!(drawn.at(x + w - 13, row), 0x0000ff);
	assert_eq!(drawn.at(x + w - 12, row), COLORS.raised);
}

#[test]
fn progress_on_a_plain_tab_draws_its_track_on_the_bar() {
	let mut idle = tab(10, 224, "");
	idle.progress = Some((Some(0), 0x0000ff));
	let drawn = draw(&header(1, vec![idle], Vec::new()));
	let (x, y, w, h) = pill(10, 224, (4, 44), 1);
	let track = blend(COLORS.bar, 0x0000ff, 60);
	// Two rows of nothing done yet, 3 above the tab's bottom.
	for row in [y + h - 3, y + h - 2] {
		assert_eq!(drawn.at(x + 12, row), track);
		assert_eq!(drawn.at(x + w - 13, row), track);
	}
	assert_eq!(drawn.at(x + 12, y + h - 1), COLORS.bar);
	assert_eq!(drawn.at(x + 12, y + h - 4), COLORS.bar);
}

fn big_button(icon: Icon) -> HeaderButton {
	HeaderButton {
		rect: (300, 10, 72, 64),
		icon,
		hovered: false,
		enabled: true,
		pressed: false,
	}
}

#[test]
fn icons_double_at_twice_the_scale_and_their_strokes_grow_by_half() {
	let drawn = draw(&header(2, Vec::new(), vec![big_button(Icon::Plus)]));
	let (cx, cy) = (336, 42);
	let thickness = (cy - 10..cy + 10)
		.filter(|&y| drawn.at(cx + 8, y) == COLORS.fg)
		.count();
	let length = (300..372).filter(|&x| drawn.at(x, cy) == COLORS.fg).count();
	assert_eq!((thickness, length), (3, 24));
	let drawn = draw(&header(2, Vec::new(), vec![big_button(Icon::Menu)]));
	let width = (300..372).filter(|&x| drawn.at(x, cy) == COLORS.fg).count();
	assert_eq!(width, 28, "the menu's bars");
	let rows: Vec<_> = (10..74).filter(|&y| drawn.at(cx, y) == COLORS.fg).collect();
	assert_eq!(
		rows,
		[
			cy - 11,
			cy - 10,
			cy - 9,
			cy - 1,
			cy,
			cy + 1,
			cy + 9,
			cy + 10,
			cy + 11
		]
	);
}

#[test]
fn a_disabled_icon_is_drawn_in_the_dim_color() {
	let drawn = draw(&header(
		1,
		Vec::new(),
		vec![button(Icon::Plus, false, false)],
	));
	assert_eq!(drawn.at(318, 26), COLORS.dim);
	assert!(!drawn.any((300, 10, 36, 32), COLORS.fg));
}

#[test]
fn each_arrow_points_its_own_way() {
	for (icon, points_left) in [(Icon::Left, true), (Icon::Right, false)] {
		let drawn = draw(&header(1, Vec::new(), vec![button(icon, false, true)]));
		let columns: Vec<_> = (300..336)
			.filter(|&x| drawn.inked((x, 10, 1, 32)))
			.collect();
		let (first, last) = (columns[0], *columns.last().unwrap());
		let (tip, open) = if points_left {
			(first, last)
		} else {
			(last, first)
		};
		// The tip is a point; the open side spans both arms.
		let span = |x| {
			let (top, bottom) = drawn.ink_rows((x, 10, 1, 32));
			bottom - top
		};
		assert!(
			span(tip) < span(open),
			"{icon:?}: {} against {}",
			span(tip),
			span(open)
		);
	}
}

#[test]
fn each_tab_is_drawn_in_its_own_place() {
	let mut first = tab(10, 150, "one");
	first.fill = Some(COLORS.raised);
	let second = tab(166, 150, "two");
	let mut third = tab(322, 70, "");
	third.fill = Some(COLORS.hover);
	let drawn = draw(&header(1, vec![first, second, third], Vec::new()));
	// Just inside the top of each fill, clear of its rounded corners.
	assert_eq!(drawn.at(85, 20), COLORS.raised);
	assert_eq!(drawn.at(240, 20), COLORS.bar);
	assert_eq!(drawn.at(357, 20), COLORS.hover);
	assert!(drawn.inked((22, 16, 120, 32)) && drawn.inked((178, 16, 120, 32)));
	assert!(
		!drawn.inked((322, 4, 70, 44)),
		"the untitled tab has no text"
	);
}

#[test]
fn a_status_follows_the_title_in_its_own_color() {
	let mut busy = tab(10, 300, "vim");
	busy.label.status = Some("main");
	busy.label.colors = (COLORS.fg, 0x00ff00);
	let drawn = draw(&header(1, vec![busy], Vec::new()));
	let green = |pixel: u32| (pixel >> 8 & 0xff) > 0x80 && pixel >> 16 < 0x60;
	let status = (10..310)
		.find(|&x| (10..42).any(|y| green(drawn.at(x, y))))
		.expect("the status is drawn");
	let title = first_ink(&drawn);
	assert!(
		title >= 22 && status > title + 20,
		"title at {title}, status at {status}"
	);
}

#[test]
fn the_close_mark_is_centered_in_its_button() {
	for scale in [1, 2] {
		let width = 160 * scale;
		let mut shown = tab(10, width, "");
		shown.close = Some(false);
		let drawn = draw(&header(scale, vec![shown], Vec::new()));
		let rect @ (x, y, w, h) = close_rect(10, width, (4, 44 * scale), scale);
		let columns: Vec<_> = (x..x + w)
			.filter(|&column| drawn.inked((column, y, 1, h)))
			.collect();
		let (left, right) = (columns[0] - x, x + w - 1 - columns.last().unwrap());
		let (top, bottom) = drawn.ink_rows(rect);
		let (above, below) = (top - y, y + h - 1 - bottom);
		assert!(
			left.abs_diff(right) <= scale + 1,
			"{left} and {right} at {scale}x"
		);
		assert!(
			above.abs_diff(below) <= 3 * scale,
			"{above} and {below} at {scale}x"
		);
	}
}

#[test]
fn progress_doubles_at_twice_the_scale() {
	let mut busy = tab(10, 300, "");
	busy.fill = Some(COLORS.raised);
	busy.progress = Some((Some(50), 0x0000ff));
	let drawn = draw(&header(2, vec![busy], Vec::new()));
	let (x, y, w, h) = pill(10, 300, (4, 88), 2);
	let rows_of = |column, color| {
		let rows = (y..y + h).filter(|&row| drawn.at(column, row) == color);
		rows.collect::<Vec<_>>()
	};
	let bar = [y + h - 6, y + h - 5, y + h - 4, y + h - 3];
	assert_eq!(rows_of(x + 30, 0x0000ff), bar, "the share done");
	let track = blend(COLORS.raised, 0x0000ff, 60);
	assert_eq!(rows_of(x + w - 30, track), bar, "the rest of the track");
	let row = y + h - 6;
	let columns: Vec<_> = (x..x + w)
		.filter(|&column| [0x0000ff, track].contains(&drawn.at(column, row)))
		.collect();
	assert_eq!((columns[0], *columns.last().unwrap()), (x + 24, x + w - 25));
}

#[test]
fn corners_round_twice_as_wide_at_twice_the_scale() {
	// Two pixels in from a corner lies inside a 6-pixel arc but outside a
	// 12-pixel one.
	for (scale, inside) in [(1, true), (2, false)] {
		let mut raised = tab(20, 160 * scale, "");
		raised.fill = Some(COLORS.raised);
		let drawn = draw(&header(scale, vec![raised], Vec::new()));
		let (x, y, ..) = pill(20, 160 * scale, (4, 44 * scale), scale);
		assert_eq!(
			drawn.at(x + 2, y + 2) == COLORS.raised,
			inside,
			"tab at {scale}x"
		);
		let hovered = HeaderButton {
			rect: (300, 10, 36 * scale, 32 * scale),
			icon: Icon::Plus,
			hovered: true,
			enabled: true,
			pressed: false,
		};
		let drawn = draw(&header(scale, Vec::new(), vec![hovered]));
		assert_eq!(
			drawn.at(302, 12) == COLORS.hover,
			inside,
			"button at {scale}x"
		);
	}
}

#[test]
fn arrows_are_drawn_larger_than_the_tab_text() {
	for (icon, glyph) in [(Icon::Left, "‹"), (Icon::Right, "›")] {
		let arrow = draw(&header(1, Vec::new(), vec![button(icon, false, true)]));
		let (top, bottom) = arrow.ink_rows((300, 10, 36, 32));
		let title = draw(&header(1, vec![tab(10, 200, glyph)], Vec::new()));
		let (title_top, title_bottom) = title.ink_rows((10, 4, 200, 44));
		assert!(
			bottom - top > title_bottom - title_top,
			"{icon:?}: {} against {}",
			bottom - top,
			title_bottom - title_top
		);
	}
}

#[test]
fn a_body_never_grows_taller_than_its_header() {
	// A header shorter than a tab leaves the tab its whole height.
	assert_eq!(body(10, 100, (4, 20), 1), (10, 4, 100, 20));
	assert_eq!(body(10, 100, (4, 0), 1), (10, 4, 100, 0));
	assert_eq!(body(10, 100, (4, 40), 1), (10, 12, 100, 32));
}

#[test]
fn the_body_hugs_the_headers_bottom_edge_at_every_scale() {
	for scale in 1..=4 {
		let (y, height) = (7, 40 * scale);
		let (_, top, _, tall) = body(0, 50, (y, height), scale);
		assert_eq!(top + tall, y + height, "{scale}x");
		assert_eq!(tall, 32 * scale, "{scale}x");
	}
}

#[test]
fn the_floating_fill_clears_the_separator_and_the_top_edge() {
	for scale in 1..=3 {
		let rect = body(0, 90, (0, 40 * scale), scale);
		let (_, y, _, h) = inset(rect, scale);
		assert_eq!(y - rect.1, 3 * scale, "{scale}x top");
		assert_eq!(rect.1 + rect.3 - (y + h), 4 * scale, "{scale}x bottom");
	}
}

#[test]
fn the_floating_fill_of_a_tiny_body_saturates_instead_of_wrapping() {
	let (_, _, _, h) = inset((0, 0, 50, 5), 1);
	assert_eq!(h, 0);
	let (_, y, _, h) = inset((0, 10, 50, 0), 2);
	assert_eq!((y, h), (16, 0));
}

#[test]
fn a_hovered_tab_floats_clear_of_the_separator() {
	let mut hovered = tab(20, 160, "");
	hovered.fill = Some(COLORS.hover);
	let drawn = draw(&header(1, vec![hovered], Vec::new()));
	// The separator row and the one above stay the bar's.
	assert_eq!(drawn.at(100, 47), COLORS.separator);
	assert_eq!(drawn.at(100, 46), COLORS.bar);
	assert_eq!(drawn.at(100, 43), COLORS.hover);
	assert_eq!(drawn.at(100, 44), COLORS.bar);
	assert_eq!(drawn.at(100, 18), COLORS.bar);
	assert_eq!(drawn.at(100, 19), COLORS.hover);
}

#[test]
fn a_sidebar_row_fills_its_whole_rectangle() {
	let mut row = tab(10, 160, "");
	row.fill = Some(COLORS.hover);
	row.shape = TabShape::Row;
	let drawn = draw(&header(1, vec![row], Vec::new()));
	let (x, y, w, h) = body(10, 160, (4, 44), 1);
	assert_eq!(drawn.at(x + w / 2, y), COLORS.hover);
	assert_eq!(drawn.at(x + w / 2, y + h - 1), COLORS.hover);
}

#[test]
fn the_joined_tab_outlines_only_its_top_and_sides() {
	let mut active = tab(20, 160, "");
	active.fill = Some(COLORS.raised);
	active.shape = TabShape::Joined;
	let drawn = draw(&header(1, vec![active], Vec::new()));
	let (x, y, w, h) = body(20, 160, (4, 44), 1);
	for row in y + 12..y + h {
		assert_eq!(drawn.at(x - 1, row), COLORS.separator, "left, row {row}");
		assert_eq!(drawn.at(x + w, row), COLORS.separator, "right, row {row}");
	}
	assert_eq!(
		drawn.at(x - 2, y + 20),
		COLORS.bar,
		"one pixel of outline only"
	);
	assert_eq!(
		drawn.at(x + w + 1, y + 20),
		COLORS.bar,
		"one pixel of outline only"
	);
}

#[test]
fn progress_runs_along_the_bottom_of_a_joined_tab() {
	let mut busy = tab(10, 224, "");
	busy.fill = Some(COLORS.raised);
	busy.shape = TabShape::Joined;
	busy.progress = Some((Some(50), 0x0000ff));
	let drawn = draw(&header(1, vec![busy], Vec::new()));
	let (x, y, _, h) = body(10, 224, (4, 44), 1);
	let row = y + h - 3;
	assert_eq!(drawn.at(x + 12, row), 0x0000ff);
	assert_eq!(drawn.at(x + 12, y + h - 4), COLORS.raised);
}

#[test]
fn the_close_buttons_light_is_a_chip_not_a_circle() {
	let mut hovered = tab(10, 160, "");
	hovered.fill = Some(COLORS.raised);
	hovered.close = Some(true);
	let drawn = draw(&header(1, vec![hovered], Vec::new()));
	let (x, y, size, _) = close_rect(10, 160, (4, 44), 1);
	// A circle leaves its corner and the point beside it unlit; a 5-pixel
	// chip lights the second pixel of the top row.
	assert_eq!(drawn.at(x, y), COLORS.raised);
	assert_ne!(drawn.at(x + 2, y), COLORS.raised);
	assert_ne!(drawn.at(x + size - 3, y), COLORS.raised);
}

fn with_panes(width: usize, close: Option<bool>) -> HeaderTab<'static> {
	let mut split = tab(10, width, "Hg");
	split.panes = Some(0x00ff00);
	split.close = close;
	split
}

#[test]
fn the_panes_icon_sits_left_of_the_close_button_and_right_of_the_title() {
	for scale in [1, 2] {
		let (width, bounds) = (200 * scale, (4, 44 * scale));
		let icon = panes_rect(10, width, bounds, scale, true);
		let close = close_rect(10, width, bounds, scale);
		assert_eq!((icon.2, icon.3), (14 * scale, 12 * scale), "{scale}x");
		assert_eq!(icon.0 + icon.2 + 6 * scale, close.0, "{scale}x");
		let body = body(10, width, bounds, scale);
		assert_eq!(
			icon.1 + icon.3 / 2,
			body.1 + body.3 / 2,
			"{scale}x centered"
		);
	}
}

#[test]
fn without_a_close_button_the_icon_moves_to_the_padding() {
	let with = panes_rect(10, 200, (4, 44), 1, true);
	let without = panes_rect(10, 200, (4, 44), 1, false);
	assert!(without.0 > with.0);
	assert_eq!(without.0 + without.2 + 12, 10 + 200);
}

#[test]
fn a_split_tab_draws_its_icon_in_the_given_color_and_a_plain_one_does_not() {
	let drawn = draw(&header(1, vec![with_panes(200, None)], Vec::new()));
	let icon = panes_rect(10, 200, (4, 44), 1, false);
	assert!(drawn.any(icon, 0x00ff00));
	let plain = draw(&header(1, vec![tab(10, 200, "Hg")], Vec::new()));
	assert!(!plain.any(icon, 0x00ff00));
}

#[test]
fn the_icon_is_an_outlined_box_with_a_divider_and_a_half_line() {
	let drawn = draw(&header(1, vec![with_panes(200, None)], Vec::new()));
	let (x, y, w, h) = panes_rect(10, 200, (4, 44), 1, false);
	let lit = |dx: usize, dy: usize| drawn.at(x + dx, y + dy) == 0x00ff00;
	assert!(lit(3, 0) && lit(3, h - 1), "top and bottom edges");
	assert!(lit(0, 5) && lit(w - 1, 5), "left and right edges");
	assert!(lit(6, 5), "the vertical divider");
	assert!(lit(10, h / 2), "the line across the right half");
	assert!(!lit(10, 2), "the right half is otherwise empty");
	assert!(!lit(2, h / 2), "the left half is empty");
	assert!(!lit(0, 0), "rounded corner");
}

#[test]
fn the_title_gives_way_to_the_icon() {
	let long = "cargo build --release --all-targets and more";
	let mut split = tab(10, 200, long);
	split.panes = Some(0x00ff00);
	let with_icon = draw(&header(1, vec![split], Vec::new()));
	let without = draw(&header(1, vec![tab(10, 200, long)], Vec::new()));
	let icon = panes_rect(10, 200, (4, 44), 1, false);
	let (x, ..) = icon;
	assert!(!with_icon.inked((x - 4, 16, 4, 32)), "ink up to the icon");
	assert!(
		without.inked((x - 4, 16, 4, 32)),
		"the plain tab runs further"
	);
}

#[test]
fn the_icon_doubles_at_twice_the_scale() {
	let mut split = tab(20, 400, "");
	split.panes = Some(0x00ff00);
	let drawn = draw(&header(2, vec![split], Vec::new()));
	let (x, y, w, h) = panes_rect(20, 400, (4, 88), 2, false);
	assert_eq!((w, h), (28, 24));
	assert!(drawn.at(x + 6, y) == 0x00ff00 && drawn.at(x + 12, y + 4) == 0x00ff00);
}
