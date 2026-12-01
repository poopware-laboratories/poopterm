//! Tests of opening blur through a window's window system, on the fake
//! libwayland: only that system's library is loaded, failures leave the
//! window unblurred, and what is opened blurs.
use super::{Compositor, Target};
use crate::present::{
	wayland::outside_tests::{
		FAKE_DISPLAY, fake_blurred, fake_broken, fake_client, fake_leaked, fake_offer_blur,
		fake_surface,
	},
	x11,
};
use std::{cell::Cell, ptr};

/// A Wayland target on a fresh fake compositor, and its client.
fn wayland(offers: bool) -> (Target, crate::present::wayland::client::Client) {
	let client = fake_client();
	if offers {
		fake_offer_blur();
	}
	let target = Target::Wayland {
		display: FAKE_DISPLAY,
		surface: fake_surface(6),
	};
	(target, client)
}

fn no_x11() -> Result<x11::blur::Client, String> {
	panic!("a Wayland window loads no libxcb")
}

#[test]
fn a_wayland_window_is_blurred_through_libwayland_alone() {
	let (target, client) = wayland(true);
	// SAFETY: the fake's display and surface live as long as the thread.
	let blur = unsafe { Compositor::on(target, (|| Ok(client), no_x11)) };
	let mut blur = blur.expect("offered");
	assert!(matches!(blur, Compositor::Wayland(_)));
	blur.set(true);
	assert_eq!(fake_blurred(), Some(crate::blur::REGION));
	blur.set(false);
	assert_eq!(fake_blurred(), None);
	drop(blur);
	assert_eq!(fake_broken(), Vec::<String>::new());
	assert_eq!(fake_leaked(), 0);
}

#[test]
fn a_compositor_without_blur_leaves_the_window_unblurred() {
	let (target, client) = wayland(false);
	// SAFETY: as above.
	assert!(unsafe { Compositor::on(target, (|| Ok(client), no_x11)) }.is_none());
	assert_eq!(fake_leaked(), 0);
}

#[test]
fn a_library_that_will_not_load_leaves_the_window_unblurred() {
	let wayland_target = Target::Wayland {
		display: ptr::null_mut(),
		surface: ptr::null_mut(),
	};
	let x11_target = Target::X11 {
		display: ptr::null_mut(),
		window: 1,
	};
	for target in [wayland_target, x11_target] {
		let loads = Cell::new(0);
		let wayland = || {
			loads.set(loads.get() + 1);
			Err("no libwayland".to_owned())
		};
		let x11 = || {
			loads.set(loads.get() + 1);
			Err("no libxcb".to_owned())
		};
		// SAFETY: nothing is read through the handles, as loading fails.
		assert!(unsafe { Compositor::on(target, (wayland, x11)) }.is_none());
		assert_eq!(loads.get(), 1, "only its own");
	}
}
