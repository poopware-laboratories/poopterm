//! Windows to draw into: the instance extensions a window system needs, a
//! surface made from a window's handles and destroyed on drop, and which
//! queue families can show on it.
use super::{
	call::{Error, check, enumerate},
	choose::Device,
	entry::{cast, load},
	instance::Instance,
	surface_types::*,
	swapchain_plan::{Capabilities, FIFO_LATEST_READY, Plan, SurfaceFormat, plan},
	types::RawPhysicalDevice,
};
use std::{
	ffi::{CStr, c_ulong, c_void},
	ptr::{self, NonNull},
	rc::Rc,
};

pub(crate) const SURFACE: &CStr = c"VK_KHR_surface";

/// A window system Vulkan can show in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Platform {
	Wayland,
	Xlib,
	Win32,
	/// No window system: surfaces that show nothing, which test drawing
	/// to a window against real drivers.
	Headless,
}

impl Platform {
	/// The instance extensions that make surfaces for its windows.
	pub(crate) fn extensions(self) -> [&'static CStr; 2] {
		let own = match self {
			Self::Wayland => c"VK_KHR_wayland_surface",
			Self::Xlib => c"VK_KHR_xlib_surface",
			Self::Win32 => c"VK_KHR_win32_surface",
			Self::Headless => c"VK_EXT_headless_surface",
		};
		[SURFACE, own]
	}

	/// What shows the window's frames, for the Diagnostics page.
	pub(crate) fn presenter(self) -> &'static str {
		match self {
			Self::Wayland => "Vulkan on Wayland",
			Self::Xlib => "Vulkan on X11",
			Self::Win32 => "Vulkan on Windows",
			Self::Headless => "Vulkan, headless",
		}
	}
}

/// A window's handles, as its window system gives them.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Window {
	Wayland {
		/// A `wl_display`.
		display: NonNull<c_void>,
		/// A `wl_surface`.
		surface: NonNull<c_void>,
	},
	Xlib {
		/// An Xlib `Display`.
		display: NonNull<c_void>,
		window: c_ulong,
	},
	Win32 {
		/// An `HINSTANCE`, as an address.
		hinstance: usize,
		/// An `HWND`, as an address.
		hwnd: usize,
	},
	Headless,
}

impl Window {
	pub(crate) fn platform(self) -> Platform {
		match self {
			Self::Wayland { .. } => Platform::Wayland,
			Self::Xlib { .. } => Platform::Xlib,
			Self::Win32 { .. } => Platform::Win32,
			Self::Headless => Platform::Headless,
		}
	}
}

/// The instance's functions for surfaces, other than making them.
struct Functions {
	destroy: DestroySurface,
	support: GetPhysicalDeviceSurfaceSupport,
	capabilities: GetPhysicalDeviceSurfaceCapabilities,
	formats: GetPhysicalDeviceSurfaceFormats,
	modes: GetPhysicalDeviceSurfacePresentModes,
}

impl Functions {
	fn load(instance: &Instance) -> Result<Self, Error> {
		let function = |name| instance.function(name);
		Ok(Self {
			destroy: load!(function, c"vkDestroySurfaceKHR"),
			support: load!(function, c"vkGetPhysicalDeviceSurfaceSupportKHR"),
			capabilities: load!(function, c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR"),
			formats: load!(function, c"vkGetPhysicalDeviceSurfaceFormatsKHR"),
			modes: load!(function, c"vkGetPhysicalDeviceSurfacePresentModesKHR"),
		})
	}
}

pub(crate) struct Surface {
	handle: RawSurface,
	functions: Functions,
	/// Dropped after the surface is destroyed.
	pub(super) instance: Rc<Instance>,
}

impl Surface {
	/// A surface showing `window`, made with `instance`, which must have
	/// been made for its platform.
	///
	/// # Safety
	///
	/// The window's handles are live, and stay live until the surface is
	/// dropped.
	pub(crate) unsafe fn new(instance: &Rc<Instance>, window: Window) -> Result<Self, Error> {
		let platform = window.platform();
		if instance.platform != Some(platform) {
			return Err(Error::Missing(platform.extensions()[1]));
		}
		let functions = Functions::load(instance)?;
		let (wayland, xlib, win32, headless);
		let (name, info): (&'static CStr, *const c_void) = match window {
			Window::Wayland { display, surface } => {
				wayland = WaylandSurfaceCreateInfo {
					s_type: STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO,
					next: ptr::null(),
					flags: 0,
					display: display.as_ptr(),
					surface: surface.as_ptr(),
				};
				(c"vkCreateWaylandSurfaceKHR", (&raw const wayland).cast())
			}
			Window::Xlib { display, window } => {
				xlib = XlibSurfaceCreateInfo {
					s_type: STRUCTURE_TYPE_XLIB_SURFACE_CREATE_INFO,
					next: ptr::null(),
					flags: 0,
					display: display.as_ptr(),
					window,
				};
				(c"vkCreateXlibSurfaceKHR", (&raw const xlib).cast())
			}
			Window::Win32 { hinstance, hwnd } => {
				win32 = Win32SurfaceCreateInfo {
					s_type: STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO,
					next: ptr::null(),
					flags: 0,
					hinstance,
					hwnd,
				};
				(c"vkCreateWin32SurfaceKHR", (&raw const win32).cast())
			}
			Window::Headless => {
				headless = HeadlessSurfaceCreateInfo {
					s_type: STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO,
					next: ptr::null(),
					flags: 0,
				};
				(c"vkCreateHeadlessSurfaceEXT", (&raw const headless).cast())
			}
		};
		// SAFETY: the function the loader returned for this name has this
		// type but for the pointee of its info, and pointers to sized types
		// are passed alike.
		let create: CreateSurface = unsafe { cast(instance.function(name)?) };
		let mut handle = RawSurface::NULL;
		// SAFETY: the instance is live, `info` is the structure `create`
		// takes and outlives the call, the caller vouches for the handles,
		// and `handle` is writable.
		check(unsafe { create(instance.handle(), info, ptr::null(), &mut handle) })?;
		Ok(Self {
			handle,
			functions,
			instance: instance.clone(),
		})
	}

	/// Marks which queue families of `device`, the description of
	/// `physical`, can show on this surface.
	pub(crate) fn mark_present(
		&self,
		physical: RawPhysicalDevice,
		device: &mut Device,
	) -> Result<(), Error> {
		for (index, family) in device.families.iter_mut().enumerate() {
			family.present = self.shows(physical, index as u32)?;
		}
		Ok(())
	}

	/// Whether queues of `family`, one of `physical`'s, can show on it.
	pub(crate) fn shows(&self, physical: RawPhysicalDevice, family: u32) -> Result<bool, Error> {
		let mut supported = 0;
		// SAFETY: `physical` is one of the instance's devices, `family` one
		// of its families, the surface is live and `supported` writable.
		check(unsafe { (self.functions.support)(physical, family, self.handle, &mut supported) })?;
		Ok(supported != 0)
	}

	pub(super) fn handle(&self) -> RawSurface {
		self.handle
	}

	/// The swapchain to make on `physical`, one of the instance's devices,
	/// for a window of `window` pixels, in FIFO_LATEST_READY only when
	/// `latest_ready`, the device made able to; `Error::Unfit` says why none
	/// suits.
	pub(crate) fn plan(
		&self,
		physical: RawPhysicalDevice,
		window: [u32; 2],
		latest_ready: bool,
	) -> Result<Plan, Error> {
		let (functions, handle) = (&self.functions, self.handle);
		let mut capabilities = Capabilities::default();
		// SAFETY: `physical` is one of the instance's devices, the surface is
		// live and `capabilities` writable.
		check(unsafe { (functions.capabilities)(physical, handle, &mut capabilities) })?;
		let none = SurfaceFormat {
			format: 0,
			color_space: 0,
		};
		let formats = enumerate(none, |count, formats| {
			// SAFETY: as above, and `enumerate` passes room for `count`.
			unsafe { (functions.formats)(physical, handle, count, formats) }
		})?;
		let mut modes = enumerate(0, |count, modes| {
			// SAFETY: as above.
			unsafe { (functions.modes)(physical, handle, count, modes) }
		})?;
		// Listed whether or not the device was made able to use it.
		modes.retain(|&mode| latest_ready || mode != FIFO_LATEST_READY);
		plan(&capabilities, &formats, &modes, window).map_err(Error::Unfit)
	}
}

impl Drop for Surface {
	fn drop(&mut self) {
		// SAFETY: the surface is live, made with this live instance, and
		// nothing made from it is left.
		unsafe { (self.functions.destroy)(self.instance.handle(), self.handle, ptr::null()) };
	}
}

#[cfg(test)]
#[path = "surface_table_tests.rs"]
mod table_tests;
