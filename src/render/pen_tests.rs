//! Tests of the grid's pen: a pen that records what the grid draws, then
//! replays it, paints the same pixels as drawing directly, so the calls a
//! GPU renderer gets say everything; and every glyph's key finds its bitmap
//! again.
use super::{
	boxdraw::Drawn,
	glyphs::{FontSet, Glyph, Presentation, Shape},
	grid::{GridView, draw_grid},
	grid_case_tests::{
		BG, CELL, ORIGIN, SIZE, assert_paints_like_software, cases, fonts, frame, view,
	},
	images::draw_placement,
	painter::Painter,
	pen::{Ink, Pen},
};
use crate::{
	fonts::{FontStyle, Metrics},
	graphics::{Placement, Rect},
	ui::selection::{CellPoint, Selection},
};
use std::ops::Range;

#[path = "pen_shaping_tests.rs"]
mod shaping;

/// Which bitmap a glyph stroke shows.
#[derive(Clone, Debug, PartialEq)]
enum InkKey {
	Char(char, Presentation, f32, FontStyle),
	/// A joined cluster: its characters in [`GridRecord::chars`], size and
	/// style.
	Cluster(Range<usize>, f32, FontStyle),
	/// A glyph chosen by a shaped run: its id, size, style and synth effects.
	Glyph(u16, f32, FontStyle, FontStyle),
	/// A character made to fill a cell of this size.
	Drawn(char, (usize, usize)),
}

/// One drawing operation, in pixels of the surface, in drawing order.
#[derive(Clone, Debug)]
enum Stroke {
	Rect {
		x: usize,
		y: usize,
		w: usize,
		h: usize,
		color: u32,
	},
	/// A glyph bitmap with its top-left corner at `origin`, clipped to
	/// `clip` (left, top, right, bottom).
	Glyph {
		ink: InkKey,
		metrics: Metrics,
		origin: (i32, i32),
		clip: (i32, i32, i32, i32),
		color: u32,
	},
	/// The part of an image inside `clip`, its top-left corner at `at`.
	Image {
		clip: Rect,
		placement: Placement,
		at: (isize, isize),
		cell: (usize, usize),
	},
}

/// What the grid drew on a surface `width` by `height` pixels.
#[derive(Debug, Default)]
struct GridRecord {
	pub width: usize,
	pub height: usize,
	pub strokes: Vec<Stroke>,
	/// The characters of joined clusters, which their keys index.
	pub chars: Vec<char>,
}

impl GridRecord {
	fn new(width: usize, height: usize) -> Self {
		Self {
			width,
			height,
			..Self::default()
		}
	}
}

impl Pen for GridRecord {
	fn size(&self) -> (usize, usize) {
		(self.width, self.height)
	}

	fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
		self.strokes.push(Stroke::Rect { x, y, w, h, color });
	}

	fn round_rect(&mut self, _: (usize, usize, usize, usize), _: usize, _: u32) {
		unreachable!("the grid draws no rounded rectangles");
	}

	fn glyph(
		&mut self,
		glyph: &Glyph,
		ink: Ink,
		origin: (i32, i32),
		clip: (i32, i32, i32, i32),
		color: u32,
	) {
		let ink = match ink {
			Ink::Text(Shape::Char(ch, presentation), px, style) => {
				InkKey::Char(ch, presentation, px, style)
			}
			Ink::Text(Shape::Cluster(chars), px, style) => {
				let start = self.chars.len();
				self.chars.extend_from_slice(chars);
				InkKey::Cluster(start..self.chars.len(), px, style)
			}
			Ink::Text(Shape::Glyph(glyph, synth), px, style) => InkKey::Glyph(glyph, px, style, synth),
			Ink::Drawn(ch, cell) => InkKey::Drawn(ch, cell),
			Ink::Ui(..) | Ink::Mono(..) | Ink::Icon(..) => {
				unreachable!("the grid draws with the terminal's fonts")
			}
		};
		self.strokes.push(Stroke::Glyph {
			ink,
			metrics: glyph.metrics,
			origin,
			clip,
			color,
		});
	}

	fn placement(
		&mut self,
		clip: Rect,
		placement: &Placement,
		at: (isize, isize),
		cell: (usize, usize),
	) {
		self.strokes.push(Stroke::Image {
			clip,
			placement: placement.clone(),
			at,
			cell,
		});
	}
}

/// Paints `record` the way the grid painted it, checking each glyph's key
/// finds a bitmap with the recorded metrics.
fn replay(record: &GridRecord, p: &mut Painter, fonts: &mut FontSet) {
	for stroke in &record.strokes {
		match stroke {
			&Stroke::Rect { x, y, w, h, color } => p.rect(x, y, w, h, color),
			Stroke::Glyph {
				ink,
				metrics,
				origin,
				clip,
				color,
			} => {
				let glyph = match *ink {
					InkKey::Char(ch, presentation, px, style) => {
						fonts.presented_style(ch, px, presentation, style)
					}
					InkKey::Cluster(ref chars, px, style) => {
						fonts.shaped_style(Shape::Cluster(&record.chars[chars.clone()]), px, style)
					}
					InkKey::Glyph(glyph, px, style, synth) => fonts.glyph_id_style(glyph, px, style, synth),
					InkKey::Drawn(ch, cell) => match fonts.drawn(ch, cell) {
						Some(Drawn::Bitmap { glyph, .. }) => glyph,
						_ => panic!("{ch:?} drew no bitmap"),
					},
				};
				assert_eq!(glyph.metrics, *metrics, "{ink:?}");
				p.glyph(glyph, *origin, *clip, *color);
			}
			Stroke::Image {
				clip,
				placement,
				at,
				cell,
			} => draw_placement(p.pixels, p.width, *clip, placement, *at, *cell),
		}
	}
}

/// Draws `view` through a record and replays it.
fn replayed(view: &GridView) -> Vec<u32> {
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts(), view, None);
	let mut pixels = vec![BG; SIZE.0 * SIZE.1];
	replay(
		&record,
		&mut Painter::new(&mut pixels, SIZE.0, SIZE.1),
		&mut fonts(),
	);
	pixels
}

fn assert_same(view: &GridView, what: &str) {
	assert_paints_like_software(view, &replayed(view), what);
}

#[test]
fn every_case_replays_what_drawing_directly_paints() {
	for case in cases() {
		assert_same(&case.view(), &case.name);
	}
}

/// The glyph strokes of `input` drawn alone.
fn inks(input: &str) -> (GridRecord, Vec<InkKey>) {
	let mut frame = frame(input);
	frame.cursor = None;
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts(), &view(&frame), None);
	let inks = record.strokes.iter().filter_map(|stroke| match stroke {
		Stroke::Glyph { ink, .. } => Some(ink.clone()),
		_ => None,
	});
	let inks = inks.collect();
	(record, inks)
}

#[test]
fn a_single_cell_is_not_a_shaped_run() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("-")), None);
	assert!(shaped_ids(&record).is_empty());
}

#[test]
fn a_bold_italic_run_carries_both_synthetic_effects() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("\x1b[1;3m-.")), None);
	assert!(record.strokes.iter().any(|stroke| matches!(
		stroke,
		Stroke::Glyph {
			ink: InkKey::Glyph(_, _, FontStyle::BOLD_ITALIC, FontStyle::BOLD_ITALIC),
			..
		}
	)));
}

#[test]
fn a_shaped_run_skips_box_drawing_and_wide_cells() {
	let mut fonts = shape_font();
	for input in ["-\u{2500}", "-🇺🇸", "-\u{ff21}", "-é"] {
		let mut record = GridRecord::new(SIZE.0, SIZE.1);
		draw_grid(&mut record, &mut fonts, &view(&frame(input)), None);
		assert!(
			!record.strokes.iter().any(|stroke| matches!(
				stroke,
				Stroke::Glyph {
					ink: InkKey::Glyph(..),
					..
				}
			)),
			"{input:?}"
		);
	}
}

#[test]
fn a_shaped_run_skips_marked_and_linked_cells() {
	let mut fonts = shape_font();
	let linked = "\x1b]8;;https://example.com\x07-.\x1b]8;;\x07";
	for input in ["e\u{301}-", linked] {
		let mut record = GridRecord::new(SIZE.0, SIZE.1);
		draw_grid(&mut record, &mut fonts, &view(&frame(input)), None);
		assert!(
			!record.strokes.iter().any(|stroke| matches!(
				stroke,
				Stroke::Glyph {
					ink: InkKey::Glyph(..),
					..
				}
			)),
			"{input:?}"
		);
	}
}

#[test]
fn a_shape_run_keeps_one_stroke_per_cell() {
	let mut fonts = shape_font();
	let expected = fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap().0;
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("-.")), None);
	let glyphs: Vec<_> = record
		.strokes
		.iter()
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Glyph(glyph, ..),
				..
			} => Some(*glyph),
			_ => None,
		})
		.collect();
	assert_eq!(glyphs.len(), 2);
	assert_eq!(glyphs, expected.iter().rev().copied().collect::<Vec<_>>());
}

#[test]
fn a_shape_run_leaves_plain_text_without_a_candidate_alone() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("aé")), None);
	assert!(shaped_ids(&record).is_empty());
}

#[test]
#[ignore = "needs JetBrainsMono Nerd Font installed"]
fn jetbrains_arrow_gets_an_overhanging_clip() {
	let bytes = std::fs::read("/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf").unwrap();
	let mut fonts = FontSet::new(
		crate::fonts::Font::from_bytes(bytes, 0).unwrap(),
		Vec::new(),
	);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("->")), None);
	let clip = record.strokes.iter().find_map(|stroke| match stroke {
		Stroke::Glyph {
			ink: InkKey::Glyph(..),
			clip,
			..
		} => Some(*clip),
		_ => None,
	});
	let clip = clip.expect("the arrow is a shaped glyph");
	assert!(clip.2 - clip.0 > CELL.0 as i32, "{clip:?}");
}

#[test]
fn a_shaped_run_replaces_per_cell_glyphs() {
	let font = crate::fonts::ligature_test_font(
		&['-', '.'],
		vec![(b"GSUB", crate::fonts::ligature_test_calt())],
	);
	let expected = font.shape(&['-', '.']);
	let mut fonts = FontSet::new(font, Vec::new());
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("-.")), None);
	let glyphs: Vec<_> = record
		.strokes
		.iter()
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Glyph(glyph, ..),
				..
			} => Some(*glyph),
			_ => None,
		})
		.collect();
	assert_eq!(glyphs, expected.iter().rev().copied().collect::<Vec<_>>());
}

fn shape_font() -> FontSet {
	FontSet::new(
		crate::fonts::ligature_test_font(
			&['-', '.'],
			vec![(b"GSUB", crate::fonts::ligature_test_calt())],
		),
		Vec::new(),
	)
}

fn shaped_ids(record: &GridRecord) -> Vec<u16> {
	record
		.strokes
		.iter()
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Glyph(glyph, ..),
				..
			} => Some(*glyph),
			_ => None,
		})
		.collect()
}

#[test]
fn a_shaped_run_is_split_by_foreground_color() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(
		&mut record,
		&mut fonts,
		&view(&frame("\x1b[31m-\x1b[32m.")),
		None,
	);
	assert!(shaped_ids(&record).is_empty());
}

#[test]
fn a_shaped_run_is_split_by_background_color() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(
		&mut record,
		&mut fonts,
		&view(&frame("\x1b[41m-\x1b[42m.")),
		None,
	);
	assert!(shaped_ids(&record).is_empty());
}

#[test]
fn a_shaped_run_is_split_by_bold_and_italic() {
	let mut fonts = shape_font();
	for input in ["\x1b[1m-\x1b[0m.", "\x1b[3m-\x1b[0m."] {
		let mut record = GridRecord::new(SIZE.0, SIZE.1);
		draw_grid(&mut record, &mut fonts, &view(&frame(input)), None);
		assert!(shaped_ids(&record).is_empty(), "{input:?}");
	}
}

#[test]
fn a_cursor_or_guide_disables_shaping_on_its_cells() {
	let mut fonts = shape_font();
	for (col, guide) in [(0, None), (1, None), (0, Some(0))] {
		let mut frame = frame("-.");
		frame.cursor = Some((col, 0));
		frame.guide = guide;
		let mut record = GridRecord::new(SIZE.0, SIZE.1);
		draw_grid(&mut record, &mut fonts, &view(&frame), None);
		assert!(shaped_ids(&record).is_empty(), "{col} {guide:?}");
	}
}

#[test]
fn a_selection_or_search_match_disables_shaping_on_its_cells() {
	let mut fonts = shape_font();
	for search in [false, true] {
		let frame = frame("-.");
		let mut view = view(&frame);
		let selection = Some(Selection {
			start: CellPoint { row: 0, col: 1 },
			end: CellPoint { row: 0, col: 1 },
			block: false,
		});
		if search {
			view.search_match = selection;
		} else {
			view.selection = selection;
		}
		let mut record = GridRecord::new(SIZE.0, SIZE.1);
		draw_grid(&mut record, &mut fonts, &view, None);
		assert!(shaped_ids(&record).is_empty(), "search {search}");
	}
}

#[test]
fn a_decoration_or_link_disables_shaping() {
	let mut fonts = shape_font();
	for input in ["\x1b[4m-.", "\x1b[9m-.", "\x1b[8m-."] {
		let mut record = GridRecord::new(SIZE.0, SIZE.1);
		draw_grid(&mut record, &mut fonts, &view(&frame(input)), None);
		assert!(shaped_ids(&record).is_empty(), "{input:?}");
	}
}

#[test]
fn a_bold_run_keeps_synthetic_bold_effects() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("\x1b[1m-.")), None);
	let strokes: Vec<_> = record
		.strokes
		.iter()
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Glyph(_, _, style, synth),
				..
			} => Some((*style, *synth)),
			_ => None,
		})
		.collect();
	assert_eq!(strokes, [(FontStyle::BOLD, FontStyle::BOLD); 2]);
}

#[test]
fn text_without_a_ligature_candidate_keeps_the_per_cell_path() {
	let mut fonts = shape_font();
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("ab")), None);
	assert!(shaped_ids(&record).is_empty());
	assert!(record.strokes.iter().any(|stroke| matches!(
		stroke,
		Stroke::Glyph {
			ink: InkKey::Char('a', ..),
			..
		}
	)));
}

#[test]
fn bold_text_is_keyed_as_bold() {
	let (_, inks) = inks("\x1b[1mH");
	assert_eq!(
		inks,
		[InkKey::Char(
			'H',
			Presentation::Default,
			13.0,
			FontStyle::BOLD
		)]
	);
}

#[test]
fn bold_italic_text_keeps_both_style_bits() {
	let (_, inks) = inks("\x1b[1;3mH");
	assert_eq!(
		inks,
		[InkKey::Char(
			'H',
			Presentation::Default,
			13.0,
			FontStyle::BOLD_ITALIC
		)]
	);
}

#[test]
fn an_italic_glyph_may_lean_past_its_cell_on_both_sides() {
	let (record, _) = inks("\x1b[3mH");
	let italic: Vec<_> = (record.strokes.iter())
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Char('H', _, _, FontStyle::ITALIC),
				clip,
				..
			} => Some(*clip),
			_ => None,
		})
		.collect();
	assert_eq!(italic.len(), 1, "{italic:?}");
	let (left, _, right, _) = italic[0];
	assert!(
		left < ORIGIN.0 as i32,
		"clip {italic:?} starts after the cell"
	);
	assert!(
		right > (ORIGIN.0 + CELL.0) as i32,
		"clip {italic:?} ends at the cell edge"
	);
}

#[test]
fn glyphs_are_keyed_by_character_presentation_and_size() {
	let (record, inks) = inks("a\u{301}❤\u{fe0f}╭─");
	// Right to left: the arc (lines are rectangles, not glyphs), the heart,
	// the a, then its mark.
	assert_eq!(
		inks,
		[
			InkKey::Drawn('╭', CELL),
			InkKey::Char('❤', Presentation::Emoji, 13.0, FontStyle::REGULAR),
			InkKey::Char('a', Presentation::Default, 13.0, FontStyle::REGULAR),
			InkKey::Char('\u{301}', Presentation::Default, 13.0, FontStyle::REGULAR),
		]
	);
	let line = (record.strokes.iter()).filter(
		|stroke| matches!(stroke, Stroke::Rect { x, w, .. } if *x == ORIGIN.0 + 4 * CELL.0 && *w > 0),
	);
	assert!(line.count() > 0, "the line is drawn as rectangles");
}

#[test]
fn bold_scaled_text_keeps_its_style_and_scaled_size() {
	let input = "\x1b[1;3m\x1b]66;s=2;B\x07";
	let (_, inks) = inks(input);
	let key = InkKey::Char('B', Presentation::Default, 26.0, FontStyle::BOLD_ITALIC);
	assert_eq!(inks, [key.clone(), key]);
}

#[test]
fn bold_and_regular_clusters_keep_different_keys() {
	let (_, regular) = inks("1\u{fe0f}\u{20e3}");
	let (_, bold) = inks("\x1b[1m1\u{fe0f}\u{20e3}");
	assert_ne!(regular, bold);
	assert!(matches!(
		bold.as_slice(),
		[InkKey::Cluster(_, _, FontStyle { bold: true, .. })]
	));
}

#[test]
fn a_joined_cluster_keeps_its_bold_style() {
	let (_, inks) = inks("\x1b[1m1\u{fe0f}\u{20e3}");
	assert!(
		matches!(
			inks.as_slice(),
			[InkKey::Cluster(
				_,
				13.0,
				FontStyle {
					bold: true,
					italic: false
				}
			)]
		),
		"{inks:?}"
	);
}

#[test]
fn joined_clusters_keep_their_characters_beside_the_strokes() {
	let (record, inks) = inks("1\u{fe0f}\u{20e3} ❤\u{fe0f}\u{200d}🔥 ok");
	let clusters: Vec<_> = (inks.iter())
		.filter_map(|ink| match ink {
			InkKey::Cluster(chars, px, _) => Some((&record.chars[chars.clone()], *px)),
			_ => None,
		})
		.collect();
	// Right to left, each cluster's characters after the last one's.
	let heart_on_fire = &['❤', '\u{fe0f}', '\u{200d}', '🔥'][..];
	let keycap = &['1', '\u{fe0f}', '\u{20e3}'][..];
	assert_eq!(clusters, [(heart_on_fire, 13.0), (keycap, 13.0)]);
	assert_eq!(record.chars.len(), 7);
}

#[test]
fn glyphs_too_wide_for_their_cell_are_keyed_at_the_size_drawn() {
	// "W" at 40 px is far wider than an 8-pixel cell, so it shrinks.
	let frame = frame("W");
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	let view = GridView {
		px: 40.0,
		..view(&frame)
	};
	draw_grid(&mut record, &mut fonts(), &view, None);
	let sizes: Vec<f32> = (record.strokes.iter())
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Char('W', _, px, _),
				..
			} => Some(*px),
			_ => None,
		})
		.collect();
	assert_eq!(sizes.len(), 1);
	assert!(sizes[0] < 40.0, "drawn at {}", sizes[0]);
	assert_same(&view, "shrunk W");
}

#[test]
fn scaled_text_is_keyed_at_its_scaled_size_and_presentation() {
	let input = "\x1b]66;s=2;❤\u{fe0f}a\x07";
	let (_, inks) = inks(input);
	// Each character is a block two rows tall; each row draws its slice of
	// the blocks, right to left like every cell.
	let heart = InkKey::Char('❤', Presentation::Emoji, 26.0, FontStyle::REGULAR);
	let a = InkKey::Char('a', Presentation::Default, 26.0, FontStyle::REGULAR);
	assert_eq!(inks, [a.clone(), heart.clone(), a, heart]);
	assert_same(&view(&frame(input)), "scaled emoji");
}

#[test]
#[ignore = "needs JetBrainsMono Nerd Font installed"]
fn jetbrains_ellipsis_spans_three_cell_clips() {
	let bytes = std::fs::read("/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf").unwrap();
	let mut fonts = FontSet::new(
		crate::fonts::Font::from_bytes(bytes, 0).unwrap(),
		Vec::new(),
	);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("...")), None);
	let clips: Vec<_> = record
		.strokes
		.iter()
		.filter_map(|stroke| match stroke {
			Stroke::Glyph {
				ink: InkKey::Glyph(..),
				clip,
				..
			} => Some(*clip),
			_ => None,
		})
		.collect();
	assert_eq!(clips.len(), 3, "{clips:?}");
	assert!(
		clips.iter().any(|clip| clip.2 - clip.0 > 3 * CELL.0 as i32),
		"{clips:?}"
	);
}

#[test]
fn a_single_zero_substitution_is_drawn_as_a_shaped_glyph() {
	use crate::fonts::gsub_tests::{gsub, lookup, single};
	let table = gsub(
		&[(b"zero", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 2)])])],
	);
	let font = crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("0")), None);
	assert_eq!(shaped_ids(&record), [2]);
}

#[test]
fn a_zero_substitution_needs_the_feature_on_the_grid() {
	use crate::fonts::gsub_tests::{gsub, lookup, single};
	let table = gsub(
		&[(b"zero", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 2)])])],
	);
	let font = crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new());
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("0")), None);
	assert!(shaped_ids(&record).is_empty(), "zero is off by default");
}

#[test]
fn zero_applies_inside_a_shaped_run() {
	use crate::fonts::gsub_tests::{gsub, lookup, single};
	let table = gsub(
		&[(b"zero", &[0])],
		vec![lookup(1, 0, vec![single(&[(2, 4)])])],
	);
	let font = crate::fonts::ligature_test_font(&['-', '0', '1', '2'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("-0")), None);
	assert_eq!(shaped_ids(&record), [4], "the hyphen keeps its glyph");
}

#[test]
fn a_single_letter_stylistic_set_is_shaped() {
	use crate::fonts::gsub_tests::{gsub, lookup, single};
	let table = gsub(
		&[(b"ss01", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 3)])])],
	);
	let font = crate::fonts::ligature_test_font(&['a', 'b', 'c'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"ss01"]);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("a")), None);
	assert_eq!(shaped_ids(&record), [3]);
}

#[test]
fn a_single_substitution_that_keeps_the_same_glyph_stays_per_cell() {
	use crate::fonts::gsub_tests::{gsub, lookup, single};
	let table = gsub(
		&[(b"zero", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 1)])])],
	);
	let font = crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("0")), None);
	assert!(shaped_ids(&record).is_empty());
}

#[test]
fn a_feature_on_a_font_without_gsub_stays_per_cell() {
	let font = crate::fonts::ligature_test_font(&['0'], Vec::new());
	let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
	assert!(fonts.shape_singles());
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("0")), None);
	assert!(shaped_ids(&record).is_empty());
}

#[test]
fn a_shaped_single_cell_is_the_only_substituted_cell() {
	use crate::fonts::gsub_tests::{gsub, lookup, single};
	let table = gsub(
		&[(b"zero", &[0])],
		vec![lookup(1, 0, vec![single(&[(1, 3)])])],
	);
	let font = crate::fonts::ligature_test_font(&['0', '1', '2'], vec![(b"GSUB", table)]);
	let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
	let mut record = GridRecord::new(SIZE.0, SIZE.1);
	draw_grid(&mut record, &mut fonts, &view(&frame("0ab")), None);
	assert_eq!(shaped_ids(&record), [3]);
}
