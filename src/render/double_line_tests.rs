//! Views, columns and clipped box drawing for double-size rows.
use super::*;
use crate::{render::painter::Painter, term::Frame};

fn view(frame: &Frame) -> GridView<'_> {
	GridView {
		frame,
		origin: (0, 0),
		cell: (10, 20),
		px: 16.0,
		ascent: 15,
		scale: 1,
		default_bg: 0,
		link_color: 0,
		selection_colors: (0, 0),
		match_colors: (0, 0),
		selection: None,
		search_match: None,
		focused: true,
		padding: None,
		dim: None,
	}
}

#[test]
fn double_views_widen_cells_and_grow_text_only_for_decdhl() {
	let frame = Frame::default();
	let base = view(&frame);
	let wide = double_view(&base, LineSize::DoubleWidth);
	assert_eq!((wide.cell, wide.px, wide.ascent), ((20, 20), 16.0, 15));
	let top = double_view(&base, LineSize::DoubleTop);
	assert_eq!((top.cell, top.px, top.ascent), ((20, 20), 32.0, 30));
	let bottom = double_view(&base, LineSize::DoubleBottom);
	assert_eq!(
		(bottom.cell, bottom.px, bottom.ascent),
		((20, 20), 32.0, 10),
		"the baseline one row up"
	);
}

#[test]
fn only_decdhl_halves_have_rows_above() {
	assert_eq!(rows_above(LineSize::DoubleTop), Some(0));
	assert_eq!(rows_above(LineSize::DoubleBottom), Some(1));
	assert_eq!(rows_above(LineSize::DoubleWidth), None);
	assert_eq!(rows_above(LineSize::Single), None);
}

#[test]
fn double_rows_show_half_the_columns_and_at_least_one() {
	assert_eq!(double_columns(80), 40);
	assert_eq!(double_columns(81), 40);
	assert_eq!(double_columns(1), 1);
	assert_eq!(double_columns(0), 1);
}

/// The rows of a 20×40 buffer with any ink, after drawing `c` as the half
/// `rows_above` says at row 1 (pixels 20 to 39).
fn inked_rows(c: char, rows_above: usize) -> Vec<usize> {
	let mut pixels = vec![0u32; 20 * 40];
	let mut fonts = FontSet::new(
		crate::fonts::Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap(),
		Vec::new(),
	);
	let mut painter = Painter::new(&mut pixels, 20, 40);
	draw_drawn_half(
		&mut painter,
		&mut fonts,
		c,
		(0, 20),
		(20, 20),
		rows_above,
		0xffffff,
	);
	(0..40)
		.filter(|&y| pixels[y * 20..][..20].iter().any(|&px| px != 0))
		.collect()
}

#[test]
fn an_upper_half_block_fills_the_top_half_and_nothing_below() {
	assert_eq!(inked_rows('▀', 0), (20..40).collect::<Vec<_>>());
	assert!(inked_rows('▀', 1).is_empty());
}

#[test]
fn a_lower_half_block_fills_only_the_bottom_half() {
	assert!(inked_rows('▄', 0).is_empty());
	assert_eq!(inked_rows('▄', 1), (20..40).collect::<Vec<_>>());
}

#[test]
fn drawn_halves_never_reach_outside_their_row() {
	for c in ['█', '│', '─', '┼', '╱', '⣿'] {
		for above in [0, 1] {
			let rows = inked_rows(c, above);
			assert!(
				rows.iter().all(|y| (20..40).contains(y)),
				"{c} {above}: {rows:?}"
			);
			assert!(!rows.is_empty() || c == '─', "{c} {above} draws something");
		}
	}
}
