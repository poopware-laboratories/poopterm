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
