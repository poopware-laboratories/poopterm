//! The Fonts page preview: a small terminal frame drawn through the real
//! grid renderer, with the family and OpenType features being chosen.
use std::sync::Arc;

use crate::{
	graphics::Bitmap,
	parser::Parser,
	render::{
		glyphs::FontSet,
		grid::{GridView, draw_grid},
		painter::Painter,
		scene::Scene,
	},
	term::{Frame, Term},
	theme::Theme,
};

/// What the preview is made from. A change here invalidates the bitmap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviewKey {
	pub(crate) family: String,
	pub(crate) features: Vec<[u8; 4]>,
	/// The regular weight the preview was drawn at.
	pub(crate) weight: u16,
	pub(crate) width: usize,
	pub(crate) height: usize,
	pub(crate) px_bits: u32,
	pub(crate) theme: crate::theme::ThemeKind,
	pub(crate) bg: u32,
	pub(crate) fg: u32,
}

/// A rendered preview bitmap and the key that made it.
pub(crate) struct FontPreview {
	pub(crate) key: PreviewKey,
	pub(crate) bitmap: Arc<Bitmap>,
	/// Feature tags the selected family offers.
	pub(crate) available: Vec<[u8; 4]>,
	/// Real upright weights the selected family has, lightest first.
	pub(crate) weights: Vec<u16>,
}

/// The preview's place on the Fonts page: right of the family list.
pub(crate) const LEFT: usize = 340;
pub(crate) const TOP: usize = 104;
pub(crate) const HEIGHT: usize = 150;
pub(crate) const MARGIN: usize = 24;

/// The preview rectangle in a page `width` physical pixels wide.
pub(crate) fn rect(width: usize, scale: usize) -> (usize, usize, usize, usize) {
	let x = LEFT * scale;
	let y = TOP * scale;
	let w = width.saturating_sub((LEFT + MARGIN) * scale);
	(x, y, w, HEIGHT * scale)
}

/// Where the sample goes in that rectangle: inside its border and rounded
/// corners.
pub(crate) fn inner(width: usize, scale: usize) -> (usize, usize, usize, usize) {
	let (x, y, w, h) = rect(width, scale);
	let pad = 8 * scale;
	(x + pad, y + pad, w.saturating_sub(2 * pad), h - 2 * pad)
}

/// The sample: styles, a zero, ligatures, ordinary text and emoji, without
/// a cursor. Its lines suit the box at the usual sizes.
const SAMPLE: &str = concat!(
	"\x1b[?25l\x1b[1mBold\x1b[0m \x1b[3mitalic\x1b[0m 0123 -> => != === www\r\n",
	"The quick brown fox jumps over the lazy dog.\r\n",
	"\x1b[2mdim\x1b[22m \x1b[4munderline\x1b[24m \x1b[7mreverse\x1b[27m 🐱 👍🏽",
);

/// Renders the preview at the default weight, or `None` when there is no
/// room for a cell.
#[cfg(test)]
pub(crate) fn render(
	family: &str,
	features: &[[u8; 4]],
	theme: Theme,
	px: f32,
	(width, height): (usize, usize),
) -> Option<FontPreview> {
	render_weight(
		family,
		features,
		crate::fonts::DEFAULT_WEIGHT,
		theme,
		px,
		(width, height),
	)
}

/// [`render`] with the regular weight being chosen.
pub(crate) fn render_weight(
	family: &str,
	features: &[[u8; 4]],
	weight: u16,
	theme: Theme,
	px: f32,
	(width, height): (usize, usize),
) -> Option<FontPreview> {
	if width == 0 || height == 0 {
		return None;
	}
	let mut fonts = FontSet::for_family_weight(family, features.to_vec(), weight);
	let weights = crate::fonts::weights_for(family);
	let available = fonts.available_features();
	let metrics = fonts.primary().horizontal_line_metrics(px)?;
	let ascent = metrics.ascent.round() as i32;
	let ch = metrics.new_line_size.ceil() as usize;
	let cw = fonts.primary().metrics('M', px).advance_width.ceil() as usize;
	if cw == 0 || ch == 0 {
		return None;
	}
	let cols = (width / cw).max(1);
	// Rows for all of the sample, so that none of it scrolls away: rows past
	// the picture's bottom edge are cut off.
	let rows = (height / ch).max(SAMPLE.len().div_ceil(cols) + 2);
	let mut term = Term::new(cols, rows, theme, "/".into());
	Parser::new().advance(&mut term, SAMPLE.as_bytes());
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	let mut pixels = vec![theme.bg; width * height];
	let mut painter = Painter::new(&mut pixels, width, height);
	let view = GridView {
		frame: &frame,
		origin: (0, 0),
		cell: (cw, ch),
		px,
		ascent,
		scale: 1,
		default_bg: theme.bg,
		link_color: theme.palette[4],
		selection_colors: crate::theme::SELECTION_COLORS,
		selection: None,
		search_match: None,
		match_colors: (theme.bg, theme.fg),
		focused: false,
		padding: None,
		dim: None,
	};
	draw_grid(&mut painter, &mut fonts, &view, None);
	// Drawn colors have no alpha; a picture without it is transparent.
	pixels.iter_mut().for_each(|pixel| *pixel |= 0xff00_0000);
	let key = PreviewKey {
		family: family.to_owned(),
		features: features.to_vec(),
		weight,
		width,
		height,
		px_bits: px.to_bits(),
		theme: theme.kind,
		bg: theme.bg,
		fg: theme.fg,
	};
	Some(FontPreview {
		key,
		bitmap: Arc::new(Bitmap::new(width, height, pixels)),
		available,
		weights,
	})
}

/// Draws the preview's box on the Fonts page, and `preview` in it.
pub(crate) fn compose_preview(
	p: &mut Scene,
	preview: Option<&FontPreview>,
	theme: &Theme,
	scale: usize,
) {
	let (x, y, w, h) = rect(p.width, scale);
	p.round_rect(x, y, w, h, 6 * scale, theme.border);
	let (inside_w, inside_h) = (w.saturating_sub(2 * scale), h - 2 * scale);
	p.round_rect(
		x + scale,
		y + scale,
		inside_w,
		inside_h,
		5 * scale,
		theme.bg,
	);
	if let Some(preview) = preview {
		let clip = inner(p.width, scale);
		let at = (clip.0 as isize, clip.1 as isize);
		p.image(preview.bitmap.clone(), at, clip, (1, 1));
	}
}

impl crate::app::App {
	/// Makes sure the Fonts page has a preview for its current family, size
	/// and theme.
	pub(super) fn refresh_font_preview(&mut self, scale: usize, page_width: usize) {
		if self.settings_editor.page != crate::app::settings_hit::SettingsPage::Fonts {
			return;
		}
		let (_, _, width, height) = inner(page_width, scale);
		let features = self.settings_editor.font_features.clone();
		let px = self.px.max(12.0 * scale as f32);
		let key = PreviewKey {
			family: self.settings_editor.fonts.chosen.clone(),
			features: features.clone(),
			weight: self.settings_editor.font_weight,
			width,
			height,
			px_bits: px.to_bits(),
			theme: self.theme.kind,
			bg: self.theme.bg,
			fg: self.theme.fg,
		};
		if self
			.font_preview
			.as_ref()
			.is_some_and(|preview| preview.key == key)
		{
			return;
		}
		self.font_preview = render_weight(
			&key.family,
			&features,
			key.weight,
			self.theme,
			px,
			(width, height),
		);
	}
}

#[cfg(test)]
#[path = "settings_font_preview_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "settings_font_preview_page_tests.rs"]
mod page_tests;
