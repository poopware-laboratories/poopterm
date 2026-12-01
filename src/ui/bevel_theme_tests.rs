//! Tests that text stays readable on every lit surface of the bevelled
//! chrome in every built-in theme: from the top to the bottom of each
//! gradient, the same contrast the flat chrome keeps on its flat fills.
use super::{
	bevel::{bar_light, dark, gloss, gloss_base, ink_on, raised, sunken},
	contrast::{TEXT, UI, ratio},
	header::{TabPalette, header_colors},
};
use crate::{
	render::{blend::blend, popover::field_face},
	theme::{Theme, ThemeKind},
};

/// Every built-in theme.
pub(super) fn themes() -> Vec<Theme> {
	let mut kinds = vec![ThemeKind::MacOsDark];
	while kinds.last().unwrap().next() != ThemeKind::MacOsDark {
		kinds.push(kinds.last().unwrap().next());
	}
	kinds.into_iter().map(Theme::from_kind).collect()
}

/// The lowest contrast `text` has across a gradient from `top` to
/// `bottom`, ends included.
fn worst(text: u32, (top, bottom): (u32, u32)) -> f64 {
	(0..=8)
		.map(|step| ratio(text, blend(top, bottom, step * 255 / 8)))
		.fold(f64::INFINITY, f64::min)
}

#[test]
fn hovered_tab_titles_read_on_their_raised_face_in_every_theme() {
	for theme in themes() {
		let colors = header_colors(&theme);
		let face = raised(colors.hover, dark(colors.bar));
		let contrast = worst(theme.fg, (face.top, face.bottom));
		assert!(contrast >= TEXT, "{:?}: {contrast:.2}", theme.kind);
	}
}

#[test]
fn status_bar_text_reads_down_the_whole_lit_bar_in_every_theme() {
	for theme in themes() {
		let palette = TabPalette::new(&theme);
		let light = bar_light(palette.colors.bar, dark(palette.colors.bar));
		for (what, text) in [("text", theme.fg), ("muted text", palette.dim)] {
			let contrast = worst(text, (light.top, light.bottom));
			assert!(contrast >= TEXT, "{:?} {what}: {contrast:.2}", theme.kind);
		}
	}
}

#[test]
fn popover_rows_read_on_the_raised_panel_in_every_theme() {
	for theme in themes() {
		let colors = header_colors(&theme);
		let panel = raised(colors.bar, dark(colors.bar));
		let contrast = worst(theme.fg, (panel.top, panel.bottom));
		assert!(contrast >= TEXT, "{:?}: {contrast:.2}", theme.kind);
	}
}

#[test]
fn typed_text_reads_in_the_sunken_field_in_every_theme() {
	for theme in themes() {
		let colors = header_colors(&theme);
		let well = sunken(field_face(colors.bar), dark(colors.bar));
		let contrast = worst(theme.fg, (well.top, well.bottom));
		assert!(contrast >= TEXT, "{:?}: {contrast:.2}", theme.kind);
	}
}

#[test]
fn placeholders_and_counts_stay_visible_in_the_sunken_field() {
	// Dim text is a hint, held to the contrast of UI shapes.
	for theme in themes() {
		let palette = TabPalette::new(&theme);
		let well = sunken(field_face(palette.colors.bar), dark(palette.colors.bar));
		let contrast = worst(palette.dim, (well.top, well.bottom));
		assert!(contrast >= UI, "{:?}: {contrast:.2}", theme.kind);
	}
}

#[test]
fn a_raised_tab_stands_out_from_the_bar_it_rises_from() {
	// Without a visible edge a raised tab would melt into the bar. On pure
	// black nothing is darker than the bar, so the light line carries it.
	for theme in themes() {
		let colors = header_colors(&theme);
		let face = raised(colors.hover, dark(colors.bar));
		let light = bar_light(colors.bar, dark(colors.bar));
		let seen = |line: u32| ratio(line, light.top).min(ratio(line, light.bottom));
		let contrast = seen(face.edge).max(seen(face.light));
		assert!(contrast >= 1.2, "{:?}: {contrast:.2}", theme.kind);
	}
}

#[test]
fn the_active_tab_gloss_reads_white_from_sheen_to_base_in_every_theme() {
	for theme in themes() {
		let colors = header_colors(&theme);
		let base = gloss_base(colors.bar, colors.accent);
		let ink = ink_on(base);
		assert_eq!(
			ink, 0xffffff,
			"{:?}: the gloss is deep enough for white",
			theme.kind
		);
		// Across the whole face, row by row, at a tab's height at 1x and 2x.
		for rows in [25, 50] {
			let contrast = (0..rows)
				.map(|row| ratio(ink, gloss(base, row, rows)))
				.fold(f64::INFINITY, f64::min);
			assert!(
				contrast >= UI,
				"{:?} {rows} rows: {contrast:.2}",
				theme.kind
			);
		}
	}
}

#[test]
fn a_tinted_tab_glosses_readably_in_every_theme() {
	// Programs pick any tint; the gloss deepens it until white reads.
	for theme in themes() {
		let colors = header_colors(&theme);
		for tint in [0xffff00, 0x00ffff, 0xffffff, 0x20a060, 0x000000] {
			let base = gloss_base(colors.bar, blend(colors.bar, tint, 150));
			let contrast = ratio(ink_on(base), base);
			assert!(
				contrast >= TEXT,
				"{:?} {tint:06x}: {contrast:.2}",
				theme.kind
			);
		}
	}
}

#[test]
fn settings_labels_read_on_raised_buttons_in_every_theme() {
	for theme in themes() {
		let face = blend(theme.bg, theme.border, 38);
		let lit = raised(face, dark(theme.bg));
		let contrast = worst(theme.fg, (lit.top, lit.bottom));
		assert!(contrast >= TEXT, "{:?}: {contrast:.2}", theme.kind);
	}
}
