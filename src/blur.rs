//! Background blur behind a translucent window: whether to ask the window
//! system for it, which Wayland protocol asks and for what region, and how
//! a macOS window is faded so the desktop behind shows blurred. The calls
//! are in `present::wayland::blur`, `present::x11::blur` and `platform`.

/// Whether blur is asked for: turned on, and the window translucent. An
/// opaque window asks for none, as nothing behind it shows.
pub(crate) fn wanted(enabled: bool, opacity: usize) -> bool {
	enabled && opacity < 100
}

/// The `ext-background-effect-v1` global.
#[cfg_attr(
	not(any(test, target_os = "linux", target_os = "freebsd")),
	expect(dead_code, reason = "only Wayland compositors are asked")
)]
pub(crate) const EXT_MANAGER: &[u8] = b"ext_background_effect_manager_v1";
/// The global of KDE's blur protocol.
#[cfg_attr(
	not(any(test, target_os = "linux", target_os = "freebsd")),
	expect(dead_code, reason = "only Wayland compositors are asked")
)]
pub(crate) const KDE_MANAGER: &[u8] = b"org_kde_kwin_blur_manager";

/// The Wayland protocol that asks for blur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
	not(any(test, target_os = "linux", target_os = "freebsd")),
	expect(dead_code, reason = "only Wayland compositors are asked")
)]
pub(crate) enum Protocol {
	Ext,
	Kde,
}

/// The protocol to use on a compositor offering `globals`: the standard
/// one when it is offered and said it can blur (`ext_blurs`), else KDE's.
#[cfg_attr(
	not(any(test, target_os = "linux", target_os = "freebsd")),
	expect(dead_code, reason = "only Wayland compositors are asked")
)]
pub(crate) fn protocol<'a>(
	globals: impl IntoIterator<Item = &'a [u8]>,
	ext_blurs: bool,
) -> Option<Protocol> {
	let (mut ext, mut kde) = (false, false);
	for global in globals {
		ext |= global == EXT_MANAGER;
		kde |= global == KDE_MANAGER;
	}
	if ext && ext_blurs {
		return Some(Protocol::Ext);
	}
	kde.then_some(Protocol::Kde)
}

/// The Wayland region blurred, `[x, y, width, height]` in surface
/// coordinates: all of any surface, as compositors clip it to the surface.
#[cfg_attr(
	not(any(test, target_os = "linux", target_os = "freebsd")),
	expect(dead_code, reason = "only Wayland compositors are asked")
)]
pub(crate) const REGION: [i32; 4] = [0, 0, i32::MAX, i32::MAX];

/// The radius macOS blurs with, in points.
#[cfg_attr(
	not(any(test, target_os = "macos")),
	expect(dead_code, reason = "only macOS windows take this look")
)]
pub(crate) const MAC_RADIUS: i32 = 20;

/// How a macOS window shows its opacity and blur.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
	not(any(test, target_os = "macos")),
	expect(dead_code, reason = "only macOS windows take this look")
)]
pub(crate) struct MacLook {
	/// `-[NSWindow setAlphaValue:]`.
	pub window_alpha: f64,
	/// `-[CALayer setOpacity:]` of the content view's layer.
	pub content_alpha: f64,
	/// `-[NSWindow setOpaque:]`.
	pub opaque: bool,
	/// The window server's background blur radius; zero for none.
	pub radius: i32,
}

/// The look of a window at `opacity` percent with blur turned on or not.
/// The system blurs only behind a window that is not opaque, through the
/// alpha of what is drawn in it, never through the window's own fade: so a
/// blurred window fades its content instead.
#[cfg_attr(
	not(any(test, target_os = "macos")),
	expect(dead_code, reason = "only macOS windows take this look")
)]
pub(crate) fn mac_look(opacity: usize, blur: bool) -> MacLook {
	let alpha = opacity as f64 / 100.0;
	if wanted(blur, opacity) {
		MacLook {
			window_alpha: 1.0,
			content_alpha: alpha,
			opaque: false,
			radius: MAC_RADIUS,
		}
	} else {
		MacLook {
			window_alpha: alpha,
			content_alpha: 1.0,
			opaque: true,
			radius: 0,
		}
	}
}

#[cfg(test)]
#[path = "blur_tests.rs"]
mod tests;
