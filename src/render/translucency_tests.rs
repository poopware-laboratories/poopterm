//! Tests of window opacity drawn per pixel: the alpha an opacity gives,
//! the clearness byte that marks a translucent background, its conversion
//! to the premultiplied ARGB window systems composite, and images placed
//! over a translucent background.
use super::translucency::*;

#[test]
fn opacity_percent_maps_to_the_nearest_alpha() {
	assert_eq!(alpha(100), 255);
	assert_eq!(alpha(0), 0);
	// 60% of 255 is 153; 85% is 216.75, rounded up.
	assert_eq!(alpha(60), 153);
	assert_eq!(alpha(85), 217);
	assert_eq!(alpha(50), 128);
}

#[test]
fn opacity_past_a_hundred_is_opaque() {
	assert_eq!(alpha(101), 255);
	assert_eq!(alpha(usize::MAX), 255);
}

#[test]
fn background_alpha_is_opaque_where_the_window_cannot_show_alpha() {
	assert_eq!(background_alpha(80, false), 255);
	assert_eq!(background_alpha(80, true), alpha(80));
	assert_eq!(background_alpha(100, true), 255);
}

#[test]
fn marking_keeps_the_color_and_stores_how_clear_it_is() {
	assert_eq!(mark(0x12_3456, 255), 0x0012_3456);
	assert_eq!(mark(0x12_3456, 0), 0xff12_3456);
	assert_eq!(mark(0x12_3456, 153), 0x6612_3456);
	// Whatever the color carried in its top byte is replaced.
	assert_eq!(mark(0xab12_3456, 255), 0x0012_3456);
	assert_eq!(mark(0xab12_3456, 200), 0x3712_3456);
}

#[test]
fn every_unmarked_color_is_opaque() {
	assert_eq!(alpha_of(0x0000_0000), 255);
	assert_eq!(alpha_of(0x00ff_ffff), 255);
	assert_eq!(alpha_of(CLEAR), 0);
	for alpha in [0, 1, 100, 153, 254, 255] {
		assert_eq!(alpha_of(mark(0x80_8080, alpha)), alpha);
	}
}

#[test]
fn opaque_pixels_premultiply_to_themselves_with_full_alpha() {
	assert_eq!(premultiplied(0x0012_3456), 0xff12_3456);
	assert_eq!(premultiplied(0x0000_0000), 0xff00_0000);
	assert_eq!(premultiplied(0x00ff_ffff), 0xffff_ffff);
}

#[test]
fn translucent_pixels_premultiply_their_channels_by_their_alpha() {
	// Alpha 153 (60%): 255 → 153, 128 → 77 (76.8 rounded), 0 stays 0.
	assert_eq!(premultiplied(mark(0xff_8000, 153)), 0x9999_4d00);
	assert_eq!(premultiplied(mark(0xff_ffff, 128)), 0x8080_8080);
	assert_eq!(premultiplied(mark(0x40_2010, 0)), 0);
	assert_eq!(premultiplied(CLEAR), 0);
}

#[test]
fn premultiplied_channels_never_exceed_their_alpha() {
	for alpha in 0..=255u8 {
		for channel in [0u32, 1, 127, 128, 254, 255] {
			let pixel = premultiplied(mark(channel << 16 | channel << 8 | channel, alpha));
			let a = pixel >> 24;
			assert_eq!(a, u32::from(alpha));
			for shift in [0, 8, 16] {
				assert!((pixel >> shift & 0xff) <= a, "{pixel:#x}");
			}
		}
	}
}

#[test]
fn premultiplying_rows_converts_each_pixel_whatever_the_length() {
	let pixels: Vec<u32> = (0..37u32)
		.map(|i| mark(i * 0x0003_0507, (i * 7) as u8))
		.collect();
	for len in [0, 1, 3, 4, 7, 8, 9, 16, 17, 37] {
		let mut out = vec![0xdead_beef; len];
		premultiply(&pixels[..len], &mut out);
		let expected: Vec<u32> = pixels[..len].iter().map(|&p| premultiplied(p)).collect();
		assert_eq!(out, expected, "{len} pixels");
	}
}

#[test]
fn premultiplying_stops_at_the_shorter_slice() {
	let mut out = [7u32; 2];
	premultiply(&[0x10, 0x20, 0x30], &mut out);
	assert_eq!(out, [0xff00_0010, 0xff00_0020]);
	let mut out = [7u32; 4];
	premultiply(&[0x10], &mut out);
	assert_eq!(out, [0xff00_0010, 7, 7, 7]);
}

#[test]
fn making_rows_opaque_sets_full_alpha_and_keeps_the_colors() {
	let pixels = [
		0x0012_3456,
		mark(0xab_cdef, 100),
		CLEAR,
		0xffff_ffff,
		0x0000_0001,
	];
	let mut out = [0u32; 5];
	opaque(&pixels, &mut out);
	assert_eq!(
		out,
		[
			0xff12_3456,
			0xffab_cdef,
			0xff00_0000,
			0xffff_ffff,
			0xff00_0001
		]
	);
}

#[test]
fn over_an_opaque_pixel_blends_as_before() {
	let below = 0x0000_00ff;
	// Half red over opaque blue, as `blend` gives it.
	assert_eq!(over(below, 0x80ff_0000), 0x0080_007f);
	// Opaque replaces, transparent leaves it.
	assert_eq!(over(below, 0xff12_3456), 0x0012_3456);
	assert_eq!(over(below, 0x0012_3456), below);
}

#[test]
fn over_a_clear_pixel_takes_the_image_color_at_its_alpha() {
	assert_eq!(over(CLEAR, 0x9912_3456), mark(0x12_3456, 0x99));
	assert_eq!(over(CLEAR, 0xff12_3456), 0x0012_3456);
	assert_eq!(over(CLEAR, 0x0012_3456), CLEAR);
}

#[test]
fn over_a_translucent_pixel_composites_color_and_alpha() {
	// Opaque white at 60% under half black: alpha 128 + 153 × 127 / 255
	// = 204; the white keeps 153 × 127 of its 204 × 255 share.
	let below = mark(0xff_ffff, 153);
	let out = over(below, 0x8000_0000);
	assert_eq!(alpha_of(out), 204);
	let white = (255 * 153 * 127 + 204 * 255 / 2) / (204 * 255);
	assert_eq!(out & 0xff_ffff, white << 16 | white << 8 | white);
	// The same color above and below stays that color.
	let out = over(mark(0x40_8040, 153), 0x8040_8040);
	assert_eq!(out & 0xff_ffff, 0x40_8040);
}

#[test]
fn over_never_lowers_alpha() {
	for below in [0u8, 1, 100, 153, 254, 255] {
		for above in [0u32, 1, 100, 200, 255] {
			let out = over(mark(0x33_6699, below), above << 24 | 0xcc_9966);
			assert!(alpha_of(out) >= below, "{below} under {above}");
			assert!(u32::from(alpha_of(out)) >= above, "{below} under {above}");
		}
	}
}

#[test]
fn opacity_is_adjustable_where_it_is_drawn() {
	let unix = cfg!(any(
		target_os = "linux",
		target_os = "dragonfly",
		target_os = "freebsd",
		target_os = "netbsd",
		target_os = "openbsd"
	));
	assert_eq!(PER_PIXEL, unix);
	assert_eq!(ADJUSTABLE, unix || cfg!(target_os = "macos"));
}

#[test]
fn the_window_background_is_marked_only_where_alpha_is_shown() {
	assert_eq!(background(0x10_2030, 80, true), mark(0x10_2030, alpha(80)));
	assert_eq!(background(0x10_2030, 80, false), 0x10_2030);
	assert_eq!(background(0x10_2030, 100, true), 0x10_2030);
	// The theme's color is taken as RGB, whatever its top byte held.
	assert_eq!(background(0xff10_2030, 100, false), 0x10_2030);
}

#[test]
fn frames_for_a_window_without_alpha_shown_are_copied_opaque_where_it_takes_alpha() {
	let pixels = [0x10_2030, mark(0x40_5060, 0x99)];
	let mut out = [0u32; 2];
	copy_opaque(&pixels, &mut out);
	match PER_PIXEL {
		// A transparent window, whose visual may take alpha: shown opaque.
		true => assert_eq!(out, [0xff10_2030, 0xff40_5060]),
		false => assert_eq!(out, pixels),
	}
	let mut out = [7u32; 3];
	copy_opaque(&pixels, &mut out);
	assert_eq!(out[2], 7, "only what both hold");
}

#[test]
fn only_full_opacity_is_opaque() {
	assert!(!translucent(100));
	assert!(!translucent(150));
	assert!(translucent(99));
	assert!(translucent(60));
	assert!(translucent(0));
}
