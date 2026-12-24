//! The Vulkan loader's entry point, which finds every other function, and
//! the instance it creates.
use super::{
	call::{Error, check, enumerate, fixed_string},
	instance::Instance,
	surface::Platform,
	surface_types::EnumerateInstanceExtensionProperties,
	types::*,
	version::{api_version, requested},
};
use crate::sys::dl::Library;
use std::{
	ffi::CStr,
	mem::{size_of, transmute_copy},
	ptr,
};

/// The loader's name on each platform.
#[cfg(not(windows))]
pub(crate) const LOADER: &CStr = c"libvulkan.so.1";
#[cfg(windows)]
pub(crate) const LOADER: &CStr = c"vulkan-1.dll";

pub(crate) struct Entry {
	pub(super) get_instance_proc_addr: GetInstanceProcAddr,
	/// Kept open while the functions it gave are in use.
	pub(super) _library: Option<Library>,
}

impl Entry {
	/// The system's loader.
	pub(crate) fn load() -> Result<Self, Error> {
		#[cfg(windows)]
		let library = Library::open_system(LOADER);
		#[cfg(not(windows))]
		let library = Library::open(LOADER);
		Self::from_library(library.map_err(Error::NoLoader)?)
	}

	pub(crate) fn from_library(library: Library) -> Result<Self, Error> {
		const NAME: &CStr = c"vkGetInstanceProcAddr";
		let symbol = library.symbol(NAME).ok_or(Error::Missing(NAME))?;
		// SAFETY: a Vulkan loader exports vkGetInstanceProcAddr with this type,
		// and a function pointer is the size of a data pointer here.
		let get_instance_proc_addr = unsafe { transmute_copy(&symbol) };
		Ok(Self {
			get_instance_proc_addr,
			_library: Some(library),
		})
	}

	/// The function `name` of `instance`, which is live, or the global
	/// function `name` when `instance` is null.
	pub(crate) fn function(
		&self,
		instance: RawInstance,
		name: &'static CStr,
	) -> Result<VoidFunction, Error> {
		// SAFETY: the loader's own function, given a live or null instance and
		// a C string.
		unsafe { (self.get_instance_proc_addr)(instance, name.as_ptr()) }.ok_or(Error::Missing(name))
	}

	/// The Vulkan version the loader offers; a 1.0 loader lacks the call.
	pub(crate) fn version(&self) -> Result<u32, Error> {
		let Ok(function) = self.function(RawInstance::NULL, c"vkEnumerateInstanceVersion") else {
			return Ok(api_version(1, 0));
		};
		// SAFETY: the function the loader returned for this name has this type.
		let enumerate: EnumerateInstanceVersion = unsafe { cast(function) };
		let mut version = 0;
		// SAFETY: `version` is writable.
		check(unsafe { enumerate(&mut version) })?;
		Ok(version)
	}

	/// The instance extensions the loader and its drivers offer.
	pub(crate) fn instance_extensions(&self) -> Result<Vec<String>, Error> {
		let function = self.function(RawInstance::NULL, c"vkEnumerateInstanceExtensionProperties")?;
		// SAFETY: the function the loader returned for this name has this type.
		let list: EnumerateInstanceExtensionProperties = unsafe { cast(function) };
		let none = ExtensionProperties {
			extension_name: [0; 256],
			spec_version: 0,
		};
		let extensions = enumerate(none, |count, extensions| {
			// SAFETY: `enumerate` passes room for `count` extensions, and no
			// layer.
			unsafe { list(ptr::null(), count, extensions) }
		})?;
		Ok(
			(extensions.iter())
				.map(|extension| fixed_string(&extension.extension_name))
				.collect(),
		)
	}

	/// An instance named `application`, asking for the newest version the
	/// renderer uses, that draws offscreen.
	pub(crate) fn create_instance(self, application: &CStr) -> Result<Instance, Error> {
		self.create(application, None)
	}

	/// An instance as [`Self::create_instance`] makes, that also makes
	/// surfaces for windows of `platform`; `Error::Missing` names the first
	/// extension for it that the loader lacks.
	pub(crate) fn create_window_instance(
		self,
		application: &CStr,
		platform: Platform,
	) -> Result<Instance, Error> {
		let offered = self.instance_extensions()?;
		let lacked = (platform.extensions().into_iter()).find(|name| {
			!offered
				.iter()
				.any(|offered| offered.as_bytes() == name.to_bytes())
		});
		if let Some(name) = lacked {
			return Err(Error::Missing(name));
		}
		self.create(application, Some(platform))
	}

	fn create(self, application: &CStr, platform: Option<Platform>) -> Result<Instance, Error> {
		let loader = self.version()?;
		let api = requested(loader).ok_or(Error::TooOld(loader))?;
		// SAFETY: the function the loader returned for this name has this type.
		let create: CreateInstance =
			unsafe { cast(self.function(RawInstance::NULL, c"vkCreateInstance")?) };
		let extensions = platform.map_or(Vec::new(), |platform| {
			(platform.extensions().iter())
				.map(|name| name.as_ptr())
				.collect()
		});
		let application = ApplicationInfo {
			s_type: STRUCTURE_TYPE_APPLICATION_INFO,
			next: ptr::null(),
			application_name: application.as_ptr(),
			application_version: 0,
			engine_name: application.as_ptr(),
			engine_version: 0,
			api_version: api,
		};
		let info = InstanceCreateInfo {
			s_type: STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
			next: ptr::null(),
			flags: 0,
			application_info: &application,
			enabled_layer_count: 0,
			enabled_layer_names: ptr::null(),
			enabled_extension_count: extensions.len() as u32,
			enabled_extension_names: extensions.as_ptr(),
		};
		let mut handle = RawInstance::NULL;
		// SAFETY: `info` and the strings it points to outlive the call, and
		// `handle` is writable.
		check(unsafe { create(&info, ptr::null(), &mut handle) })?;
		Instance::new(self, handle, api, platform)
	}
}

/// `load!(function, c"vkName")`: the function `function` finds for the
/// name, as the type the specification gives it, which must be the type of
/// the field it fills. Returns early with the error when it is missing.
macro_rules! load {
	($function:expr, $name:literal) => {{
		let found = $function($name)?;
		// SAFETY: the function the loader returned for this name has the
		// type the specification declares, and that is the field's type.
		unsafe { $crate::gpu::vk::entry::cast(found) }
	}};
}
pub(crate) use load;

/// `load_optional!(function, c"vkName")`: like [`load!`], but `None` when
/// the driver lacks the function.
macro_rules! load_optional {
	($function:expr, $name:literal) => {
		$function($name).ok().map(|found| {
			// SAFETY: as in `load!`.
			unsafe { $crate::gpu::vk::entry::cast(found) }
		})
	};
}
pub(crate) use load_optional;

/// `function` as the type `F` the specification gives it.
///
/// # Safety
///
/// `F` must be the type of the function the loader returned.
pub(crate) unsafe fn cast<F: Copy>(function: VoidFunction) -> F {
	const { assert!(size_of::<F>() == size_of::<VoidFunction>()) };
	// SAFETY: both are function pointers of one size, and the caller vouches
	// for the type.
	unsafe { transmute_copy(&function) }
}
