//! The Fonts page preview is a real terminal frame, not UI text.
use super::*;
use crate::fonts::features;
use crate::theme::{Theme, ThemeKind};

fn theme() -> Theme {
	Theme::from_kind(ThemeKind::Poop)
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
			.any(|&pixel| pixel != theme().bg),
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
	assert_eq!((x, y, h), (340, 104, 180));
	assert_eq!(w, 760 - 364);
	let (x, y, w, h) = rect(1520, 2);
	assert_eq!((x, y, w, h), (680, 208, 792, 360));
}
