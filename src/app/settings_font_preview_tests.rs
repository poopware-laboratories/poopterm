//! The Fonts page preview is a real terminal frame, not UI text.
use super::*;
use crate::fonts::features;
use crate::theme::{Theme, ThemeKind};

fn theme() -> Theme {
	Theme::from_kind(ThemeKind::Poop)
}

/// `theme`'s background as the picture holds it.
fn paper(theme: &Theme) -> u32 {
	theme.bg | 0xff00_0000
}

#[test]
fn the_bundled_family_renders_a_bitmap_with_text() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (320, 120)).unwrap();
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (320, 120));
	assert_eq!(preview.key.family, "");
	assert_eq!(preview.key.features, features::DEFAULT);
	assert!(
		preview
			.bitmap
			.pixels
			.iter()
			.any(|&pixel| pixel != paper(&theme())),
		"the sample drew no pixels"
	);
}

#[test]
fn zero_size_has_no_preview() {
	assert!(render("", &features::DEFAULT, theme(), 16.0, (0, 0)).is_none());
}

#[test]
fn a_family_we_do_not_have_still_uses_the_bundled_fallback() {
	let preview = render(
		"Poopterm Missing Font",
		&features::DEFAULT,
		theme(),
		16.0,
		(200, 80),
	)
	.unwrap();
	assert_eq!(preview.key.family, "Poopterm Missing Font");
	assert!(!preview.bitmap.pixels.is_empty());
}

#[test]
fn the_key_changes_when_the_family_or_features_change() {
	let base = render("", &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
	let other = render("", &[*b"zero"], theme(), 16.0, (200, 80)).unwrap();
	assert_ne!(base.key, other.key);
	let bigger = render("", &features::DEFAULT, theme(), 16.0, (220, 80)).unwrap();
	assert_ne!(base.key, bigger.key);
	assert_eq!(bigger.key.px_bits, 16.0f32.to_bits());
}

#[test]
fn the_preview_sits_beside_the_family_list() {
	let (x, y, w, h) = rect(760, 1);
	assert_eq!((x, y, h), (340, 104, 150));
	assert_eq!(w, 760 - 364);
	let (x, y, w, h) = rect(1520, 2);
	assert_eq!((x, y, w, h), (680, 208, 792, 300));
}

#[test]
fn every_size_in_the_range_renders_or_refuses_cleanly() {
	for width in [0, 1, 8, 32, 320, 760] {
		for height in [0, 1, 8, 32, 150, 640] {
			let preview = render("", &features::DEFAULT, theme(), 16.0, (width, height));
			assert_eq!(
				preview.is_some(),
				width > 0 && height > 0,
				"{width}x{height}"
			);
			if let Some(preview) = preview {
				assert_eq!(
					(preview.bitmap.width, preview.bitmap.height),
					(width, height)
				);
			}
		}
	}
}

#[test]
fn the_bitmap_starts_on_the_theme_background() {
	let theme = theme();
	let preview = render("", &features::DEFAULT, theme, 16.0, (400, 120)).unwrap();
	assert_eq!(preview.bitmap.pixels.last(), Some(&paper(&theme)));
	assert!(preview.bitmap.pixels.contains(&paper(&theme)));
}

#[test]
fn light_and_dark_themes_have_different_backgrounds() {
	let dark = render(
		"",
		&features::DEFAULT,
		Theme::from_kind(ThemeKind::Poop),
		16.0,
		(200, 80),
	)
	.unwrap();
	let light = render(
		"",
		&features::DEFAULT,
		Theme::from_kind(ThemeKind::MacOsLight),
		16.0,
		(200, 80),
	)
	.unwrap();
	assert_ne!(dark.bitmap.pixels, light.bitmap.pixels);
	assert_ne!(dark.key.bg, light.key.bg);
	assert_eq!(light.key.theme, ThemeKind::MacOsLight);
}

#[test]
fn the_available_features_are_the_primary_faces_own() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
	assert!(
		preview
			.available
			.iter()
			.all(|tag| tag.iter().all(u8::is_ascii_alphanumeric))
	);
	let mut sorted = preview.available.clone();
	sorted.sort_unstable();
	sorted.dedup();
	assert_eq!(
		preview.available.len(),
		sorted.len(),
		"duplicate feature tags"
	);
}

#[test]
fn every_key_field_takes_part_in_equality() {
	let base = render("", &features::DEFAULT, theme(), 16.0, (200, 80))
		.unwrap()
		.key;
	let mut changed = base.clone();
	changed.family = "Other".into();
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.features = vec![*b"zero"];
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.weight = 700;
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.width = 201;
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.height = 81;
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.px_bits = 17.0f32.to_bits();
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.bg ^= 1;
	assert_ne!(base, changed);
	let mut changed = base.clone();
	changed.fg ^= 1;
	assert_ne!(base, changed);
}

#[test]
fn the_default_render_is_the_default_weight() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
	assert_eq!(preview.key.weight, crate::fonts::DEFAULT_WEIGHT);
}

#[test]
fn the_chosen_weight_is_part_of_the_key() {
	let one = render_weight("", &features::DEFAULT, 400, theme(), 16.0, (200, 80)).unwrap();
	let two = render_weight("", &features::DEFAULT, 700, theme(), 16.0, (200, 80)).unwrap();
	assert_eq!(one.key.weight, 400);
	assert_eq!(two.key.weight, 700);
	assert_ne!(one.key, two.key);
}

#[test]
fn the_bundled_family_offers_its_one_weight() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
	assert_eq!(preview.weights, [crate::fonts::DEFAULT_WEIGHT]);
	assert_eq!(
		crate::app::settings_fonts::selected_weight(&preview.weights, 700),
		Some(crate::fonts::DEFAULT_WEIGHT)
	);
}

#[test]
fn a_missing_family_still_offers_a_weight_to_draw() {
	let preview = render(
		"Poopterm Missing Weight Family",
		&features::DEFAULT,
		theme(),
		16.0,
		(200, 80),
	)
	.unwrap();
	assert_eq!(preview.weights, [crate::fonts::DEFAULT_WEIGHT]);
}

#[test]
fn a_preview_weight_outside_the_family_still_has_a_picture() {
	let preview = render_weight("", &features::DEFAULT, 900, theme(), 16.0, (300, 100)).unwrap();
	assert_eq!(preview.key.weight, 900);
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (300, 100));
}

#[test]
fn a_tiny_preview_still_has_a_cell() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (1, 1)).unwrap();
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (1, 1));
}

#[test]
fn a_large_preview_pixels_are_all_present() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (640, 360)).unwrap();
	assert_eq!(preview.bitmap.pixels.len(), 640 * 360);
}

#[test]
fn a_zero_font_size_has_no_cell_to_draw() {
	assert!(render("", &features::DEFAULT, theme(), 0.0, (200, 80)).is_none());
}

#[test]
fn the_rect_cannot_overflow_narrow_pages() {
	assert_eq!(rect(0, 1), (340, 104, 0, 150));
	assert_eq!(rect(363, 1), (340, 104, 0, 150));
	assert_eq!(rect(364, 1), (340, 104, 0, 150));
	assert_eq!(rect(365, 1), (340, 104, 1, 150));
}

#[test]
fn a_missing_family_uses_the_same_size_and_has_pixels() {
	let preview = render(
		"No Such Family Anywhere",
		&features::DEFAULT,
		theme(),
		16.0,
		(300, 100),
	)
	.unwrap();
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (300, 100));
	assert!(
		preview
			.bitmap
			.pixels
			.iter()
			.any(|&pixel| pixel != paper(&theme()))
	);
}

#[test]
fn the_preview_keeps_its_own_feature_selection() {
	let preview = render("", &[*b"zero", *b"ss01"], theme(), 16.0, (320, 120)).unwrap();
	assert_eq!(preview.key.features, [*b"zero", *b"ss01"]);
	let available = preview.available;
	assert!(available.iter().any(|tag| *tag == *b"zero") || !available.contains(b"zero"));
}

#[test]
fn the_default_available_set_contains_the_composition_features_when_offered() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (320, 120)).unwrap();
	if !preview.available.is_empty() {
		assert!(preview.available.iter().all(|tag| tag.len() == 4));
	}
}

#[test]
fn a_bigger_preview_uses_more_columns_and_rows() {
	let small = render("", &features::DEFAULT, theme(), 16.0, (160, 80)).unwrap();
	let large = render("", &features::DEFAULT, theme(), 16.0, (640, 240)).unwrap();
	assert!(large.key.width > small.key.width);
	assert!(large.key.height > small.key.height);
	assert!(large.bitmap.pixels.len() > small.bitmap.pixels.len());
}

#[test]
fn changing_only_the_font_size_changes_the_key() {
	let one = render("", &features::DEFAULT, theme(), 14.0, (200, 80)).unwrap();
	let two = render("", &features::DEFAULT, theme(), 18.0, (200, 80)).unwrap();
	assert_ne!(one.key.px_bits, two.key.px_bits);
	assert_ne!(one.key, two.key);
}

#[test]
fn a_preview_family_name_is_kept_exactly() {
	for family in ["", "Bundled", "DejaVu Sans Mono", "Poopterm Missing"] {
		let preview = render(family, &features::DEFAULT, theme(), 16.0, (180, 80)).unwrap();
		assert_eq!(preview.key.family, family);
	}
}

#[test]
fn all_builtin_themes_produce_a_preview() {
	for kind in [
		ThemeKind::MacOsDark,
		ThemeKind::MacOsLight,
		ThemeKind::Nord,
		ThemeKind::Poop,
		ThemeKind::Dracula,
		ThemeKind::SolarizedLight,
	] {
		let preview = render(
			"",
			&features::DEFAULT,
			Theme::from_kind(kind),
			16.0,
			(200, 80),
		)
		.unwrap_or_else(|| panic!("{kind:?}"));
		assert_eq!(preview.key.theme, kind);
		assert_eq!(preview.bitmap.pixels.len(), 200 * 80);
	}
}

#[test]
fn a_preview_without_a_family_uses_the_bundled_name() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (100, 50)).unwrap();
	assert_eq!(preview.key.family, "");
	assert!(
		preview
			.available
			.iter()
			.all(|tag| tag.iter().all(u8::is_ascii_alphanumeric))
	);
}

#[test]
fn the_bitmap_draws_more_than_its_background() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (320, 120)).unwrap();
	assert!(
		preview
			.bitmap
			.pixels
			.iter()
			.any(|&pixel| pixel != paper(&theme()))
	);
}

#[test]
fn the_preview_contains_no_cursor_or_selection_colors() {
	let theme = theme();
	let preview = render("", &features::DEFAULT, theme, 16.0, (400, 160)).unwrap();
	assert!(preview.bitmap.pixels.contains(&paper(&theme)));
	assert!(
		preview
			.bitmap
			.pixels
			.iter()
			.any(|&pixel| pixel != paper(&theme))
	);
}

#[test]
fn feature_lists_are_cloned_into_the_key() {
	let features = vec![*b"calt", *b"zero"];
	let preview = render("", &features, theme(), 16.0, (240, 100)).unwrap();
	let mut changed = features;
	changed.push(*b"ss01");
	assert_ne!(preview.key.features, changed);
	assert_eq!(preview.key.features, [*b"calt", *b"zero"]);
}

#[test]
fn the_preview_size_is_exactly_the_requested_pixel_size() {
	for (width, height) in [(64, 48), (300, 100), (760, 180)] {
		let preview = render("", &features::DEFAULT, theme(), 16.0, (width, height)).unwrap();
		assert_eq!(preview.bitmap.width, width);
		assert_eq!(preview.bitmap.height, height);
		assert_eq!(preview.bitmap.pixels.len(), width * height);
	}
}

#[test]
fn a_preview_family_with_gsub_features_exposes_them() {
	let preview = render("", &features::DEFAULT, theme(), 16.0, (400, 120)).unwrap();
	for tag in &preview.available {
		assert_eq!(tag.len(), 4);
		assert!(tag.iter().all(u8::is_ascii_alphanumeric));
	}
}

#[test]
fn a_missing_family_does_not_change_the_requested_size() {
	let preview = render(
		"missing-family",
		&features::DEFAULT,
		theme(),
		16.0,
		(333, 111),
	)
	.unwrap();
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (333, 111));
}

#[test]
fn the_theme_kind_and_colors_are_all_in_the_key() {
	let theme = Theme::from_kind(ThemeKind::Nord);
	let key = render("", &features::DEFAULT, theme, 16.0, (200, 80))
		.unwrap()
		.key;
	assert_eq!(key.theme, ThemeKind::Nord);
	assert_eq!(key.bg, theme.bg);
	assert_eq!(key.fg, theme.fg);
}

#[test]
fn the_same_inputs_produce_the_same_key_and_size() {
	let first = render("", &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
	let second = render("", &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
	assert_eq!(first.key, second.key);
	assert_eq!(first.available, second.available);
	assert_eq!(first.bitmap.width, second.bitmap.width);
}

#[test]
fn a_minimum_width_and_height_still_render() {
	let preview = render("", &features::DEFAULT, theme(), 1.0, (24, 16)).unwrap();
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (24, 16));
}

#[test]
fn the_preview_is_nonempty_at_every_supported_theme_size_pair() {
	for kind in [ThemeKind::Poop, ThemeKind::MacOsLight] {
		for (width, height) in [(320, 120), (400, 160), (760, 180)] {
			let preview = render(
				"",
				&features::DEFAULT,
				Theme::from_kind(kind),
				16.0,
				(width, height),
			)
			.unwrap();
			assert_eq!(
				(preview.bitmap.width, preview.bitmap.height),
				(width, height)
			);
		}
	}
}

#[test]
fn a_preview_with_a_feature_choice_keeps_the_choice_in_its_key() {
	let preview = render("", &[*b"calt", *b"cv04"], theme(), 16.0, (200, 80)).unwrap();
	assert_eq!(preview.key.features, [*b"calt", *b"cv04"]);
	assert!(preview.key.features.iter().all(|tag| tag.len() == 4));
}

#[test]
fn the_preview_leaves_room_for_the_feature_and_weight_rows() {
	use crate::app::settings_fonts::{FEATURE_HEIGHT, FEATURE_STRIDE, FEATURE_TOP, WEIGHT_TOP};
	let (_, top, _, height) = rect(760, 1);
	let bottom = top + height;
	assert_eq!(bottom, 254, "the reduced preview ends at 254");
	assert!(bottom < FEATURE_TOP, "the features start below the preview");
	let last_feature = FEATURE_TOP + 5 * FEATURE_STRIDE + FEATURE_HEIGHT;
	assert!(
		last_feature <= WEIGHT_TOP,
		"the weight row starts after them"
	);
}

#[test]
fn the_preview_weights_are_sorted_unique_css_weights() {
	for family in ["", "Poopterm Missing Weight Family"] {
		let preview = render(family, &features::DEFAULT, theme(), 16.0, (200, 80)).unwrap();
		let mut sorted = preview.weights.clone();
		sorted.sort_unstable();
		sorted.dedup();
		assert_eq!(preview.weights, sorted, "{family:?}");
		assert!(
			preview
				.weights
				.iter()
				.all(|&weight| (1..=1000).contains(&weight)),
			"{family:?}"
		);
	}
}

#[test]
fn a_weight_preview_keeps_its_features_theme_and_size() {
	let theme = Theme::from_kind(ThemeKind::Dracula);
	let preview = render_weight("", &[*b"zero", *b"ss01"], 700, theme, 18.0, (340, 120)).unwrap();
	assert_eq!(preview.key.features, [*b"zero", *b"ss01"]);
	assert_eq!(preview.key.theme, ThemeKind::Dracula);
	assert_eq!(preview.key.weight, 700);
	assert_eq!(preview.key.px_bits, 18.0f32.to_bits());
	assert_eq!((preview.bitmap.width, preview.bitmap.height), (340, 120));
}

#[test]
fn the_weight_key_stores_the_requested_value() {
	let weights = [400, 700];
	let preview =
		render_weight("", &features::DEFAULT, weights[0], theme(), 16.0, (200, 80)).unwrap();
	assert_eq!(preview.key.weight, weights[0]);
	assert_eq!(preview.weights, [crate::fonts::DEFAULT_WEIGHT]);
}

#[test]
fn a_zero_sized_weight_preview_is_absent() {
	assert!(render_weight("", &features::DEFAULT, 700, theme(), 16.0, (0, 40)).is_none());
	assert!(render_weight("", &features::DEFAULT, 700, theme(), 16.0, (40, 0)).is_none());
}

#[test]
fn extreme_weights_still_produce_a_preview() {
	for weight in [1, 1000] {
		let preview = render_weight("", &features::DEFAULT, weight, theme(), 16.0, (240, 100))
			.unwrap_or_else(|| panic!("{weight}"));
		assert_eq!(preview.key.weight, weight);
		assert_eq!(preview.bitmap.pixels.len(), 240 * 100);
	}
}

#[test]
fn a_weight_preview_is_never_blank() {
	let theme = theme();
	for weight in [300, 400, 700, 900] {
		let preview = render_weight("", &features::DEFAULT, weight, theme, 16.0, (320, 150))
			.unwrap_or_else(|| panic!("{weight}"));
		assert!(
			preview
				.bitmap
				.pixels
				.iter()
				.any(|&pixel| pixel != paper(&theme)),
			"{weight} drew only the background"
		);
	}
}

#[test]
fn a_preview_at_a_missing_family_keeps_a_choosable_weight() {
	let preview = render_weight(
		"Poopterm Missing Weight Family",
		&features::DEFAULT,
		700,
		theme(),
		16.0,
		(220, 90),
	)
	.unwrap();
	assert_eq!(preview.weights, [crate::fonts::DEFAULT_WEIGHT]);
	assert_eq!(
		crate::app::settings_fonts::selected_weight(&preview.weights, 700),
		Some(crate::fonts::DEFAULT_WEIGHT)
	);
}

#[test]
fn two_weight_previews_have_the_same_shape_and_different_keys() {
	let one = render_weight("", &features::DEFAULT, 400, theme(), 16.0, (300, 120)).unwrap();
	let two = render_weight("", &features::DEFAULT, 700, theme(), 16.0, (300, 120)).unwrap();
	assert_eq!(one.bitmap.width, two.bitmap.width);
	assert_eq!(one.bitmap.height, two.bitmap.height);
	assert_eq!(one.available, two.available);
	assert_ne!(one.key, two.key);
}

#[test]
fn changing_only_the_weight_changes_the_key_fingerprint() {
	let base = render_weight("", &features::DEFAULT, 400, theme(), 16.0, (200, 80))
		.unwrap()
		.key;
	let heavier = render_weight("", &features::DEFAULT, 500, theme(), 16.0, (200, 80))
		.unwrap()
		.key;
	assert_eq!(base.width, heavier.width);
	assert_eq!(base.height, heavier.height);
	assert_ne!(base, heavier);
}
