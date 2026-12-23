//! Color glyphs from bitmap fonts: the PNG decoded and resampled from its
//! strike's size to the font size.
use super::{Metrics, cbdt::ColorBitmap};

/// Largest side of a resampled glyph, as for outlines.
const MAX_SIDE: usize = 4096;

/// `bitmap` at `px` pixels per em, as `0xAARRGGBB` pixels with straight
/// alpha; `None` when its PNG does not decode.
pub(crate) fn render(bitmap: &ColorBitmap, px: f32) -> Option<(Metrics, Vec<u32>)> {
	let image = crate::graphics::kitty::decode::png(bitmap.png)?;
	let scale = px / f32::from(bitmap.ppem.max(1));
	let side = |pixels: usize| ((pixels as f32 * scale).round() as usize).clamp(1, MAX_SIDE);
	let (width, height) = (side(image.width), side(image.height));
	let metrics = Metrics {
		xmin: (f32::from(bitmap.left) * scale).round() as i32,
		ymin: (f32::from(bitmap.top) * scale).round() as i32 - height as i32,
		width,
		height,
		advance_width: f32::from(bitmap.advance) * scale,
	};
	let source = (image.width, image.height);
	Some((metrics, resample(&image.pixels, source, (width, height))))
}

/// Box-filters `pixels` (rows of `width`) to `to`, weighting colors by
/// alpha so transparent pixels do not darken the edges.
pub(crate) fn resample(
	pixels: &[u32],
	(width, height): (usize, usize),
	to: (usize, usize),
) -> Vec<u32> {
	if to == (width, height) {
		return pixels.to_vec();
	}
	if to.0 >= width && to.1 >= height {
		return grow(pixels, (width, height), to);
	}
	// The source pixels behind output pixel `i` of `n`: at least one.
	let span =
		|i: usize, from: usize, n: usize| (i * from / n, ((i + 1) * from / n).max(i * from / n + 1));
	let mut out = Vec::with_capacity(to.0 * to.1);
	for y in 0..to.1 {
		let (top, bottom) = span(y, height, to.1);
		for x in 0..to.0 {
			let (left, right) = span(x, width, to.0);
			let (mut sum, mut alpha) = ([0u64; 3], 0u64);
			for row in top..bottom {
				for &pixel in &pixels[row * width + left..row * width + right] {
					let a = u64::from(pixel >> 24);
					alpha += a;
					for (channel, shift) in sum.iter_mut().zip([16, 8, 0]) {
						*channel += u64::from(pixel >> shift & 0xff) * a;
					}
				}
			}
			let count = ((bottom - top) * (right - left)) as u64;
			let rgb = match alpha {
				0 => 0,
				_ => sum
					.iter()
					.fold(0, |rgb, &c| rgb << 8 | ((c + alpha / 2) / alpha) as u32),
			};
			out.push((((alpha + count / 2) / count) as u32) << 24 | rgb);
		}
	}
	out
}

/// Bilinear upscaling, weighting colors by alpha so transparent pixels do
/// not darken the edges it creates.
fn grow(pixels: &[u32], (width, height): (usize, usize), to: (usize, usize)) -> Vec<u32> {
	let sample = |x: usize, y: usize| pixels[y * width + x];
	let axis = |i: usize, from: usize, n: usize| {
		let at = ((i as f32 + 0.5) * from as f32 / n as f32 - 0.5).max(0.0);
		let low = at.floor() as usize;
		let low = low.min(from - 1);
		(
			low,
			(low + 1).min(from - 1),
			(at - low as f32).clamp(0.0, 1.0),
		)
	};
	let mut out = Vec::with_capacity(to.0 * to.1);
	for y in 0..to.1 {
		let (top, bottom, fy) = axis(y, height, to.1);
		for x in 0..to.0 {
			let (left, right, fx) = axis(x, width, to.0);
			let corners = [
				(sample(left, top), (1.0 - fx) * (1.0 - fy)),
				(sample(right, top), fx * (1.0 - fy)),
				(sample(left, bottom), (1.0 - fx) * fy),
				(sample(right, bottom), fx * fy),
			];
			let mut alpha = 0.0;
			let mut rgb = [0.0; 3];
			for (pixel, weight) in corners {
				let a = f32::from((pixel >> 24) as u8) * weight;
				alpha += a;
				for (channel, shift) in rgb.iter_mut().zip([16, 8, 0]) {
					*channel += f32::from((pixel >> shift & 0xff) as u8) * a;
				}
			}
			let a = (alpha.round() as u32).min(255);
			let rgb = if alpha == 0.0 {
				0
			} else {
				rgb
					.iter()
					.fold(0, |rgb, &c| rgb << 8 | (c / alpha).round() as u32)
			};
			out.push(a << 24 | rgb);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	const RED: u32 = 0xffff_0000;
	const BLUE: u32 = 0xff00_00ff;
	const CLEAR: u32 = 0x0000_0000;

	#[test]
	fn the_same_size_keeps_every_pixel() {
		let pixels = [RED, BLUE, 0x80_123456, CLEAR, 0xff_00ff00, 0x01_ffffff];
		assert_eq!(resample(&pixels, (3, 2), (3, 2)), pixels);
	}

	#[test]
	fn shrinking_averages_the_pixels_behind_each_one() {
		let pixels = [RED, BLUE, BLUE, RED];
		assert_eq!(resample(&pixels, (2, 2), (1, 1)), [0xff80_0080]);
		// Rows and columns shrink independently.
		assert_eq!(
			resample(&[RED, RED, BLUE, BLUE], (2, 2), (2, 1)),
			[0xff80_0080; 2]
		);
		assert_eq!(
			resample(&[RED, BLUE, RED, BLUE], (2, 2), (2, 1)),
			[RED, BLUE]
		);
	}

	#[test]
	fn transparent_pixels_do_not_darken_the_colors_they_border() {
		// Averaging straight colors would give a dark half-red.
		let edge = resample(&[RED, CLEAR], (2, 1), (1, 1));
		assert_eq!(edge, [0x80ff_0000]);
		assert_eq!(resample(&[CLEAR; 4], (2, 2), (1, 1)), [CLEAR]);
		// A faint pixel tints the result by its weight only.
		let tinted = resample(&[RED, 0x3300_00ff], (2, 1), (1, 1));
		assert_eq!(tinted, [0x99d5_002b]);
	}

	#[test]
	fn growing_interpolates_between_source_pixels() {
		assert_eq!(
			resample(&[RED, BLUE], (2, 1), (4, 1)),
			[RED, 0xffbf_0040, 0xff40_00bf, BLUE]
		);
		let rows = resample(&[RED, BLUE], (2, 1), (4, 2));
		assert_eq!(rows[..4], [RED, 0xffbf_0040, 0xff40_00bf, BLUE]);
		assert_eq!(rows[4..], rows[..4]);
	}

	#[test]
	fn growing_a_transparent_edge_does_not_darken_it() {
		let out = resample(&[RED, CLEAR], (2, 1), (4, 1));
		assert_eq!(out[0], RED);
		assert!(out[3] == CLEAR);
		// The red fades out without gaining a dark fringe.
		assert_eq!(out[1], 0xbf_ff_00_00);
		assert_eq!(out[2], 0x40_ff_00_00);
	}

	#[test]
	fn growing_one_pixel_keeps_its_color() {
		for color in [RED, BLUE, 0x80_12_34_56, 0x01_ff_ff_ff] {
			let out = resample(&[color], (1, 1), (5, 4));
			assert!(out.iter().all(|&pixel| pixel == color));
		}
	}

	#[test]
	fn uneven_shrinks_still_use_every_source_pixel() {
		// Three columns into two: the boxes are one and two pixels wide.
		let out = resample(&[RED, BLUE, BLUE], (3, 1), (2, 1));
		assert_eq!(out, [RED, BLUE]);
		let out = resample(&[RED, RED, BLUE, BLUE, BLUE], (5, 1), (2, 1));
		assert_eq!(out, [RED, BLUE]);
		// Seven into three.
		let out = resample(&[RED; 7], (7, 1), (3, 1));
		assert_eq!(out, [RED; 3]);
	}
}

#[cfg(test)]
mod more_tests {
	use super::*;

	const RED: u32 = 0xffff_0000;
	const BLUE: u32 = 0xff00_00ff;
	const CLEAR: u32 = 0x0000_0000;

	#[test]
	fn bilinear_upscaling_stays_between_its_source_pixels() {
		let pixels = [
			0xff10_2030,
			0x8040_5060,
			0x20a0_b0c0,
			0xffd0_e0f0,
			0x00ff_ffff,
			0x80ff_ffff,
		];
		let out = resample(&pixels, (3, 2), (7, 5));
		assert_eq!(out.len(), 35);
		assert_eq!(out[0], pixels[0]);
		assert_eq!(out[34], pixels[5]);
		for pixel in &out {
			let alpha = pixel >> 24;
			assert!((0x00..=0xff).contains(&alpha));
		}
	}

	#[test]
	fn a_two_by_two_grows_smoothly_in_both_axes() {
		let out = resample(&[RED, BLUE, BLUE, RED], (2, 2), (3, 3));
		assert_eq!(out.len(), 9);
		assert_eq!(out[0], RED);
		assert_eq!(out[2], BLUE);
		assert_eq!(out[6], BLUE);
		assert_eq!(out[8], RED);
		// The middle mixes all four corners equally.
		assert_eq!(out[4], 0xff80_0080);
	}

	#[test]
	fn growing_a_fully_transparent_image_stays_clear() {
		assert_eq!(resample(&[CLEAR; 4], (2, 2), (5, 5)), [CLEAR; 25]);
	}

	#[test]
	fn mixed_axis_resizes_keep_the_box_filter() {
		// Two columns become one, two rows become four: the same averaged
		// column repeats on every row.
		let out = resample(&[RED, BLUE, BLUE, RED], (2, 2), (1, 4));
		assert_eq!(out, [0xff80_0080; 4]);
	}
}

#[cfg(test)]
mod resize_property_tests {
	use super::*;

	fn image(width: usize, height: usize, seed: u32) -> Vec<u32> {
		let mut state = seed;
		(0..width * height)
			.map(|_| {
				state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
				let a = state >> 24;
				let r = state >> 16 & 0xff;
				let g = state >> 8 & 0xff;
				let b = state & 0xff;
				a << 24 | r << 16 | g << 8 | b
			})
			.collect()
	}

	#[test]
	fn every_resize_has_the_requested_shape_and_alpha_range() {
		for seed in 1..=8u32 {
			let (width, height) = ((seed % 4 + 1) as usize, (seed % 3 + 1) as usize);
			let pixels = image(width, height, seed);
			let min_alpha = pixels.iter().map(|pixel| pixel >> 24).min().unwrap();
			let max_alpha = pixels.iter().map(|pixel| pixel >> 24).max().unwrap();
			for (w, h) in [(1, 1), (1, 7), (7, 1), (3, 5), (8, 8)] {
				let out = resample(&pixels, (width, height), (w, h));
				assert_eq!(out.len(), w * h, "{seed} {w}x{h}");
				for pixel in &out {
					let alpha = pixel >> 24;
					assert!(alpha >= min_alpha && alpha <= max_alpha, "{seed} {w}x{h}");
				}
			}
		}
	}

	#[test]
	fn one_dimensional_growth_is_monotonic() {
		let out = resample(&[0xffff_0000, 0xff00_00ff], (2, 1), (9, 1));
		let red: Vec<u32> = out.iter().map(|pixel| pixel >> 16 & 0xff).collect();
		let blue: Vec<u32> = out.iter().map(|pixel| pixel & 0xff).collect();
		assert_eq!(out[0] >> 24, 0xff);
		assert!(red.windows(2).all(|pair| pair[0] >= pair[1]), "{red:?}");
		assert!(blue.windows(2).all(|pair| pair[0] <= pair[1]), "{blue:?}");
		assert_eq!(out.len(), 9);
	}

	#[test]
	fn growing_one_row_repeats_that_row() {
		let row = [0xff10_2030, 0x8040_5060, 0x20a0_b0c0];
		let out = resample(&row, (3, 1), (5, 4));
		assert_eq!(out.len(), 20);
		assert_eq!(out[..5], out[5..10]);
		assert_eq!(out[..5], out[10..15]);
		assert_eq!(out[..5], out[15..]);
	}

	#[test]
	fn same_shape_keeps_every_alpha_and_color() {
		for seed in 1..=20 {
			let pixels = image(5, 4, seed);
			assert_eq!(resample(&pixels, (5, 4), (5, 4)), pixels);
		}
	}
}

#[cfg(test)]
mod alpha_interpolation_tests {
	use super::*;

	const RED: u32 = 0xffff_0000;
	const BLUE: u32 = 0xff00_00ff;

	#[test]
	fn bilinear_alpha_is_interpolated() {
		let out = resample(&[0x80ff_0000, 0x0000_ff00], (2, 1), (3, 1));
		assert_eq!(out[0] >> 24, 0x80);
		assert_eq!(out[1] >> 24, 0x40);
		assert_eq!(out[2] >> 24, 0x00);
	}

	#[test]
	fn a_fully_transparent_output_pixel_has_no_rgb() {
		let out = resample(&[0x0000_ff00, 0x0000_00ff], (2, 1), (3, 1));
		assert_eq!(out[2], 0);
	}

	#[test]
	fn growing_by_one_adds_quarter_steps() {
		let out = resample(&[RED, BLUE], (2, 1), (3, 1));
		assert_eq!(out[0], RED);
		assert_eq!(out[1], 0xff80_0080);
		assert_eq!(out[2], BLUE);
		assert_eq!(out[0] >> 24, 0xff);
		assert_eq!(out[2] >> 24, 0xff);
	}
}
