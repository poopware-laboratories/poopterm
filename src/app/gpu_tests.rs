//! Tests of the main window's Vulkan glue: which windows Vulkan draws in,
//! when a CPU device may draw, and that any Vulkan failure abandons the
//! GPU. What other outcomes lead to is `gpu_outcome_tests`'.
use super::{Next, allows_cpu_device, next, surface_window};
use crate::{
	config::RendererPreference,
	gpu::vk::{call::Error, surface::Window, swapchain_plan::Unfit},
};
use std::{ffi::c_void, num::NonZeroU32, ptr::NonNull};
use winit::raw_window_handle::{
	RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle, XcbDisplayHandle,
	XcbWindowHandle, XlibDisplayHandle, XlibWindowHandle,
};

fn pointer(address: usize) -> NonNull<c_void> {
	NonNull::new(address as *mut c_void).unwrap()
}

fn wayland() -> (RawWindowHandle, RawDisplayHandle) {
	let window = WaylandWindowHandle::new(pointer(0x5000));
	let display = WaylandDisplayHandle::new(pointer(0xd000));
	(window.into(), display.into())
}

fn xlib(display: Option<NonNull<c_void>>) -> (RawWindowHandle, RawDisplayHandle) {
	let window = XlibWindowHandle::new(0x4a0_0007);
	(window.into(), XlibDisplayHandle::new(display, 0).into())
}

#[test]
fn a_cpu_vulkan_device_is_used_only_when_the_gpu_is_asked_for_by_name() {
	// Our software renderer is faster than Vulkan drawn by the CPU, so
	// `auto` falls back to it instead.
	assert!(allows_cpu_device(RendererPreference::Gpu));
	assert!(!allows_cpu_device(RendererPreference::Auto));
	assert!(!allows_cpu_device(RendererPreference::Software));
}

#[test]
fn a_wayland_window_is_drawn_in_through_its_display_and_surface() {
	let (window, display) = wayland();
	let Some(Window::Wayland { display, surface }) = surface_window(window, display) else {
		panic!("a Wayland window");
	};
	assert_eq!((display, surface), (pointer(0xd000), pointer(0x5000)));
}

#[test]
fn an_xlib_window_is_drawn_in_through_its_display_and_number() {
	let (window, display) = xlib(Some(pointer(0xd000)));
	let Some(Window::Xlib { display, window }) = surface_window(window, display) else {
		panic!("an Xlib window");
	};
	assert_eq!((display, window), (pointer(0xd000), 0x4a0_0007));
}

#[test]
fn windows_vulkan_cannot_draw_in_are_left_to_software() {
	// Xlib's default display is not one Vulkan can name.
	let (window, display) = xlib(None);
	assert!(surface_window(window, display).is_none());
	// Nor a window and display of different systems.
	let (wayland, _) = wayland();
	let (_, xlib) = xlib(Some(pointer(0xd000)));
	assert!(surface_window(wayland, xlib).is_none());
	// Nor XCB, for which we make no surface.
	let xcb_window = XcbWindowHandle::new(NonZeroU32::new(7).unwrap());
	let xcb_display = XcbDisplayHandle::new(Some(pointer(0xc000)), 0);
	assert!(surface_window(xcb_window.into(), xcb_display.into()).is_none());
}

#[cfg(windows)]
#[test]
fn a_win32_window_is_drawn_in_through_its_hwnd_and_instance() {
	use std::num::NonZeroIsize;
	use winit::raw_window_handle::{Win32WindowHandle, WindowsDisplayHandle};

	let hwnd = NonZeroIsize::new(0x4a0_0007).unwrap();
	let handles = |hinstance: Option<NonZeroIsize>| {
		let mut window = Win32WindowHandle::new(hwnd);
		window.hinstance = hinstance;
		(window.into(), WindowsDisplayHandle::new().into())
	};
	let (window, display) = handles(None);
	let Some(Window::Win32 {
		hinstance,
		hwnd: number,
	}) = surface_window(window, display)
	else {
		panic!("a Win32 window");
	};
	// No instance module: Vulkan gets the null handle, 0.
	assert_eq!((hinstance, number), (0, 0x4a0_0007));
	let (window, display) = handles(NonZeroIsize::new(0x1000));
	let Some(Window::Win32 { hinstance, .. }) = surface_window(window, display) else {
		panic!("a Win32 window");
	};
	assert_eq!(hinstance, 0x1000);
	// A Win32 window is no surface for another system's display.
	let (window, _) = handles(None);
	let (_, xlib) = xlib(Some(pointer(0xd000)));
	assert!(surface_window(window, xlib).is_none());
}

#[test]
fn any_failure_abandons_the_gpu_and_says_why() {
	// A frame the GPU cannot draw too: software draws the window from then on.
	for error in [
		Error::Draw,
		Error::Failed(-4),
		Error::Unfit(Unfit::Format),
		Error::NoMemory,
	] {
		let said = error.to_string();
		assert_eq!(next(Err(error)), Next::Abandon(said));
	}
}
