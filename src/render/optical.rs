//! Vertical placement of chrome text by its visible ink, not its line box.
//!
//! A font's ascent leaves room for accents above the capitals, so text
//! centered by `ascent - descent` sits low in its pill or button. Labels
//! center their capitals instead, and icons such as `×` their own marks.
use super::glyphs::{FontSet, Glyph};

/// The part of a line that shows: how far its ink rises above the
/// baseline, and how many rows it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ink {
	pub(crate) rise: i32,
	pub(crate) height: usize,
}

/// The top to draw text from with `ascent` (its baseline is `top +
/// ascent`) so that `ink` is centered in the band `(y, height)`. An odd
/// spare row goes below the ink; text is never placed above row 0.
pub(crate) fn centered_top((y, height): (usize, usize), ascent: i32, ink: Ink) -> usize {
	let spare = height as i64 - ink.height as i64;
	let baseline = y as i64 + spare.div_euclid(2) + i64::from(ink.rise);
	usize::try_from(baseline - i64::from(ascent)).unwrap_or(0)
}

/// Coverage at or above this shows: fainter edge rows of a mark do not
/// count toward its ink, as the eye does not count them either.
pub(crate) const SEEN: u8 = 32;

/// The rows of `glyph` that show, as the rise of the top one above the
/// baseline and the drop of the bottom one below it (negative when it
/// ends above the baseline); `None` when nothing shows. Color glyphs
/// count their whole box.
pub(crate) fn glyph_span(glyph: &Glyph) -> Option<(i32, i32)> {
	let (width, height) = (glyph.metrics.width, glyph.metrics.height);
	let top = glyph.metrics.ymin + height as i32;
	if glyph.color.is_some() {
		return (height > 0).then_some((top, glyph.metrics.ymin));
	}
	let seen = |row: &[u8]| row.iter().any(|&coverage| coverage >= SEEN);
	let rows = glyph.coverage.chunks_exact(width.max(1)).take(height);
	let mut shown = rows
		.enumerate()
		.filter(|(_, row)| seen(row))
		.map(|(index, _)| index);
	let first = shown.next()?;
	let last = shown.next_back().unwrap_or(first);
	Some((top - first as i32, top - last as i32 - 1))
}

/// The ink of a capital at `px`: what labels center, so titles with and
/// without descenders share a baseline.
pub(crate) fn cap_ink(fonts: &mut FontSet, px: f32) -> Ink {
	let (top, bottom) = glyph_span(fonts.glyph('H', px)).unwrap_or((0, 0));
	Ink {
		rise: top,
		height: usize::try_from(top - bottom).unwrap_or(0),
	}
}

/// The ink of `text` at `px`, from its tallest mark to its lowest; the
/// capitals' when nothing in it shows.
pub(crate) fn text_ink(fonts: &mut FontSet, text: &str, px: f32) -> Ink {
	let span = text.chars().fold(None, |span: Option<(i32, i32)>, ch| {
		match (span, glyph_span(fonts.glyph(ch, px))) {
			(Some((t, b)), Some((top, bottom))) => Some((t.max(top), b.min(bottom))),
			(span, shown) => span.or(shown),
		}
	});
	match span {
		Some((top, bottom)) => Ink {
			rise: top,
			height: usize::try_from(top - bottom).unwrap_or(0),
		},
		None => cap_ink(fonts, px),
	}
}

/// Where to draw a label at `px` so its capitals sit on the middle of the
/// band `(y, height)`: the top to hand `Scene::text`, and the ascent that
/// goes with it.
pub(crate) fn label_top(fonts: &mut FontSet, px: f32, band: (usize, usize)) -> (usize, i32) {
	let ascent = super::header::line(fonts, px).1;
	(centered_top(band, ascent, cap_ink(fonts, px)), ascent)
}
