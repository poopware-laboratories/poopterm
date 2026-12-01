//! Tests of asking a compositor to blur behind a surface, against the fake
//! libwayland: which protocol is bound, the region it is given, what the
//! surface's next commit shows, turning it off again, and that nothing is
//! left behind, breaking no protocol rule on the way.
use super::{
	blur::Blur,
	fake_tests::{self, DEFAULT_QUEUE, DISPLAY, Kind, client, install, with},
};
use crate::blur::REGION;
use std::ffi::CStr;

const COMPOSITOR: (u32, &CStr, u32) = (1, c"wl_compositor", 6);
const EXT: (u32, &CStr, u32) = (7, c"ext_background_effect_manager_v1", 1);
const KDE: (u32, &CStr, u32) = (8, c"org_kde_kwin_blur_manager", 1);
const BLURS: u32 = 1;

/// Blur on a surface of a compositor offering `globals`, which says
/// `capabilities` of the ext protocol, after `setup`.
fn open_on(
	globals: &[(u32, &'static CStr, u32)],
	capabilities: u32,
	setup: impl FnOnce(&mut fake_tests::Wayland),
) -> Option<Blur> {
	install();
	let surface = with(|wayland| {
		wayland.globals = globals.to_vec();
		wayland.capabilities = capabilities;
		setup(wayland);
		wayland.surface(6)
	});
	// SAFETY: the fake's display and surface live as long as the thread.
	unsafe { Blur::new(client(), DISPLAY, surface) }
}

fn open(globals: &[(u32, &'static CStr, u32)], capabilities: u32) -> Option<Blur> {
	open_on(globals, capabilities, |_| {})
}

fn live_kinds() -> Vec<Kind> {
	let mut kinds: Vec<Kind> = with(|wayland| wayland.leaked().iter().map(|&(_, k)| k).collect());
	kinds.sort_unstable();
	kinds
}

/// The region blurred once the surface commits.
fn committed() -> Option<[i32; 4]> {
	with(|wayland| {
		wayland.apply_effect();
		wayland.effect.blurred
	})
}

/// The compositor was sent everything, no rule was broken, and nothing
/// of ours is left.
fn done(blur: Option<Blur>) {
	drop(blur);
	with(|wayland| {
		assert!(wayland.broken.is_empty(), "{:#?}", wayland.broken);
		assert_eq!(wayland.leaked(), [], "left behind");
		assert!(wayland.queues.values().all(|&live| !live), "a queue left");
	});
}

fn globals(manager: (u32, &'static CStr, u32)) -> [(u32, &'static CStr, u32); 2] {
	[COMPOSITOR, manager]
}

#[test]
fn the_ext_protocol_blurs_the_whole_surface_on_its_next_commit() {
	let mut blur = open(&globals(EXT), BLURS).expect("offered");
	assert_eq!(committed(), None, "nothing until asked");
	blur.set(true);
	assert_eq!(with(|w| w.effect.blurred), None, "double-buffered");
	assert_eq!(committed(), Some(REGION));
	assert_eq!(
		live_kinds(),
		[Kind::Compositor, Kind::ExtManager, Kind::ExtSurface],
		"the region goes at once"
	);
	assert_eq!(with(|w| w.unflushed), 0, "sent");
	done(Some(blur));
}

#[test]
fn kdes_protocol_commits_its_region_before_the_surface_does() {
	let mut blur = open(&globals(KDE), 0).expect("offered");
	blur.set(true);
	assert_eq!(committed(), Some(REGION));
	assert_eq!(
		live_kinds(),
		[Kind::Compositor, Kind::KdeManager, Kind::KdeBlur]
	);
	assert_eq!(with(|w| w.unflushed), 0, "sent");
	done(Some(blur));
}

#[test]
fn turning_blur_off_removes_it_on_the_next_commit() {
	for manager in [EXT, KDE] {
		let mut blur = open(&globals(manager), BLURS).expect("offered");
		blur.set(true);
		assert_eq!(committed(), Some(REGION), "{manager:?}");
		blur.set(false);
		assert_eq!(committed(), None, "{manager:?}");
		assert_eq!(with(|w| w.effect.object), None, "{manager:?}");
		assert_eq!(with(|w| w.unflushed), 0, "{manager:?}");
		blur.set(true);
		assert_eq!(committed(), Some(REGION), "{manager:?} again");
		done(Some(blur));
	}
}

#[test]
fn asking_twice_makes_one_effect_and_off_without_on_sends_nothing() {
	for manager in [EXT, KDE] {
		let mut blur = open(&globals(manager), BLURS).expect("offered");
		let before = with(|w| w.requests);
		blur.set(false);
		assert_eq!(with(|w| w.requests), before, "{manager:?}");
		blur.set(true);
		let asked = with(|w| w.requests);
		blur.set(true);
		assert_eq!(with(|w| w.requests), asked, "{manager:?}");
		done(Some(blur));
	}
}

#[test]
fn the_ext_protocol_is_used_over_kdes_when_it_can_blur() {
	let mut blur = open(&[COMPOSITOR, KDE, EXT], BLURS).expect("offered");
	blur.set(true);
	assert_eq!(
		live_kinds(),
		[Kind::Compositor, Kind::ExtManager, Kind::ExtSurface]
	);
	done(Some(blur));
}

#[test]
fn an_ext_manager_that_cannot_blur_gives_way_to_kdes() {
	let mut blur = open(&[COMPOSITOR, EXT, KDE], 0).expect("offered");
	blur.set(true);
	assert_eq!(
		live_kinds(),
		[Kind::Compositor, Kind::KdeManager, Kind::KdeBlur],
		"the ext manager is destroyed"
	);
	done(Some(blur));
}

#[test]
fn only_our_own_queue_is_used() {
	let blur = open(&globals(EXT), BLURS).expect("offered");
	let ours = with(|wayland| {
		let live = wayland
			.objects
			.values()
			.filter(|o| o.live && o.kind != Kind::Surface);
		live.map(|o| o.queue).collect::<Vec<_>>()
	});
	assert!(!ours.is_empty());
	assert!(ours.iter().all(|&queue| queue != DEFAULT_QUEUE), "{ours:?}");
	done(Some(blur));
}

#[test]
fn a_compositor_without_a_way_to_blur_opens_nothing() {
	for (offered, capabilities) in [
		(&[COMPOSITOR][..], BLURS),
		(&[COMPOSITOR, EXT][..], 0),
		(&[EXT, KDE][..], BLURS),
		(&[][..], BLURS),
	] {
		assert!(open(offered, capabilities).is_none(), "{offered:?}");
		done(None);
	}
}

#[test]
fn a_connection_that_cannot_serve_opens_nothing_and_leaks_nothing() {
	type Setup = fn(&mut fake_tests::Wayland);
	let setups: [Setup; 4] = [
		|w| w.no_queue = true,
		|w| w.lost = true,
		|w| w.refuse.push((Kind::Wrapper, 0)),
		|w| w.refuse.push((Kind::Registry, 0)),
	];
	for setup in setups {
		assert!(open_on(&globals(KDE), 0, setup).is_none());
		done(None);
	}
}

#[test]
fn an_effect_libwayland_cannot_make_is_asked_for_again() {
	for (manager, request) in [(EXT, (Kind::ExtManager, 1)), (KDE, (Kind::KdeManager, 0))] {
		let mut blur = open(&globals(manager), BLURS).expect("offered");
		with(|w| w.refuse.push(request));
		blur.set(true);
		assert_eq!(committed(), None);
		with(|w| {
			w.refuse.clear();
			w.effect.object = None;
		});
		blur.set(true);
		assert_eq!(committed(), Some(REGION), "{manager:?}");
		done(Some(blur));
	}
}

#[test]
fn without_a_region_the_effect_is_not_asked_for() {
	let mut blur = open(&globals(EXT), BLURS).expect("offered");
	with(|w| w.refuse.push((Kind::Compositor, 1)));
	blur.set(true);
	assert_eq!(committed(), None);
	assert_eq!(live_kinds(), [Kind::Compositor, Kind::ExtManager]);
	done(Some(blur));
}
