//! The device-independent color strings of Xlib (`CIEXYZ:`, `CIEuvY:`,
//! `CIExyY:`, `CIELab:`, `CIELuv:`), converted to sRGB under a D65 white
//! point. Space names ignore case, as in XParseColor.

/// D65, the reference white, as XYZ with Y = 1.
const WHITE: [f64; 3] = [0.95047, 1.0, 1.08883];

/// Parses one of the CIE forms; `None` for anything else or values that
/// are not three numbers.
pub(super) fn parse_cie(text: &str) -> Option<u32> {
	let (space, values) = text.split_once(':')?;
	let mut numbers = values.split('/').map(number);
	let (a, b, c) = (numbers.next()??, numbers.next()??, numbers.next()??);
	if numbers.next().is_some() {
		return None;
	}
	let xyz = match space.to_ascii_lowercase().as_str() {
		"ciexyz" => [a, b, c],
		"cieuvy" => from_uv(a, b, c),
		"ciexyy" => from_xy(a, b, c),
		"cielab" => from_lab(a, b, c),
		"cieluv" => from_luv(a, b, c),
		_ => return None,
	};
	Some(srgb(xyz))
}

/// A finite decimal number.
fn number(text: &str) -> Option<f64> {
	let valid = |byte: u8| byte.is_ascii_digit() || b".eE+-".contains(&byte);
	if text.is_empty() || text.len() > 32 || !text.bytes().all(valid) {
		return None;
	}
	text.parse().ok().filter(|value: &f64| value.is_finite())
}

/// Chromaticity `x`, `y` and luminance `Y` as XYZ; no chromaticity at
/// `y` = 0 is black.
fn from_xy(x: f64, y: f64, luminance: f64) -> [f64; 3] {
	if y == 0.0 {
		return [0.0; 3];
	}
	[x * luminance / y, luminance, (1.0 - x - y) * luminance / y]
}

/// CIE 1976 `u′`, `v′` and luminance `Y` as XYZ.
fn from_uv(u: f64, v: f64, luminance: f64) -> [f64; 3] {
	let d = 6.0 * u - 16.0 * v + 12.0;
	if d == 0.0 {
		return [0.0; 3];
	}
	from_xy(9.0 * u / d, 4.0 * v / d, luminance)
}

/// The inverse of CIE's lightness function, `f⁻¹`.
fn finv(t: f64) -> f64 {
	const DELTA: f64 = 6.0 / 29.0;
	if t > DELTA {
		t * t * t
	} else {
		3.0 * DELTA * DELTA * (t - 4.0 / 29.0)
	}
}

/// CIE L*a*b* (L from 0 to 100) as XYZ.
fn from_lab(l: f64, a: f64, b: f64) -> [f64; 3] {
	let fy = (l + 16.0) / 116.0;
	let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
	[
		WHITE[0] * finv(fx),
		WHITE[1] * finv(fy),
		WHITE[2] * finv(fz),
	]
}

/// CIE L*u*v* (L from 0 to 100) as XYZ.
fn from_luv(l: f64, u: f64, v: f64) -> [f64; 3] {
	if l <= 0.0 {
		return [0.0; 3];
	}
	let d = WHITE[0] + 15.0 * WHITE[1] + 3.0 * WHITE[2];
	let (un, vn) = (4.0 * WHITE[0] / d, 9.0 * WHITE[1] / d);
	let luminance = WHITE[1] * finv((l + 16.0) / 116.0);
	from_uv(u / (13.0 * l) + un, v / (13.0 * l) + vn, luminance)
}

/// XYZ as 8-bit sRGB, clipped to the gamut.
fn srgb([x, y, z]: [f64; 3]) -> u32 {
	let linear = [
		3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
		-0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
		0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
	];
	linear.iter().fold(0, |color, &c| {
		let c = c.clamp(0.0, 1.0);
		let encoded = if c <= 0.0031308 {
			12.92 * c
		} else {
			1.055 * c.powf(1.0 / 2.4) - 0.055
		};
		color << 8 | (encoded * 255.0).round() as u32
	})
}

#[cfg(test)]
#[path = "cie_color_tests.rs"]
mod tests;
