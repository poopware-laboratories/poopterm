//! A shared library opened at run time on Windows: the Vulkan loader.
//! Mirrors the Unix `dl` contract (`Library::open`, `symbol`, drop closes)
//! over `LoadLibraryW`/`GetProcAddress`/`FreeLibrary`.
// Calls into the Windows loader; docs/unsafe.md lists each block.
#![allow(unsafe_code)]
use std::{
	ffi::{CStr, OsString, c_void},
	os::windows::ffi::OsStrExt,
	ptr::NonNull,
};

#[link(name = "kernel32")]
unsafe extern "system" {
	#[cfg(test)]
	fn LoadLibraryW(name: *const u16) -> *mut c_void;
	fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
	fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
	fn FreeLibrary(module: *mut c_void) -> i32;
	fn GetLastError() -> u32;
	fn FormatMessageW(
		flags: u32,
		source: *const c_void,
		message_id: u32,
		language_id: u32,
		buffer: *mut *mut u16,
		size: u32,
		arguments: *mut c_void,
	) -> u32;
	fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

/// An open library, closed when dropped.
pub(crate) struct Library(NonNull<c_void>);

impl Library {
	/// The library `name`, or why the Windows loader could not open it.
	#[cfg(test)]
	pub(crate) fn open(name: &CStr) -> Result<Self, String> {
		let buffer = wide_name(name);
		// SAFETY: `buffer` is a NUL-terminated UTF-16 name that outlives the
		// call. Opening runs the library's initializers, which for these
		// libraries is what loading them is for. Binding every symbol is
		// left to callers, as on Unix.
		let handle = unsafe { LoadLibraryW(buffer.as_ptr()) };
		NonNull::new(handle)
			.map(Self)
			.ok_or_else(|| last_error(name))
	}

	/// Open a library from the system directory only. The Vulkan loader is
	/// installed there; opening it by name would otherwise search the
	/// application and current directories, where a planted `vulkan-1.dll`
	/// could be loaded instead.
	pub(crate) fn open_system(name: &CStr) -> Result<Self, String> {
		/// `LOAD_LIBRARY_SEARCH_SYSTEM32`.
		const SYSTEM32: u32 = 0x0000_0800;
		let buffer = wide_name(name);
		// SAFETY: `buffer` is NUL-terminated UTF-16 and outlives the call;
		// the flags restrict the search to the system directory.
		let handle = unsafe { LoadLibraryExW(buffer.as_ptr(), std::ptr::null_mut(), SYSTEM32) };
		NonNull::new(handle)
			.map(Self)
			.ok_or_else(|| last_error(name))
	}

	/// The address of the symbol `name`, if the library has it.
	pub(crate) fn symbol(&self, name: &CStr) -> Option<NonNull<c_void>> {
		// SAFETY: the handle stays open while `self` lives, and `name` is a
		// C string.
		NonNull::new(unsafe { GetProcAddress(self.0.as_ptr(), name.as_ptr().cast()) })
	}
}

impl Drop for Library {
	fn drop(&mut self) {
		// SAFETY: the handle is open, and nothing taken from the library
		// outlives `self` (an instance owns the entry that owns this).
		unsafe { FreeLibrary(self.0.as_ptr()) };
	}
}

/// The `name` as UTF-16 units, without a terminator.
fn wide(name: &CStr) -> Vec<u16> {
	OsString::from(name.to_string_lossy().into_owned())
		.encode_wide()
		.collect()
}

/// The `name` as NUL-terminated UTF-16 units.
fn wide_name(name: &CStr) -> Vec<u16> {
	let mut name = wide(name);
	name.push(0);
	name
}

/// Why the last `LoadLibraryW` on this thread failed, naming `name`.
fn last_error(name: &CStr) -> String {
	// SAFETY: `GetLastError` takes no arguments and cannot fail.
	let code = unsafe { GetLastError() };
	const FORMAT_MESSAGE_ALLOCATE_BUFFER: u32 = 0x0000_0100;
	const FORMAT_MESSAGE_FROM_SYSTEM: u32 = 0x0000_1000;
	const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x0000_0200;
	let mut message: *mut u16 = std::ptr::null_mut();
	// SAFETY: with FORMAT_MESSAGE_ALLOCATE_BUFFER the system writes the
	// buffer pointer into `message` and allocates with `LocalAlloc`; it is
	// freed below with LocalFree. Arguments is null, as no inserts are used.
	let written = unsafe {
		FormatMessageW(
			FORMAT_MESSAGE_ALLOCATE_BUFFER | FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
			std::ptr::null(),
			code,
			0,
			std::ptr::addr_of_mut!(message),
			0,
			std::ptr::null_mut(),
		)
	};
	let text = if written != 0 && !message.is_null() {
		// SAFETY: `written` counts the UTF-16 units the system wrote,
		// excluding the terminator, into the buffer it allocated.
		let slice = unsafe { std::slice::from_raw_parts(message, written as usize) };
		String::from_utf16_lossy(slice).trim().to_owned()
	} else {
		String::new()
	};
	if !message.is_null() {
		// SAFETY: `message` is the buffer `FormatMessageW` allocated above.
		unsafe { LocalFree(message.cast()) };
	}
	if text.is_empty() {
		format!("{} (error {code})", name.to_string_lossy())
	} else {
		format!("{}: {text}", name.to_string_lossy())
	}
}

#[cfg(test)]
#[path = "dl_windows_tests.rs"]
mod tests;
