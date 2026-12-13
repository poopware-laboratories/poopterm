//! Unfiltered rows to `0xAARRGGBB` pixels: samples of 1 to 16 bits scaled
//! to 8, palettes looked up, and `tRNS` turned into alpha. The common
//! 8-bit formats without transparency have rows of their own.
use super::chunks::Png;

fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
	u32::from_be_bytes([a, r, g, b])
}

/// Fills `out` from `line`, one unfiltered row.
pub(crate) fn row(png: &Png, line: &[u8], out: &mut [u32]) {
	match (png.header.color, png.header.depth, &png.transparency) {
		(6, 8, _) => each(line, out, |[r, g, b, a]| argb(a, r, g, b)),
		(2, 8, None) => each(line, out, |[r, g, b]| argb(0xff, r, g, b)),
		(0, 8, None) => each(line, out, |[g]| argb(0xff, g, g, g)),
		(4, 8, _) => each(line, out, |[g, a]| argb(a, g, g, g)),
		_ => any(png, line, out),
	}
}

/// Fills `out` from pixels of `N` bytes.
fn each<const N: usize>(line: &[u8], out: &mut [u32], pixel: impl Fn([u8; N]) -> u32) {
	for (&bytes, out) in line.as_chunks().0.iter().zip(out) {
		*out = pixel(bytes);
	}
}

/// Any format, a sample at a time.
pub(super) fn any(png: &Png, line: &[u8], out: &mut [u32]) {
	let (color, depth) = (png.header.color, usize::from(png.header.depth));
	let channels = png.header.channels();
	let trns = png.transparency.as_deref().unwrap_or_default();
	let sample = |index: usize| match depth {
		16 => u16::from_be_bytes([line[2 * index], line[2 * index + 1]]),
		_ => {
			let bit = index * depth;
			u16::from(line[bit / 8] << (bit % 8) >> (8 - depth))
		}
	};
	// A sample scaled to eight bits.
	let eight = |value: u16| match depth {
		16 => ((u32::from(value) + 128) / 257) as u8,
		_ => (u32::from(value) * 255 / ((1 << depth) - 1)) as u8,
	};
	for (x, out) in out.iter_mut().enumerate() {
		let mut samples = [0; 4];
		for (n, value) in samples[..channels].iter_mut().enumerate() {
			*value = sample(x * channels + n);
		}
		// Gray and RGB have one transparent color, compared before scaling;
		// bits past the depth mean nothing.
		let same = |(&key, &sample): (&[u8; 2], &u16)| {
			(u16::from_be_bytes(key) ^ sample) & (u16::MAX >> (16 - depth)) == 0
		};
		let mut keys = trns.as_chunks().0.iter().zip(&samples[..channels]);
		let clear = keys.len() == channels && keys.all(same);
		let alpha = if clear { 0 } else { 0xff };
		let [r, g, b, a] = samples.map(eight);
		*out = match color {
			0 => argb(alpha, r, r, r),
			2 => argb(alpha, r, g, b),
			3 => {
				let index = usize::from(samples[0]);
				let [r, g, b] = png.palette.get(index).copied().unwrap_or_default();
				argb(trns.get(index).copied().unwrap_or(0xff), r, g, b)
			}
			4 => argb(g, r, r, r),
			_ => argb(a, r, g, b),
		};
	}
}
