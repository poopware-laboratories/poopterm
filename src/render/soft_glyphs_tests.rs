//! Soft (DECDLD) glyphs scaled to the cell, in a row and on double-height
//! rows, undefined soft characters, and the frame and damage that carry
//! the loaded set.
use super::{
	damage::grid_damage,
	grid::GridView,
	grid_case_tests::{BG, direct, frame, view},
	painter::Painter,
	soft_glyphs::{UNDEFINED, draw_soft},
};
use crate::{
	term::{
		Frame,
		soft_font::{Glyph, MAX_HEIGHT},
	},
	ui::selection::{CellPoint, Selection},
};

const INK: u32 = 0xab_cdef;

/// Rows `0..` set to `rows`, the rest clear.
fn rows(rows: &[u16]) -> Glyph {
	let mut all = [0; MAX_HEIGHT];
	all[..rows.len()].copy_from_slice(rows);
	all
}

/// The pixels of a `width`×`height` buffer after drawing `glyph` (of
/// `size` pixels) into `cell` at `origin`, as half `half` of a tall row.
fn drawn(
	glyph: &Glyph,
	size: (usize, usize),
	(width, height): (usize, usize),
	origin: (usize, usize),
	cell: (usize, usize),
	half: Option<usize>,
) -> Vec<Vec<bool>> {
	let mut pixels = vec![0; width * height];
	draw_soft(
		&mut Painter::new(&mut pixels, width, height),
		glyph,
		size,
		origin,
		cell,
		half,
		INK,
	);
	pixels
		.chunks(width)
		.map(|row| {
			row
				.iter()
				.map(|&pixel| {
					assert!(pixel == 0 || pixel == INK, "only ink: {pixel:#x}");
					pixel == INK
				})
				.collect()
		})
		.collect()
}

/// `text` rows of `#` (ink) and `.` (none), for readable expectations.
fn picture(text: &[&str]) -> Vec<Vec<bool>> {
	text
		.iter()
		.map(|row| row.chars().map(|c| c == '#').collect())
		.collect()
}

#[test]
fn a_full_glyph_fills_exactly_its_cell() {
	let full = rows(&[0x3ff; MAX_HEIGHT]);
	let pixels = drawn(&full, (10, 16), (6, 5), (1, 1), (4, 3), None);
	assert_eq!(
		pixels,
		picture(&["......", ".####.", ".####.", ".####.", "......"])
	);
}

#[test]
fn a_pixel_scales_to_its_share_of_the_cell() {
	let dot = rows(&[1]);
	let pixels = drawn(&dot, (5, 10), (10, 20), (0, 0), (10, 20), None);
	let ink: Vec<(usize, usize)> = (0..20)
		.flat_map(|y| (0..10).map(move |x| (x, y)))
		.filter(|&(x, y)| pixels[y][x])
		.collect();
	assert_eq!(ink, [(0, 0), (1, 0), (0, 1), (1, 1)], "2×2 pixels");
}

#[test]
fn the_last_pixel_reaches_the_cell_edge() {
	// Bit 4 of row 9 in a 5×10 glyph: the bottom-right pixel.
	let corner = rows(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 1 << 4]);
	let pixels = drawn(&corner, (5, 10), (7, 13), (0, 0), (7, 13), None);
	let ink: Vec<(usize, usize)> = (0..13)
		.flat_map(|y| (0..7).map(move |x| (x, y)))
		.filter(|&(x, y)| pixels[y][x])
		.collect();
	// Columns 4·7/5 = 5 to 7, rows 9·13/10 = 11 to 13.
	assert_eq!(ink, [(5, 11), (6, 11), (5, 12), (6, 12)]);
}

#[test]
fn uneven_scaling_leaves_no_gaps_between_pixels() {
	let full = rows(&[0b111; 3]);
	let pixels = drawn(&full, (3, 3), (8, 16), (0, 0), (8, 16), None);
	assert!(pixels.iter().flatten().all(|&ink| ink), "{pixels:?}");
}

#[test]
fn neighboring_pixels_share_no_column() {
	// Alternate columns of a 3-wide glyph in a 7-wide cell: 0..2, 4..7.
	let stripes = rows(&[0b101]);
	let pixels = drawn(&stripes, (3, 1), (7, 1), (0, 0), (7, 1), None);
	assert_eq!(pixels, picture(&["##..###"]));
}

#[test]
fn runs_of_pixels_draw_as_one_band_with_holes_kept() {
	let pattern = rows(&[0b11_0111, 0, 0b10_0001]);
	let pixels = drawn(&pattern, (6, 3), (6, 3), (0, 0), (6, 3), None);
	assert_eq!(pixels, picture(&["###.##", "......", "#....#"]));
}

#[test]
fn an_empty_glyph_draws_nothing() {
	let pixels = drawn(&rows(&[]), (10, 16), (4, 4), (0, 0), (4, 4), None);
	assert!(pixels.iter().flatten().all(|&ink| !ink));
}

#[test]
fn pixels_outside_the_glyph_size_are_not_drawn() {
	// Bits past the width and rows past the height stay invisible, also
	// where they continue a run of pixels inside.
	let mut glyph = rows(&[1 << 3, 0b1100, 1]);
	glyph[MAX_HEIGHT - 1] = 1;
	let pixels = drawn(&glyph, (3, 2), (6, 4), (0, 0), (3, 2), None);
	assert_eq!(pixels, picture(&["......", "..#...", "......", "......"]));
}

#[test]
fn the_top_half_of_a_tall_row_shows_the_glyph_top() {
	let top_only = rows(&[1]);
	let bottom_only = rows(&[0, 1]);
	let full = picture(&["#", "#", "#"]);
	let empty = picture(&[".", ".", "."]);
	// A 1×2 glyph two rows of 3 tall: each glyph row is one text row.
	assert_eq!(
		drawn(&top_only, (1, 2), (1, 3), (0, 0), (1, 3), Some(0)),
		full
	);
	assert_eq!(
		drawn(&bottom_only, (1, 2), (1, 3), (0, 0), (1, 3), Some(0)),
		empty
	);
	assert_eq!(
		drawn(&top_only, (1, 2), (1, 3), (0, 0), (1, 3), Some(1)),
		empty
	);
	assert_eq!(
		drawn(&bottom_only, (1, 2), (1, 3), (0, 0), (1, 3), Some(1)),
		full
	);
}

#[test]
fn a_glyph_row_split_between_halves_shows_in_both() {
	// One glyph row twice 3 tall: the middle pixel spans both halves.
	let middle = rows(&[0, 1, 0]);
	let top = drawn(&middle, (1, 3), (1, 3), (0, 0), (1, 3), Some(0));
	let bottom = drawn(&middle, (1, 3), (1, 3), (0, 0), (1, 3), Some(1));
	assert_eq!(top, picture(&[".", ".", "#"]));
	assert_eq!(bottom, picture(&["#", ".", "."]));
}

#[test]
fn a_tall_half_stays_in_its_own_row() {
	let full = rows(&[0b11; 4]);
	let pixels = drawn(&full, (2, 4), (2, 6), (0, 2), (2, 2), Some(1));
	assert_eq!(pixels, picture(&["..", "..", "##", "##", "..", ".."]));
}

/// How many pixels the grids of `a` and `b` paint differently.
fn differing(a: &Frame, b: &Frame) -> usize {
	let (a, b) = (direct(&view(a)), direct(&view(b)));
	a.iter().zip(&b).filter(|(a, b)| a != b).count()
}

/// Checks two inputs paint the same grid.
fn assert_same(a: &str, b: &str) {
	assert_eq!(differing(&frame(a), &frame(b)), 0, "{a:?} and {b:?}");
}

/// A 5×16 set named ` @` with `!` (position 1) solid and `"` empty.
const SOLID: &str = "\x1bP1;1;0;5;0;2;16;0{ @~~~~~/~~~~~/~~~~~;\x1b\\\x1b( @";

#[test]
fn a_solid_soft_character_draws_like_a_full_block() {
	assert_same(&format!("{SOLID}!"), "█");
}

#[test]
fn soft_characters_take_the_cell_colors() {
	assert_same(&format!("{SOLID}\x1b[32;45m!\x1b(Bx"), "\x1b[32;45m█x");
}

#[test]
fn soft_characters_on_double_rows_draw_like_a_full_block() {
	for line in ["\x1b#3", "\x1b#4", "\x1b#6"] {
		assert_same(&format!("{SOLID}{line}!"), &format!("{line}█"));
	}
}

#[test]
fn an_undefined_soft_character_draws_a_reversed_question_mark() {
	let undefined = format!("{SOLID}\"");
	let pixels = direct(&view(&frame(&undefined)));
	assert!(pixels.iter().any(|&pixel| pixel != BG), "visible");
	assert_same(&undefined, &UNDEFINED.to_string());
}

#[test]
fn soft_characters_without_a_set_draw_a_reversed_question_mark() {
	// RIS drops the set; what was printed with it stays undefined.
	let mut soft = frame(&format!("{SOLID}!"));
	assert!(soft.soft_font.is_some());
	soft.soft_font = None;
	assert_eq!(differing(&soft, &frame(&UNDEFINED.to_string())), 0);
}

#[test]
fn ordinary_text_beside_a_soft_set_is_unchanged() {
	assert_same(&format!("{SOLID}\x1b(Bab ─"), "ab ─");
}

#[test]
fn frames_carry_the_loaded_set_and_reset_drops_it() {
	assert!(frame("x").soft_font.is_none());
	let loaded = frame(SOLID);
	let font = loaded.soft_font.as_deref().expect("the set");
	assert_eq!(font.size(), (5, 16));
	assert!(frame(&format!("{SOLID}\x1bc")).soft_font.is_none());
}

#[test]
fn a_new_set_redraws_the_whole_grid() {
	let before = frame(&format!("{SOLID}!"));
	let mut after = before.clone();
	assert!(grid_damage(&before, &after, true).is_some(), "same set");
	after.soft_font = None;
	assert!(grid_damage(&before, &after, true).is_none(), "set dropped");
	let other = frame("\x1bP1;1;0;5;0;2;16;0{ @??;\x1b\\");
	after.soft_font = other.soft_font.clone();
	assert!(grid_damage(&before, &after, true).is_none(), "set replaced");
	let reloaded = frame(SOLID);
	after.soft_font = reloaded.soft_font.clone();
	assert!(
		grid_damage(&before, &after, true).is_some(),
		"the same glyphs loaded again"
	);
}

#[test]
fn soft_characters_take_every_attribute_a_block_takes() {
	for sgr in [
		"1",
		"2",
		"4",
		"7",
		"8",
		"9",
		"21",
		"53",
		"4:3;58:2::255:0:0",
		"38;5;208;48;2;1;2;3",
		"7;38;2;9;9;9",
	] {
		assert_same(&format!("{SOLID}\x1b[{sgr}m!"), &format!("\x1b[{sgr}m█"));
	}
}

#[test]
fn marks_on_soft_characters_draw_over_them() {
	assert_same(&format!("{SOLID}!\u{301}"), "█\u{301}");
	let undefined = format!("{SOLID}\"\u{323}");
	assert_same(&undefined, &format!("{UNDEFINED}\u{323}"));
}

#[test]
fn undefined_soft_characters_on_double_rows_draw_like_the_mark() {
	for line in ["\x1b#3", "\x1b#4", "\x1b#6"] {
		assert_same(&format!("{SOLID}{line}\""), &format!("{line}{UNDEFINED}"));
	}
}

#[test]
fn selected_soft_characters_take_the_selection_colors() {
	let (soft, block) = (frame(&format!("{SOLID}!!")), frame("██"));
	let selected = |f: &Frame| {
		let point = |col| CellPoint {
			row: f.first_row,
			col,
		};
		let selection = Selection {
			start: point(1),
			end: point(1),
			block: false,
		};
		direct(&GridView {
			selection: Some(selection),
			..view(f)
		})
	};
	let pixels = selected(&soft);
	assert!(pixels != direct(&view(&soft)), "the selection shows");
	assert!(pixels == selected(&block));
}

#[test]
fn soft_glyphs_fill_cells_of_any_size_like_a_block() {
	let (soft, block) = (frame(&format!("{SOLID}!\x1b#6!")), frame("█\x1b#6█"));
	for cell in [(5, 9), (7, 15), (13, 27), (16, 32)] {
		let at = |f| direct(&GridView { cell, ..view(f) });
		assert!(at(&soft) == at(&block), "{cell:?}");
	}
}
