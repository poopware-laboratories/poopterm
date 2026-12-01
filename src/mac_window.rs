//! A macOS window's opacity and background blur: the AppKit calls that
//! give it a `blur::MacLook`, and the window server's blur.
// Calls into C or the kernel; docs/unsafe.md lists each block.
#![allow(unsafe_code)]
use crate::{blur::MacLook, sys::dl::any_symbol};
use objc2::{class, msg_send, runtime::AnyObject};
use std::{ffi::c_void, mem::transmute, ptr::NonNull};

/// Gives the window of `view` this `look`, asking `server` for the radius
/// by the window's number. A window never blurred keeps its backing as the
/// system made it.
///
/// # Safety
///
/// `view` is a live `NSView`, used from the main thread.
pub(crate) unsafe fn apply(view: *mut AnyObject, look: MacLook, server: impl FnOnce(u32, i32)) {
	// SAFETY: `window` takes nothing and returns the view's NSWindow or nil.
	let window: *mut AnyObject = unsafe { msg_send![view, window] };
	if window.is_null() {
		return;
	}
	// SAFETY: a live NSWindow, checked above; `setAlphaValue:` takes a
	// CGFloat and returns nothing.
	let _: () = unsafe { msg_send![window, setAlphaValue: look.window_alpha] };
	// The content fades through the view's layer, which is the renderer's
	// own where it hosts one: AppKit does not carry a view's alpha there.
	// SAFETY: `layer` takes nothing and returns the view's CALayer or nil.
	let layer: *mut AnyObject = unsafe { msg_send![view, layer] };
	if !layer.is_null() {
		// SAFETY: a live CALayer, checked above; `setOpacity:` takes a float.
		let _: () = unsafe { msg_send![layer, setOpacity: look.content_alpha as f32] };
	}
	// SAFETY: `isOpaque` takes nothing and returns a BOOL.
	let was_opaque: bool = unsafe { msg_send![window, isOpaque] };
	if was_opaque && look.opaque {
		return;
	}
	// SAFETY: `setOpaque:` takes a BOOL.
	let _: () = unsafe { msg_send![window, setOpaque: look.opaque] };
	let color: *mut AnyObject = if look.opaque {
		// SAFETY: a class method of NSColor that takes nothing and returns a
		// color.
		unsafe { msg_send![class!(NSColor), windowBackgroundColor] }
	} else {
		// SAFETY: as above.
		unsafe { msg_send![class!(NSColor), clearColor] }
	};
	// SAFETY: `setBackgroundColor:` takes an NSColor.
	let _: () = unsafe { msg_send![window, setBackgroundColor: color] };
	// SAFETY: `windowNumber` takes nothing and returns an NSInteger.
	let number: isize = unsafe { msg_send![window, windowNumber] };
	// A window not on screen has no number the window server knows.
	if let Some(number) = u32::try_from(number).ok().filter(|&number| number > 0) {
		server(number, look.radius);
	}
}

type Connection = extern "C" fn() -> i32;
type SetRadius = extern "C" fn(i32, u32, i32) -> i32;

/// Blurs what is behind window `number` by `radius` points, zero for not at
/// all, through the window server's own background blur. It has no public
/// call, so the two symbols are looked up, and a system without them keeps
/// the window unblurred.
pub(crate) fn background_blur(number: u32, radius: i32) {
	set_radius(any_symbol, number, radius);
}

/// [`background_blur`] with the symbols `lookup` finds: the server's
/// error, or `None` without the symbols.
fn set_radius(
	lookup: impl Fn(&std::ffi::CStr) -> Option<NonNull<c_void>>,
	number: u32,
	radius: i32,
) -> Option<i32> {
	let connection = lookup(c"CGSMainConnectionID")?;
	let set = lookup(c"CGSSetWindowBackgroundBlurRadius")?;
	// SAFETY: `int CGSMainConnectionID(void)`, a function pointer's size.
	let connection = unsafe { transmute::<NonNull<c_void>, Connection>(connection) };
	// SAFETY: `CGError CGSSetWindowBackgroundBlurRadius(int, uint32_t, int)`.
	let set = unsafe { transmute::<NonNull<c_void>, SetRadius>(set) };
	Some(set(connection(), number, radius))
}

#[cfg(test)]
#[path = "mac_window_tests.rs"]
mod tests;
