//! Tests of the app's blur glue: which window system a window's handles
//! name, and when blur is opened, set and left alone.
use super::{Target, target, update};
use std::{cell::RefCell, ffi::c_void, ptr::NonNull, rc::Rc};
use winit::raw_window_handle::{
	AppKitWindowHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
	XcbDisplayHandle, XcbWindowHandle, XlibDisplayHandle, XlibWindowHandle,
};

fn pointer(address: usize) -> NonNull<c_void> {
	NonNull::new(address as *mut c_void).unwrap()
}

fn wayland() -> (RawWindowHandle, RawDisplayHandle) {
	let window = WaylandWindowHandle::new(pointer(0x5000));
	let display = WaylandDisplayHandle::new(pointer(0xd000));
	(window.into(), display.into())
}

fn xlib(window: u64) -> (RawWindowHandle, RawDisplayHandle) {
	let window = XlibWindowHandle::new(window as _);
	let display = XlibDisplayHandle::new(Some(pointer(0xd000)), 0);
	(window.into(), display.into())
}

#[test]
fn a_wayland_window_is_named_by_its_display_and_surface() {
	let (window, display) = wayland();
	let expected = Target::Wayland {
		display: 0xd000 as _,
		surface: 0x5000 as _,
	};
	assert_eq!(target(window, display), Some(expected));
}

#[test]
fn an_x11_window_is_named_by_its_display_and_id() {
	let (window, display) = xlib(0x4a0_0007);
	let expected = Target::X11 {
		display: 0xd000 as _,
		window: 0x4a0_0007,
	};
	assert_eq!(target(window, display), Some(expected));
}

#[test]
fn other_mismatched_and_unusable_windows_get_no_blur() {
	let (wayland_window, wayland_display) = wayland();
	let (xlib_window, xlib_display) = xlib(7);
	let no_display = XlibDisplayHandle::new(None, 0).into();
	let appkit = AppKitWindowHandle::new(pointer(1)).into();
	let xcb_window = XcbWindowHandle::new(7.try_into().unwrap()).into();
	let xcb_display = XcbDisplayHandle::new(Some(pointer(0xd000)), 0).into();
	for (window, display) in [
		(wayland_window, xlib_display),
		(xlib_window, wayland_display),
		(xlib_window, no_display),
		(xlib(0).0, xlib_display),
		(appkit, xlib_display),
		(xcb_window, xcb_display),
	] {
		assert_eq!(target(window, display), None, "{window:?} {display:?}");
	}
}

/// What was asked of a fake blur.
type Log = Rc<RefCell<Vec<bool>>>;

fn run(slot: &mut Option<Log>, on: bool, log: Option<&Log>) -> usize {
	let mut opened = 0;
	update(
		slot,
		on,
		|| {
			opened += 1;
			log.cloned()
		},
		|log, on| log.borrow_mut().push(on),
	);
	opened
}

#[test]
fn an_unwanted_blur_is_never_opened() {
	let log = Log::default();
	let mut slot = None;
	assert_eq!(run(&mut slot, false, Some(&log)), 0);
	assert!(slot.is_none());
	assert!(log.borrow().is_empty());
}

#[test]
fn a_wanted_blur_opens_once_and_follows_every_change() {
	let log = Log::default();
	let mut slot = None;
	assert_eq!(run(&mut slot, true, Some(&log)), 1);
	assert_eq!(*log.borrow(), [true]);
	for on in [false, true, true, false] {
		assert_eq!(run(&mut slot, on, Some(&log)), 0, "kept open");
	}
	assert_eq!(*log.borrow(), [true, false, true, true, false]);
}

#[test]
fn a_window_system_without_blur_is_asked_again_only_when_wanted() {
	let mut slot: Option<Log> = None;
	assert_eq!(run(&mut slot, true, None), 1);
	assert!(slot.is_none());
	assert_eq!(run(&mut slot, false, None), 0);
	assert_eq!(run(&mut slot, true, None), 1);
}

#[test]
fn an_x11_id_past_32_bits_is_refused_not_cut_short() {
	let largest = u64::from(u32::MAX);
	let (window, display) = xlib(largest);
	let expected = Target::X11 {
		display: 0xd000 as _,
		window: u32::MAX,
	};
	assert_eq!(target(window, display), Some(expected));
	// Only where Xlib's `long` holds more than an X id does.
	if std::ffi::c_ulong::BITS > 32 {
		for id in [largest + 1, largest + 0x4a0_0007] {
			let (window, display) = xlib(id);
			assert_eq!(target(window, display), None, "{id:#x}");
		}
	}
}
