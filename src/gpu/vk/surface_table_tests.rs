//! The platform and window tables, and the surface's function table against
//! the instance's lookups.
use super::super::{
	driver_tests::{install, with_devices},
	surface::{Platform, Window},
	surface_driver_tests::{surface, window_instance},
};
use crate::gpu::vk::types::VoidFunction;
use std::{
	ffi::{CStr, c_void},
	ptr::NonNull,
};

#[test]
fn every_platform_asks_for_its_own_extension_and_names_its_presenter() {
	let cases = [
		(
			Platform::Wayland,
			c"VK_KHR_wayland_surface",
			"Vulkan on Wayland",
		),
		(Platform::Xlib, c"VK_KHR_xlib_surface", "Vulkan on X11"),
		(
			Platform::Win32,
			c"VK_KHR_win32_surface",
			"Vulkan on Windows",
		),
		(
			Platform::Headless,
			c"VK_EXT_headless_surface",
			"Vulkan, headless",
		),
	];
	for (platform, own, presenter) in cases {
		assert_eq!(platform.extensions(), [c"VK_KHR_surface", own]);
		assert_eq!(platform.presenter(), presenter);
	}
}

#[test]
fn every_window_names_the_platform_its_handles_come_from() {
	let display = NonNull::<c_void>::dangling();
	let cases = [
		(
			Window::Wayland {
				display,
				surface: display,
			},
			Platform::Wayland,
		),
		(Window::Xlib { display, window: 7 }, Platform::Xlib),
		(
			Window::Win32 {
				hinstance: 0x0040_0000,
				hwnd: 0x0012_3456,
			},
			Platform::Win32,
		),
		(Window::Headless, Platform::Headless),
	];
	for (window, platform) in cases {
		assert_eq!(window.platform(), platform, "{window:?}");
	}
}

/// An address to compare functions by; 0 for none.
fn address(function: Option<VoidFunction>) -> usize {
	function.map_or(0, |function| function as usize)
}

/// Each field holds the function looked up for that field's own name: the
/// type each field casts to is right for that name alone, so a swapped name
/// would call a function through the wrong type.
#[test]
fn every_function_is_the_one_its_name_looks_up() {
	let instance = window_instance(install(with_devices(&[])), Platform::Headless);
	let made = surface(&instance, Window::Headless).unwrap();
	let lookup = |name: &'static CStr| address(instance.function(name).ok());
	let fields: [(&CStr, usize, usize); 5] = [
		(
			c"vkDestroySurfaceKHR",
			made.functions.destroy as usize,
			lookup(c"vkDestroySurfaceKHR"),
		),
		(
			c"vkGetPhysicalDeviceSurfaceSupportKHR",
			made.functions.support as usize,
			lookup(c"vkGetPhysicalDeviceSurfaceSupportKHR"),
		),
		(
			c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR",
			made.functions.capabilities as usize,
			lookup(c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR"),
		),
		(
			c"vkGetPhysicalDeviceSurfaceFormatsKHR",
			made.functions.formats as usize,
			lookup(c"vkGetPhysicalDeviceSurfaceFormatsKHR"),
		),
		(
			c"vkGetPhysicalDeviceSurfacePresentModesKHR",
			made.functions.modes as usize,
			lookup(c"vkGetPhysicalDeviceSurfacePresentModesKHR"),
		),
	];
	for (name, field, looked_up) in fields {
		assert_ne!(field, 0, "{name:?}");
		assert_eq!(field, looked_up, "{name:?} holds another function");
	}
	let distinct: std::collections::HashSet<usize> =
		fields.iter().map(|&(_, field, _)| field).collect();
	assert_eq!(distinct.len(), fields.len(), "two fields hold one function");
}
