//! CIE color strings against reference values for D65 and sRGB.
use super::*;

#[test]
fn the_white_point_is_white_in_every_space() {
	assert_eq!(parse_cie("CIEXYZ:0.95047/1/1.08883"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("CIELab:100/0/0"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("CIELuv:100/0/0"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("CIExyY:0.312727/0.329023/1"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("CIEuvY:0.197839/0.468336/1"), Some(0xff_ff_ff));
}

#[test]
fn black_is_black_in_every_space() {
	for spec in [
		"CIEXYZ:0/0/0",
		"CIELab:0/0/0",
		"CIELuv:0/0/0",
		"CIExyY:0.3/0.3/0",
		"CIEuvY:0.2/0.4/0",
	] {
		assert_eq!(parse_cie(spec), Some(0), "{spec}");
	}
}

#[test]
fn srgb_primaries_come_back_from_their_lab_values() {
	// The CIELab values of pure sRGB red, green and blue under D65.
	assert_eq!(
		parse_cie("CIELab:53.2408/80.0925/67.2032"),
		Some(0xff_00_00)
	);
	assert_eq!(
		parse_cie("CIELab:87.7347/-86.1827/83.1793"),
		Some(0x00_ff_00)
	);
	assert_eq!(
		parse_cie("CIELab:32.2970/79.1875/-107.8602"),
		Some(0x00_00_ff)
	);
}

#[test]
fn srgb_primaries_come_back_from_their_luv_and_xyz_values() {
	assert_eq!(
		parse_cie("CIELuv:53.2408/175.0151/37.7564"),
		Some(0xff_00_00)
	);
	assert_eq!(
		parse_cie("CIEXYZ:0.4124564/0.2126729/0.0193339"),
		Some(0xff_00_00)
	);
	assert_eq!(
		parse_cie("CIEXYZ:0.1804375/0.0721750/0.9503041"),
		Some(0x00_00_ff)
	);
}

#[test]
fn middle_gray_uses_the_srgb_curve() {
	// L* 53.389 is sRGB 128 gray (0.2158605 linear).
	assert_eq!(parse_cie("CIELab:53.389/0/0"), Some(0x80_80_80));
	assert_eq!(
		parse_cie("CIEXYZ:0.20517/0.2158605/0.23503"),
		Some(0x80_80_80)
	);
}

#[test]
fn the_dark_end_of_lightness_is_linear() {
	// Below L* 8 the inverse lightness function is a line, not a cube.
	let dark = parse_cie("CIELab:5/0/0").unwrap();
	assert_eq!(dark >> 16, dark & 0xff);
	assert!((0x0c..=0x14).contains(&(dark & 0xff)), "{dark:06x}");
}

#[test]
fn colors_outside_srgb_are_clipped() {
	assert_eq!(parse_cie("CIEXYZ:2/2/2"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("CIELab:50/200/0").map(|c| c >> 16), Some(0xff));
	assert_eq!(parse_cie("CIEXYZ:-1/-1/-1"), Some(0));
}

#[test]
fn space_names_ignore_case() {
	assert_eq!(parse_cie("cielab:100/0/0"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("CIELAB:100/0/0"), Some(0xff_ff_ff));
	assert_eq!(parse_cie("cIeXyZ:0/0/0"), Some(0));
}

#[test]
fn malformed_strings_are_rejected() {
	for bad in [
		"CIELab:1/2",
		"CIELab:1/2/3/4",
		"CIELab:1//3",
		"CIELab:a/b/c",
		"CIELab:inf/0/0",
		"CIELab:nan/0/0",
		"CIELab:1e999/0/0",
		"CIELab",
		"TekHVC:1/1/1",
		"CIE:1/1/1",
		"rgb:1/2/3",
	] {
		assert_eq!(parse_cie(bad), None, "{bad}");
	}
	assert_eq!(
		parse_cie(&format!("CIELab:{}/0/0", "1".repeat(33))),
		None,
		"too long"
	);
}

#[test]
fn chromaticities_with_no_luminance_divisor_are_black() {
	assert_eq!(parse_cie("CIExyY:0.3/0/1"), Some(0));
	assert_eq!(parse_cie("CIEuvY:0/0.75/1"), Some(0), "6u − 16v + 12 = 0");
}

/// sRGB to linear light, the inverse of the encoding [`srgb`] applies.
fn linear(channel: u32) -> f64 {
	let c = f64::from(channel) / 255.0;
	if c <= 0.04045 {
		c / 12.92
	} else {
		((c + 0.055) / 1.055).powf(2.4)
	}
}

/// An sRGB color as XYZ, by the forward sRGB matrix.
fn to_xyz(rgb: u32) -> [f64; 3] {
	let [r, g, b] = [
		linear(rgb >> 16 & 0xff),
		linear(rgb >> 8 & 0xff),
		linear(rgb & 0xff),
	];
	[
		0.4124564 * r + 0.3575761 * g + 0.1804375 * b,
		0.2126729 * r + 0.7151522 * g + 0.0721750 * b,
		0.0193339 * r + 0.1191920 * g + 0.9503041 * b,
	]
}

/// CIE's lightness function `f`.
fn f(t: f64) -> f64 {
	const DELTA: f64 = 6.0 / 29.0;
	if t > DELTA * DELTA * DELTA {
		t.cbrt()
	} else {
		t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
	}
}

fn to_lab(rgb: u32) -> [f64; 3] {
	let [x, y, z] = to_xyz(rgb);
	let (fx, fy, fz) = (f(x / WHITE[0]), f(y / WHITE[1]), f(z / WHITE[2]));
	[116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn to_uv([x, y, z]: [f64; 3]) -> (f64, f64) {
	let d = x + 15.0 * y + 3.0 * z;
	if d == 0.0 {
		(0.0, 0.0)
	} else {
		(4.0 * x / d, 9.0 * y / d)
	}
}

fn to_luv(rgb: u32) -> [f64; 3] {
	let xyz = to_xyz(rgb);
	let l = 116.0 * f(xyz[1] / WHITE[1]) - 16.0;
	let (u, v) = to_uv(xyz);
	let (un, vn) = to_uv(WHITE);
	[l, 13.0 * l * (u - un), 13.0 * l * (v - vn)]
}

/// Every 17th level of each channel: 16³ colors across the cube.
fn cube() -> impl Iterator<Item = u32> {
	let levels = || (0..=255).step_by(17);
	levels()
		.flat_map(move |r| levels().flat_map(move |g| levels().map(move |b| r << 16 | g << 8 | b)))
}

fn spec(space: &str, [a, b, c]: [f64; 3]) -> String {
	format!("{space}:{a:.9}/{b:.9}/{c:.9}")
}

#[test]
fn lab_round_trips_every_color_of_the_cube() {
	for rgb in cube() {
		assert_eq!(
			parse_cie(&spec("CIELab", to_lab(rgb))),
			Some(rgb),
			"{rgb:06x}"
		);
	}
}

#[test]
fn luv_round_trips_every_color_of_the_cube() {
	for rgb in cube().filter(|&rgb| rgb != 0) {
		assert_eq!(
			parse_cie(&spec("CIELuv", to_luv(rgb))),
			Some(rgb),
			"{rgb:06x}"
		);
	}
}

#[test]
fn xyz_xyy_and_uvy_round_trip_every_color_of_the_cube() {
	for rgb in cube().filter(|&rgb| rgb != 0) {
		let xyz = to_xyz(rgb);
		assert_eq!(parse_cie(&spec("CIEXYZ", xyz)), Some(rgb), "XYZ {rgb:06x}");
		let sum = xyz[0] + xyz[1] + xyz[2];
		let xyy = [xyz[0] / sum, xyz[1] / sum, xyz[1]];
		assert_eq!(parse_cie(&spec("CIExyY", xyy)), Some(rgb), "xyY {rgb:06x}");
		let (u, v) = to_uv(xyz);
		assert_eq!(
			parse_cie(&spec("CIEuvY", [u, v, xyz[1]])),
			Some(rgb),
			"uvY {rgb:06x}"
		);
	}
}

#[test]
fn lightness_alone_gives_grays_that_never_get_darker() {
	let grays: Vec<u32> = (0..=100)
		.map(|l| parse_cie(&format!("CIELab:{l}/0/0")).unwrap())
		.collect();
	assert!(
		grays
			.iter()
			.all(|&gray| gray >> 16 == gray & 0xff && gray >> 8 & 0xff == gray & 0xff)
	);
	assert!(grays.windows(2).all(|pair| pair[0] <= pair[1]));
	assert_eq!((grays[0], grays[100]), (0, 0xff_ff_ff));
}

#[test]
fn signs_exponents_and_points_are_numbers() {
	assert_eq!(parse_cie("CIELab:+1e2/-0.0/.0"), Some(0xff_ff_ff));
	assert_eq!(
		parse_cie("CIEXYZ:0.95047/1.0e0/108.883E-2"),
		Some(0xff_ff_ff)
	);
}
