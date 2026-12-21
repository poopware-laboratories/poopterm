//! Tests of the windows' X11 glue against the fake libxcb: which windows
//! our presenter shows frames in, when it opens and what a failure leaves
//! behind, and what each frame shown leads to.
use super::{describe, handles, open, present};
use crate::{
	app::renderer::Shown,
	present::x11::{
		client::Client,
		outside_tests::{
			FAKE_DISPLAY, fake_broken, fake_client, fake_formats, fake_lose, fake_serve, fake_shown,
			fake_window,
		},
		presenter::{Error, Presenter},
	},
};
use std::{cell::Cell, ffi::c_void, ptr::NonNull};
use winit::raw_window_handle::{
	RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle, XcbDisplayHandle,
	XcbWindowHandle, XlibDisplayHandle, XlibWindowHandle,
};

const WIDTH: usize = 4;

fn pointer(address: usize) -> NonNull<c_void> {
	NonNull::new(address as *mut c_void).unwrap()
}

/// A presenter on a fresh fake server, for a window of `depth` and `size`.
fn opened(depth: u8, size: [usize; 2]) -> (Presenter, u32) {
	let window = fake_window(depth, size);
	// SAFETY: the fake's display and window live as long as the thread.
	let presenter = unsafe { open(Some((FAKE_DISPLAY, window)), || Ok(fake_client())) };
	(presenter.expect("a presenter"), window)
}

/// `rows` rows of `WIDTH` pixels, each saying where it is and which frame.
fn frame(rows: usize, seed: u32) -> Vec<u32> {
	(0..rows * WIDTH)
		.map(|index| seed << 16 | index as u32)
		.collect()
}

#[test]
fn an_x11_window_is_shown_in_through_its_display_and_window_id() {
	let window = XlibWindowHandle::new(0x4a0_0007);
	let display = XlibDisplayHandle::new(Some(pointer(0xd000)), 0);
	let found = handles(window.into(), display.into());
	assert_eq!(found, Some((0xd000 as *mut c_void, 0x4a0_0007)));
}

#[test]
fn wayland_xcb_and_mismatched_handles_are_left_to_softbuffer() {
	let wayland_window: RawWindowHandle = WaylandWindowHandle::new(pointer(0x5000)).into();
	let wayland_display: RawDisplayHandle = WaylandDisplayHandle::new(pointer(0xd000)).into();
	let xlib_window: RawWindowHandle = XlibWindowHandle::new(0x4a0_0007).into();
	let xlib_display: RawDisplayHandle = XlibDisplayHandle::new(Some(pointer(0xd000)), 0).into();
	let xcb_window = XcbWindowHandle::new(0x4a0_0007.try_into().unwrap()).into();
	let xcb_display = XcbDisplayHandle::new(Some(pointer(0xd000)), 0).into();
	let pairs = [
		(wayland_window, wayland_display),
		(xcb_window, xcb_display),
		(wayland_window, xlib_display),
		(xlib_window, wayland_display),
	];
	for (window, display) in pairs {
		assert_eq!(handles(window, display), None, "{window:?} on {display:?}");
	}
}

#[test]
fn an_x11_window_without_a_display_or_id_is_left_to_softbuffer() {
	let window = XlibWindowHandle::new(7);
	let display = XlibDisplayHandle::new(None, 0);
	assert_eq!(handles(window.into(), display.into()), None);
	let display = XlibDisplayHandle::new(Some(pointer(0xd000)), 0);
	let window = XlibWindowHandle::new(0);
	assert_eq!(handles(window.into(), display.into()), None);
}

#[test]
fn a_window_without_x11_handles_never_loads_libxcb() {
	let loaded = Cell::new(false);
	let load = || {
		loaded.set(true);
		Err::<Client, _>("unreachable".to_owned())
	};
	// SAFETY: no handles, so nothing is used.
	assert!(unsafe { open(None, load) }.is_none());
	assert!(!loaded.get());
}

#[test]
fn a_missing_libxcb_leaves_the_window_to_softbuffer() {
	let window = fake_window(24, [WIDTH, 1]);
	let load = || Err::<Client, _>("libxcb.so.1: not found".to_owned());
	// SAFETY: the fake's display and window live as long as the thread.
	let presenter = unsafe { open(Some((FAKE_DISPLAY, window)), load) };
	assert!(presenter.is_none());
}

#[test]
fn a_window_that_takes_no_32_bit_pixels_gets_no_presenter() {
	let window = fake_window(16, [WIDTH, 1]);
	// SAFETY: the fake's display and window live as long as the thread.
	let presenter = unsafe { open(Some((FAKE_DISPLAY, window)), || Ok(fake_client())) };
	assert!(presenter.is_none());
}

#[test]
fn a_presenter_takes_the_frames_at_the_size_of_the_pixels() {
	let (mut presenter, window) = opened(24, [WIDTH, 2]);
	let pixels = frame(2, 1);
	assert_eq!(present(&mut presenter, &pixels, WIDTH, None), Shown::Done);
	fake_serve();
	assert_eq!(fake_shown(window), pixels);
	assert!(fake_broken().is_empty());
}

#[test]
fn damage_bands_only_touch_their_rows() {
	let (mut presenter, window) = opened(24, [WIDTH, 3]);
	let first = frame(3, 1);
	assert_eq!(present(&mut presenter, &first, WIDTH, None), Shown::Done);
	fake_serve();
	let mut second = first.clone();
	second[0] = 0xdead_0000;
	second[WIDTH] = 0xdead_0001;
	second[2 * WIDTH] = 0xdead_0002;
	assert_eq!(
		present(&mut presenter, &second, WIDTH, Some(&[(1, 2)])),
		Shown::Done
	);
	fake_serve();
	let shown = fake_shown(window);
	assert_eq!(&shown[..WIDTH], &first[..WIDTH], "row 0 was not damaged");
	assert_eq!(&shown[WIDTH..2 * WIDTH], &second[WIDTH..2 * WIDTH]);
	assert_eq!(
		&shown[2 * WIDTH..],
		&first[2 * WIDTH..],
		"row 2 was not damaged"
	);
}

#[test]
fn the_server_holding_every_buffer_asks_for_another_frame() {
	let (mut presenter, _) = opened(24, [WIDTH, 2]);
	let mut seed = 0;
	let busy = loop {
		seed += 1;
		match present(&mut presenter, &frame(2, seed), WIDTH, None) {
			Shown::Done => continue,
			other => break other,
		}
	};
	assert_eq!(busy, Shown::Retry);
}

#[test]
fn a_lost_server_is_a_failed_presenter() {
	let (mut presenter, _) = opened(24, [WIDTH, 1]);
	fake_lose();
	let shown = present(&mut presenter, &frame(1, 1), WIDTH, None);
	assert!(
		matches!(shown, Shown::Failed(ref error) if error.contains("broke")),
		"{shown:?}"
	);
}

#[test]
fn a_frame_shorter_than_one_row_presents_nothing() {
	let (mut presenter, window) = opened(24, [WIDTH, 1]);
	assert_eq!(present(&mut presenter, &[], WIDTH, None), Shown::Done);
	assert_eq!(present(&mut presenter, &[1, 2], 0, None), Shown::Done);
	fake_serve();
	assert_eq!(fake_shown(window), [0; WIDTH]);
}

#[test]
fn a_32_bit_window_shows_alpha_and_a_24_bit_one_does_not() {
	let (presenter, _) = opened(24, [1, 1]);
	assert!(!presenter.translucent());
	let (presenter, _) = opened(32, [1, 1]);
	assert!(presenter.translucent());
}

#[test]
fn errors_say_what_went_wrong() {
	assert!(describe(&Error::Lost).contains("connection"));
	assert!(describe(&Error::Format).contains("32-bit pixels"));
	assert!(describe(&Error::Memory("a frame".into())).contains("no X11 memory for a frame"));
}

#[test]
fn an_id_past_32_bits_is_refused_not_cut_short() {
	let window = XlibWindowHandle::new(u64::MAX);
	let display = XlibDisplayHandle::new(Some(pointer(0xd000)), 0);
	assert_eq!(handles(window.into(), display.into()), None);
}

#[test]
fn a_server_lost_at_startup_gets_no_presenter() {
	let window = fake_window(24, [WIDTH, 1]);
	fake_lose();
	// SAFETY: the fake's display and window live as long as the thread.
	let presenter = unsafe { open(Some((FAKE_DISPLAY, window)), || Ok(fake_client())) };
	assert!(presenter.is_none());
}

#[test]
fn a_setup_without_our_pixels_gets_no_presenter() {
	fake_formats(&[(24, 24)]);
	let window = fake_window(24, [WIDTH, 1]);
	// SAFETY: the fake's display and window live as long as the thread.
	let presenter = unsafe { open(Some((FAKE_DISPLAY, window)), || Ok(fake_client())) };
	assert!(presenter.is_none());
}

#[test]
fn a_32_bit_window_gets_premultiplied_alpha() {
	let (mut presenter, window) = opened(32, [WIDTH, 1]);
	// Top byte 0x7f is transparency 127, so alpha 128; red 255 premultiplies to 128.
	let pixels = vec![0x7fff_0000; WIDTH];
	assert_eq!(present(&mut presenter, &pixels, WIDTH, None), Shown::Done);
	fake_serve();
	for pixel in fake_shown(window) {
		assert_eq!(pixel >> 24, 0x80, "alpha is kept");
		assert_eq!((pixel >> 16) & 0xff, 0x80, "red is premultiplied");
		assert_eq!(pixel & 0xffff, 0, "green and blue untouched");
	}
}

#[test]
fn a_whole_frame_of_damage_is_the_same_as_none() {
	let (mut presenter, window) = opened(24, [WIDTH, 3]);
	let pixels = frame(3, 7);
	assert_eq!(
		present(&mut presenter, &pixels, WIDTH, Some(&[(0, 3)])),
		Shown::Done
	);
	fake_serve();
	assert_eq!(fake_shown(window), pixels);
}

#[test]
fn a_frame_narrower_than_one_row_presents_nothing() {
	let (mut presenter, window) = opened(24, [WIDTH, 1]);
	assert_eq!(
		present(&mut presenter, &[1, 2], WIDTH + 1, None),
		Shown::Done
	);
	fake_serve();
	assert_eq!(fake_shown(window), [0; WIDTH]);
}

#[test]
fn a_one_pixel_frame_is_shown() {
	let (mut presenter, window) = opened(24, [1, 1]);
	assert_eq!(
		present(&mut presenter, &[0x1234_5678], 1, None),
		Shown::Done
	);
	fake_serve();
	assert_eq!(fake_shown(window), [0x1234_5678]);
}
