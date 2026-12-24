//! Shaped text looks the same wherever it stands: at any run length, in any
//! window width, on any background, and under the cursor or a selection.
use super::*;
use crate::{
	fonts::{
		Styles,
		gsub_tests::{F, coverage, gsub, lookup, single, table},
		ligature_test_calt, ligature_test_font,
	},
	parser::Parser,
	term::{Frame, Term},
	theme::{Theme, ThemeKind},
};

/// A row `cols` wide holding `input`, without a cursor.
fn wide_frame(input: &str, cols: usize) -> Frame {
	let mut term = Term::new(cols, 1, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, input.as_bytes());
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	frame.cursor = None;
	frame
}

fn record(fonts: &mut FontSet, view: &GridView) -> GridRecord {
	let mut record = GridRecord::new(view.frame.cols * CELL.0 + ORIGIN.0, SIZE.1);
	draw_grid(&mut record, fonts, view, None);
	record
}

/// `0` becomes glyph 4 with `zero`; `-` and `.` swap with `calt`.
fn zero_font() -> FontSet {
	let table = gsub(
		&[(b"calt", &[0]), (b"zero", &[1])],
		vec![
			lookup(1, 0, vec![single(&[(1, 2), (2, 1)])]),
			lookup(1, 0, vec![single(&[(3, 4)])]),
		],
	);
	let font = ligature_test_font(&['-', '.', '0', '1'], vec![(b"GSUB", table)]);
	FontSet::new(font, Vec::new()).with_features(vec![*b"calt", *b"zero"])
}

fn point(col: usize) -> Option<Selection> {
	Some(Selection {
		start: CellPoint { row: 0, col },
		end: CellPoint { row: 0, col },
		block: false,
	})
}

#[test]
fn a_ligature_is_drawn_in_a_window_of_any_width() {
	for cols in [2, 30, 63, 64, 65, 80, 200, 500] {
		let frame = wide_frame("-.", cols);
		let record = record(&mut shape_font(), &view(&frame));
		assert_eq!(shaped_ids(&record), [1, 2], "{cols} columns");
	}
}

#[test]
fn a_ligature_is_drawn_wherever_it_is_in_a_long_line() {
	for before in [0, 1, 62, 63, 64, 65, 150] {
		let text = format!("{}-. -.", "- ".repeat(before / 2) + &" ".repeat(before % 2));
		let frame = wide_frame(&text, 200);
		let record = record(&mut shape_font(), &view(&frame));
		assert_eq!(shaped_ids(&record), [1, 2, 1, 2], "after {before} cells");
	}
}

#[test]
fn a_word_longer_than_a_cluster_is_shaped_whole() {
	for length in [64, 65, 100, 300] {
		let word = "-.".repeat(length / 2) + &"-".repeat(length % 2);
		let frame = wide_frame(&word, 320);
		let record = record(&mut shape_font(), &view(&frame));
		assert_eq!(shaped_ids(&record).len(), length);
	}
}

#[test]
fn a_blank_between_words_is_not_part_of_either() {
	let frame = wide_frame("- .  -", 30);
	let record = record(&mut shape_font(), &view(&frame));
	assert!(shaped_ids(&record).is_empty(), "each is a single cell");
}

#[test]
fn a_ligature_never_joins_cells_that_look_different() {
	for (between, joined) in [
		("", true),
		("\x1b[31m", false),
		("\x1b[41m", false),
		("\x1b[1m", false),
		("\x1b[3m", false),
		("\x1b[4m", false),
		("\x1b[39m", true),
	] {
		let frame = wide_frame(&format!("-{between}."), 30);
		let ids = shaped_ids(&record(&mut shape_font(), &view(&frame)));
		assert_eq!(!ids.is_empty(), joined, "{between:?} between them");
	}
}

#[test]
fn only_the_ligature_being_pointed_at_comes_apart() {
	// Three ligatures: at 0, 3 and 6. A cursor, a selection or a match on
	// either half of the middle one shows its two characters.
	for col in [3, 4] {
		let mut frame = wide_frame("-. -. -.", 30);
		let marked = view(&frame);
		for (selection, search_match) in [(point(col), None), (None, point(col))] {
			let view = GridView {
				selection,
				search_match,
				..view(&frame)
			};
			let ids = shaped_ids(&record(&mut shape_font(), &view));
			assert_eq!(ids, [1, 2, 1, 2], "column {col}");
		}
		assert_eq!(shaped_ids(&record(&mut shape_font(), &marked)).len(), 6);
		frame.cursor = Some((col, 0));
		let ids = shaped_ids(&record(&mut shape_font(), &view(&frame)));
		assert_eq!(ids, [1, 2, 1, 2], "cursor at {col}");
	}
}

#[test]
fn a_slashed_zero_stays_slashed_under_the_cursor() {
	for cursor in [None, Some((0, 0)), Some((1, 0)), Some((2, 0))] {
		let mut frame = wide_frame("000", 30);
		frame.cursor = cursor;
		let record = record(&mut zero_font(), &view(&frame));
		assert_eq!(shaped_ids(&record), [4, 4, 4], "{cursor:?}");
	}
}

#[test]
fn a_slashed_zero_stays_slashed_in_selections_and_matches() {
	let frame = wide_frame("000", 30);
	for (selection, search_match) in [(point(1), None), (None, point(1)), (point(0), point(2))] {
		let view = GridView {
			selection,
			search_match,
			..view(&frame)
		};
		assert_eq!(shaped_ids(&record(&mut zero_font(), &view)), [4, 4, 4]);
	}
}

#[test]
fn a_slashed_zero_stays_slashed_when_decorated_or_linked() {
	for input in [
		"\x1b[4m0",
		"\x1b[21m0",
		"\x1b[9m0",
		"\x1b[53m0",
		"\x1b[5m0",
		"\x1b]8;;http://x\x070",
	] {
		let frame = wide_frame(input, 30);
		let record = record(&mut zero_font(), &view(&frame));
		assert_eq!(shaped_ids(&record), [4], "{input:?}");
	}
}

#[test]
fn a_slashed_zero_stays_slashed_on_the_guide_row() {
	let mut frame = wide_frame("0", 30);
	frame.guide = Some(0);
	assert_eq!(shaped_ids(&record(&mut zero_font(), &view(&frame))), [4]);
}

#[test]
fn a_marked_zero_keeps_its_own_glyph() {
	let frame = wide_frame("0\u{301}", 30);
	let record = record(&mut zero_font(), &view(&frame));
	assert!(shaped_ids(&record).is_empty());
}

#[test]
fn a_character_shaping_leaves_alone_is_drawn_as_in_plain_text() {
	// An icon too wide for its cell shrinks to fit beside punctuation as it
	// does beside a letter: only what a run substitutes may overhang.
	let table = gsub(
		&[(b"calt", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 2)])])],
	);
	let font = ligature_test_font(&['-', '.', 'M'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new());
	let frame = wide_frame("M-M", 30);
	let record = record(&mut fonts, &view(&frame));
	assert_eq!(shaped_ids(&record), [2], "the hyphen alone");
	let plain = |stroke: &&Stroke| {
		matches!(
			stroke,
			Stroke::Glyph {
				ink: InkKey::Char('M', ..),
				..
			}
		)
	};
	assert_eq!(record.strokes.iter().filter(plain).count(), 2);
}

#[test]
fn a_run_that_keeps_a_character_is_not_overruled_cell_by_cell() {
	// `ss01` changes the hyphen, and `calt` changes it back before a dot.
	let before_a_dot = table(vec![
		F::V(3),
		F::V(0),
		F::V(1),
		F::O(coverage(&[4])),
		F::V(1),
		F::O(coverage(&[2])),
		F::V(1),
		F::V(0),
		F::V(2),
	]);
	let gsub = gsub(
		&[(b"calt", &[1]), (b"ss01", &[0])],
		vec![
			lookup(1, 0, vec![single(&[(1, 4)])]),
			lookup(6, 0, vec![before_a_dot]),
			lookup(1, 0, vec![single(&[(4, 1)])]),
		],
	);
	let font = ligature_test_font(&['-', '.', '0', '1'], vec![(b"GSUB", gsub)]);
	let features = vec![*b"calt", *b"ss01"];
	let mut fonts = FontSet::new(font, Vec::new()).with_features(features);
	for (text, ids) in [("-", vec![4]), ("-.", vec![]), ("--.", vec![4])] {
		let frame = wide_frame(text, 30);
		let ids_drawn = shaped_ids(&record(&mut fonts, &view(&frame)));
		assert_eq!(ids_drawn, ids, "{text}");
	}
}

/// Whether every rectangle of `record` comes before its first glyph.
fn backgrounds_come_first(record: &GridRecord) -> bool {
	let glyph = |stroke: &Stroke| matches!(stroke, Stroke::Glyph { .. });
	let first = record.strokes.iter().position(glyph).unwrap();
	record.strokes[first..].iter().all(glyph)
}

#[test]
fn a_ligature_reaches_over_the_backgrounds_of_the_cells_before_it() {
	let frame = wide_frame("\x1b[41m-.\x1b[0m", 30);
	let record = record(&mut shape_font(), &view(&frame));
	assert_eq!(shaped_ids(&record), [1, 2]);
	assert!(backgrounds_come_first(&record));
}

#[test]
fn a_ligature_beside_a_cursor_keeps_the_cursor_block_behind_text() {
	let mut frame = wide_frame("\x1b[41m-.0", 30);
	frame.cursor = Some((2, 0));
	let record = record(&mut zero_font(), &view(&frame));
	assert_eq!(shaped_ids(&record), [4, 1, 2]);
	assert!(backgrounds_come_first(&record));
}

#[test]
fn a_bold_italic_ligature_comes_from_the_face_that_shaped_it() {
	// The italic cut shapes the run and lacks a bold: its glyphs are
	// emboldened, not looked up by number in the regular face.
	let cut = ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_calt())]);
	let styles = Styles {
		italic: Some(cut),
		..Styles::default()
	};
	let regular = crate::fonts::Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
	let mut fonts = FontSet::new(regular, Vec::new()).with_styles(styles);
	let (glyphs, synth) = fonts
		.shape_run(&['-', '.'], FontStyle::BOLD_ITALIC)
		.unwrap();
	assert_eq!(synth, FontStyle::BOLD);
	let glyph = fonts.glyph_id_style(glyphs[0], 16.0, FontStyle::BOLD_ITALIC, synth);
	assert!(glyph.color.is_some(), "only the italic cut is a color font");
}

#[test]
fn a_run_the_cut_cannot_shape_comes_from_the_regular_face() {
	let styles = Styles {
		bold: Some(ligature_test_font(&['x'], Vec::new())),
		..Styles::default()
	};
	let regular = crate::fonts::Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
	let mut fonts = FontSet::new(regular, Vec::new()).with_styles(styles);
	let (glyphs, synth) = fonts.shape_run(&['-', '.'], FontStyle::BOLD).unwrap();
	assert_eq!(synth, FontStyle::BOLD);
	let glyph = fonts.glyph_id_style(glyphs[0], 16.0, FontStyle::BOLD, synth);
	assert!(glyph.color.is_none(), "the bold cut is a color font");
}

/// `text` in JetBrains Mono with `zero`, `cols` columns wide: the glyphs
/// shaping chose, from the left.
fn jetbrains(text: &str, cols: usize) -> Vec<u16> {
	let path = "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Regular.ttf";
	let font = crate::fonts::Font::from_bytes(std::fs::read(path).unwrap(), 0).unwrap();
	let features = vec![*b"ccmp", *b"rlig", *b"liga", *b"calt", *b"zero"];
	let mut fonts = FontSet::new(font, Vec::new()).with_features(features);
	let frame = wide_frame(text, cols);
	let mut ids = shaped_ids(&record(&mut fonts, &view(&frame)));
	ids.reverse();
	ids
}

#[test]
#[ignore = "needs JetBrainsMono Nerd Font installed"]
fn jetbrains_text_is_the_same_in_every_window() {
	let text = "if a != b && x->y >= 10 { www => \"0x40\" } // W@M";
	let narrow = jetbrains(text, 50);
	for (word, glyph) in [("!=", 12420), ("->", 12389), ("=>", 12492)] {
		assert!(narrow.contains(&glyph), "HarfBuzz draws {word} as {glyph}");
	}
	for cols in [60, 64, 65, 120, 300] {
		assert_eq!(jetbrains(text, cols), narrow, "{cols} columns");
	}
}
