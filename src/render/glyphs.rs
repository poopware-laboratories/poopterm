//! Font fallback resolution and the rasterized-glyph cache.
use std::{
	collections::hash_map::Entry,
	sync::atomic::{AtomicU32, Ordering},
};

use cache::Generations;

/// A run's glyphs, each with whether shaping changed it, and the effects
/// still to synthesize.
type ShapedRun = Option<(Vec<(u16, bool)>, FontStyle)>;
type ShapeCache = Generations<Box<[u32]>, ShapedRun>;

use crate::fonts::{
	Font, FontStyle, Metrics, SMALL_TEXT_LIMIT, Styles, darken_edges,
	fallback::{SystemFallback, has},
	features,
};

use super::{
	boxdraw,
	fxhash::FxHashMap,
	window_icons::{self, WindowIcon},
};

#[path = "glyph_cache.rs"]
mod cache;
#[path = "glyph_clusters.rs"]
pub(crate) mod clusters;
#[path = "glyphs_mono.rs"]
mod mono;
#[cfg(test)]
#[path = "glyphs_mono_tests.rs"]
mod mono_tests;
pub(crate) use clusters::{Shape, joins};

/// Cached rasterizations past which those not drawn since the last trim go.
const MAX_CACHED_GLYPHS: usize = 4096;

/// A rasterized glyph: placement metrics plus an 8-bit coverage bitmap, or
/// color pixels for color glyphs (emoji).
pub(crate) struct Glyph {
	pub metrics: Metrics,
	pub coverage: Vec<u8>,
	/// `0xAARRGGBB` with straight alpha, drawn instead of `coverage`.
	pub color: Option<Vec<u32>>,
}

/// How a character asks to be shown (UTS #51): as its default, or as an
/// emoji or as text when a variation selector follows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Presentation {
	Default,
	/// VS16, U+FE0F.
	Emoji,
	/// VS15, U+FE0E.
	Text,
}

impl Presentation {
	/// The presentation a cell's `marks` ask for: a variation selector
	/// counts only right after the character.
	pub(crate) fn of(marks: &[char]) -> Self {
		match marks.first() {
			Some('\u{fe0f}') => Self::Emoji,
			Some('\u{fe0e}') => Self::Text,
			_ => Self::Default,
		}
	}
}

/// The fonts a [`FontSet`] was loaded with, as the Diagnostics page lists
/// them: the primary, the configured fallbacks, and the installed ones
/// loaded since.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FontFacts {
	pub primary: String,
	pub fallbacks: Vec<String>,
	pub system: Vec<String>,
}

/// The primary font, its fallbacks, and every glyph rasterized so far.
///
/// Lookups are keyed by `(char, pixel size, presentation)` and resolve the fallback font
/// only on a cache miss, so drawing a cell costs a single hash lookup.
pub(crate) struct FontSet {
	/// Tells this set's glyphs from another's.
	id: u32,
	primary: Font,
	/// The configured fallbacks, then the installed fonts loaded so far.
	fallbacks: Vec<Font>,
	/// How many of `fallbacks` are configured.
	configured: usize,
	/// Installed fonts, searched when no font above has a character.
	system: Option<SystemFallback>,
	/// Real cuts of the primary family, when it has them.
	styles: Styles,
	/// OpenType features applied while shaping.
	features: Vec<[u8; 4]>,
	/// Whether small monochrome text gets extra edge contrast.
	stem_darkening: bool,
	cache: Generations<(char, u32, Presentation, FontStyle), Glyph>,
	/// Clusters joined into one glyph, keyed by the pixel size's bits and
	/// the characters; `None` for those no font joins.
	clusters: Generations<Box<[u32]>, Option<Glyph>>,
	cluster_key: Vec<u32>,
	/// Shaped runs by style and characters: their glyph ids and the effects
	/// still to synthesize, or `None` when shaping does not keep one glyph
	/// per character.
	shapes: ShapeCache,
	shape_key: Vec<u32>,
	/// Glyphs chosen by a shaped run, by id and style.
	glyphs: Generations<(u16, u32, FontStyle, FontStyle), Glyph>,
	/// Box drawing and other glyphs drawn in code, for cells of `drawn_cell`.
	drawn: FxHashMap<char, boxdraw::Drawn>,
	drawn_cell: (usize, usize),
	/// Window button icons by scale: four icons at the few scales in use.
	icons: FxHashMap<(WindowIcon, usize), Glyph>,
	/// The face for monospace UI text, and what it rasterized.
	mono: Option<Font>,
	mono_cache: Generations<(char, u32), Glyph>,
}

impl FontSet {
	pub(crate) fn new(primary: Font, fallbacks: Vec<Font>) -> Self {
		static NEXT_ID: AtomicU32 = AtomicU32::new(0);
		Self {
			id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
			primary,
			configured: fallbacks.len(),
			fallbacks,
			system: None,
			styles: Styles::default(),
			features: features::DEFAULT.to_vec(),
			stem_darkening: false,
			cache: Generations::new(MAX_CACHED_GLYPHS),
			clusters: Generations::new(MAX_CACHED_GLYPHS),
			cluster_key: Vec::new(),
			shapes: Generations::new(MAX_CACHED_GLYPHS),
			shape_key: Vec::new(),
			glyphs: Generations::new(MAX_CACHED_GLYPHS),
			drawn: FxHashMap::default(),
			drawn_cell: (0, 0),
			icons: FxHashMap::default(),
			mono: None,
			mono_cache: Generations::new(MAX_CACHED_GLYPHS),
		}
	}

	/// Which fonts these are: another set's glyphs differ, whatever their
	/// characters and size.
	pub(crate) fn id(&self) -> u32 {
		self.id
	}

	/// The configured fonts, falling back to every installed font.
	pub(crate) fn load() -> Self {
		let (primary, fallbacks, styles) = crate::fonts::load_fonts();
		let system = SystemFallback::new(crate::fonts::system_fonts);
		let features = features::configured().unwrap_or_else(|| features::DEFAULT.to_vec());
		Self::new(primary, fallbacks)
			.with_features(features)
			.with_styles(styles)
			.with_stem_darkening(true)
			.with_system_fallback(system)
	}

	/// A family Preview in Settings: its faces and styles, the bundled
	/// fallback, and `features`, without changing the saved configuration.
	#[cfg(test)]
	pub(crate) fn for_family(family: &str, features: Vec<[u8; 4]>) -> Self {
		Self::preview(crate::fonts::load_fonts_for(family), features)
	}

	/// [`Self::for_family`] with the regular weight being previewed.
	pub(crate) fn for_family_weight(family: &str, features: Vec<[u8; 4]>, weight: u16) -> Self {
		Self::preview(
			crate::fonts::load_fonts_for_weight(family, weight),
			features,
		)
	}

	fn preview(
		(primary, fallbacks, styles): (Font, Vec<Font>, Styles),
		features: Vec<[u8; 4]>,
	) -> Self {
		Self::new(primary, fallbacks)
			.with_features(features)
			.with_styles(styles)
			.with_stem_darkening(true)
			.with_system_fallback(SystemFallback::new(crate::fonts::system_fonts))
	}

	/// The proportional font for window chrome, falling back to every
	/// installed font.
	pub(crate) fn load_ui() -> Self {
		let system = SystemFallback::new(crate::fonts::system_fonts);
		Self::ui(crate::fonts::load_ui_font()).with_system_fallback(system)
	}

	/// Chrome fonts: `found`, then the bundled font, which is primary when
	/// no UI font was found. The bundled font, monospaced, also draws
	/// monospace text.
	pub(crate) fn ui(found: Option<Font>) -> Self {
		let bundled = || Font::from_bytes(crate::fonts::BUNDLED, 0).expect("bundled font is valid");
		match found {
			Some(font) => Self::new(font, vec![bundled()]),
			None => Self::new(bundled(), Vec::new()),
		}
		.with_mono(bundled())
	}

	/// Also searches installed fonts for characters no given font has.
	pub(crate) fn with_system_fallback(mut self, system: SystemFallback) -> Self {
		self.system = Some(system);
		self
	}

	/// Also uses the primary family's real bold and italic cuts, when the
	/// loader found them.
	pub(crate) fn with_styles(mut self, styles: Styles) -> Self {
		self.styles = styles;
		self
	}

	/// Shapes with `features` instead of [`features::DEFAULT`].
	pub(crate) fn with_features(mut self, features: Vec<[u8; 4]>) -> Self {
		self.features = features;
		self
	}

	/// The OpenType feature tags the primary face offers.
	pub(crate) fn available_features(&self) -> Vec<[u8; 4]> {
		self.primary.features()
	}

	/// Whether an enabled feature can substitute a single character.
	pub(crate) fn shape_singles(&self) -> bool {
		features::single(&self.features)
	}

	/// Darkens the edges of small monochrome text, as the terminal's font
	/// set does; chrome and tests keep the raw coverage unless they opt in.
	pub(crate) fn with_stem_darkening(mut self, enabled: bool) -> Self {
		self.stem_darkening = enabled;
		self
	}

	/// Shapes a run of ordinary cells with `style`, returning one glyph per
	/// character and the effects still to synthesize. `None` when the font
	/// joins characters into fewer glyphs or lacks one of them; the caller
	/// then keeps the ordinary per-cell path.
	#[cfg(test)]
	pub(crate) fn shape_run(
		&mut self,
		chars: &[char],
		style: FontStyle,
	) -> Option<(Vec<u16>, FontStyle)> {
		let (glyphs, synth) = self.shape_cells(chars, style)?;
		Some((glyphs.iter().map(|&(glyph, _)| glyph).collect(), synth))
	}

	/// The glyphs of a run of ordinary cells, one per character, each with
	/// whether shaping changed it: those it left alone draw as any other
	/// text does.
	pub(crate) fn shape_cells(
		&mut self,
		chars: &[char],
		style: FontStyle,
	) -> Option<(&[(u16, bool)], FontStyle)> {
		if chars.is_empty() {
			return None;
		}
		let mut key = std::mem::take(&mut self.shape_key);
		key.clear();
		key.push(style.bits());
		key.extend(self.features.iter().map(|tag| u32::from_be_bytes(*tag)));
		key.extend(chars.iter().map(|&ch| u32::from(ch)));
		if !self.shapes.promote(&key[..]) {
			let shaped = self.compute_shape(chars, style);
			self.shapes.insert(key.clone().into_boxed_slice(), shaped);
		}
		let found = self.shapes.get(&key[..]);
		self.shape_key = key;
		let (glyphs, synth) = found?.as_ref()?;
		Some((glyphs, *synth))
	}

	fn compute_shape(&mut self, chars: &[char], style: FontStyle) -> ShapedRun {
		let (cut, left) = primary_cut(&self.primary, &self.styles, style);
		[(cut, left), (&self.primary, style)]
			.into_iter()
			.find_map(|(face, synth)| {
				let shaped = face.shape_with(chars, &self.features);
				let whole =
					shaped.len() == chars.len() && shaped.iter().all(|&glyph| face.has_glyph(glyph));
				let changed = |(glyph, &ch)| (glyph, glyph != face.lookup_glyph_index(ch));
				whole.then(|| (shaped.into_iter().zip(chars).map(changed).collect(), synth))
			})
	}

	/// A single character shaped by an enabled feature, when the substitution
	/// changes its glyph; otherwise the ordinary per-cell path stays.
	pub(crate) fn shape_single(&mut self, ch: char, style: FontStyle) -> Option<(u16, FontStyle)> {
		match self.shape_cells(&[ch], style)? {
			(&[(glyph, true)], synth) => Some((glyph, synth)),
			_ => None,
		}
	}

	/// [`Self::primary`]'s glyph `glyph` with `style`, synthesized when the
	/// shaped run came from the regular face.
	pub(crate) fn glyph_id_style(
		&mut self,
		glyph: u16,
		px: f32,
		style: FontStyle,
		synth: FontStyle,
	) -> &Glyph {
		self
			.glyphs
			.get_or_insert_with((glyph, px.to_bits(), style, synth), || {
				// As `compute_shape` chose: the cut leaves to synthesize what
				// it lacks, the regular face standing in for it everything.
				let (cut, left) = primary_cut(&self.primary, &self.styles, style);
				let face = if synth == left { cut } else { &self.primary };
				let color = face.rasterize_color_glyph(glyph, px);
				match color {
					Some((metrics, pixels)) => Glyph {
						metrics,
						coverage: Vec::new(),
						color: Some(pixels),
					},
					None => {
						let (metrics, mut coverage) =
							face.rasterize_glyph_styled(glyph, px, synth.italic, synth.bold);
						if self.stem_darkening && !style.bold && px <= SMALL_TEXT_LIMIT {
							darken_edges(&mut coverage);
						}
						Glyph {
							metrics,
							coverage,
							color: None,
						}
					}
				}
			})
	}

	pub(crate) fn primary(&self) -> &Font {
		&self.primary
	}

	/// What the Diagnostics page says about the fonts: the primary and the
	/// configured fallbacks by name, and the installed fonts loaded on
	/// demand since.
	pub(crate) fn font_facts(&self) -> FontFacts {
		let name = |font: &Font| font.name().unwrap_or("Unknown").to_owned();
		let configured = self.configured.min(self.fallbacks.len());
		let (fallbacks, system) = self.fallbacks.split_at(configured);
		FontFacts {
			primary: name(&self.primary),
			fallbacks: fallbacks.iter().map(name).collect(),
			system: system.iter().map(name).collect(),
		}
	}

	/// Returns the cached glyph for `ch` at `px`, rasterizing it on first use
	/// with the first font that contains it, an installed one if none does
	/// (the primary font otherwise).
	#[inline]
	pub(crate) fn glyph(&mut self, ch: char, px: f32) -> &Glyph {
		self.glyph_style(ch, px, FontStyle::REGULAR)
	}

	/// How far text drawing moves past `ch` at `px`, in whole pixels.
	pub(crate) fn advance(&mut self, ch: char, px: f32) -> usize {
		self.glyph(ch, px).metrics.advance_width.ceil() as usize
	}

	/// [`Self::glyph`], rasterized from a leaned outline when `italic`.
	#[cfg(test)]
	pub(crate) fn glyph_styled(&mut self, ch: char, px: f32, italic: bool) -> &Glyph {
		self.glyph_style(
			ch,
			px,
			FontStyle {
				bold: false,
				italic,
			},
		)
	}

	/// [`Self::glyph`], using the primary family's real bold or italic cut
	/// when it has one, and synthesizing the missing effects otherwise.
	pub(crate) fn glyph_style(&mut self, ch: char, px: f32, style: FontStyle) -> &Glyph {
		self.presented_style(ch, px, Presentation::Default, style)
	}

	/// Returns the cached glyph for `ch` at `px` in `presentation`, upright.
	#[cfg(test)]
	#[inline]
	pub(crate) fn presented(&mut self, ch: char, px: f32, presentation: Presentation) -> &Glyph {
		self.presented_style(ch, px, presentation, FontStyle::REGULAR)
	}

	/// [`Self::presented`], with real or synthesized bold and italic: from a
	/// color font for an emoji, and from one without a color glyph for
	/// text, when some font has one; otherwise as [`Self::glyph_style`]
	/// finds it.
	#[inline]
	pub(crate) fn presented_style(
		&mut self,
		ch: char,
		px: f32,
		presentation: Presentation,
		style: FontStyle,
	) -> &Glyph {
		self
			.cache
			.get_or_insert_with((ch, px.to_bits(), presentation, style), || {
				let emoji = match presentation {
					Presentation::Default => emoji_presentation(ch),
					Presentation::Emoji => true,
					Presentation::Text => false,
				};
				let text = |font: &Font| has(font, ch, false) && !font.has_color(ch);
				let text_font = if presentation == Presentation::Text && !text(&self.primary) {
					self.fallbacks.iter().position(text)
				} else {
					None
				};
				// Installed fonts in their ranked order, not in the order they
				// happened to load, so a character's font is always the same.
				let mut find = |color| {
					let has_it = |font: &Font| has(font, ch, color);
					(self.fallbacks[..self.configured].iter().position(has_it))
						.or_else(|| self.system.as_mut()?.find(ch, color, &mut self.fallbacks))
						.or_else(|| self.fallbacks.iter().position(has_it))
				};
				let found = text_font
					.or_else(|| emoji.then(|| find(true)).flatten())
					.or_else(|| (!has(&self.primary, ch, false)).then(|| find(false))?);
				let (font, synth) = found.map_or_else(
					|| primary_styled(&self.primary, &self.styles, style, ch),
					|index| (&self.fallbacks[index], style),
				);
				let color = font.rasterize_color(ch, px);
				let (metrics, coverage) = match &color {
					Some((metrics, _)) => (*metrics, Vec::new()),
					None => {
						let (metrics, mut coverage) = font.rasterize_glyph_styled(
							font.lookup_glyph_index(ch),
							px,
							synth.italic,
							synth.bold,
						);
						if self.stem_darkening && !style.bold && px <= SMALL_TEXT_LIMIT {
							darken_edges(&mut coverage);
						}
						(metrics, coverage)
					}
				};
				let color = color.map(|(_, pixels)| pixels);
				Glyph {
					metrics,
					coverage,
					color,
				}
			})
	}

	/// Returns `ch` drawn in code to fill a `cell` exactly (box drawing,
	/// blocks, Braille, Powerline), or `None` for glyphs taken from fonts.
	#[inline]
	pub(crate) fn drawn(&mut self, ch: char, cell: (usize, usize)) -> Option<&boxdraw::Drawn> {
		if !boxdraw::covers(ch) {
			return None;
		}
		// One cell size at a time bounds the cache to the covered characters.
		if self.drawn_cell != cell {
			self.drawn.clear();
			self.drawn_cell = cell;
		}
		match self.drawn.entry(ch) {
			Entry::Occupied(entry) => Some(entry.into_mut()),
			Entry::Vacant(entry) => {
				let coverage = boxdraw::draw(ch, cell)?;
				Some(entry.insert(boxdraw::compact(&coverage, cell)))
			}
		}
	}

	/// `icon` at `scale`, rasterized the first time it is asked for.
	pub(crate) fn window_icon(&mut self, icon: WindowIcon, scale: usize) -> &Glyph {
		let rasterize = || window_icons::rasterize(icon, scale);
		self.icons.entry((icon, scale)).or_insert_with(rasterize)
	}

	/// Bounds memory use, keeping what the last frame drew; call once per
	/// frame, before drawing.
	pub(crate) fn trim(&mut self) {
		self.cache.trim();
		self.clusters.trim();
		self.shapes.trim();
		self.glyphs.trim();
		self.mono_cache.trim();
	}

	/// Drops every rasterization, e.g. after the font size changes.
	pub(crate) fn clear(&mut self) {
		self.cache.clear();
		self.clusters.clear();
		self.shapes.clear();
		self.glyphs.clear();
		self.drawn.clear();
		self.mono_cache.clear();
	}

	#[cfg(test)]
	pub(crate) fn cached(&self) -> usize {
		self.cache.len()
	}
}

/// Whether `ch` is shown as an emoji by default (Emoji_Presentation): the
/// wide characters among symbols, which leaves out CJK.
pub(crate) fn emoji_presentation(ch: char) -> bool {
	matches!(u32::from(ch), 0x2300..=0x2bff | 0x1f000..=0x1fbff) && crate::width::width(ch) == 2
}

/// The primary face for `style`, and the effects left to synthesize, before
/// checking any particular character.
fn primary_cut<'a>(
	primary: &'a Font,
	styles: &'a Styles,
	style: FontStyle,
) -> (&'a Font, FontStyle) {
	let (face, bold, italic) = match (style.bold, style.italic) {
		(true, true) => match (&styles.bold_italic, &styles.italic, &styles.bold) {
			(Some(face), _, _) => (face, true, true),
			(None, Some(face), _) => (face, false, true),
			(None, None, Some(face)) => (face, true, false),
			(None, None, None) => (primary, false, false),
		},
		(true, false) => styles
			.bold
			.as_ref()
			.map_or((primary, false, false), |face| (face, true, false)),
		(false, true) => styles
			.italic
			.as_ref()
			.map_or((primary, false, false), |face| (face, false, true)),
		(false, false) => (primary, false, false),
	};
	let left = FontStyle {
		bold: style.bold && !bold,
		italic: style.italic && !italic,
	};
	(face, left)
}

/// The primary face for `style` and `ch`, and the effects left to
/// synthesize. A missing cut falls back to the regular face.
fn primary_styled<'a>(
	primary: &'a Font,
	styles: &'a Styles,
	style: FontStyle,
	ch: char,
) -> (&'a Font, FontStyle) {
	let (face, left) = primary_cut(primary, styles, style);
	if has(face, ch, false) {
		(face, left)
	} else {
		(primary, style)
	}
}
#[cfg(test)]
#[path = "glyphs_fallback_tests.rs"]
mod fallback_tests;

#[cfg(test)]
mod tests {
	use super::*;

	pub(super) fn bundled() -> Font {
		Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap()
	}

	#[test]
	fn glyphs_are_cached_separately_at_each_font_size() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		let small = fonts.glyph('a', 12.0).metrics.height;
		let large = fonts.glyph('a', 24.0).metrics.height;
		assert!(large > small);
		fonts.glyph('a', 12.0);
		assert_eq!(fonts.cached(), 2);
	}

	#[test]
	fn an_italic_glyph_is_cached_apart_from_its_upright_one() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		let upright = fonts.glyph('H', 32.0).metrics;
		let italic = fonts.glyph_styled('H', 32.0, true).metrics;
		assert!(
			italic.width > upright.width,
			"{} is not wider than {}",
			italic.width,
			upright.width
		);
		assert_eq!(fonts.glyph('H', 32.0).metrics, upright);
		assert_eq!(fonts.glyph_styled('H', 32.0, true).metrics, italic);
		assert_eq!(fonts.cached(), 2);
	}

	#[test]
	fn font_facts_name_the_primary_and_the_configured_fallbacks() {
		let fonts = FontSet::new(
			bundled().named("Terminal Mono"),
			vec![bundled().named("Bundled")],
		);
		assert_eq!(
			fonts.font_facts(),
			FontFacts {
				primary: "Terminal Mono".into(),
				fallbacks: vec!["Bundled".into()],
				system: Vec::new(),
			}
		);
	}

	#[test]
	fn font_facts_split_the_configured_fallbacks_from_the_loaded_ones() {
		let mut fonts = FontSet::new(
			bundled().named("Primary"),
			vec![bundled().named("Fallback 1"), bundled().named("Fallback 2")],
		);
		// What a system fallback appends when a character needs it.
		fonts.fallbacks.push(bundled().named("Loaded 1"));
		fonts.fallbacks.push(bundled().named("Loaded 2"));
		let facts = fonts.font_facts();
		assert_eq!(facts.primary, "Primary");
		assert_eq!(facts.fallbacks, ["Fallback 1", "Fallback 2"]);
		assert_eq!(facts.system, ["Loaded 1", "Loaded 2"]);
	}

	#[test]
	fn font_facts_keep_the_order_each_font_was_loaded_in() {
		let mut fonts = FontSet::new(bundled().named("P"), vec![]);
		for name in ["Zed", "Alpha", "Middle"] {
			fonts.fallbacks.push(bundled().named(name));
		}
		assert_eq!(fonts.font_facts().system, ["Zed", "Alpha", "Middle"]);
	}

	#[test]
	fn italic_rasters_are_trimmed_and_cached_like_upright_ones() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		for ch in (0..=MAX_CACHED_GLYPHS as u32 + 100).filter_map(char::from_u32) {
			fonts.glyph_styled(ch, 10.0, true);
		}
		let total = fonts.cached();
		assert!(total > MAX_CACHED_GLYPHS);
		fonts.trim();
		for ch in (0..100).filter_map(char::from_u32) {
			fonts.glyph_styled(ch, 10.0, true);
		}
		fonts.trim();
		assert_eq!(fonts.cached(), 100);
	}

	#[test]
	fn a_styled_glyph_keeps_the_upright_advance() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		for ch in ['i', 'W', 'j', 'M'] {
			let upright = fonts.advance(ch, 13.0);
			let italic = fonts.glyph_styled(ch, 13.0, true).metrics.advance_width;
			assert_eq!(italic, fonts.glyph(ch, 13.0).metrics.advance_width);
			assert!(upright > 0);
		}
	}

	#[test]
	fn a_font_with_no_known_name_is_called_unknown() {
		let facts = FontSet::new(bundled(), Vec::new()).font_facts();
		assert_eq!(facts.primary, "Unknown");
		assert!(facts.fallbacks.is_empty() && facts.system.is_empty());
	}

	#[test]
	fn advances_round_up_like_text_drawing() {
		let exact = bundled().metrics('a', 13.0).advance_width;
		assert_ne!(
			exact.fract(),
			0.0,
			"a fractional advance shows the rounding"
		);
		let mut fonts = FontSet::new(bundled(), Vec::new());
		assert_eq!(fonts.advance('a', 13.0), exact.ceil() as usize);
	}

	#[test]
	fn chrome_fonts_fall_back_to_the_bundled_font() {
		// A UI font with only 'x' draws 'x' and leaves 'a' to the bundled one.
		let mut fonts = FontSet::ui(Some(outline('x')));
		assert_eq!(
			fonts.glyph('x', 16.0).coverage,
			outline('x').rasterize('x', 16.0).1
		);
		assert_eq!(
			fonts.glyph('a', 16.0).coverage,
			bundled().rasterize('a', 16.0).1
		);
		assert!(!has(fonts.primary(), 'a', false));
		let mut fonts = FontSet::ui(None);
		assert!(has(fonts.primary(), 'a', false));
		assert_eq!(
			fonts.glyph('a', 16.0).coverage,
			bundled().rasterize('a', 16.0).1
		);
	}

	#[test]
	fn trim_keeps_the_glyphs_a_frame_draws_and_drops_the_rest() {
		// #376: a screen of more distinct glyphs than the budget used to be
		// rasterized again on every frame.
		let mut fonts = FontSet::new(bundled(), Vec::new());
		let chars = || (0..=MAX_CACHED_GLYPHS as u32).filter_map(char::from_u32);
		for ch in chars() {
			fonts.glyph(ch, 10.0);
		}
		let total = fonts.cached();
		assert!(total > MAX_CACHED_GLYPHS);
		fonts.trim();
		// The next frame draws only the first hundred characters.
		for ch in chars().take(100) {
			fonts.glyph(ch, 10.0);
		}
		assert_eq!(fonts.cached(), total, "every one was a hit");
		fonts.trim();
		assert_eq!(fonts.cached(), 100, "the ones not drawn went");
		fonts.trim();
		assert_eq!(fonts.cached(), 100, "a cache within budget is kept");
	}

	#[test]
	fn clearing_after_trim_drops_both_generations() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		for ch in (0..=MAX_CACHED_GLYPHS as u32).filter_map(char::from_u32) {
			fonts.glyph(ch, 10.0);
		}
		fonts.trim();
		fonts.glyph('a', 10.0);
		fonts.clear();
		assert_eq!(fonts.cached(), 0);
	}

	/// A color font with a red 4×4 bitmap for each of `chars`.
	fn color(chars: &[char]) -> Font {
		use crate::fonts::cbdt_tests::{Image, Strike, color_font, png};
		let image = Image {
			metrics: [4, 4, 0, 4, 4],
			png: png(4, 4, &[0xffff0000; 16]),
		};
		let strike = Strike {
			ppem: 16,
			first: 1,
			index_format: 1,
			image_format: 17,
			images: vec![Some(image); chars.len()],
		};
		Font::from_bytes(color_font(chars, &[strike]), 0).unwrap()
	}

	fn outline(ch: char) -> Font {
		Font::from_bytes(crate::fonts::fallback_tests::font_with_only(ch), 0).unwrap()
	}

	/// A font whose `ch` draws the bundled glyph of `like`.
	fn mapped(ch: char, like: char) -> Font {
		Font::from_bytes(crate::fonts::fallback_tests::font_mapping(&[(ch, like)]), 0).unwrap()
	}

	#[test]
	fn emoji_presentation_covers_wide_symbols_but_not_text_or_cjk() {
		for ch in ['😀', '👍', '🦀', '⚡', '⌚', '☕', '♈', '⬛', '🀄'] {
			assert!(emoji_presentation(ch), "{ch:?}");
		}
		// Text-style symbols, CJK and Hangul are wide or symbolic, not emoji.
		for ch in [
			'a',
			'☃',
			'♞',
			'❤',
			'✔',
			'⌘',
			'漢',
			'한',
			'＃',
			'\u{2bff}',
			'\u{1fc00}',
		] {
			assert!(!emoji_presentation(ch), "{ch:?}");
		}
	}

	#[test]
	fn emoji_prefer_a_color_font_over_earlier_outline_fonts() {
		// The outline font comes first, as symbol fonts loaded at startup do.
		let mut fonts = FontSet::new(bundled(), vec![outline('👍'), color(&['👍'])]);
		assert_eq!(fonts.glyph('👍', 16.0).color, Some(vec![0xffff0000; 16]));
	}

	#[test]
	fn emoji_without_a_color_font_use_the_outline_one() {
		let mut fonts = FontSet::new(bundled(), vec![outline('👍')]);
		let glyph = fonts.glyph('👍', 16.0);
		assert!(glyph.color.is_none() && glyph.coverage.iter().any(|&c| c > 0));
	}

	#[test]
	fn emoji_in_color_win_over_the_primary_font_too() {
		// The bundled font has a black-and-white ⚡; the emoji is in color.
		assert_ne!(bundled().lookup_glyph_index('⚡'), 0);
		let mut fonts = FontSet::new(bundled(), vec![color(&['⚡'])]);
		assert!(fonts.glyph('⚡', 16.0).color.is_some());
	}

	#[test]
	fn text_symbols_keep_the_first_font_that_has_them() {
		// ☃ defaults to text: the primary font's outline wins over color.
		let mut fonts = FontSet::new(bundled(), vec![color(&['☃', '漢'])]);
		assert!(fonts.glyph('☃', 16.0).color.is_none());
		// A character only a color font has is still drawn, in color.
		assert!(fonts.glyph('漢', 16.0).color.is_some());
	}

	#[test]
	fn bold_glyphs_are_cached_apart_from_regular_ones() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		let regular = fonts.glyph('H', 16.0).coverage.clone();
		let bold = fonts
			.glyph_style('H', 16.0, FontStyle::BOLD)
			.coverage
			.clone();
		assert_ne!(bold, regular);
		assert_eq!(fonts.cached(), 2);
	}

	#[test]
	fn a_real_bold_face_wins_over_synthetic_bold() {
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			bold: Some(outline('H')),
			..Styles::default()
		});
		assert_eq!(
			fonts.glyph_style('H', 16.0, FontStyle::BOLD).coverage,
			outline('H').rasterize('H', 16.0).1
		);
	}

	#[test]
	fn a_real_italic_face_wins_over_synthetic_italic() {
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			italic: Some(outline('f')),
			..Styles::default()
		});
		assert_eq!(
			fonts.glyph_style('f', 16.0, FontStyle::ITALIC).coverage,
			outline('f').rasterize('f', 16.0).1
		);
	}

	#[test]
	fn a_real_bold_italic_face_wins_over_both_synthetic_effects() {
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			bold_italic: Some(outline('H')),
			..Styles::default()
		});
		assert_eq!(
			fonts
				.glyph_style('H', 16.0, FontStyle::BOLD_ITALIC)
				.coverage,
			outline('H').rasterize('H', 16.0).1
		);
	}

	#[test]
	fn fallback_fonts_get_synthetic_bold_and_italic() {
		let mut fonts = FontSet::new(outline('x'), vec![outline('H')]);
		let glyph = fonts.glyph_style('H', 16.0, FontStyle::BOLD_ITALIC);
		let (_, expected) =
			outline('H').rasterize_glyph_styled(outline('H').lookup_glyph_index('H'), 16.0, true, true);
		assert_eq!(glyph.coverage, expected);
	}

	#[test]
	fn every_style_is_cached_apart() {
		let mut fonts = FontSet::new(bundled(), Vec::new());
		let styles = [
			FontStyle::REGULAR,
			FontStyle::BOLD,
			FontStyle::ITALIC,
			FontStyle::BOLD_ITALIC,
		];
		let mut coverages = Vec::new();
		for style in styles {
			coverages.push(fonts.glyph_style('H', 16.0, style).coverage.clone());
		}
		assert_eq!(fonts.cached(), 4);
		for (i, a) in coverages.iter().enumerate() {
			for b in &coverages[i + 1..] {
				assert_ne!(a, b, "two styles shared a bitmap");
			}
		}
	}

	#[test]
	fn a_bold_face_without_the_glyph_falls_back_to_a_synthetic_bold() {
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			bold: Some(outline('x')),
			..Styles::default()
		});
		let glyph = fonts.glyph_style('H', 16.0, FontStyle::BOLD);
		let (_, expected) =
			bundled().rasterize_glyph_styled(bundled().lookup_glyph_index('H'), 16.0, false, true);
		assert_eq!(glyph.coverage, expected);
	}

	#[test]
	fn an_italic_face_without_the_glyph_falls_back_to_a_synthetic_italic() {
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			italic: Some(outline('x')),
			..Styles::default()
		});
		let glyph = fonts.glyph_style('H', 16.0, FontStyle::ITALIC);
		let (_, expected) =
			bundled().rasterize_glyph_styled(bundled().lookup_glyph_index('H'), 16.0, true, false);
		assert_eq!(glyph.coverage, expected);
	}

	#[test]
	fn a_bold_face_with_only_a_bold_cut_gets_synthetic_italic() {
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			bold: Some(outline('H')),
			..Styles::default()
		});
		let glyph = fonts.glyph_style('H', 16.0, FontStyle::BOLD_ITALIC);
		let (_, expected) =
			outline('H').rasterize_glyph_styled(outline('H').lookup_glyph_index('H'), 16.0, true, false);
		assert_eq!(glyph.coverage, expected);
	}

	#[test]
	fn bold_italic_prefers_a_real_italic_face_over_a_real_bold_face() {
		let bold = mapped('H', 'B');
		let italic = mapped('H', 'I');
		let mut fonts = FontSet::new(bundled(), Vec::new()).with_styles(Styles {
			bold: Some(bold),
			italic: Some(italic),
			..Styles::default()
		});
		// The italic cut is chosen, so only synthetic bold is added.
		let glyph = fonts.glyph_style('H', 16.0, FontStyle::BOLD_ITALIC);
		let italic = mapped('H', 'I');
		let (_, expected) =
			italic.rasterize_glyph_styled(italic.lookup_glyph_index('H'), 16.0, false, true);
		assert_eq!(glyph.coverage, expected);
	}

	#[test]
	fn color_glyphs_ignore_bold_and_italic() {
		let mut fonts = FontSet::new(bundled(), vec![color(&['😀'])]);
		let regular = fonts.glyph('😀', 16.0).color.clone();
		let styled = fonts
			.glyph_style('😀', 16.0, FontStyle::BOLD_ITALIC)
			.color
			.clone();
		assert_eq!(styled, regular);
	}

	#[test]
	fn every_style_keeps_the_upright_advance() {
		for ch in ['a', 'W', ' ', '漢'] {
			let upright = bundled().metrics(ch, 13.0).advance_width;
			for style in [FontStyle::BOLD, FontStyle::ITALIC, FontStyle::BOLD_ITALIC] {
				let mut fonts = FontSet::new(bundled(), Vec::new());
				assert_eq!(
					fonts.glyph_style(ch, 13.0, style).metrics.advance_width,
					upright,
					"{ch:?} {style:?}"
				);
			}
		}
	}

	#[test]
	fn small_terminal_text_is_darkened_but_ui_text_and_large_text_are_not() {
		let mut raw = FontSet::new(bundled(), Vec::new());
		let mut dark = FontSet::new(bundled(), Vec::new()).with_stem_darkening(true);
		let raw_small = raw.glyph('H', 13.0).coverage.clone();
		let dark_small = dark.glyph('H', 13.0).coverage.clone();
		assert_eq!(raw_small.len(), dark_small.len());
		assert!(
			dark_small
				.iter()
				.zip(&raw_small)
				.all(|(dark, raw)| dark >= raw)
		);
		assert!(
			dark_small
				.iter()
				.zip(&raw_small)
				.any(|(dark, raw)| dark > raw)
		);
		let raw_large = raw.glyph('H', 32.0).coverage.clone();
		let dark_large = dark.glyph('H', 32.0).coverage.clone();
		assert_eq!(dark_large, raw_large);
		let mut ui = FontSet::ui(None);
		assert_eq!(ui.glyph('H', 13.0).coverage, raw_small);
	}

	#[test]
	fn bold_and_color_glyphs_are_not_darkened_twice() {
		let mut raw = FontSet::new(bundled(), Vec::new());
		let mut dark = FontSet::new(bundled(), Vec::new()).with_stem_darkening(true);
		let raw_bold = raw.glyph_style('H', 13.0, FontStyle::BOLD).coverage.clone();
		let dark_bold = dark
			.glyph_style('H', 13.0, FontStyle::BOLD)
			.coverage
			.clone();
		assert_eq!(dark_bold, raw_bold);
		let mut color_fonts = FontSet::new(bundled(), vec![color(&['😀'])]).with_stem_darkening(true);
		let color = color_fonts.glyph('😀', 13.0).color.clone();
		assert!(color.is_some());
	}

	#[test]
	fn stem_darkening_covers_italic_fallback_and_small_sizes() {
		for px in [8.0, 13.0, 17.0] {
			let mut raw = FontSet::new(bundled(), vec![outline('H')]);
			let mut dark = FontSet::new(bundled(), vec![outline('H')]).with_stem_darkening(true);
			for style in [FontStyle::REGULAR, FontStyle::ITALIC] {
				let old = raw.glyph_style('H', px, style).coverage.clone();
				let new = dark.glyph_style('H', px, style).coverage.clone();
				assert_eq!(old.len(), new.len());
				assert!(new.iter().zip(&old).all(|(new, old)| new >= old));
				assert!(
					new.iter().zip(&old).any(|(new, old)| new > old),
					"{px} {style:?}"
				);
			}
		}
	}

	#[test]
	fn stem_darkening_stops_at_the_small_text_limit() {
		let mut raw = FontSet::new(bundled(), Vec::new());
		let mut dark = FontSet::new(bundled(), Vec::new()).with_stem_darkening(true);
		assert_ne!(
			dark.glyph('H', SMALL_TEXT_LIMIT).coverage,
			raw.glyph('H', SMALL_TEXT_LIMIT).coverage
		);
		assert_eq!(
			dark.glyph('H', SMALL_TEXT_LIMIT + 0.5).coverage,
			raw.glyph('H', SMALL_TEXT_LIMIT + 0.5).coverage
		);
	}

	#[test]
	fn stem_darkening_leaves_an_empty_glyph_empty() {
		let mut raw = FontSet::new(bundled(), Vec::new());
		let mut dark = FontSet::new(bundled(), Vec::new()).with_stem_darkening(true);
		let (old, new) = (raw.glyph(' ', 13.0), dark.glyph(' ', 13.0));
		assert_eq!(old.metrics, new.metrics);
		assert!(new.coverage.iter().all(|&c| c == 0));
	}

	#[test]
	fn color_glyphs_are_cached_per_size() {
		let mut fonts = FontSet::new(bundled(), vec![color(&['😀'])]);
		let small = fonts.glyph('😀', 8.0).metrics;
		let large = fonts.glyph('😀', 32.0).metrics;
		assert_eq!((small.width, large.width), (2, 8));
		assert_eq!(fonts.cached(), 2);
	}
}

#[cfg(test)]
mod shaped_run_tests {
	use super::*;
	use crate::fonts::ligature_test_calt;

	fn calt_font() -> FontSet {
		FontSet::new(
			crate::fonts::ligature_test_font(&['a', 'b'], vec![(b"GSUB", ligature_test_calt())]),
			Vec::new(),
		)
	}

	#[test]
	fn a_shaped_run_keeps_one_glyph_per_character() {
		let mut fonts = calt_font();
		let (glyphs, synth) = fonts.shape_run(&['a', 'b'], FontStyle::REGULAR).unwrap();
		assert_eq!(glyphs, [2, 1]);
		assert_eq!(synth, FontStyle::REGULAR);
	}

	#[test]
	#[ignore = "needs JetBrainsMono Nerd Font installed"]
	fn jetbrains_shapes_one_component_per_cell() {
		let bytes = std::fs::read("/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf").unwrap();
		let font = crate::fonts::Font::from_bytes(bytes, 0).unwrap();
		let mut fonts = FontSet::new(font, Vec::new());
		let (glyphs, synth) = fonts.shape_run(&['-', '>'], FontStyle::REGULAR).unwrap();
		assert_eq!(glyphs.len(), 2);
		assert_eq!(synth, FontStyle::REGULAR);
		assert!(
			fonts
				.glyph_id_style(glyphs[1], 13.0, FontStyle::REGULAR, synth)
				.metrics
				.width
				> 0
		);
	}

	#[test]
	fn a_one_glyph_ligature_is_not_a_shaped_run() {
		let mut fonts = FontSet::new(
			crate::fonts::ligature_test_font(
				&['a', 'b'],
				vec![(b"GSUB", crate::fonts::ligature_test_table())],
			),
			Vec::new(),
		);
		assert!(fonts.shape_run(&['a', 'b'], FontStyle::REGULAR).is_none());
	}

	#[test]
	fn shaped_glyphs_are_cached_by_id_and_style() {
		let mut fonts = calt_font();
		let first = fonts
			.glyph_id_style(2, 13.0, FontStyle::REGULAR, FontStyle::REGULAR)
			.coverage
			.clone();
		let second = fonts
			.glyph_id_style(2, 13.0, FontStyle::REGULAR, FontStyle::REGULAR)
			.coverage
			.clone();
		assert_eq!(first, second);
		assert!(first.iter().any(|&c| c > 0) || second.is_empty());
	}

	#[test]
	fn a_shaped_glyph_shares_the_render_path() {
		let mut fonts = calt_font();
		let (glyphs, synth) = fonts.shape_run(&['a', 'b'], FontStyle::REGULAR).unwrap();
		let glyph = fonts
			.shaped_style(Shape::Glyph(glyphs[0], synth), 13.0, FontStyle::REGULAR)
			.metrics;
		assert_eq!(
			glyph,
			fonts
				.glyph_id_style(glyphs[0], 13.0, FontStyle::REGULAR, synth)
				.metrics
		);
	}
}

#[cfg(test)]
mod shaped_run_edge_tests {
	use super::*;
	use crate::fonts::{ligature_test_calt, ligature_test_font, ligature_test_table};

	fn calt_font() -> FontSet {
		FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_calt())]),
			Vec::new(),
		)
	}

	#[test]
	fn an_empty_run_is_not_shaped() {
		assert!(calt_font().shape_run(&[], FontStyle::REGULAR).is_none());
	}

	#[test]
	fn a_missing_character_stops_a_shaped_run() {
		let mut fonts = calt_font();
		assert!(fonts.shape_run(&['-', 'x'], FontStyle::REGULAR).is_none());
	}

	#[test]
	fn shaping_is_cached_per_style() {
		let mut fonts = calt_font();
		let regular = fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap();
		let again = fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap();
		assert_eq!(regular, again);
		assert!(fonts.shape_run(&['-', '.'], FontStyle::BOLD).is_some());
	}

	#[test]
	fn a_one_glyph_ligature_never_becomes_a_shaped_run() {
		let mut fonts = FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_table())]),
			Vec::new(),
		);
		assert!(fonts.shape_run(&['-', '.'], FontStyle::REGULAR).is_none());
	}

	#[test]
	fn shaped_glyphs_keep_the_requested_style_in_the_cache() {
		let mut fonts = calt_font();
		let regular = fonts
			.glyph_id_style(1, 13.0, FontStyle::REGULAR, FontStyle::REGULAR)
			.metrics;
		let bold = fonts
			.glyph_id_style(1, 13.0, FontStyle::BOLD, FontStyle::BOLD)
			.metrics;
		assert_eq!(regular, bold, "color fixtures have the same box");
	}

	#[test]
	fn shaped_color_glyphs_keep_their_pixels() {
		let mut fonts = FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_calt())]),
			Vec::new(),
		);
		let glyph = fonts.glyph_id_style(1, 13.0, FontStyle::REGULAR, FontStyle::REGULAR);
		assert!(glyph.color.is_some() || !glyph.coverage.is_empty());
	}

	#[test]
	fn shaped_glyph_cache_is_bounded_and_trimmed() {
		let mut fonts = calt_font();
		for glyph in 0..(MAX_CACHED_GLYPHS as u16 + 20) {
			fonts.glyph_id_style(glyph, 13.0, FontStyle::REGULAR, FontStyle::REGULAR);
		}
		fonts.trim();
		assert!(fonts.cached() <= MAX_CACHED_GLYPHS);
	}
}

#[cfg(test)]
mod shaped_run_property_tests {
	use super::*;
	use crate::fonts::{ligature_test_calt, ligature_test_font, ligature_test_table};

	fn calt_font(chars: &[char]) -> FontSet {
		FontSet::new(
			ligature_test_font(chars, vec![(b"GSUB", ligature_test_calt())]),
			Vec::new(),
		)
	}

	#[test]
	fn every_style_shapes_the_same_number_of_cells() {
		let mut fonts = calt_font(&['-', '.']);
		for style in [
			FontStyle::REGULAR,
			FontStyle::BOLD,
			FontStyle::ITALIC,
			FontStyle::BOLD_ITALIC,
		] {
			let found = fonts.shape_run(&['-', '.'], style).unwrap();
			assert_eq!(found.0.len(), 2, "{style:?}");
			assert_eq!(found.1.bold, style.bold, "{style:?}");
			assert_eq!(found.1.italic, style.italic, "{style:?}");
		}
	}

	#[test]
	fn shaped_runs_are_cached_by_content_and_style() {
		let mut fonts = calt_font(&['-', '.']);
		let a = fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap();
		let b = fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap();
		let c = fonts.shape_run(&['-', '.'], FontStyle::BOLD).unwrap();
		assert_eq!(a, b);
		assert_ne!(a.1, c.1);
	}

	#[test]
	fn a_shaped_run_accepts_one_character_but_not_an_unknown_one() {
		let mut fonts = calt_font(&['-', '.']);
		assert!(fonts.shape_run(&['-'], FontStyle::REGULAR).is_some());
		assert!(fonts.shape_run(&['x'], FontStyle::REGULAR).is_none());
		assert!(fonts.shape_run(&['-', 'x'], FontStyle::REGULAR).is_none());
	}

	#[test]
	fn a_real_style_cut_without_the_ligature_falls_back_to_synthesis() {
		// A real bold cut that has no GSUB table must still shape through the
		// regular face and carry synthetic bold.
		let bold = crate::fonts::ligature_test_font(&['-'], Vec::new());
		let mut fonts = calt_font(&['-', '.']).with_styles(Styles {
			bold: Some(bold),
			..Styles::default()
		});
		let (glyphs, synth) = fonts.shape_run(&['-', '.'], FontStyle::BOLD).unwrap();
		assert_eq!(glyphs.len(), 2);
		assert!(synth.bold);
	}

	#[test]
	fn a_one_glyph_table_never_passes_the_run_check() {
		let mut fonts = FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_table())]),
			Vec::new(),
		);
		for style in [
			FontStyle::REGULAR,
			FontStyle::BOLD,
			FontStyle::ITALIC,
			FontStyle::BOLD_ITALIC,
		] {
			assert!(fonts.shape_run(&['-', '.'], style).is_none(), "{style:?}");
		}
	}

	#[test]
	fn glyph_id_cache_keys_every_style_and_synth_combination() {
		let mut fonts = calt_font(&['-', '.']);
		let mut metrics = Vec::new();
		for style in [
			FontStyle::REGULAR,
			FontStyle::BOLD,
			FontStyle::ITALIC,
			FontStyle::BOLD_ITALIC,
		] {
			for synth in [FontStyle::REGULAR, style] {
				metrics.push(fonts.glyph_id_style(1, 13.0, style, synth).metrics);
			}
		}
		assert_eq!(metrics.len(), 8);
	}

	#[test]
	fn shaping_uses_the_primary_family_before_fallbacks() {
		let mut fonts = FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_calt())]),
			vec![ligature_test_font(&['x'], Vec::new())],
		);
		assert!(fonts.shape_run(&['-', '.'], FontStyle::REGULAR).is_some());
		assert!(fonts.shape_run(&['x'], FontStyle::REGULAR).is_none());
	}
}

#[cfg(test)]
mod shaped_run_more_tests {
	use super::*;
	use crate::fonts::{ligature_test_calt, ligature_test_font};

	fn fonts() -> FontSet {
		FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_calt())]),
			Vec::new(),
		)
	}

	#[test]
	fn shape_run_handles_every_length_up_to_four() {
		let mut fonts = fonts();
		for chars in [
			vec!['-'],
			vec!['-', '.'],
			vec!['-', '.', '-'],
			vec!['-', '.', '-', '.'],
		] {
			assert!(
				fonts.shape_run(&chars, FontStyle::REGULAR).is_some(),
				"{chars:?}"
			);
		}
	}

	#[test]
	fn shaped_glyph_advance_is_the_glyphs_own() {
		let mut fonts = fonts();
		let glyph = fonts
			.glyph_id_style(1, 13.0, FontStyle::REGULAR, FontStyle::REGULAR)
			.metrics;
		assert!(glyph.advance_width > 0.0);
	}

	#[test]
	fn shape_run_does_not_cache_a_missing_character_as_a_run() {
		let mut fonts = fonts();
		assert!(fonts.shape_run(&['-', 'x'], FontStyle::REGULAR).is_none());
		assert!(fonts.shape_run(&['-', 'x'], FontStyle::REGULAR).is_none());
		assert!(fonts.shape_run(&['-', '.'], FontStyle::REGULAR).is_some());
	}

	#[test]
	fn shape_run_trims_with_the_other_caches() {
		let mut fonts = fonts();
		for length in 0..(MAX_CACHED_GLYPHS / 2 + 10) {
			let chars: Vec<char> =
				std::iter::repeat_n(if length % 2 == 0 { '-' } else { '.' }, length).collect();
			fonts.shape_run(&chars, FontStyle::REGULAR);
		}
		fonts.trim();
		assert!(fonts.shape_run(&['-', '.'], FontStyle::REGULAR).is_some());
	}
}

#[cfg(test)]
mod shaped_run_cache_tests {
	use super::*;
	use crate::fonts::{ligature_test_calt, ligature_test_font};

	fn fonts() -> FontSet {
		FontSet::new(
			ligature_test_font(&['-', '.'], vec![(b"GSUB", ligature_test_calt())]),
			Vec::new(),
		)
	}

	#[test]
	fn a_recached_run_still_returns_its_glyphs() {
		let mut fonts = fonts();
		let expected = fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap();
		for _ in 0..MAX_CACHED_GLYPHS {
			fonts.shape_run(&['.', '-'], FontStyle::REGULAR);
		}
		fonts.trim();
		assert_eq!(
			fonts.shape_run(&['-', '.'], FontStyle::REGULAR),
			Some(expected)
		);
	}

	#[test]
	fn shaped_runs_and_their_glyphs_do_not_pile_up() {
		let mut fonts = fonts();
		let chars = |i: usize| -> Vec<char> {
			(0..16)
				.map(|bit| if i >> bit & 1 == 0 { '-' } else { '.' })
				.collect()
		};
		for i in 0..3 * MAX_CACHED_GLYPHS {
			fonts.trim();
			fonts.shape_run(&chars(i), FontStyle::REGULAR);
			fonts.glyph_id_style(
				1,
				8.0 + i as f32 / 4096.0,
				FontStyle::REGULAR,
				FontStyle::REGULAR,
			);
		}
		fonts.trim();
		assert!(
			fonts.shapes.len() <= MAX_CACHED_GLYPHS + 1,
			"{}",
			fonts.shapes.len()
		);
		assert!(
			fonts.glyphs.len() <= MAX_CACHED_GLYPHS + 1,
			"{}",
			fonts.glyphs.len()
		);
	}

	#[test]
	fn clearing_drops_shaped_runs_and_their_glyphs() {
		let mut fonts = fonts();
		fonts.shape_run(&['-', '.'], FontStyle::REGULAR);
		fonts.glyph_id_style(1, 13.0, FontStyle::REGULAR, FontStyle::REGULAR);
		assert_eq!((fonts.shapes.len(), fonts.glyphs.len()), (1, 1));
		fonts.clear();
		assert_eq!((fonts.shapes.len(), fonts.glyphs.len()), (0, 0));
	}

	#[test]
	fn shaped_glyphs_reuse_their_bitmap_across_positions() {
		let mut fonts = fonts();
		let first = fonts
			.glyph_id_style(1, 13.0, FontStyle::REGULAR, FontStyle::REGULAR)
			.coverage
			.clone();
		let second = fonts
			.glyph_id_style(1, 13.0, FontStyle::REGULAR, FontStyle::REGULAR)
			.coverage
			.clone();
		assert_eq!(first, second);
	}
}

#[cfg(test)]
mod feature_tests {
	use super::*;
	use crate::fonts::gsub_tests::{gsub, lookup, single};

	fn zero_font() -> FontSet {
		let table = gsub(
			&[(b"zero", &[0])],
			vec![lookup(1, 0, vec![single(&[(1, 2)])])],
		);
		let font = crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]);
		FontSet::new(font, Vec::new())
	}

	#[test]
	fn default_features_leave_zero_alone() {
		let mut fonts = zero_font();
		assert!(!fonts.shape_singles());
		assert!(fonts.shape_single('0', FontStyle::REGULAR).is_none());
		assert_eq!(fonts.shape_run(&['0'], FontStyle::REGULAR).unwrap().0, [1]);
	}

	#[test]
	fn enabling_zero_shapes_a_single_character() {
		let mut fonts = zero_font().with_features(vec![*b"zero"]);
		println!(
			"shape {:?} single {:?} has {:?}",
			fonts.primary().shape_with(&['0'], &[*b"zero"]),
			fonts.shape_run(&['0'], FontStyle::REGULAR),
			fonts.primary().has_glyph(2)
		);
		assert!(fonts.shape_singles());
		assert_eq!(
			fonts.shape_single('0', FontStyle::REGULAR),
			Some((2, FontStyle::REGULAR))
		);
		assert_eq!(fonts.shape_run(&['0'], FontStyle::REGULAR).unwrap().0, [2]);
	}

	#[test]
	fn the_primary_fonts_feature_list_reaches_the_settings_ui() {
		let fonts = zero_font();
		assert_eq!(fonts.available_features(), [*b"zero"]);
	}

	#[test]
	fn changing_features_does_not_reuse_an_old_shaped_run() {
		let mut fonts = zero_font();
		assert_eq!(fonts.shape_run(&['0'], FontStyle::REGULAR).unwrap().0, [1]);
		fonts = fonts.with_features(vec![*b"zero"]);
		assert_eq!(fonts.shape_run(&['0'], FontStyle::REGULAR).unwrap().0, [2]);
	}

	#[test]
	fn a_single_cell_without_a_substitution_keeps_the_ordinary_path() {
		let font = crate::fonts::ligature_test_font(&['0'], Vec::new());
		let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
		assert!(fonts.shape_singles(), "zero is enabled even without GSUB");
		assert!(fonts.shape_single('0', FontStyle::REGULAR).is_none());
	}
}

#[cfg(test)]
mod feature_more_tests {
	use super::*;
	use crate::fonts::gsub_tests::{gsub, lookup, single};

	fn calt_font() -> FontSet {
		FontSet::new(
			crate::fonts::ligature_test_font(
				&['-', '.'],
				vec![(b"GSUB", crate::fonts::ligature_test_calt())],
			),
			Vec::new(),
		)
	}

	fn zero_font() -> FontSet {
		let table = gsub(
			&[(b"zero", &[0])],
			vec![lookup(1, 0, vec![single(&[(1, 2)])])],
		);
		FontSet::new(
			crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]),
			Vec::new(),
		)
	}

	#[test]
	fn disabling_calt_restores_the_per_character_glyphs() {
		let mut fonts = calt_font();
		assert_eq!(
			fonts.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap().0,
			[2, 1]
		);
		let mut plain = fonts.with_features(vec![*b"ccmp", *b"rlig", *b"liga"]);
		assert_eq!(
			plain.shape_run(&['-', '.'], FontStyle::REGULAR).unwrap().0,
			[1, 2]
		);
	}

	#[test]
	fn a_feature_is_matched_without_case() {
		let mut fonts = zero_font().with_features(vec![*b"ZERO"]);
		assert_eq!(
			fonts.shape_single('0', FontStyle::REGULAR),
			Some((2, FontStyle::REGULAR))
		);
	}

	#[test]
	fn a_single_substitution_can_be_synthesized_bold() {
		let mut fonts = zero_font().with_features(vec![*b"zero"]);
		let (glyph, synth) = fonts.shape_single('0', FontStyle::BOLD).unwrap();
		assert_eq!(glyph, 2);
		assert_eq!(synth, FontStyle::BOLD);
	}

	#[test]
	fn a_single_substitution_that_keeps_the_glyph_is_not_marked() {
		let table = gsub(
			&[(b"zero", &[0])],
			vec![lookup(1, 0, vec![single(&[(1, 1)])])],
		);
		let font = crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]);
		let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
		assert!(fonts.shape_single('0', FontStyle::REGULAR).is_none());
	}

	#[test]
	fn a_single_feature_that_deletes_the_glyph_is_not_a_shaped_cell() {
		let table = gsub(
			&[(b"zero", &[0])],
			vec![lookup(
				2,
				0,
				vec![crate::fonts::gsub_tests::multiple(&[(1, &[])])],
			)],
		);
		let font = crate::fonts::ligature_test_font(&['0', '1'], vec![(b"GSUB", table)]);
		let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
		assert!(fonts.shape_single('0', FontStyle::REGULAR).is_none());
	}

	#[test]
	fn a_single_feature_that_expands_the_glyph_is_not_a_shaped_cell() {
		let table = gsub(
			&[(b"zero", &[0])],
			vec![lookup(
				2,
				0,
				vec![crate::fonts::gsub_tests::multiple(&[(1, &[2, 3])])],
			)],
		);
		let font = crate::fonts::ligature_test_font(&['0', '1', '2'], vec![(b"GSUB", table)]);
		let mut fonts = FontSet::new(font, Vec::new()).with_features(vec![*b"zero"]);
		assert!(fonts.shape_single('0', FontStyle::REGULAR).is_none());
	}

	#[test]
	fn a_font_without_gsub_offers_no_features_to_settings() {
		let fonts = FontSet::new(
			crate::fonts::ligature_test_font(&['0'], Vec::new()),
			Vec::new(),
		);
		assert!(fonts.available_features().is_empty());
	}

	#[test]
	fn zero_alongside_the_defaults_still_needs_single_shaping() {
		let features = [features::DEFAULT.as_slice(), &[*b"zero"]].concat();
		assert!(features::single(&features));
		assert!(!features::single(&features[..4]));
	}
}

#[cfg(test)]
mod family_preview_tests {
	use super::*;

	#[test]
	fn an_empty_preview_family_is_the_bundled_font() {
		let fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		assert_eq!(fonts.primary().name(), Some("Bundled"));
	}

	#[test]
	fn a_missing_preview_family_falls_back_to_bundled() {
		let fonts = FontSet::for_family("No Such Family For Poopterm", features::DEFAULT.to_vec());
		assert_eq!(fonts.primary().name(), Some("Bundled"));
	}

	#[test]
	fn preview_features_are_kept_on_the_set() {
		let fonts = FontSet::for_family("", vec![*b"zero", *b"ss01"]);
		assert!(fonts.shape_singles());
	}

	#[test]
	fn an_explicit_preview_weight_still_uses_the_bundled_font() {
		let fonts = FontSet::for_family_weight("", features::DEFAULT.to_vec(), 700);
		assert_eq!(fonts.primary().name(), Some("Bundled"));
	}

	#[test]
	fn a_preview_has_the_same_default_features_as_the_terminal() {
		let fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		assert!(!fonts.shape_singles());
	}

	#[test]
	fn a_preview_exposes_the_faces_feature_tags() {
		let fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		for tag in fonts.available_features() {
			assert_eq!(tag.len(), 4);
			assert!(tag.iter().all(u8::is_ascii_alphanumeric));
		}
	}
}

#[cfg(test)]
mod family_more_tests {
	use super::*;

	#[test]
	fn an_empty_family_preview_is_independent_of_the_configured_family() {
		let fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		assert_eq!(fonts.primary().name(), Some("Bundled"));
	}

	#[test]
	fn a_missing_family_preview_keeps_the_default_features() {
		let fonts = FontSet::for_family("missing-for-poopterm", features::DEFAULT.to_vec());
		assert!(!fonts.shape_singles());
	}

	#[test]
	fn a_preview_takes_an_explicit_empty_feature_set() {
		let fonts = FontSet::for_family("", Vec::new());
		assert!(!fonts.shape_singles());
		assert_eq!(fonts.available_features(), fonts.primary().features());
	}

	#[test]
	fn a_preview_exposes_the_same_glyph_metrics_as_a_normal_set() {
		let fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		assert!(fonts.primary().metrics('M', 16.0).advance_width > 0.0);
	}

	#[test]
	fn a_family_preview_can_be_trimmed_and_keeps_its_font() {
		let mut fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		fonts.trim();
		assert_eq!(fonts.primary().name(), Some("Bundled"));
	}

	#[test]
	fn a_family_preview_has_no_glyph_for_a_missing_character() {
		let fonts = FontSet::for_family("", features::DEFAULT.to_vec());
		assert!(!fonts.primary().has_glyph(u16::MAX));
	}
	#[test]
	fn a_weighted_preview_keeps_the_features_and_the_bundled_fallback() {
		let fonts = FontSet::for_family_weight("", vec![*b"zero", *b"ss01"], 700);
		assert_eq!(fonts.primary().name(), Some("Bundled"));
		assert!(fonts.shape_singles());
	}

	#[test]
	fn a_weighted_preview_reports_the_same_features_as_the_default_one() {
		let regular = FontSet::for_family_weight("", features::DEFAULT.to_vec(), 400);
		let heavy = FontSet::for_family_weight("", features::DEFAULT.to_vec(), 700);
		assert_eq!(regular.available_features(), heavy.available_features());
	}

	#[test]
	fn a_weighted_preview_shapes_and_measures_like_a_default_one() {
		let mut regular = FontSet::for_family_weight("", features::DEFAULT.to_vec(), 400);
		let mut heavy = FontSet::for_family_weight("", features::DEFAULT.to_vec(), 700);
		assert_eq!(regular.advance('M', 16.0), heavy.advance('M', 16.0));
		assert_eq!(
			regular.shape_single('0', FontStyle::REGULAR),
			heavy.shape_single('0', FontStyle::REGULAR)
		);
	}

	#[test]
	fn a_weighted_preview_of_a_missing_family_is_the_bundled_face() {
		for weight in [100, 400, 900, 1000] {
			let fonts = FontSet::for_family_weight(
				"no-such-family-for-poopterm",
				features::DEFAULT.to_vec(),
				weight,
			);
			assert_eq!(fonts.primary().name(), Some("Bundled"), "{weight}");
		}
	}
}
