//! Tests of blur on compositors that are less than ideal: globals in any
//! order and version, requests libwayland cannot make, a connection that
//! breaks, a capability withdrawn, and blur dropped while still on.
use super::{
	blur::Blur,
	fake_tests::{self, DISPLAY, Kind, client, install, with},
};
use crate::blur::REGION;
use std::ffi::CStr;

type Global = (u32, &'static CStr, u32);

const COMPOSITOR: Global = (1, c"wl_compositor", 6);
const EXT: Global = (7, c"ext_background_effect_manager_v1", 1);
const KDE: Global = (8, c"org_kde_kwin_blur_manager", 1);

fn open_on(globals: &[Global], setup: impl FnOnce(&mut fake_tests::Wayland)) -> Option<Blur> {
	install();
	let surface = with(|wayland| {
		wayland.globals = globals.to_vec();
		setup(wayland);
		wayland.surface(6)
	});
	// SAFETY: the fake's display and surface live as long as the thread.
	unsafe { Blur::new(client(), DISPLAY, surface) }
}

fn open(manager: Global) -> Blur {
	open_on(&[COMPOSITOR, manager], |_| {}).expect("offered")
}

fn committed() -> Option<[i32; 4]> {
	with(|wayland| {
		wayland.apply_effect();
		wayland.effect.blurred
	})
}

fn clean() {
	with(|wayland| {
		assert!(wayland.broken.is_empty(), "{:#?}", wayland.broken);
		assert_eq!(wayland.leaked(), [], "left behind");
		assert!(wayland.queues.values().all(|&live| !live), "a queue left");
	});
}

fn version_of(kind: Kind) -> u32 {
	with(|wayland| {
		let found = wayland.objects.values().find(|o| o.live && o.kind == kind);
		found.expect("bound").version
	})
}

#[test]
fn globals_are_found_wherever_the_compositor_lists_them() {
	let others: [Global; 2] = [(2, c"wl_shm", 2), (3, c"xdg_wm_base", 6)];
	for manager in [EXT, KDE] {
		let orders = [
			[manager, others[0], COMPOSITOR, others[1]],
			[others[0], others[1], manager, COMPOSITOR],
			[COMPOSITOR, others[1], others[0], manager],
		];
		for order in orders {
			let mut blur = open_on(&order, |_| {}).expect("offered");
			blur.set(true);
			assert_eq!(committed(), Some(REGION), "{order:?}");
			drop(blur);
			clean();
		}
	}
}

#[test]
fn everything_is_bound_at_version_one_whatever_is_offered() {
	let newer: Global = (7, c"ext_background_effect_manager_v1", 4);
	let blur = open_on(&[COMPOSITOR, newer], |_| {}).expect("offered");
	assert_eq!(version_of(Kind::ExtManager), 1);
	assert_eq!(version_of(Kind::Compositor), 1);
	drop(blur);
	clean();
}

#[test]
fn dropping_blur_that_is_on_removes_it_from_the_surface() {
	for manager in [EXT, KDE] {
		let mut blur = open(manager);
		blur.set(true);
		assert_eq!(committed(), Some(REGION), "{manager:?}");
		drop(blur);
		assert_eq!(committed(), None, "{manager:?}");
		assert_eq!(with(|w| w.unflushed), 0, "{manager:?}: sent");
		clean();
	}
}

#[test]
fn a_connection_that_breaks_later_is_survived_and_leaks_nothing() {
	for manager in [EXT, KDE] {
		for on_first in [false, true] {
			let mut blur = open(manager);
			blur.set(on_first);
			with(|wayland| wayland.lost = true);
			blur.set(!on_first);
			blur.set(on_first);
			drop(blur);
			clean();
		}
	}
}

#[test]
fn a_compositor_or_manager_libwayland_cannot_bind_opens_nothing() {
	for manager in [EXT, KDE] {
		let refused = open_on(&[COMPOSITOR, manager], |wayland| {
			wayland.refuse.push((Kind::Registry, 0));
		});
		assert!(refused.is_none(), "{manager:?}");
		clean();
	}
}

#[test]
fn a_registry_that_cannot_be_asked_opens_nothing() {
	let refused = open_on(&[COMPOSITOR, KDE], |wayland| {
		wayland.refuse.push((Kind::Wrapper, 1));
	});
	assert!(refused.is_none());
	clean();
}

#[test]
fn a_region_lost_after_blur_was_on_does_not_stop_turning_it_off() {
	let mut blur = open(KDE);
	blur.set(true);
	committed();
	with(|wayland| wayland.refuse.push((Kind::Compositor, 1)));
	blur.set(false);
	assert_eq!(committed(), None);
	blur.set(true);
	assert_eq!(committed(), None, "no region to give");
	drop(blur);
	clean();
}

#[test]
fn a_capability_withdrawn_while_off_still_lets_the_object_be_made() {
	// The compositor then ignores the effect, as the protocol has it.
	let mut blur = open(EXT);
	let (queue, manager) = with(|wayland| {
		let found = (wayland.objects.iter()).find(|(_, o)| o.live && o.kind == Kind::ExtManager);
		let (&id, object) = found.expect("bound");
		(object.queue, id)
	});
	with(|wayland| wayland.event(queue, manager, 0, &[0], None));
	blur.set(true);
	assert_eq!(committed(), Some(REGION));
	drop(blur);
	clean();
}

#[test]
fn kdes_effect_is_made_anew_each_time_it_is_turned_on() {
	let mut blur = open(KDE);
	let mut effects = Vec::new();
	for _ in 0..2 {
		blur.set(true);
		effects.push(with(|wayland| wayland.effect.object).expect("made"));
		blur.set(false);
	}
	assert_ne!(effects[0], effects[1]);
	drop(blur);
	clean();
}
