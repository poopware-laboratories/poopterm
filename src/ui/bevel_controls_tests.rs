//! Tests of the bevelled Settings switches and segmented controls' colors:
//! what each part is lit as, and that knobs, labels and glossy faces read
//! in every built-in theme.
use super::{
	bevel::{dark, gloss, gloss_base, ink_on, raised, sunken},
	bevel_controls::{Face, Palette, segmented, switch, well},
	bevel_theme_tests::themes,
	contrast::{TEXT, UI, ratio},
};
use crate::{render::blend::blend, render::header::edge_of, theme::Theme};

const DARK: Palette = Palette {
	background: 0x101010,
	border: 0x808080,
	accent: 0x3060ff,
	fg: 0xeeeeee,
};

const LIGHT: Palette = Palette {
	background: 0xf4f4f6,
	border: 0xc0c0c8,
	accent: 0x3060ff,
	fg: 0x101010,
};

/// The Settings window's colors in `theme`, as `App::button_style` and the
/// pen pick them.
fn palette(theme: &Theme) -> Palette {
	Palette {
		background: theme.bg,
		border: theme.border,
		accent: theme.palette[4],
		fg: theme.fg,
	}
}

/// The colors a face shows from its top to its bottom, at a switch's height
/// at 1x and 2x for glossy ones.
fn shades(face: Face) -> Vec<u32> {
	match face {
		Face::Sunken(well) => vec![well.top, well.bottom],
		Face::Glossy { base, .. } => [18, 36]
			.into_iter()
			.flat_map(|rows| (0..rows).map(move |row| gloss(base, row, rows)))
			.collect(),
	}
}

#[test]
fn the_well_is_the_quiet_shade_between_page_and_border() {
	assert_eq!(well(DARK), blend(DARK.background, DARK.border, 70));
	assert_eq!(well(LIGHT), blend(LIGHT.background, LIGHT.border, 70));
}

#[test]
fn an_off_switch_sinks_its_track_into_the_page() {
	for colors in [DARK, LIGHT] {
		let drawn = switch(colors, false);
		let expected = sunken(well(colors), dark(colors.background));
		assert_eq!(drawn.track, Face::Sunken(expected));
	}
}

#[test]
fn an_on_switch_glosses_its_track_in_the_accent() {
	for colors in [DARK, LIGHT] {
		let base = gloss_base(colors.background, colors.accent);
		let edge = edge_of(base);
		assert_eq!(switch(colors, true).track, Face::Glossy { base, edge });
	}
}

#[test]
fn the_knob_is_a_raised_white_face_in_either_state() {
	for colors in [DARK, LIGHT] {
		let lit = raised(0xffffff, dark(colors.background));
		for on in [false, true] {
			let knob = switch(colors, on).knob;
			assert_eq!(
				(knob.top, knob.bottom, knob.light, knob.shade),
				(lit.top, lit.bottom, lit.light, lit.shade),
				"on {on}"
			);
		}
	}
}

#[test]
fn a_knob_whose_face_already_stands_out_keeps_its_own_edge() {
	// White on a dark well reads by itself; only a pale well needs an outline.
	let lit = raised(0xffffff, true);
	assert_eq!(switch(DARK, false).knob.edge, lit.edge);
	assert_eq!(switch(DARK, true).knob.edge, lit.edge);
}

#[test]
fn a_knob_on_a_pale_well_gets_an_outline_dark_enough_to_see() {
	let drawn = switch(LIGHT, false);
	let Face::Sunken(well) = drawn.track else {
		panic!("off is sunken");
	};
	assert_ne!(drawn.knob.edge, raised(0xffffff, false).edge);
	for shade in [well.top, well.bottom] {
		assert!(ratio(drawn.knob.edge, shade) >= UI);
	}
}

#[test]
fn the_knob_stands_out_from_its_track_in_every_theme_and_state() {
	for theme in themes() {
		for on in [false, true] {
			let drawn = switch(palette(&theme), on);
			for shade in shades(drawn.track) {
				let face = ratio(drawn.knob.top, shade).min(ratio(drawn.knob.bottom, shade));
				let seen = face.max(ratio(drawn.knob.edge, shade));
				assert!(seen >= UI, "{:?} on {on}: {seen:.2}", theme.kind);
			}
		}
	}
}

#[test]
fn a_segmented_control_sinks_its_track_and_glosses_the_chosen_segment() {
	for colors in [DARK, LIGHT] {
		let drawn = segmented(colors);
		assert_eq!(drawn.track, sunken(well(colors), dark(colors.background)));
		let base = gloss_base(colors.background, colors.accent);
		assert_eq!(drawn.chosen, (base, edge_of(base)));
		assert_eq!(drawn.chosen_ink, ink_on(base));
	}
}

#[test]
fn the_chosen_segment_reads_white_from_sheen_to_base_in_every_theme() {
	for theme in themes() {
		let drawn = segmented(palette(&theme));
		let (base, _) = drawn.chosen;
		assert_eq!(drawn.chosen_ink, 0xffffff, "{:?}", theme.kind);
		assert!(ratio(drawn.chosen_ink, base) >= TEXT, "{:?}", theme.kind);
		// Row by row at a segment's height at 1x and 2x.
		for rows in [24, 48] {
			let contrast = (0..rows)
				.map(|row| ratio(drawn.chosen_ink, gloss(base, row, rows)))
				.fold(f64::INFINITY, f64::min);
			assert!(contrast >= UI, "{:?} {rows}: {contrast:.2}", theme.kind);
		}
	}
}

#[test]
fn the_other_labels_read_down_the_sunken_track_in_every_theme() {
	for theme in themes() {
		let drawn = segmented(palette(&theme));
		let contrast = (0..=8)
			.map(|step| blend(drawn.track.top, drawn.track.bottom, step * 255 / 8))
			.map(|shade| ratio(drawn.ink, shade))
			.fold(f64::INFINITY, f64::min);
		assert!(contrast >= TEXT, "{:?}: {contrast:.2}", theme.kind);
	}
}

#[test]
fn the_other_labels_stay_quieter_than_the_text_where_they_can() {
	for colors in [DARK, LIGHT] {
		let drawn = segmented(colors);
		let muted = blend(colors.fg, colors.background, 70);
		// Toward the text from the flat look's muted shade, never past it.
		let onto_text = (0..=255).map(|a| blend(muted, colors.fg, a));
		assert!(
			onto_text.clone().any(|color| color == drawn.ink),
			"{:06x}",
			drawn.ink
		);
		assert_ne!(drawn.ink, colors.fg, "room to stay quiet");
	}
}

#[test]
fn a_theme_whose_muted_text_fails_on_the_track_falls_back_toward_full_text() {
	// Text barely darker than its page: the muted shade cannot read.
	let faint = Palette {
		background: 0x606060,
		border: 0x707070,
		accent: 0x3060ff,
		fg: 0x000000,
	};
	let drawn = segmented(faint);
	let muted = blend(faint.fg, faint.background, 70);
	assert_ne!(drawn.ink, muted);
	assert!(ratio(drawn.ink, drawn.track.top) >= ratio(muted, drawn.track.top));
}
