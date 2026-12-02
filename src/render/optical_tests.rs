//! Tests of placing chrome text by its visible ink.
use super::{
	glyphs::{FontSet, Glyph},
	optical::{Ink, SEEN, cap_ink, centered_top, glyph_span, text_ink},
};
use crate::fonts::{BUNDLED, Font, Metrics};

fn fonts() -> FontSet {
	FontSet::new(Font::from_bytes(BUNDLED, 0).unwrap(), Vec::new())
}

/// The first and one-past-last rows `ink` covers when drawn from `top`
/// with `ascent`: the baseline is `top + ascent`.
fn rows(top: usize, ascent: i32, ink: Ink) -> (i64, i64) {
	let baseline = top as i64 + i64::from(ascent);
	let first = baseline - i64::from(ink.rise);
	(first, first + ink.height as i64)
}

#[test]
fn ink_of_even_height_sits_exactly_in_the_middle_of_an_even_band() {
	let ink = Ink {
		rise: 12,
		height: 12,
	};
	let top = centered_top((100, 32), 15, ink);
	assert_eq!(rows(top, 15, ink), (110, 122));
}

#[test]
fn an_odd_spare_pixel_goes_below_the_ink() {
	let ink = Ink {
		rise: 12,
		height: 12,
	};
	let top = centered_top((0, 25), 15, ink);
	let (first, end) = rows(top, 15, ink);
	assert_eq!((first, 25 - end), (6, 7));
}

#[test]
fn ink_below_the_baseline_moves_the_text_up() {
	// A descender-only mark: ink from 4 below the baseline to 2 above it.
	let ink = Ink { rise: 2, height: 6 };
	let top = centered_top((100, 20), 15, ink);
	assert_eq!(rows(top, 15, ink), (107, 113));
}

#[test]
fn the_placement_does_not_depend_on_the_ascent() {
	let ink = Ink { rise: 9, height: 9 };
	for ascent in [9, 12, 15, 20] {
		let top = centered_top((40, 30), ascent, ink);
		assert_eq!(rows(top, ascent, ink), (50, 59), "ascent {ascent}");
	}
}

#[test]
fn ink_taller_than_its_band_is_centered_on_it_and_overflows_both_ways() {
	let ink = Ink {
		rise: 30,
		height: 30,
	};
	let top = centered_top((50, 20), 25, ink);
	assert_eq!(rows(top, 25, ink), (45, 75));
}

#[test]
fn text_that_would_start_above_the_window_is_clamped_to_its_top() {
	assert_eq!(
		centered_top(
			(0, 4),
			20,
			Ink {
				rise: 10,
				height: 10
			}
		),
		0
	);
}

#[test]
fn cap_ink_is_the_height_of_a_capital_standing_on_the_baseline() {
	let mut fonts = fonts();
	for px in [13.0, 16.0, 26.0] {
		let ink = cap_ink(&mut fonts, px);
		assert_eq!(ink.rise, ink.height as i32, "{px}");
		// Capitals are about 0.7 em in the bundled font.
		let em = ink.height as f32 / px;
		assert!((0.6..0.8).contains(&em), "{em} em at {px}");
	}
}

#[test]
fn text_ink_reaches_from_the_tallest_mark_to_the_lowest() {
	let mut fonts = fonts();
	let caps = cap_ink(&mut fonts, 16.0);
	let x = text_ink(&mut fonts, "x", 16.0);
	assert_eq!(x.rise, x.height as i32, "x stands on the baseline");
	assert!(x.height < caps.height);
	let hg = text_ink(&mut fonts, "Hg", 16.0);
	assert_eq!(hg.rise, caps.rise);
	assert!(hg.height > caps.height + 2, "g reaches below the baseline");
	let dash = text_ink(&mut fonts, "-", 16.0);
	assert!(dash.rise < caps.rise && dash.rise > 0, "{dash:?}");
}

#[test]
fn text_without_ink_falls_back_to_the_capitals() {
	let mut fonts = fonts();
	let caps = cap_ink(&mut fonts, 16.0);
	assert_eq!(text_ink(&mut fonts, "", 16.0), caps);
	assert_eq!(text_ink(&mut fonts, "   ", 16.0), caps);
}

/// A 2-pixel-wide glyph whose rows have the given coverage, its box
/// starting `ymin` rows below the baseline.
fn glyph(ymin: i32, rows: &[u8]) -> Glyph {
	Glyph {
		metrics: Metrics {
			xmin: 0,
			ymin,
			width: 2,
			height: rows.len(),
			advance_width: 2.0,
		},
		coverage: rows.iter().flat_map(|&row| [0, row]).collect(),
		color: None,
	}
}

#[test]
fn a_glyph_spans_its_box_when_every_row_shows() {
	// Five rows from 2 below the baseline: 3 rise above it.
	assert_eq!(glyph_span(&glyph(-2, &[255; 5])), Some((3, -2)));
}

#[test]
fn faint_edge_rows_do_not_count_as_ink() {
	let faint = SEEN - 1;
	let span = glyph_span(&glyph(0, &[faint, 255, 255, SEEN, faint]));
	// Rows 1 to 3 of a box rising 5 above the baseline.
	assert_eq!(span, Some((4, 1)));
}

#[test]
fn a_glyph_with_nothing_seen_has_no_span() {
	assert_eq!(glyph_span(&glyph(0, &[SEEN - 1; 4])), None);
	assert_eq!(glyph_span(&glyph(0, &[])), None);
}

#[test]
fn a_single_seen_row_spans_one_row() {
	assert_eq!(glyph_span(&glyph(3, &[0, 0, 200, 0])), Some((5, 4)));
}

#[test]
fn a_color_glyph_counts_its_whole_box() {
	let mut emoji = glyph(-3, &[0; 12]);
	emoji.color = Some(vec![0; 24]);
	assert_eq!(glyph_span(&emoji), Some((9, -3)));
	emoji.metrics.height = 0;
	assert_eq!(glyph_span(&emoji), None);
}

#[test]
fn text_ink_ignores_marks_that_do_not_show_and_unions_the_rest() {
	let mut fonts = fonts();
	let caps = cap_ink(&mut fonts, 16.0);
	assert_eq!(text_ink(&mut fonts, " H ", 16.0), caps);
	let comma = text_ink(&mut fonts, ",", 16.0);
	let both = text_ink(&mut fonts, "H,", 16.0);
	assert_eq!(both.rise, caps.rise);
	let drop = comma.rise - comma.height as i32;
	assert_eq!(
		both.height as i32,
		caps.rise - drop,
		"from H's top to the comma's tail"
	);
}
