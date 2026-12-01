//! What swapchain to make for a surface: its format, present mode, size,
//! image count and alpha, chosen from what the surface supports as plain
//! data, so the choice is tested without a driver.
use super::image::Format;
use crate::render::translucency::PER_PIXEL;

/// `VK_FORMAT_UNDEFINED`, which a surface lists alone to take any format.
const UNDEFINED: i32 = 0;
/// `VK_COLOR_SPACE_SRGB_NONLINEAR_KHR`: values as software writes them.
pub(crate) const SRGB_NONLINEAR: i32 = 0;
/// `VkPresentModeKHR`.
pub(crate) const MAILBOX: i32 = 1;
pub(crate) const FIFO: i32 = 2;
/// `VK_PRESENT_MODE_FIFO_LATEST_READY_KHR`: FIFO that shows the newest
/// frame ready at each refresh, dropping older ones, as mailbox does.
pub(crate) const FIFO_LATEST_READY: i32 = 1_000_361_000;
/// `VkCompositeAlphaFlagBitsKHR`.
pub(crate) const OPAQUE: u32 = 1;
pub(crate) const PRE_MULTIPLIED: u32 = 2;
pub(crate) const POST_MULTIPLIED: u32 = 4;
pub(crate) const INHERIT: u32 = 8;
/// `VK_IMAGE_USAGE_TRANSFER_DST_BIT` and `_COLOR_ATTACHMENT_BIT`: frames
/// are drawn into the images, or copied in when software drew them.
pub(crate) const USAGE: u32 = 0x2 | 0x10;

/// What a surface supports: `VkSurfaceCapabilitiesKHR`, as the driver
/// writes it.
#[repr(C)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Capabilities {
	pub min_images: u32,
	/// Zero for no limit.
	pub max_images: u32,
	/// `u32::MAX` twice when the swapchain sets the size, as on Wayland.
	pub current_extent: [u32; 2],
	pub min_extent: [u32; 2],
	pub max_extent: [u32; 2],
	pub max_layers: u32,
	pub transforms: u32,
	pub current_transform: u32,
	pub alpha: u32,
	pub usage: u32,
}

/// `VkSurfaceFormatKHR`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SurfaceFormat {
	pub format: i32,
	pub color_space: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
	pub format: Format,
	pub mode: i32,
	pub extent: [u32; 2],
	pub images: u32,
	pub transform: u32,
	pub alpha: u32,
}

impl Plan {
	/// Whether the window system composites the swapchain's images with
	/// their alpha, as the GPU blends it: premultiplied.
	pub(crate) fn translucent(&self) -> bool {
		self.alpha == PRE_MULTIPLIED
	}

	/// The swapchain made from it, holding `images` images, as the
	/// Diagnostics page lists it.
	pub(crate) fn facts(&self, images: usize) -> crate::gpu::facts::Swapchain {
		crate::gpu::facts::Swapchain {
			format: self.format.name(),
			mode: self.mode,
			images: u32::try_from(images).unwrap_or(u32::MAX),
		}
	}
}

/// Why no swapchain suits the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unfit {
	/// The window has no area, as when minimized: draw nothing for now.
	Hidden,
	/// No 8-bit UNORM format in sRGB nonlinear values, which the shaders
	/// blend in as software does.
	Format,
	/// Images cannot be drawn to or copied into.
	Usage,
	/// No composite alpha at all, which a driver must not report.
	Alpha,
}

/// The composite alpha to make a swapchain with, of the `supported` ones:
/// for a `translucent` window, pre-multiplied, which the GPU's blending
/// writes; else, or without it, opaque first. Post-multiplied would
/// multiply premultiplied pixels again, and inherited is opaque where the
/// window's visual has no alpha, so a translucent window takes neither
/// over opaque. `None` when the surface supports none.
pub(crate) fn composite_alpha(supported: u32, translucent: bool) -> Option<u32> {
	let preferred = translucent.then_some(PRE_MULTIPLIED);
	(preferred.into_iter())
		.chain([OPAQUE, INHERIT, PRE_MULTIPLIED, POST_MULTIPLIED])
		.find(|&alpha| supported & alpha != 0)
}

/// The swapchain for a surface supporting `capabilities`, `formats` and
/// `modes`, in a window of `window` pixels.
pub(crate) fn plan(
	capabilities: &Capabilities,
	formats: &[SurfaceFormat],
	modes: &[i32],
	window: [u32; 2],
) -> Result<Plan, Unfit> {
	let extent = if capabilities.current_extent == [u32::MAX; 2] {
		let (min, max) = (capabilities.min_extent, capabilities.max_extent);
		// Not `clamp`, which panics when a broken driver reports min > max.
		[0, 1].map(|axis| window[axis].max(min[axis]).min(max[axis]))
	} else {
		capabilities.current_extent
	};
	if extent.contains(&0) {
		return Err(Unfit::Hidden);
	}
	if capabilities.usage & USAGE != USAGE {
		return Err(Unfit::Usage);
	}
	let alpha = composite_alpha(capabilities.alpha, PER_PIXEL).ok_or(Unfit::Alpha)?;
	let any = SurfaceFormat {
		format: UNDEFINED,
		color_space: SRGB_NONLINEAR,
	};
	let format = if formats == [any] {
		Format::Bgra
	} else {
		[Format::Bgra, Format::Rgba]
			.into_iter()
			.find(|&format| {
				let wanted = SurfaceFormat {
					format: format as i32,
					color_space: SRGB_NONLINEAR,
				};
				formats.contains(&wanted)
			})
			.ok_or(Unfit::Format)?
	};
	// Three let mailbox replace a queued frame while one shows; more only
	// take memory, a full window each.
	let images = capabilities.min_images.max(3);
	let max = capabilities.max_images;
	Ok(Plan {
		format,
		mode: [MAILBOX, FIFO_LATEST_READY]
			.into_iter()
			.find(|mode| modes.contains(mode))
			.unwrap_or(FIFO),
		extent,
		images: if max == 0 { images } else { images.min(max) },
		transform: capabilities.current_transform,
		alpha,
	})
}
