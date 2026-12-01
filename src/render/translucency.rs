//! Window opacity drawn per pixel, where the window system composites the
//! window with its alpha (Linux and the BSDs), rather than fading the
//! whole window (macOS): the background and the wallpaper at the opacity
//! chosen, text and chrome opaque.
//!
//! A frame's colors are `0x__RRGGBB`. Their top byte, unused until now and
//! zero in every color drawn, says how *clear* the pixel is: `255 -
//! alpha`. So every color stays opaque unless the background marks it,
//! the blending that draws text over it makes it opaque again, and frames
//! of opaque windows are unchanged. Presenters turn it into the
//! premultiplied ARGB window systems composite ([`premultiply`]).
use super::blend::blend;

/// Whether opacity is drawn into the window's pixels here.
pub(crate) const PER_PIXEL: bool = cfg!(any(
	target_os = "linux",
	target_os = "dragonfly",
	target_os = "freebsd",
	target_os = "netbsd",
	target_os = "openbsd"
));

/// Whether the window's opacity can be set here: per pixel, or on macOS
/// for the whole window.
pub(crate) const ADJUSTABLE: bool = PER_PIXEL || cfg!(target_os = "macos");

/// A pixel with nothing of it shown: the wallpaper's area before a
/// translucent wallpaper is placed over it.
pub(crate) const CLEAR: u32 = 0xff00_0000;

/// Whether a window at `opacity` percent shows what is behind it.
#[cfg_attr(
	not(any(
		target_os = "linux",
		target_os = "dragonfly",
		target_os = "freebsd",
		target_os = "netbsd",
		target_os = "openbsd"
	)),
	allow(dead_code, reason = "only windows drawn per pixel ask")
)]
pub(crate) fn translucent(opacity: usize) -> bool {
	opacity < 100
}

/// The alpha of `opacity` percent, rounded; more than 100 is opaque.
pub(crate) fn alpha(opacity: usize) -> u8 {
	((opacity.min(100) * 255 + 50) / 100) as u8
}

/// The background's alpha for `opacity` percent: opaque unless the
/// window shows its pixels' alpha (`shown`), which a window system without
/// a compositor, or a presenter without alpha, does not.
pub(crate) fn background_alpha(opacity: usize, shown: bool) -> u8 {
	if shown { alpha(opacity) } else { u8::MAX }
}

/// The window background `color` for `opacity` percent, marked
/// translucent only where the window shows its pixels' alpha (`shown`).
pub(crate) fn background(color: u32, opacity: usize, shown: bool) -> u32 {
	mark(color, background_alpha(opacity, shown))
}

/// `color` marked as drawn at `alpha`.
pub(crate) fn mark(color: u32, alpha: u8) -> u32 {
	color & 0xff_ffff | u32::from(u8::MAX - alpha) << 24
}

/// The alpha `pixel` of a frame is drawn at.
pub(crate) fn alpha_of(pixel: u32) -> u8 {
	u8::MAX - (pixel >> 24) as u8
}

/// `pixel` of a frame as premultiplied `0xAARRGGBB`, what `wl_shm`'s
/// ARGB8888, 32-bit X11 visuals and Vulkan's pre-multiplied composite
/// alpha take.
#[inline(always)]
#[cfg_attr(
	not(any(target_os = "linux", target_os = "freebsd")),
	allow(dead_code, reason = "only our presenters show alpha")
)]
pub(crate) fn premultiplied(pixel: u32) -> u32 {
	let alpha = u32::from(alpha_of(pixel));
	let channel = |shift: u32| (((pixel >> shift & 0xff) * alpha + 127) / 255) << shift;
	alpha << 24 | channel(16) | channel(8) | channel(0)
}

/// Copies `pixels` of a frame into `out` as [`premultiplied`] ARGB, as many
/// as the shorter holds.
#[cfg_attr(
	not(any(target_os = "linux", target_os = "freebsd")),
	allow(dead_code, reason = "only our presenters show alpha")
)]
pub(crate) fn premultiply(pixels: &[u32], out: &mut [u32]) {
	for (out, &pixel) in out.iter_mut().zip(pixels) {
		*out = premultiplied(pixel);
	}
}

/// Copies `pixels` of a frame into `out` with full alpha, for a window
/// that shows alpha but should not, as many as the shorter holds.
pub(crate) fn opaque(pixels: &[u32], out: &mut [u32]) {
	for (out, &pixel) in out.iter_mut().zip(pixels) {
		*out = pixel | 0xff00_0000;
	}
}

/// Copies `pixels` into a window buffer that does not show alpha as ours
/// is meant: with full alpha where windows are made transparent, which
/// a 32-bit X11 visual would take as alpha, else as they are.
pub(crate) fn copy_opaque(pixels: &[u32], out: &mut [u32]) {
	if PER_PIXEL {
		return opaque(pixels, out);
	}
	let len = pixels.len().min(out.len());
	out[..len].copy_from_slice(&pixels[..len]);
}

/// `above`, a straight-alpha `0xAARRGGBB` image pixel, placed over
/// `below`, a frame's pixel: blended as ever over an opaque pixel, and over
/// a translucent one composited, so a translucent wallpaper or an image's
/// clear pixels keep the background as clear as it was.
#[inline]
pub(crate) fn over(below: u32, above: u32) -> u32 {
	let a = above >> 24;
	if a == 0 {
		return below;
	}
	if below >> 24 == 0 {
		return blend(below, above & 0xff_ffff, a);
	}
	let b = u32::from(alpha_of(below));
	let alpha = a + (b * (255 - a) + 127) / 255;
	let total = alpha * 255;
	let channel = |shift: u32| {
		let (fg, bg) = (above >> shift & 0xff, below >> shift & 0xff);
		((fg * a * 255 + bg * b * (255 - a) + total / 2) / total) << shift
	};
	mark(channel(16) | channel(8) | channel(0), alpha as u8)
}
