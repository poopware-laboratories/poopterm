//! Platform-specific window tweaks.
// Calls into C or the kernel; docs/unsafe.md lists each block.
#![allow(unsafe_code)]
use winit::window::{Window, WindowAttributes};

/// The app id `--app-id` chose, set once at startup.
static APP_ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Sets the app id [`identify`] gives windows; only the first call counts.
pub(crate) fn set_app_id(id: String) {
	let _ = APP_ID.set(id);
}

/// The app id windows get: the one set, or `poopterm`.
#[cfg(any(
	target_os = "linux",
	target_os = "dragonfly",
	target_os = "freebsd",
	target_os = "netbsd",
	target_os = "openbsd"
))]
fn app_id() -> &'static str {
	APP_ID.get().map_or("poopterm", String::as_str)
}

/// Tags windows with Wayland app_id and X11 WM_CLASS `poopterm`, or the
/// `--app-id` given. Desktops match `poopterm` to `poopterm.desktop` for
/// the window's icon, name, and dock pinning.
#[cfg(any(
	target_os = "linux",
	target_os = "dragonfly",
	target_os = "freebsd",
	target_os = "netbsd",
	target_os = "openbsd"
))]
pub(crate) fn identify(attributes: WindowAttributes) -> WindowAttributes {
	use winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
	let id = app_id();
	let attributes = WindowAttributesExtWayland::with_name(attributes, id, id);
	WindowAttributesExtX11::with_name(attributes, id, id)
}

/// Other platforms identify windows by their app bundle.
#[cfg(not(any(
	target_os = "linux",
	target_os = "dragonfly",
	target_os = "freebsd",
	target_os = "netbsd",
	target_os = "openbsd"
)))]
pub(crate) fn identify(attributes: WindowAttributes) -> WindowAttributes {
	attributes
}

/// Where the background is drawn translucent (`render::translucency`), in
/// a window made transparent: tells the compositor whether it is opaque
/// after all, so at full opacity it need not draw what is behind it.
#[cfg(any(
	target_os = "linux",
	target_os = "dragonfly",
	target_os = "freebsd",
	target_os = "netbsd",
	target_os = "openbsd"
))]
pub(crate) fn set_window_opacity(window: &Window, opacity: usize) {
	window.set_transparent(crate::render::translucency::translucent(opacity));
}

/// Shows the window at `opacity` percent, with the desktop behind blurred
/// if `blur` is on (`crate::blur::mac_look`): fading the whole window, or,
/// blurred, its content over a clear backing.
#[cfg(target_os = "macos")]
pub(crate) fn set_window_opacity(window: &Window, opacity: usize, blur: bool) {
	use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
	let Ok(handle) = window.window_handle() else {
		return;
	};
	let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
		return;
	};
	let view = handle.ns_view.as_ptr().cast::<objc2::runtime::AnyObject>();
	// SAFETY: `view` is the live NSView winit gave for this window, and
	// `window` takes nothing and returns its NSWindow or nil.
	let native_window: *mut objc2::runtime::AnyObject = unsafe { objc2::msg_send![view, window] };
	if native_window.is_null() {
		return;
	}
	let look = crate::blur::mac_look(opacity, blur);
	// SAFETY: a live NSWindow, checked above; `setAlphaValue:` takes a
	// CGFloat and returns nothing.
	let _: () = unsafe { objc2::msg_send![native_window, setAlphaValue: look.window_alpha] };
	// The content fades through the view's layer, which is the renderer's
	// own where it hosts one: AppKit does not carry a view's alpha there.
	// SAFETY: the live view; `layer` returns its layer or nil.
	let layer: *mut objc2::runtime::AnyObject = unsafe { objc2::msg_send![view, layer] };
	if !layer.is_null() {
		let opacity = look.content_alpha as f32;
		// SAFETY: a live CALayer, checked above; `setOpacity:` takes a float.
		let _: () = unsafe { objc2::msg_send![layer, setOpacity: opacity] };
	}
	// SAFETY: a live NSWindow; `isOpaque` takes nothing and returns a BOOL.
	let was_opaque: bool = unsafe { objc2::msg_send![native_window, isOpaque] };
	// A window never blurred keeps its backing as the system made it.
	if was_opaque && look.opaque {
		return;
	}
	// SAFETY: a live NSWindow; `setOpaque:` takes a BOOL.
	let _: () = unsafe { objc2::msg_send![native_window, setOpaque: look.opaque] };
	let color: *mut objc2::runtime::AnyObject = if look.opaque {
		// SAFETY: a class method of NSColor that takes nothing and returns a
		// color.
		unsafe { objc2::msg_send![objc2::class!(NSColor), windowBackgroundColor] }
	} else {
		// SAFETY: as above.
		unsafe { objc2::msg_send![objc2::class!(NSColor), clearColor] }
	};
	// SAFETY: a live NSWindow; `setBackgroundColor:` takes an NSColor.
	let _: () = unsafe { objc2::msg_send![native_window, setBackgroundColor: color] };
	// SAFETY: a live NSWindow; `windowNumber` takes nothing and returns an
	// NSInteger.
	let number: isize = unsafe { objc2::msg_send![native_window, windowNumber] };
	if let Ok(number) = u32::try_from(number) {
		set_background_blur(number, look.radius);
	}
}

/// Blurs what is behind window `number` by `radius` points, zero for not at
/// all, through the window server's own background blur. It has no public
/// call, so the two symbols are looked up, and a system without them keeps
/// the window unblurred.
#[cfg(target_os = "macos")]
fn set_background_blur(number: u32, radius: i32) {
	use crate::sys::dl::any_symbol;
	use std::ffi::c_void;
	type Connection = extern "C" fn() -> i32;
	type SetRadius = extern "C" fn(i32, u32, i32) -> i32;
	let (Some(connection), Some(set)) = (
		any_symbol(c"CGSMainConnectionID"),
		any_symbol(c"CGSSetWindowBackgroundBlurRadius"),
	) else {
		return;
	};
	// SAFETY: `int CGSMainConnectionID(void)`, a function pointer's size.
	let connection =
		unsafe { std::mem::transmute::<std::ptr::NonNull<c_void>, Connection>(connection) };
	// SAFETY: `CGError CGSSetWindowBackgroundBlurRadius(int, uint32_t, int)`.
	let set = unsafe { std::mem::transmute::<std::ptr::NonNull<c_void>, SetRadius>(set) };
	// The error is ignored: the window then just stays unblurred.
	set(connection(), number, radius);
}

/// The mouse buttons the system says are held right now (bit 0 is the left
/// button), or `None` where the window system always delivers releases.
#[cfg(target_os = "macos")]
pub(crate) fn held_mouse_buttons() -> Option<usize> {
	// SAFETY: `pressedMouseButtons` is a class method of `NSEvent` that takes
	// no arguments and returns an `NSUInteger`; it reads state and is safe to
	// call from the main thread, where the pointer events are handled.
	Some(unsafe { objc2::msg_send![objc2::class!(NSEvent), pressedMouseButtons] })
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn held_mouse_buttons() -> Option<usize> {
	None
}

/// This process's real user ID, which names its runtime files and finds
/// its account.
pub(crate) use crate::sys::user::uid;

#[cfg(all(test, target_os = "linux"))]
mod tests {
	use super::{app_id, set_app_id};

	// The only test that sets the app id, so the order below holds.
	#[test]
	fn windows_take_the_first_app_id_set_or_poopterm() {
		assert_eq!(app_id(), "poopterm", "nothing set yet");
		set_app_id("dropdown".into());
		assert_eq!(app_id(), "dropdown");
		set_app_id("later".into());
		assert_eq!(app_id(), "dropdown", "only the first call counts");
	}
}
