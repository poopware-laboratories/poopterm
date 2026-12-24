//! Shaping through a whole font: the character map before the
//! substitutions, the glyph bound, `GDEF` read from the font, malformed or
//! missing `GSUB` tables, which sequence `Font::ligature` prefers, and
//! drawing glyphs by index.
use super::{CCMP, color_font_with, gsub, ligatures, lookup, multiple, single};
use crate::fonts::{
	Font,
	cbdt_tests::{Image, Strike, font_tables, png, sfnt},
	otl::tests::gdef,
};

/// A color font of `chars`, sorted, as glyphs 1 on, with eight more
/// glyphs after them, and the `extra` tables.
pub(crate) fn font_with(chars: &[char], extra: Vec<(&'static [u8; 4], Vec<u8>)>) -> Font {
	let images = (0..chars.len() + 8)
		.map(|_| {
			Some(Image {
				metrics: [2, 2, 0, 2, 2],
				png: png(2, 2, &[0xff00_00ff; 4]),
			})
		})
		.collect();
	let strike = Strike {
		ppem: 20,
		first: 1,
		index_format: 1,
		image_format: 17,
		images,
	};
	let mut tables = font_tables(chars, &[strike]);
	tables.extend(extra);
	tables.sort_by_key(|table| *table.0);
	Font::from_bytes(sfnt(&tables), 0).unwrap()
}

/// A ligature of glyphs 1 and 2 into 9.
pub(crate) fn one_and_two() -> Vec<u8> {
	gsub(
		&[(CCMP, &[0])],
		vec![lookup(4, 0, vec![ligatures(&[(1, &[(9, &[2])])])])],
	)
}

/// Per-character `calt` substitutions, the way JetBrains Mono draws its
/// ligatures: one replacement glyph per input character.
pub(crate) fn calt_per_character() -> Vec<u8> {
	gsub(
		&[(b"calt", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 2), (2, 1)])])],
	)
}

#[test]
fn a_calt_font_can_replace_each_character() {
	let font = font_with(&['a', 'b'], vec![(b"GSUB", calt_per_character())]);
	assert_eq!(font.shape(&['a', 'b']), [2, 1]);
}

#[test]
fn a_font_without_substitutions_joins_nothing() {
	let font = font_with(&['a', 'b'], Vec::new());
	assert_eq!(font.ligature(&['a', 'b']), None);
	assert!(font.rasterize_color('a', 20.0).is_some(), "it still draws");
}

#[test]
fn a_gsub_the_font_cannot_read_is_ignored() {
	let mut newer = one_and_two();
	newer[1] = 2;
	let font = font_with(&['a', 'b'], vec![(b"GSUB", newer)]);
	assert_eq!(font.ligature(&['a', 'b']), None);
	assert!(font.rasterize_color('b', 20.0).is_some());
	let font = font_with(&['a', 'b'], vec![(b"GSUB", one_and_two())]);
	assert_eq!(
		font.ligature(&['a', 'b']),
		Some(9),
		"the same table, readable"
	);
}

#[test]
fn characters_the_font_lacks_break_a_sequence() {
	// 'z' maps to glyph 0, which no ligature lists.
	let font = font_with(&['a', 'b'], vec![(b"GSUB", one_and_two())]);
	assert_eq!(font.ligature(&['a', 'z', 'b']), None);
	assert_eq!(font.ligature(&['z', 'a', 'b']), None);
	assert_eq!(font.ligature(&['a', 'b', 'z']), None, "two glyphs left");
}

#[test]
fn clusters_are_shaped_from_their_first_sixty_four_characters() {
	// Every 'a' is deleted and b c join: in 64 characters they do, in 65
	// the c is past the bound and the b is left alone.
	let delete = gsub(
		&[(CCMP, &[0, 1])],
		vec![
			lookup(2, 0, vec![multiple(&[(1, &[])])]),
			lookup(4, 0, vec![ligatures(&[(2, &[(9, &[3])])])]),
		],
	);
	let font = font_with(&['a', 'b', 'c'], vec![(b"GSUB", delete)]);
	let mut chars = vec!['a'; 62];
	chars.extend(['b', 'c']);
	assert_eq!(font.ligature(&chars), Some(9));
	chars.insert(0, 'a');
	assert_eq!(font.ligature(&chars), Some(2), "the b's own glyph");
}

#[test]
fn a_fonts_gdef_lets_its_ligatures_reach_past_marks() {
	// Glyphs 1 '1', 2 '2', 3 'x', 4 'y', 5 U+0301: a mark in `gdef`. The
	// ligature 1 + 2 ignores marks; a later lookup deletes the mark.
	let chars = ['1', '2', 'x', 'y', '\u{301}'];
	let shaping = || {
		gsub(
			&[(CCMP, &[0, 1])],
			vec![
				lookup(4, 8, vec![ligatures(&[(1, &[(9, &[2])])])]),
				lookup(2, 0, vec![multiple(&[(5, &[])])]),
			],
		)
	};
	let with_classes = font_with(&chars, vec![(b"GSUB", shaping()), (b"GDEF", gdef(0))]);
	assert_eq!(with_classes.ligature(&['1', '\u{301}', '2']), Some(9));
	let without = font_with(&chars, vec![(b"GSUB", shaping())]);
	assert_eq!(without.ligature(&['1', '\u{301}', '2']), None);
	let mut broken = gdef(0);
	broken[1] = 9;
	let unreadable = font_with(&chars, vec![(b"GSUB", shaping()), (b"GDEF", broken)]);
	assert_eq!(unreadable.ligature(&['1', '\u{301}', '2']), None);
}

#[test]
fn the_sequence_as_given_is_preferred_to_one_without_selectors() {
	// Glyphs 1 '1', 2 U+20E3, 3 FE0F: 1 FE0F 20E3 → 9, and 1 20E3 → 10.
	let chars = ['1', '\u{20e3}', '\u{fe0f}'];
	let both = gsub(
		&[(CCMP, &[0])],
		vec![lookup(
			4,
			0,
			vec![ligatures(&[(1, &[(9, &[3, 2]), (10, &[2])])])],
		)],
	);
	let font = font_with(&chars, vec![(b"GSUB", both)]);
	assert_eq!(font.ligature(&['1', '\u{fe0f}', '\u{20e3}']), Some(9));
	assert_eq!(font.ligature(&['1', '\u{20e3}']), Some(10));
}

#[test]
fn every_selector_is_dropped_for_the_retry() {
	// A ZWJ sequence fully qualified on both sides, for a font whose
	// ligature has no selectors: glyphs 1 ZWJ, 2 '❤', 3 FE0F, 4 '🔥'.
	let chars = ['\u{200d}', '❤', '\u{fe0f}', '🔥'];
	let plain = gsub(
		&[(CCMP, &[0])],
		vec![lookup(4, 0, vec![ligatures(&[(2, &[(9, &[1, 4])])])])],
	);
	let font = font_with(&chars, vec![(b"GSUB", plain)]);
	assert_eq!(
		font.ligature(&['❤', '\u{fe0f}', '\u{200d}', '🔥', '\u{fe0f}']),
		Some(9)
	);
	assert_eq!(font.ligature(&['❤', '\u{200d}', '🔥']), Some(9));
	assert_eq!(
		font.ligature(&['❤', '\u{fe0e}', '\u{200d}', '🔥']),
		None,
		"text selectors stay"
	);
}

#[test]
fn drawing_a_glyph_by_index_matches_drawing_its_character() {
	let font = Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
	for ch in ['a', 'W', '@', '│', 'é'] {
		let glyph = font.lookup_glyph_index(ch);
		assert_ne!(glyph, 0, "{ch}");
		assert_eq!(
			font.rasterize_glyph(glyph, 17.5),
			font.rasterize(ch, 17.5),
			"{ch}"
		);
		assert_eq!(font.metrics(ch, 17.5), font.rasterize(ch, 17.5).0, "{ch}");
	}
	assert!(
		font.rasterize_color_glyph(1, 16.0).is_none(),
		"no color glyphs"
	);
}

#[test]
fn color_glyphs_by_index_stop_at_the_last_glyph() {
	let font = color_font_with(&['a'], one_and_two());
	assert!(font.rasterize_color_glyph(1, 20.0).is_some());
	assert!(
		font.rasterize_color_glyph(0, 20.0).is_none(),
		"glyph 0 has no image"
	);
	assert!(font.rasterize_color_glyph(u16::MAX, 20.0).is_none());
}

#[test]
fn shape_returns_one_slot_per_character_even_when_missing() {
	let font = font_with(&['a'], Vec::new());
	assert_eq!(font.shape(&[]), []);
	assert_eq!(font.shape(&['a']), [1]);
	assert_eq!(font.shape(&['a', 'x']), [1, 0]);
}

#[test]
fn has_glyph_rejects_zero_and_past_the_end() {
	let font = font_with(&['a'], Vec::new());
	assert!(!font.has_glyph(0));
	assert!(font.has_glyph(1));
	assert!(!font.has_glyph(u16::MAX));
}

#[test]
fn calt_can_replace_four_adjacent_glyphs() {
	let font = font_with(&['-', '.', '=', '>'], vec![(b"GSUB", calt_per_character())]);
	assert_eq!(font.shape(&['-', '.']), [2, 1]);
	assert_eq!(font.shape(&['=', '>']), [3, 4]);
}

#[test]
fn shaping_is_stable_across_repeated_calls() {
	let font = font_with(&['-', '.'], vec![(b"GSUB", calt_per_character())]);
	let once = font.shape(&['-', '.']);
	for _ in 0..10 {
		assert_eq!(font.shape(&['-', '.']), once);
	}
}

#[test]
fn a_zero_substitution_is_off_by_default_and_on_when_enabled() {
	let table = gsub(
		&[(b"zero", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 2)])])],
	);
	let font = font_with(&['0'], vec![(b"GSUB", table)]);
	assert_eq!(font.shape(&['0']), [1]);
	assert_eq!(font.shape_with(&['0'], &[*b"zero"]), [2]);
	assert_eq!(font.shape_with(&['0'], &[*b"calt"]), [1]);
	assert_eq!(font.features(), [*b"zero"]);
}

#[test]
fn a_feature_list_can_disable_calt() {
	let font = font_with(&['-', '.'], vec![(b"GSUB", calt_per_character())]);
	assert_eq!(font.shape(&['-', '.']), [2, 1]);
	assert_eq!(
		font.shape_with(&['-', '.'], &[*b"ccmp", *b"rlig", *b"liga"]),
		[1, 2]
	);
}

#[test]
fn ligature_with_uses_the_features_given() {
	let font = font_with(&['a', 'b'], vec![(b"GSUB", one_and_two())]);
	assert_eq!(font.ligature(&['a', 'b']), Some(9));
	assert_eq!(
		font.ligature_with(&['a', 'b'], &[]),
		None,
		"the feature is disabled"
	);
	assert_eq!(font.ligature_with(&['a', 'b'], &[*b"ccmp"]), Some(9));
}

#[test]
fn a_font_without_gsub_offers_no_features() {
	let font = font_with(&['a'], Vec::new());
	assert!(font.features().is_empty());
}

#[test]
fn a_run_longer_than_a_cluster_keeps_every_glyph() {
	let font = font_with(&['-', '.'], vec![(b"GSUB", calt_per_character())]);
	for length in [1, 63, 64, 65, 200, 1024] {
		let chars = vec!['-'; length];
		assert_eq!(font.shape(&chars), vec![2; length], "{length}");
	}
	assert_eq!(
		font.shape(&vec!['-'; 5000]).len(),
		1024,
		"but not without end"
	);
}

#[test]
fn a_long_run_is_shaped_to_its_end_by_the_last_lookup() {
	// Many lookups that match nothing before the one that does, as coding
	// fonts have: work done for one glyph must not use up another's.
	let mut lookups = vec![lookup(1, 0, vec![single(&[(9, 9)])]); 99];
	lookups.push(lookup(1, 0, vec![single(&[(1, 2)])]));
	let all: Vec<u16> = (0..100).collect();
	let font = font_with(
		&['-', '.'],
		vec![(b"GSUB", gsub(&[(b"calt", &all)], lookups))],
	);
	for length in [1, 40, 64, 300] {
		assert_eq!(font.shape(&vec!['-'; length]), vec![2; length], "{length}");
	}
}

#[test]
fn a_long_run_does_not_grow() {
	let doubled = lookup(2, 0, vec![multiple(&[(1, &[1, 1])])]);
	let font = font_with(
		&['-'],
		vec![(b"GSUB", gsub(&[(b"calt", &[0])], vec![doubled]))],
	);
	assert_eq!(font.shape(&['-'; 200]).len(), 200);
	assert_eq!(font.shape(&['-'; 4]).len(), 8, "a short one may");
}
