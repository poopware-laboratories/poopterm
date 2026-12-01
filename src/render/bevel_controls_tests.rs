//! Pixel tests of the bevelled Settings switch and segmented control: lit
//! the way the colors say, drawn only inside their own boxes, at two scales.
use super::{
	bevel_controls::{segmented, switch},
	glyphs::FontSet,
	painter::Painter,
	scene::Scene,
};
use crate::{
	fonts::{BUNDLED, Font},
	ui::{
		bevel::gloss,
		bevel_controls::{self, Face, Palette},
		contrast::luminance,
	},
};

const GROUND: u32 = 0x123456;

const COLORS: Palette = Palette {
	background: 0x202020,
	border: 0x808080,
	accent: 0x3060ff,
	fg: 0xeeeeee,
};

/// The switch's track and knob at `scale`, as the Settings pen places them,
/// on a 60×40 page.
fn switch_rects(
	scale: usize,
	on: bool,
) -> ((usize, usize, usize, usize), (usize, usize, usize, usize)) {
	let s = scale;
	let track = (10 * s, 10 * s, 34 * s, 20 * s);
	let left = if on {
		track.0 + 14 * s
	} else {
		track.0 + 2 * s
	};
	(track, (left, track.1 + 2 * s, 16 * s, 16 * s))
}

/// The segmented track and its second segment at `scale` on a 180×40 page.
fn segmented_rects(scale: usize) -> ((usize, usize, usize, usize), (usize, usize, usize, usize)) {
	let s = scale;
	(
		(10 * s, 6 * s, 156 * s, 28 * s),
		(88 * s, 8 * s, 76 * s, 24 * s),
	)
}

/// Pixels of a `(width, height)` page of `GROUND` after `draw`.
fn painted((width, height): (usize, usize), draw: impl FnOnce(&mut Scene)) -> Vec<u32> {
	let mut scene = Scene::new(width, height);
	draw(&mut scene);
	let mut pixels = vec![GROUND; width * height];
	let mut fonts = FontSet::new(Font::from_bytes(BUNDLED, 0).unwrap(), Vec::new());
	scene.replay(&mut Painter::new(&mut pixels, width, height), &mut fonts);
	pixels
}

fn switch_pixels(scale: usize, on: bool) -> (Vec<u32>, usize) {
	let width = 60 * scale;
	let look = bevel_controls::switch(COLORS, on);
	let pixels = painted((width, 40 * scale), |p| {
		switch(p, switch_rects(scale, on), &look, scale)
	});
	(pixels, width)
}

fn assert_only_inside(pixels: &[u32], width: usize, (x, y, w, h): (usize, usize, usize, usize)) {
	for (at, &pixel) in pixels.iter().enumerate() {
		let (px, py) = (at % width, at / width);
		let inside = (x..x + w).contains(&px) && (y..y + h).contains(&py);
		assert!(inside || pixel == GROUND, "({px}, {py}) painted outside");
	}
}

#[test]
fn a_switch_paints_only_inside_its_track_in_either_state_and_scale() {
	for scale in [1, 2] {
		for on in [false, true] {
			let (pixels, width) = switch_pixels(scale, on);
			assert_only_inside(&pixels, width, switch_rects(scale, on).0);
		}
	}
}

#[test]
fn an_off_track_is_darker_at_its_top_than_its_bottom_as_a_well_is() {
	let (pixels, width) = switch_pixels(1, false);
	// The track's right half, clear of the knob, two rows in from the rim.
	let (top, bottom) = (pixels[12 * width + 30], pixels[27 * width + 30]);
	assert!(
		luminance(top) < luminance(bottom),
		"{top:06x} over {bottom:06x}"
	);
}

#[test]
fn an_on_track_glosses_bright_above_and_deeper_at_its_middle() {
	let look = bevel_controls::switch(COLORS, true);
	let Face::Glossy { base, .. } = look.track else {
		panic!("on is glossy");
	};
	let (pixels, width) = switch_pixels(1, true);
	// The track's left half, clear of the knob: the sheen row, then the base.
	let sheen = pixels[11 * width + 22];
	assert_eq!(sheen, gloss(base, 0, 18));
	assert!(luminance(sheen) > luminance(pixels[20 * width + 22]));
}

#[test]
fn the_knob_is_white_on_top_and_rides_to_the_right_end_when_on() {
	for scale in [1, 2] {
		for on in [false, true] {
			let (pixels, width) = switch_pixels(scale, on);
			let (_, (kx, ky, kw, _)) = switch_rects(scale, on);
			let face = pixels[(ky + 2 * scale) * width + kx + kw / 2];
			assert_eq!(face, 0xffffff, "x{scale} on {on}");
		}
	}
}

#[test]
fn the_knob_is_outlined_in_its_edge() {
	let look = bevel_controls::switch(COLORS, false);
	// At 2x the outline is two pixels thick, clear of the curve's smoothing.
	let (pixels, width) = switch_pixels(2, false);
	let (_, (kx, ky, kw, _)) = switch_rects(2, false);
	assert_eq!(pixels[(ky + 1) * width + kx + kw / 2], look.knob.edge);
}

fn segmented_pixels(scale: usize) -> (Vec<u32>, usize) {
	let width = 180 * scale;
	let look = bevel_controls::segmented(COLORS);
	let pixels = painted((width, 40 * scale), |p| {
		segmented(p, segmented_rects(scale), &look, scale)
	});
	(pixels, width)
}

#[test]
fn a_segmented_control_paints_only_inside_its_track() {
	for scale in [1, 2] {
		let (pixels, width) = segmented_pixels(scale);
		assert_only_inside(&pixels, width, segmented_rects(scale).0);
	}
}

#[test]
fn its_track_is_a_sunken_well_and_the_chosen_segment_glosses() {
	let look = bevel_controls::segmented(COLORS);
	let (pixels, width) = segmented_pixels(1);
	// The first segment is not chosen: the bare track, shading down.
	let (top, bottom) = (pixels[8 * width + 40], pixels[31 * width + 40]);
	assert_eq!(top, look.track.top);
	assert_eq!(bottom, look.track.bottom);
	// The second is: outlined, then a sheen brighter than its base.
	let (base, edge) = look.chosen;
	assert_eq!(pixels[8 * width + 120], edge);
	assert_eq!(pixels[9 * width + 120], gloss(base, 0, 22));
	assert!(luminance(pixels[9 * width + 120]) > luminance(base));
}

#[test]
fn the_rims_of_the_track_are_lit_from_above_like_a_well() {
	let look = bevel_controls::segmented(COLORS);
	let (pixels, width) = segmented_pixels(1);
	assert_eq!(pixels[6 * width + 40], look.track.edge, "outline");
	assert_eq!(pixels[7 * width + 40], look.track.light, "the near rim");
	assert_eq!(pixels[32 * width + 40], look.track.shade, "the far rim");
}
