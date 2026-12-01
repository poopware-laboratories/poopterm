//! Tests of the chrome's lighting: reliefs lit from above, gradients cut to
//! rounded corners, and text that reads on a lit face.
use super::bevel::{
	Relief, bands, corner_inset, gloss, ink_on, linear, panel, raised, shadow_layers, sunken,
};
use crate::ui::contrast::{luminance, ratio};

const FACES: [u32; 6] = [0x000000, 0x1c140c, 0x3a3a3a, 0x808080, 0xf4f4f6, 0xffffff];

#[test]
fn a_raised_face_is_lit_above_and_shaded_below() {
	for dark in [false, true] {
		for face in FACES {
			let Relief {
				edge,
				light,
				shade,
				top,
				bottom,
			} = raised(face, dark);
			let what = format!("{face:06x} dark {dark}");
			assert!(
				luminance(light) >= luminance(top),
				"{what}: light under top"
			);
			assert!(
				luminance(top) >= luminance(bottom),
				"{what}: face lit from below"
			);
			assert!(
				luminance(bottom) >= luminance(shade),
				"{what}: shade over bottom"
			);
			assert!(
				luminance(shade) >= luminance(edge),
				"{what}: edge over shade"
			);
		}
	}
}

#[test]
fn a_raised_mid_gray_face_shows_every_edge() {
	// Away from black and white each part is its own shade.
	for dark in [false, true] {
		let Relief {
			edge,
			light,
			shade,
			top,
			bottom,
		} = raised(0x808080, dark);
		assert!(light > top && top > bottom && bottom > shade && shade > edge);
	}
}

#[test]
fn a_sunken_face_swaps_light_and_shade() {
	for dark in [false, true] {
		for face in FACES {
			let up = raised(face, dark);
			let down = sunken(face, dark);
			assert_eq!((down.light, down.shade), (up.shade, up.light), "{face:06x}");
			assert_eq!(down.edge, up.edge, "{face:06x}");
			// A well is darkest at its top, where the rim's shadow falls.
			assert!(luminance(down.top) <= luminance(down.bottom), "{face:06x}");
		}
	}
}

#[test]
fn dark_themes_light_their_reliefs_less_than_light_themes() {
	let face = 0x606060;
	let (dark, light) = (raised(face, true), raised(face, false));
	assert!(
		dark.light < light.light,
		"{:06x} {:06x}",
		dark.light,
		light.light
	);
	assert!(
		dark.edge < light.edge,
		"{:06x} {:06x}",
		dark.edge,
		light.edge
	);
}

#[test]
fn a_linear_ramp_runs_from_its_top_color_to_its_bottom_color() {
	assert_eq!(linear(0x000000, 0xffffff, 0, 11), 0x000000);
	assert_eq!(linear(0x000000, 0xffffff, 10, 11), 0xffffff);
	assert_eq!(linear(0x000000, 0xffffff, 5, 11), 0x7f7f7f);
	// Rows past the end, and one-row ramps, take the bottom color.
	assert_eq!(linear(0x102030, 0x405060, 40, 11), 0x405060);
	assert_eq!(linear(0x102030, 0x405060, 0, 1), 0x405060);
	assert_eq!(linear(0x102030, 0x405060, 0, 0), 0x405060);
}

#[test]
fn a_linear_ramp_never_steps_backwards() {
	let mut previous = 0;
	for row in 0..37 {
		let color = linear(0x101010, 0xe0e0e0, row, 37);
		assert!(
			color >= previous,
			"row {row}: {color:06x} after {previous:06x}"
		);
		previous = color;
	}
}

#[test]
fn gloss_is_brightest_at_the_top_and_breaks_at_the_middle() {
	let base = 0x2060c0;
	let height = 40;
	let at = |row| luminance(gloss(base, row, height));
	assert!(at(0) > at(19), "the upper sheen fades downward");
	assert!(at(19) > at(20), "the sheen ends in a step at the middle");
	assert!(at(39) > at(20), "the lower half glows toward the bottom");
	assert_eq!(
		gloss(base, 20, height),
		base,
		"the lower half starts at the base"
	);
}

#[test]
fn gloss_of_a_tiny_or_empty_face_is_its_base() {
	assert_eq!(gloss(0x123456, 0, 0), 0x123456);
	assert_eq!(gloss(0x123456, 0, 1), 0x123456);
}

#[test]
fn corners_cut_rows_near_the_top_and_bottom_only() {
	let (radius, height) = (8, 30);
	assert_eq!(
		corner_inset(radius, 0, height),
		corner_inset(radius, 29, height)
	);
	assert!(
		corner_inset(radius, 0, height) >= 4,
		"the first row is cut deep"
	);
	assert_eq!(
		corner_inset(radius, 8, height),
		0,
		"below the curve, rows are whole"
	);
	assert_eq!(corner_inset(radius, 15, height), 0);
	for row in 1..radius {
		assert!(
			corner_inset(radius, row, height) <= corner_inset(radius, row - 1, height),
			"row {row} cut deeper than the row above"
		);
	}
}

#[test]
fn square_corners_cut_nothing() {
	for row in 0..10 {
		assert_eq!(corner_inset(0, row, 10), 0);
	}
}

#[test]
fn a_radius_past_half_the_height_rounds_like_a_pill() {
	// A pill 10 rows tall rounds by 5 at most.
	assert_eq!(corner_inset(50, 4, 10), corner_inset(5, 4, 10));
	assert_eq!(corner_inset(50, 0, 10), corner_inset(5, 0, 10));
}

#[test]
fn bands_cover_the_rect_inside_its_corners_and_merge_equal_rows() {
	let rect = (10, 20, 100, 30);
	let flat = bands(rect, 6, |_, _| 0xabcdef);
	// One band for the square middle, plus one per distinct corner row.
	assert!(flat.len() <= 2 * 6 + 1, "{} bands", flat.len());
	let covered: usize = flat.iter().map(|&((_, _, _, h), _)| h).sum();
	assert_eq!(covered, 30, "every row covered once");
	for &((x, y, w, h), color) in &flat {
		assert_eq!(color, 0xabcdef);
		assert!(x >= 10 && x + w <= 110, "{x} {w}");
		assert!(y >= 20 && y + h <= 50, "{y} {h}");
	}
	let middle = flat.iter().find(|&&((_, y, _, _), _)| y == 26).unwrap();
	assert_eq!(middle.0, (10, 26, 100, 18), "the middle is one whole band");
}

#[test]
fn bands_follow_the_ramp_row_by_row() {
	let rect = (0, 0, 40, 4);
	let shades = bands(rect, 0, |row, _| [1, 2, 3, 4][row]);
	let colors: Vec<_> = shades.iter().map(|&(_, color)| color).collect();
	assert_eq!(colors, [1, 2, 3, 4]);
	assert!(
		shades
			.iter()
			.all(|&((x, _, w, h), _)| x == 0 && w == 40 && h == 1)
	);
}

#[test]
fn empty_rects_have_no_bands() {
	assert!(bands((0, 0, 0, 10), 4, |_, _| 1).is_empty());
	assert!(bands((0, 0, 10, 0), 4, |_, _| 1).is_empty());
}

#[test]
fn rows_cut_away_entirely_are_left_out() {
	// A 6-pixel-wide pill: its top and bottom rows are cut to nothing.
	for ((_, _, w, _), _) in bands((0, 0, 6, 20), 10, |_, _| 1) {
		assert!(w > 0);
	}
}

#[test]
fn ink_reads_on_every_face() {
	for face in [
		0x000000, 0x2060c0, 0x808080, 0xc0a040, 0xf0f0f0, 0xffffff, 0xff5f57,
	] {
		let ink = ink_on(face);
		assert!(ink == 0xffffff || ink == 0x101010, "{ink:06x}");
		assert!(ratio(ink, face) >= 4.5, "{face:06x}: {}", ratio(ink, face));
	}
}

#[test]
fn ink_is_white_on_dark_faces_and_dark_on_light_ones() {
	assert_eq!(ink_on(0x1040a0), 0xffffff);
	assert_eq!(ink_on(0xe8e8e8), 0x101010);
}

#[test]
fn a_shadow_fades_outward_and_drops_below_the_panel() {
	let (ground, rect, scale) = (0x202020, (100, 50, 200, 100), 2);
	let layers = shadow_layers(ground, rect, scale);
	assert!(layers.len() >= 2);
	for pair in layers.windows(2) {
		let ((outer, outer_color), (inner, inner_color)) = (pair[0], pair[1]);
		assert!(
			outer.2 >= inner.2 && outer.3 >= inner.3,
			"drawn outermost first"
		);
		assert!(
			luminance(outer_color) >= luminance(inner_color),
			"darker inward"
		);
	}
	for &((x, y, w, h), color) in &layers {
		assert!(luminance(color) <= luminance(ground));
		// Below the panel the shadow reaches further than above it.
		assert!(
			y >= 50 && x >= 100 && x + w <= 300 && y + h <= 150,
			"{x} {y} {w} {h}"
		);
	}
	let deepest = layers.last().unwrap().0;
	assert!(deepest.1 > 50, "the shadow drops below the panel's top");
}

#[test]
fn a_shadow_on_black_still_reads_as_a_shadow() {
	// Nothing is darker than black: the shadow keeps to black, never wraps.
	for (_, color) in shadow_layers(0x000000, (0, 0, 50, 50), 1) {
		assert_eq!(color, 0x000000);
	}
}

#[test]
fn the_panel_leaves_room_for_its_shadow_at_the_sides_and_below() {
	let frame = (100, 50, 200, 100);
	for scale in [1, 2] {
		let (x, y, w, h) = panel(frame, scale);
		assert_eq!((x, y), (100 + 3 * scale, 50), "x{scale}");
		assert_eq!(x - 100, 300 - (x + w), "x{scale}: centered across");
		assert!(
			150 - (y + h) > x - 100,
			"x{scale}: drops further than it spreads"
		);
		// The deepest shadow layer shows past the panel's bottom.
		let deepest = shadow_layers(0x404040, frame, scale).last().unwrap().0;
		assert!(deepest.1 + deepest.3 > y + h, "x{scale}");
	}
}

#[test]
fn a_panel_too_small_for_its_shadow_is_empty_not_negative() {
	assert_eq!(panel((0, 0, 4, 4), 2), (6, 0, 0, 0));
}

#[test]
fn a_bar_is_brightest_on_its_top_line_and_darkest_on_its_edge() {
	use super::bevel::bar_light;
	for dark in [false, true] {
		for bar in [0x1c140c, 0x2a2a2a, 0xe8e8ec, 0xf6f6f6] {
			let light = bar_light(bar, dark);
			let what = format!("{bar:06x} dark {dark}");
			assert!(luminance(light.highlight) >= luminance(light.top), "{what}");
			assert!(luminance(light.top) >= luminance(bar), "{what}");
			assert!(luminance(bar) >= luminance(light.bottom), "{what}");
			assert!(luminance(light.bottom) > luminance(light.edge), "{what}");
		}
	}
}

#[test]
fn dark_grounds_are_told_from_light_ones() {
	use super::bevel::dark;
	assert!(dark(0x000000) && dark(0x1c140c) && dark(0x2a2a2a));
	assert!(!dark(0xffffff) && !dark(0xe8e8ec) && !dark(0xa0a0a0));
}

#[test]
fn white_reads_on_a_gloss_in_every_themes_accent() {
	use super::bevel::gloss_base;
	use crate::theme::{Theme, ThemeKind};
	let mut kind = ThemeKind::MacOsDark;
	loop {
		let theme = Theme::from_kind(kind);
		let bar = crate::ui::chrome_colors::chrome_colors(&theme).chrome;
		let base = gloss_base(bar, theme.palette[4]);
		// The sheen at the top is the lightest part the title crosses.
		let sheen = gloss(base, 0, 28);
		let ink = ink_on(base);
		assert!(
			ratio(ink, base) >= 4.5,
			"{kind:?}: {:.2} on {base:06x}",
			ratio(ink, base)
		);
		assert!(
			ratio(ink, sheen) >= 3.0,
			"{kind:?}: {:.2} on the sheen",
			ratio(ink, sheen)
		);
		kind = kind.next();
		if kind == ThemeKind::MacOsDark {
			break;
		}
	}
}

#[test]
fn a_light_accent_is_deepened_further_than_a_dark_one() {
	use super::bevel::gloss_base;
	let (light, dark) = (
		gloss_base(0x202020, 0xa0c8ff),
		gloss_base(0x202020, 0x1040a0),
	);
	assert!(ratio(0xffffff, light) >= 4.5 && ratio(0xffffff, dark) >= 4.5);
	// Both keep their hue: blue stays the strongest channel.
	for base in [light, dark] {
		assert!(base & 0xff > (base >> 16) & 0xff, "{base:06x}");
	}
	assert_eq!(
		gloss_base(0xffffff, 0xffffff) >> 16 & 0xff,
		gloss_base(0xffffff, 0xffffff) & 0xff
	);
}

#[test]
fn looks_read_back_from_the_names_they_save_under() {
	use super::bevel::Look;
	for look in [Look::Flat, Look::Bevel] {
		assert_eq!(Look::named(look.name()), Some(look));
	}
	assert_eq!(
		Look::named(" Bevel "),
		Some(Look::Bevel),
		"spaces and case are forgiven"
	);
	assert_eq!(Look::named("aqua"), None);
	assert_eq!(
		Look::default(),
		Look::Flat,
		"the flat chrome stays the default"
	);
}

#[test]
fn chrome_style_is_read_from_the_config() {
	use super::bevel::Look;
	use crate::config::Preferences;
	assert_eq!(Preferences::parse("").chrome_style, Look::Flat);
	assert_eq!(
		Preferences::parse("chrome_style = \"bevel\"").chrome_style,
		Look::Bevel
	);
	assert_eq!(
		Preferences::parse("chrome_style = flat").chrome_style,
		Look::Flat
	);
	// An unknown style keeps the default instead of failing.
	assert_eq!(
		Preferences::parse("chrome_style = \"chrome\"").chrome_style,
		Look::Flat
	);
}

#[test]
fn a_bars_face_never_shades_toward_its_text() {
	use super::bevel::bar_light;
	// Light text on a dark bar: the face only darkens. Dark text on a
	// light bar: the face only lightens.
	for bar in [0x000000, 0x1c140c, 0x2a2a2a, 0x24273a] {
		let light = bar_light(bar, true);
		assert_eq!(light.top, bar, "{bar:06x}");
		assert!(luminance(light.bottom) <= luminance(bar), "{bar:06x}");
	}
	for bar in [0xe8e8ec, 0xf6f6f6, 0xfaf4ed] {
		let light = bar_light(bar, false);
		assert_eq!(light.bottom, bar, "{bar:06x}");
		assert!(luminance(light.top) >= luminance(bar), "{bar:06x}");
	}
}
