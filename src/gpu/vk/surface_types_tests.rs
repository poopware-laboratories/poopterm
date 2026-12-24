//! The layouts of the surface create infos against the specification's C
//! declarations on 64-bit targets: size, alignment and every field's
//! offset.
use super::surface_types::*;
use std::{
	ffi::{c_ulong, c_void},
	mem::{align_of, offset_of, size_of, size_of_val},
	ptr,
};

#[test]
fn wayland_surface_create_info_is_laid_out_as_vk_wayland_surface_create_info_khr() {
	let size = (
		size_of::<WaylandSurfaceCreateInfo>(),
		align_of::<WaylandSurfaceCreateInfo>(),
	);
	assert_eq!(size, (40, 8));
	let offsets = [
		offset_of!(WaylandSurfaceCreateInfo, s_type),
		offset_of!(WaylandSurfaceCreateInfo, next),
		offset_of!(WaylandSurfaceCreateInfo, flags),
		offset_of!(WaylandSurfaceCreateInfo, display),
		offset_of!(WaylandSurfaceCreateInfo, surface),
	];
	assert_eq!(offsets, [0, 8, 16, 24, 32]);
	assert_eq!(STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO, 1_000_006_000);
}

#[test]
fn xlib_surface_create_info_is_laid_out_as_vk_xlib_surface_create_info_khr() {
	let size = (
		size_of::<XlibSurfaceCreateInfo>(),
		align_of::<XlibSurfaceCreateInfo>(),
	);
	assert_eq!(size, (40, 8));
	let offsets = [
		offset_of!(XlibSurfaceCreateInfo, s_type),
		offset_of!(XlibSurfaceCreateInfo, next),
		offset_of!(XlibSurfaceCreateInfo, flags),
		offset_of!(XlibSurfaceCreateInfo, display),
		offset_of!(XlibSurfaceCreateInfo, window),
	];
	assert_eq!(offsets, [0, 8, 16, 24, 32]);
	assert_eq!(STRUCTURE_TYPE_XLIB_SURFACE_CREATE_INFO, 1_000_004_000);
}

#[test]
fn win32_surface_create_info_is_laid_out_as_vk_win32_surface_create_info_khr() {
	let size = (
		size_of::<Win32SurfaceCreateInfo>(),
		align_of::<Win32SurfaceCreateInfo>(),
	);
	assert_eq!(size, (40, 8));
	let offsets = [
		offset_of!(Win32SurfaceCreateInfo, s_type),
		offset_of!(Win32SurfaceCreateInfo, next),
		offset_of!(Win32SurfaceCreateInfo, flags),
		offset_of!(Win32SurfaceCreateInfo, hinstance),
		offset_of!(Win32SurfaceCreateInfo, hwnd),
	];
	assert_eq!(offsets, [0, 8, 16, 24, 32]);
	assert_eq!(STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO, 1_000_009_000);
}

#[test]
fn win32_platform_asks_for_its_extensions_and_names_its_presenter() {
	use super::surface::{Platform, Window};
	assert_eq!(
		Platform::Win32.extensions(),
		[c"VK_KHR_surface", c"VK_KHR_win32_surface"]
	);
	assert_eq!(Platform::Win32.presenter(), "Vulkan on Windows");
	let window = Window::Win32 {
		hinstance: 7,
		hwnd: 9,
	};
	assert_eq!(window.platform(), Platform::Win32);
}

#[test]
fn headless_surface_create_info_is_laid_out_as_vk_headless_surface_create_info_ext() {
	let size = (
		size_of::<HeadlessSurfaceCreateInfo>(),
		align_of::<HeadlessSurfaceCreateInfo>(),
	);
	assert_eq!(size, (24, 8));
	let offsets = [
		offset_of!(HeadlessSurfaceCreateInfo, s_type),
		offset_of!(HeadlessSurfaceCreateInfo, next),
		offset_of!(HeadlessSurfaceCreateInfo, flags),
	];
	assert_eq!(offsets, [0, 8, 16]);
	assert_eq!(STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO, 1_000_256_000);
}

#[test]
fn every_field_keeps_the_type_the_specification_declares() {
	// Offsets alone cannot tell a 32-bit `unsigned long` from a 64-bit one:
	// trailing padding hides the difference. Field sizes can.
	let wayland = WaylandSurfaceCreateInfo {
		s_type: STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO,
		next: ptr::null(),
		flags: 0,
		display: ptr::null_mut(),
		surface: ptr::null_mut(),
	};
	let fields = [
		size_of_val(&wayland.s_type),
		size_of_val(&wayland.next),
		size_of_val(&wayland.flags),
		size_of_val(&wayland.display),
		size_of_val(&wayland.surface),
	];
	assert_eq!(
		fields,
		[
			size_of::<i32>(),
			size_of::<*const c_void>(),
			size_of::<u32>(),
			size_of::<*mut c_void>(),
			size_of::<*mut c_void>(),
		]
	);
	let xlib = XlibSurfaceCreateInfo {
		s_type: STRUCTURE_TYPE_XLIB_SURFACE_CREATE_INFO,
		next: ptr::null(),
		flags: 0,
		display: ptr::null_mut(),
		window: 0,
	};
	assert_eq!(size_of_val(&xlib.window), size_of::<c_ulong>());
	let win32 = Win32SurfaceCreateInfo {
		s_type: STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO,
		next: ptr::null(),
		flags: 0,
		hinstance: 0,
		hwnd: 0,
	};
	// HINSTANCE and HWND are pointers, whatever a window is on a target.
	assert_eq!(size_of_val(&win32.hinstance), size_of::<usize>());
	assert_eq!(size_of_val(&win32.hwnd), size_of::<usize>());
	let headless = HeadlessSurfaceCreateInfo {
		s_type: STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO,
		next: ptr::null(),
		flags: 0,
	};
	assert_eq!(size_of_val(&headless.flags), size_of::<u32>());
}

#[test]
fn capabilities_are_laid_out_as_vk_surface_capabilities_khr() {
	use super::swapchain_plan::Capabilities;
	// Thirteen 32-bit fields: the extents are pairs of them.
	let size = (size_of::<Capabilities>(), align_of::<Capabilities>());
	assert_eq!(size, (52, 4));
	let offsets = [
		offset_of!(Capabilities, min_images),
		offset_of!(Capabilities, max_images),
		offset_of!(Capabilities, current_extent),
		offset_of!(Capabilities, min_extent),
		offset_of!(Capabilities, max_extent),
		offset_of!(Capabilities, max_layers),
		offset_of!(Capabilities, transforms),
		offset_of!(Capabilities, current_transform),
		offset_of!(Capabilities, alpha),
		offset_of!(Capabilities, usage),
	];
	assert_eq!(offsets, [0, 4, 8, 16, 24, 32, 36, 40, 44, 48]);
}

#[test]
fn surface_formats_are_laid_out_as_vk_surface_format_khr() {
	use super::swapchain_plan::SurfaceFormat;
	// Read as an array with a stride of 8.
	let size = (size_of::<SurfaceFormat>(), align_of::<SurfaceFormat>());
	assert_eq!(size, (8, 4));
	let offsets = [
		offset_of!(SurfaceFormat, format),
		offset_of!(SurfaceFormat, color_space),
	];
	assert_eq!(offsets, [0, 4]);
}
