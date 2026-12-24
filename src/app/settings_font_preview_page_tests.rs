//! The Fonts page preview as it reaches the screen: the page is painted and
//! its pixels are looked at, not only the preview's bitmap.
use super::*;
use crate::{
	fonts::{Font, features},
	theme::ThemeKind,
};

/// The page beside the Settings list, and what lies around the preview.
const PAGE: (usize, usize) = (760, 640);
const AROUND: u32 = 0x12_3456;

fn theme() -> Theme {
	Theme::from_kind(ThemeKind::Poop)
}

/// The preview of the bundled font for a page `width` wide.
fn preview(width: usize, scale: usize, px: f32, features: &[[u8; 4]]) -> FontPreview {
	let (_, _, w, h) = inner(width, scale);
	render("", features, theme(), px, (w, h)).expect("there is room")
}

/// The page's pixels with `preview` on it.
fn page(preview: Option<&FontPreview>, theme: &Theme, scale: usize) -> Vec<u32> {
	let (width, height) = (PAGE.0 * scale, PAGE.1 * scale);
	let mut scene = Scene::new(width, height);
	compose_preview(&mut scene, preview, theme, scale);
	let mut pixels = vec![AROUND; width * height];
	let font = Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
	let mut fonts = FontSet::new(font, vec![]);
	scene.replay(&mut Painter::new(&mut pixels, width, height), &mut fonts);
	pixels
}

/// The pixels of `area` of a page `width` wide, row by row.
fn part(pixels: &[u32], width: usize, (x, y, w, h): (usize, usize, usize, usize)) -> Vec<u32> {
	let rows = pixels.chunks(width).skip(y).take(h);
	rows.flat_map(|row| &row[x..x + w]).copied().collect()
}

#[test]
fn the_page_shows_the_previews_own_pixels() {
	for scale in [1, 2] {
		let width = PAGE.0 * scale;
		let preview = preview(width, scale, 16.0 * scale as f32, &features::DEFAULT);
		let pixels = page(Some(&preview), &theme(), scale);
		let shown = part(&pixels, width, inner(width, scale));
		let sample = preview.bitmap.pixels.iter().map(|pixel| pixel & 0xff_ffff);
		assert!(shown.iter().copied().eq(sample), "scale {scale}");
		assert!(shown.contains(&theme().bg) && !shown.contains(&theme().border));
		assert!(shown.iter().any(|&pixel| pixel == theme().fg), "no text");
	}
}

#[test]
fn a_preview_covers_what_is_under_it() {
	let preview = preview(PAGE.0, 1, 16.0, &features::DEFAULT);
	assert!(preview.bitmap.opaque, "the page shows through it");
}

#[test]
fn the_box_stays_a_border_around_the_sample() {
	for scale in [1, 2] {
		let (width, theme) = (PAGE.0 * scale, theme());
		let (x, y, w, h) = rect(width, scale);
		let preview = preview(width, scale, 16.0 * scale as f32, &features::DEFAULT);
		let pixels = page(Some(&preview), &theme, scale);
		let at = |x: usize, y: usize| pixels[y * width + x];
		for (side, pixel) in [
			("top", at(x + w / 2, y)),
			("bottom", at(x + w / 2, y + h - 1)),
			("left", at(x, y + h / 2)),
			("right", at(x + w - 1, y + h / 2)),
		] {
			assert_eq!(pixel, theme.border, "{side} at scale {scale}");
		}
		// The corners are round: nothing square is drawn over them.
		for (x, y) in [
			(x, y),
			(x + w - 1, y),
			(x, y + h - 1),
			(x + w - 1, y + h - 1),
		] {
			assert_eq!(at(x, y), AROUND, "corner {x},{y}");
		}
		// Between the border and the sample lies the terminal's background.
		let inner = inner(width, scale);
		assert_eq!(at(inner.0 - 1, y + h / 2), theme.bg);
		assert_eq!(at(inner.0 + inner.2, y + h / 2), theme.bg);
		assert!(
			pixels[(y + h) * width..]
				.iter()
				.all(|&pixel| pixel == AROUND)
		);
	}
}

#[test]
fn a_picture_from_a_larger_page_stays_in_its_box() {
	// The window shrank: until the next refresh the picture is too large.
	let large = preview(PAGE.0 + 300, 1, 16.0, &features::DEFAULT);
	let (x, y, w, h) = rect(PAGE.0, 1);
	let pixels = page(Some(&large), &theme(), 1);
	for (row, line) in pixels.chunks(PAGE.0).enumerate() {
		for (column, &pixel) in line.iter().enumerate() {
			if !(x..x + w).contains(&column) || !(y..y + h).contains(&row) {
				assert_eq!(pixel, AROUND, "drew at {column},{row}");
			}
		}
	}
	let edge = part(&pixels, PAGE.0, (x + w - 1, y + h / 2, 1, 1));
	assert_eq!(edge, [theme().border], "the picture covers the border");
}

#[test]
fn without_a_preview_the_box_is_empty() {
	let theme = theme();
	let pixels = page(None, &theme, 1);
	let shown = part(&pixels, PAGE.0, inner(PAGE.0, 1));
	assert!(shown.iter().all(|&pixel| pixel == theme.bg));
}

#[test]
fn a_page_too_narrow_for_a_sample_draws_none() {
	for width in [0, 340, 364, 370, 380] {
		assert_eq!(inner(width, 1).2, 0, "{width}");
		let mut scene = Scene::new(width, PAGE.1);
		compose_preview(&mut scene, None, &theme(), 1);
	}
	assert_eq!(inner(381, 1).2, 1);
}

/// The rows of `preview`, each `height` pixels, that have text in them.
fn text_rows(preview: &FontPreview, height: usize) -> Vec<bool> {
	let bg = preview.key.bg;
	(preview.bitmap.pixels.chunks(preview.bitmap.width * height))
		.map(|row| row.iter().any(|&pixel| pixel & 0xff_ffff != bg))
		.collect()
}

#[test]
fn the_sample_starts_at_its_first_line_at_every_size() {
	// The bold word opens the sample. A sample taller than the box loses its
	// end, never its beginning.
	let first = |width: usize, height: usize, px: f32| {
		let font = Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
		let cell = font.metrics('M', px).advance_width.ceil() as usize;
		let line = font
			.horizontal_line_metrics(px)
			.unwrap()
			.new_line_size
			.ceil() as usize;
		let preview = render("", &features::DEFAULT, theme(), px, (width, height)).unwrap();
		part(&preview.bitmap.pixels, width, (0, 0, 4 * cell, line))
	};
	for px in [12.0, 14.0, 18.0, 24.0, 32.0] {
		let (_, _, width, height) = inner(PAGE.0, 1);
		// Room for all of the sample, so that nothing scrolls.
		let whole = first(width, 40 * px as usize, px);
		assert!(first(width, height, px) == whole, "{px} px");
	}
}

#[test]
fn the_whole_sample_fits_at_the_usual_sizes() {
	for px in [12.0, 14.0, 16.0, 18.0] {
		let (_, _, width, height) = inner(PAGE.0, 1);
		let font = Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
		let line = font
			.horizontal_line_metrics(px)
			.unwrap()
			.new_line_size
			.ceil() as usize;
		let shown = render("", &features::DEFAULT, theme(), px, (width, height)).unwrap();
		let tall = render("", &features::DEFAULT, theme(), px, (width, 20 * line)).unwrap();
		let rows = |preview| {
			text_rows(preview, line)
				.iter()
				.filter(|&&text| text)
				.count()
		};
		assert_eq!(rows(&shown), rows(&tall), "{px} px");
	}
}

#[test]
fn no_cursor_stands_after_the_sample() {
	let (_, _, width, _) = inner(PAGE.0, 1);
	let font = Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap();
	let line = font
		.horizontal_line_metrics(16.0)
		.unwrap()
		.new_line_size
		.ceil() as usize;
	let tall = render("", &features::DEFAULT, theme(), 16.0, (width, 20 * line)).unwrap();
	let rows = text_rows(&tall, line);
	let lines = rows.iter().take_while(|&&text| text).count();
	assert_eq!(lines, 4, "{rows:?}");
	assert!(rows[lines..].iter().all(|&text| !text), "{rows:?}");
	// The last line ends in an emoji, and nothing follows it.
	let cell = font.metrics('M', 16.0).advance_width.ceil() as usize;
	let after = (29 * cell, 3 * line, width - 29 * cell, line);
	let rest = part(&tall.bitmap.pixels, width, after);
	assert!(
		rest
			.iter()
			.all(|&pixel| pixel == tall.bitmap.pixels[width * 19 * line])
	);
}
