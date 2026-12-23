//! Differential tests of the font engine against fontdue, the crate it
//! replaces: metrics must agree exactly and coverage within rounding.
use super::font::Font;

const BUNDLED: &[u8] = include_bytes!("../../assets/font.ttf");
const SIZES: [f32; 7] = [8.0, 11.0, 12.5, 14.0, 17.0, 24.0, 48.0];

fn sample() -> impl Iterator<Item = char> {
	(' '..='~').chain('¡'..='ÿ').chain([
		'─', '│', '┼', '█', '▀', '░', '→', '€', 'ﬁ', 'Ω', 'ж', 'λ', '\u{fffd}',
	])
}

/// The coverage at pixel `(x, y)` (y up from the baseline) of a bitmap.
fn pixel(metrics: (i32, i32, usize, usize), coverage: &[u8], x: i32, y: i32) -> u8 {
	let (xmin, ymin, width, height) = metrics;
	let (column, row) = (x - xmin, ymin + height as i32 - 1 - y);
	if column < 0 || row < 0 || column as usize >= width || row as usize >= height {
		return 0;
	}
	coverage[row as usize * width + column as usize]
}

/// Compares every sample glyph; returns how many were checked and the
/// disagreements. Boxes may differ by a pixel: fontdue's rounding adds an
/// empty column when an edge falls exactly on a pixel boundary, and its
/// quadratic stand-ins for cubic (CFF) curves can move an edge.
fn compare(bytes: &[u8], index: u32, name: &str) -> (usize, Vec<String>) {
	let ours =
		Font::from_bytes(bytes.to_vec(), index).unwrap_or_else(|error| panic!("{name}: {error}"));
	let exact_boxes = !ours.is_cff();
	let settings = fontdue::FontSettings {
		collection_index: index,
		..Default::default()
	};
	let theirs = fontdue::Font::from_bytes(bytes, settings).unwrap();
	let (mut checked, mut failures) = (0, Vec::new());
	for px in SIZES {
		let (a, b) = (
			ours.horizontal_line_metrics(px).unwrap(),
			theirs.horizontal_line_metrics(px).unwrap(),
		);
		assert!((a.ascent - b.ascent).abs() < 1e-3, "{name} {px}px ascent");
		assert!(
			(a.descent - b.descent).abs() < 1e-3,
			"{name} {px}px descent"
		);
		assert!(
			(a.new_line_size - b.new_line_size).abs() < 1e-3,
			"{name} {px}px line size"
		);
		for ch in sample() {
			let glyphs = (ours.lookup_glyph_index(ch), theirs.lookup_glyph_index(ch));
			// fontdue also reads the Mac Roman subtable as if its byte
			// codes were Unicode, inventing glyphs for U+0080..=U+00FF.
			if glyphs.0 == 0 && ('\u{80}'..='\u{ff}').contains(&ch) {
				continue;
			}
			if glyphs.0 != glyphs.1 {
				failures.push(format!(
					"{name} {ch:?}: glyph {} but fontdue {}",
					glyphs.0, glyphs.1
				));
				continue;
			}
			let (m, coverage) = ours.rasterize(ch, px);
			let (n, expected) = theirs.rasterize(ch, px);
			let context = format!("{name} {ch:?} at {px}px: ours {m:?}, fontdue {n:?}");
			assert!(
				(m.advance_width - n.advance_width).abs() < 1e-3,
				"{context}"
			);
			if n.width == 0 || n.height == 0 {
				continue;
			}
			let (ours_box, theirs_box) = (
				(m.xmin, m.ymin, m.width, m.height),
				(n.xmin, n.ymin, n.width, n.height),
			);
			checked += 1;
			let edges = |(x, y, w, h): (i32, i32, usize, usize)| [x, y, x + w as i32, y + h as i32];
			let apart = edges(ours_box)
				.iter()
				.zip(edges(theirs_box))
				.map(|(a, b)| a.abs_diff(b))
				.max();
			if apart > Some(1) {
				failures.push(format!("{context}: boxes differ"));
				continue;
			}
			let (left, bottom) = (m.xmin.min(n.xmin), m.ymin.min(n.ymin));
			let (right, top) = (
				(m.xmin + m.width as i32).max(n.xmin + n.width as i32),
				(m.ymin + m.height as i32).max(n.ymin + n.height as i32),
			);
			let (mut worst, mut total, mut count) = (0, 0usize, 0usize);
			for y in bottom..top {
				for x in left..right {
					let difference =
						pixel(ours_box, &coverage, x, y).abs_diff(pixel(theirs_box, &expected, x, y));
					(worst, total, count) = (
						worst.max(difference),
						total + usize::from(difference),
						count + 1,
					);
				}
			}
			// fontdue flattens curves into coarser chords, losing up to
			// about 56/255 of a pixel along round edges, where we stay
			// within 0.02 px of the curve. Its quadratic stand-ins for
			// cubics stray further, so CFF fonts are held to the mean only.
			let close = if exact_boxes {
				worst <= 56
			} else {
				total <= 12 * count
			};
			if !close {
				failures.push(format!(
					"{context}: worst pixel {worst}, mean {}",
					total / count
				));
			}
		}
	}
	(checked, failures)
}

#[test]
fn a_font_keeps_the_name_its_loader_gives_it() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	assert_eq!(font.name(), None);
	let named = font.named("DejaVu Sans Mono");
	assert_eq!(named.name(), Some("DejaVu Sans Mono"));
}

#[test]
fn bundled_font_matches_fontdue() {
	let (checked, failures) = compare(BUNDLED, 0, "bundled");
	assert!(checked > 1000);
	assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn metrics_without_rasterizing_match_the_bitmap() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	for ch in ['M', 'g', ' ', '█'] {
		assert_eq!(font.metrics(ch, 15.0), font.rasterize(ch, 15.0).0, "{ch:?}");
	}
}

#[test]
fn points_that_draw_nothing_leave_the_bounds_alone() {
	use super::{
		face::{Bounds, Sink},
		raster::Path,
	};
	let mut path = Path::default();
	// One-point contours, as fonts use for anchors and bounding-box marks.
	path.move_to(-500.0, -500.0);
	path.line_to(-500.0, -500.0);
	path.close();
	path.move_to(900.0, 900.0);
	path.close();
	path.move_to(0.0, 0.0);
	path.line_to(100.0, 0.0);
	path.quad_to(150.0, 50.0, 100.0, 100.0);
	path.line_to(0.0, 100.0);
	path.close();
	let expected = Bounds {
		x_min: 0.0,
		y_min: 0.0,
		x_max: 125.0,
		y_max: 100.0,
	};
	assert_eq!(path.bounds(), Some(expected));
}

#[test]
fn malformed_fonts_are_rejected_not_panicked_on() {
	for len in [0, 4, 12, 100, 1000] {
		assert!(
			Font::from_bytes(&BUNDLED[..len], 0).is_err(),
			"truncated to {len}"
		);
	}
	let mut bytes = BUNDLED.to_vec();
	// Scramble the table data but keep the directory.
	for (i, byte) in bytes.iter_mut().enumerate().skip(400) {
		*byte = byte.wrapping_mul(31).wrapping_add(i as u8);
	}
	if let Ok(font) = Font::from_bytes(bytes, 0) {
		for ch in sample() {
			font.rasterize(ch, 16.0);
		}
	}
}

/// Every installed font: `cargo test --release -- --ignored installed_fonts`.
#[test]
#[ignore = "reads the fonts installed on this machine"]
fn installed_fonts_match_fontdue() {
	let cache = super::system_fonts();
	let (mut checked, mut failures) = (0, Vec::new());
	for ((path, index), face) in cache.faces() {
		let Ok(bytes) = std::fs::read(path) else {
			continue;
		};
		// fontdue reads glyf and CFF fonts; skip what neither of us supports.
		if fontdue::Font::from_bytes(
			bytes.as_slice(),
			fontdue::FontSettings {
				collection_index: index,
				..Default::default()
			},
		)
		.is_err()
		{
			continue;
		}
		// fontdue never closes CFF2 contours, which have no endchar, and
		// fills those glyphs solid down to the bottom of the box.
		if Font::from_bytes(bytes.clone(), index).is_ok_and(|font| font.is_cff2()) {
			continue;
		}
		let name = format!("{} ({})", face.family, path.display());
		let (count, mut found) = compare(&bytes, index, &name);
		checked += count;
		failures.append(&mut found);
	}
	// The rest of fontdue's mistakes are rare (a fill leaking along a row,
	// round dots drawn with stray quadratics), so print disagreements for
	// review and fail when more than one glyph in 10,000 disagrees.
	for failure in &failures {
		eprintln!("{failure}");
	}
	eprintln!("{checked} glyphs compared, {} disagree", failures.len());
	assert!(checked > 0 && failures.len() * 10_000 <= checked);
}

/// The leftmost and rightmost pixels with coverage in `row`, in glyph
/// coordinates from the pen.
fn row_edges(metrics: &super::font::Metrics, coverage: &[u8], row: usize) -> Option<(i32, i32)> {
	let base = row * metrics.width;
	let first = (0..metrics.width).find(|&x| coverage[base + x] > 0)?;
	let last = (0..metrics.width).rfind(|&x| coverage[base + x] > 0)?;
	Some((metrics.xmin + first as i32, metrics.xmin + last as i32))
}

#[test]
fn italic_shears_the_outline_before_rasterizing_it() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let (upright_metrics, upright) = font.rasterize('H', 64.0);
	let (italic_metrics, italic) = font.rasterize_italic('H', 64.0);
	assert_eq!(italic_metrics.height, upright_metrics.height);
	assert!(
		italic_metrics.width > upright_metrics.width,
		"{} is not wider than {}",
		italic_metrics.width,
		upright_metrics.width
	);
	// A whole sixth of the height is added to the ink box, rounded out.
	assert!(
		italic_metrics.width >= upright_metrics.width + upright_metrics.height / 12,
		"{} vs {}",
		italic_metrics.width,
		upright_metrics.width
	);
	let rows: Vec<usize> = (0..upright_metrics.height)
		.filter(|&row| row_edges(&upright_metrics, &upright, row).is_some())
		.collect();
	assert!(rows.len() > 10, "{rows:?}");
	let top = rows[0];
	let bottom = *rows.last().unwrap();
	let (upright_top, _) = row_edges(&upright_metrics, &upright, top).unwrap();
	let (upright_bottom, _) = row_edges(&upright_metrics, &upright, bottom).unwrap();
	let (italic_top, _) = row_edges(&italic_metrics, &italic, top).unwrap();
	let (italic_bottom, _) = row_edges(&italic_metrics, &italic, bottom).unwrap();
	// The top leans right, and the baseline stays where it was (within a
	// pixel of antialiasing).
	assert!(
		italic_top >= upright_top + 2,
		"top {italic_top} vs {upright_top}"
	);
	assert!(
		(italic_bottom - upright_bottom).abs() <= 1,
		"bottom {italic_bottom} vs {upright_bottom}"
	);
	// Every row in between moves right by more than the one below it:
	// a shear, not a whole-row jump at one edge.
	let mut previous = i32::MAX;
	for row in rows {
		let (left, _) = row_edges(&italic_metrics, &italic, row).unwrap();
		assert!(left <= previous, "row {row}: {left} then {previous}");
		previous = left;
	}
}

#[test]
fn italic_rasters_stay_inside_their_metrics_at_any_size() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	for ch in ['H', 'f', 'g', 'j', 'M', 'W'] {
		for px in SIZES {
			let (metrics, coverage) = font.rasterize_italic(ch, px);
			assert_eq!(coverage.len(), metrics.width * metrics.height);
			assert!(
				coverage.iter().any(|&coverage| coverage > 0),
				"{ch:?} at {px}"
			);
			assert!(metrics.width <= 4096 && metrics.height <= 4096);
		}
	}
}

#[test]
fn every_sample_glyph_survives_italic_rasterization() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	for px in SIZES {
		for ch in sample() {
			let (upright, _) = font.rasterize(ch, px);
			let (italic, coverage) = font.rasterize_italic(ch, px);
			assert_eq!(italic.height, upright.height, "{ch:?} at {px}");
			assert_eq!(
				italic.advance_width, upright.advance_width,
				"{ch:?} at {px}"
			);
			assert!(
				italic.width <= upright.width + upright.height / 6 + 2,
				"{ch:?} at {px}: {} is more than a lean wider than {}",
				italic.width,
				upright.width
			);
			assert_eq!(coverage.len(), italic.width * italic.height);
		}
	}
}

#[test]
fn italic_leans_by_a_sixth_of_its_height_at_every_size() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	for px in [12.5, 17.0, 24.0, 48.0] {
		let (upright, upright_ink) = font.rasterize('H', px);
		let (italic, ink) = font.rasterize_italic('H', px);
		let rows: Vec<usize> = (0..upright.height)
			.filter(|&row| row_edges(&upright, &upright_ink, row).is_some())
			.collect();
		let top = rows[0];
		let bottom = *rows.last().unwrap();
		let top_shift =
			row_edges(&italic, &ink, top).unwrap().0 - row_edges(&upright, &upright_ink, top).unwrap().0;
		let bottom_shift = row_edges(&italic, &ink, bottom).unwrap().0
			- row_edges(&upright, &upright_ink, bottom).unwrap().0;
		let lean = top_shift - bottom_shift;
		let expected = (bottom - top + 1) as f32 / 6.0;
		assert!(
			(lean as f32 - expected).abs() <= 2.0,
			"{px}: moved {lean}, expected about {expected}"
		);
	}
}

#[test]
fn a_missing_italic_glyph_is_empty_and_has_its_advance() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let (metrics, coverage) = font.rasterize_glyph_styled(u16::MAX, 16.0, true, false);
	assert_eq!(coverage.len(), metrics.width * metrics.height);
	assert_eq!((metrics.width, metrics.height), (0, 0));
	let upright = font.rasterize_glyph(u16::MAX, 16.0).0;
	assert_eq!(metrics.advance_width, upright.advance_width);
}

#[test]
fn synthetic_bold_thickens_the_ink_without_moving_the_advance() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let glyph = font.lookup_glyph_index('H');
	let (regular_metrics, regular) = font.rasterize_glyph_styled(glyph, 16.0, false, false);
	let (bold_metrics, bold) = font.rasterize_glyph_styled(glyph, 16.0, false, true);
	assert_eq!(bold_metrics, regular_metrics);
	assert_eq!(bold.len(), regular.len());
	let ink = |coverage: &[u8]| coverage.iter().map(|&c| u32::from(c)).sum::<u32>();
	assert!(
		ink(&bold) > ink(&regular),
		"bold must put more ink on the same box"
	);
	assert!(regular.iter().any(|&c| c > 0));
	assert!(bold.iter().zip(&regular).any(|(b, r)| b > r));
}

#[test]
fn synthetic_bold_and_italic_compose() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let glyph = font.lookup_glyph_index('f');
	let (_, italic) = font.rasterize_glyph_styled(glyph, 24.0, true, false);
	let (_, both) = font.rasterize_glyph_styled(glyph, 24.0, true, true);
	assert_eq!(both.len(), italic.len());
	assert!(
		both.iter().map(|&c| u32::from(c)).sum::<u32>()
			> italic.iter().map(|&c| u32::from(c)).sum::<u32>()
	);
}

#[test]
fn synthetic_bold_leaves_empty_glyphs_alone() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let space = font.lookup_glyph_index(' ');
	let (metrics, bold) = font.rasterize_glyph_styled(space, 16.0, false, true);
	assert_eq!(metrics.width * metrics.height, bold.len());
	assert!(bold.iter().all(|&c| c == 0));
}

#[test]
fn synthetic_bold_never_lightens_a_pixel() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	for ch in ['H', 'g', 'W', 'i', '─', '█'] {
		let glyph = font.lookup_glyph_index(ch);
		let (regular_metrics, regular) = font.rasterize_glyph_styled(glyph, 18.0, false, false);
		let (bold_metrics, bold) = font.rasterize_glyph_styled(glyph, 18.0, false, true);
		assert_eq!(bold_metrics, regular_metrics, "{ch:?}");
		for (old, new) in regular.iter().zip(&bold) {
			assert!(new >= old, "{ch:?} lost coverage: {old} -> {new}");
		}
	}
}

#[test]
fn synthetic_bold_is_deterministic() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let glyph = font.lookup_glyph_index('&');
	let first = font.rasterize_glyph_styled(glyph, 21.0, false, true);
	let second = font.rasterize_glyph_styled(glyph, 21.0, false, true);
	assert_eq!(first, second);
}

#[test]
fn synthetic_bold_holds_at_small_and_large_sizes() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	for px in [8.0, 11.0, 12.5, 24.0, 48.0] {
		for ch in ['m', 'M', '1', '?'] {
			let glyph = font.lookup_glyph_index(ch);
			let (regular_metrics, regular) = font.rasterize_glyph_styled(glyph, px, false, false);
			let (bold_metrics, bold) = font.rasterize_glyph_styled(glyph, px, false, true);
			assert_eq!(bold_metrics, regular_metrics, "{ch:?} at {px}px");
			let ink = |coverage: &[u8]| coverage.iter().map(|&c| u32::from(c)).sum::<u32>();
			assert!(ink(&bold) >= ink(&regular), "{ch:?} at {px}px");
		}
	}
}

#[test]
fn synthetic_bold_keeps_an_italics_lean_and_height() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let glyph = font.lookup_glyph_index('f');
	let italic = font.rasterize_glyph_styled(glyph, 28.0, true, false);
	let bold = font.rasterize_glyph_styled(glyph, 28.0, true, true);
	assert_eq!(bold.0, italic.0, "the box and baseline must not move");
	assert_eq!(bold.1.len(), italic.1.len());
	assert!(
		bold.1.iter().map(|&c| u32::from(c)).sum::<u32>()
			> italic.1.iter().map(|&c| u32::from(c)).sum::<u32>()
	);
}

#[test]
fn synthetic_bold_darkens_each_pixel_from_its_left_neighbor() {
	let font = Font::from_bytes(BUNDLED, 0).unwrap();
	let glyph = font.lookup_glyph_index('L');
	let (metrics, regular) = font.rasterize_glyph_styled(glyph, 24.0, false, false);
	let (_, bold) = font.rasterize_glyph_styled(glyph, 24.0, false, true);
	for (old_row, new_row) in regular
		.chunks(metrics.width)
		.zip(bold.chunks(metrics.width))
	{
		assert_eq!(new_row[0], old_row[0], "the left edge stays put");
		for x in 1..metrics.width {
			assert_eq!(
				new_row[x],
				old_row[x].max(old_row[x - 1]),
				"pixel {x} must take its left neighbor"
			);
		}
	}
}
