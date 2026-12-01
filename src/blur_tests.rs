//! Tests of the background blur decisions: when it is asked for, which
//! Wayland protocol asks, and how a macOS window looks with it.
use super::{
	EXT_MANAGER, KDE_MANAGER, MAC_RADIUS, MacLook, Protocol, REGION, mac_look, protocol, wanted,
};

#[test]
fn blur_is_wanted_only_when_on_and_the_window_is_translucent() {
	assert!(wanted(true, 99));
	assert!(wanted(true, 60));
	assert!(wanted(true, 0));
	assert!(!wanted(true, 100), "an opaque window shows nothing behind");
	assert!(!wanted(true, 120));
	assert!(!wanted(false, 60), "off");
	assert!(!wanted(false, 100));
}

const OTHERS: [&[u8]; 3] = [b"wl_compositor", b"wl_shm", b"xdg_wm_base"];

fn offered(extra: &[&'static [u8]]) -> impl Iterator<Item = &'static [u8]> {
	OTHERS.into_iter().chain(extra.to_vec())
}

#[test]
fn the_ext_protocol_is_preferred_when_it_can_blur() {
	let both = [KDE_MANAGER, EXT_MANAGER];
	assert_eq!(protocol(offered(&both), true), Some(Protocol::Ext));
	assert_eq!(protocol(offered(&[EXT_MANAGER]), true), Some(Protocol::Ext));
}

#[test]
fn kdes_protocol_serves_without_a_blurring_ext_one() {
	assert_eq!(
		protocol(offered(&[KDE_MANAGER]), false),
		Some(Protocol::Kde)
	);
	let both = [EXT_MANAGER, KDE_MANAGER];
	assert_eq!(protocol(offered(&both), false), Some(Protocol::Kde));
	// A capability heard from a manager not offered counts for nothing.
	assert_eq!(protocol(offered(&[KDE_MANAGER]), true), Some(Protocol::Kde));
}

#[test]
fn a_compositor_offering_neither_gets_no_blur() {
	assert_eq!(protocol(offered(&[]), false), None);
	assert_eq!(protocol(offered(&[]), true), None);
	assert_eq!(protocol(offered(&[EXT_MANAGER]), false), None);
	assert_eq!(protocol([], false), None);
}

#[test]
fn the_globals_are_named_as_their_protocols_name_them() {
	assert_eq!(EXT_MANAGER, b"ext_background_effect_manager_v1");
	assert_eq!(KDE_MANAGER, b"org_kde_kwin_blur_manager");
}

#[test]
fn the_region_covers_any_surface_from_its_corner() {
	// Compositors clip it to the surface, so a resize needs no new one.
	assert_eq!(REGION, [0, 0, i32::MAX, i32::MAX]);
}

#[test]
fn an_unblurred_macos_window_fades_whole() {
	for (opacity, alpha) in [(100, 1.0), (60, 0.6), (85, 0.85)] {
		let look = MacLook {
			window_alpha: alpha,
			content_alpha: 1.0,
			opaque: true,
			radius: 0,
		};
		assert_eq!(mac_look(opacity, false), look, "{opacity}");
	}
	assert_eq!(mac_look(100, true), mac_look(100, false), "opaque");
}

#[test]
fn a_blurred_macos_window_fades_its_content_over_a_clear_backing() {
	// A faded window shows the desktop sharp; faded content shows it blurred.
	for (opacity, alpha) in [(99, 0.99), (60, 0.6), (85, 0.85)] {
		let look = MacLook {
			window_alpha: 1.0,
			content_alpha: alpha,
			opaque: false,
			radius: MAC_RADIUS,
		};
		assert_eq!(mac_look(opacity, true), look, "{opacity}");
	}
	const { assert!(MAC_RADIUS > 0) };
}

#[test]
fn every_combination_of_offers_picks_the_protocol_the_order_says() {
	use Protocol::{Ext, Kde};
	// (ext offered, KDE offered, ext says it blurs) and the choice.
	for (ext, kde, blurs, expected) in [
		(false, false, false, None),
		(false, false, true, None),
		(false, true, false, Some(Kde)),
		(false, true, true, Some(Kde)),
		(true, false, false, None),
		(true, false, true, Some(Ext)),
		(true, true, false, Some(Kde)),
		(true, true, true, Some(Ext)),
	] {
		let mut globals: Vec<&[u8]> = OTHERS.to_vec();
		globals.extend(ext.then_some(EXT_MANAGER));
		globals.extend(kde.then_some(KDE_MANAGER));
		let found = protocol(globals.iter().copied(), blurs);
		assert_eq!(found, expected, "{ext} {kde} {blurs}");
		let reversed = protocol(globals.into_iter().rev(), blurs);
		assert_eq!(reversed, expected, "in any order");
	}
}

#[test]
fn blur_is_wanted_exactly_where_a_window_shows_what_is_behind() {
	for opacity in 0..=110 {
		let translucent = crate::render::translucency::translucent(opacity);
		assert_eq!(wanted(true, opacity), translucent, "{opacity}");
		assert!(!wanted(false, opacity), "{opacity}");
		assert_eq!(mac_look(opacity, true).radius > 0, translucent);
		assert_eq!(mac_look(opacity, true).opaque, !translucent);
	}
}

#[test]
fn a_configs_blur_and_opacity_together_decide() {
	for (config, expected) in [
		("", false),
		("blur = true", false),
		("opacity = 80", false),
		("blur = true\nopacity = 80", true),
		("blur = false\nopacity = 80", false),
		("blur = true\nopacity = 100", false),
		("blur = true\nopacity = 99", true),
		("blur = yes\nopacity = 80", false),
		// Clamped to the lowest opacity offered, which is translucent.
		("blur = true\nopacity = 10", true),
		// An unreadable opacity falls back to opaque.
		("blur = true\nopacity = clear", false),
	] {
		let preferences = crate::config::Preferences::parse(config);
		let asked = wanted(preferences.blur, preferences.opacity);
		assert_eq!(asked, expected, "{config:?}");
	}
}
