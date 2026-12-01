//! Partial redraws: restoring the background under changed rows, drawing
//! only damaged rows, and presenting changed pixel rows to the window.
use super::{
	canvas::{merge_bands, scroll_pixels},
	*,
};
use crate::render::{
	background::{fill, wallpaper},
	damage::GridDamage,
	painter::Painter,
	pen::Pen,
	translucency::copy_opaque,
};

impl App {
	/// Updates the previous frame's pixels: shifts scrolled rows, redraws
	/// damaged rows and the tab and status bars. Returns the changed pixel
	/// rows as `(start, end)` bands.
	pub(super) fn compose_damaged(
		&mut self,
		p: &mut Painter,
		damage: &GridDamage,
	) -> Vec<(usize, usize)> {
		let scale = self.scale();
		let (top, ch, width) = (self.top, self.ch, p.width);
		// With vertical tabs, grid rows are redrawn right of the sidebar only.
		let sidebar = self.sidebar_extent();
		let grid_bottom = (top + self.frame.rows * ch).min(p.height);
		let mut bands = self.redraw_bars(p, scale);
		if damage.scroll > 0 {
			scroll_pixels(
				p.pixels,
				width,
				(top, grid_bottom),
				damage.scroll * ch,
				sidebar,
			);
			bands.push((top, grid_bottom));
		}
		for (row, _) in damage
			.rows
			.iter()
			.enumerate()
			.filter(|(_, damaged)| **damaged)
		{
			let y = top + row * ch;
			self.restore_background_from(p, y, ch, sidebar);
			bands.push((y, (y + ch).min(p.height)));
		}
		// The padding above and below the grid takes the first and last
		// rows' backgrounds; it is a few pixel rows, so repaint it always.
		let area = self.padding_area(width, p.height);
		let below = (area.y + area.height).max(grid_bottom);
		self.restore_background_from(p, area.y, top.saturating_sub(area.y), sidebar);
		self.restore_background_from(p, grid_bottom, below - grid_bottom, sidebar);
		bands.extend([(area.y, top), (grid_bottom, below)]);
		self.draw_terminal(p, scale, Some(&damage.rows));
		merge_bands(&mut bands);
		bands
	}

	/// Redraws the tab bar or the sidebar, if it changed, and the status
	/// bar, at a whole-number `scale`. Returns the pixel rows they changed.
	pub(super) fn redraw_bars(&mut self, p: &mut Painter, scale: usize) -> Vec<(usize, usize)> {
		let ui = self.ui_font(18.0 * scale as f32);
		let status_y = p.height.saturating_sub(self.status_height + self.border);
		let mut bands = vec![(status_y, p.height)];
		if self.sidebar_width() > 0 {
			bands.extend(self.redraw_sidebar_if_changed(p, ui));
		} else {
			self.restore_background(p, 0, self.top);
			self.draw_tab_bar(p, ui);
			bands.push((0, self.top.min(p.height)));
		}
		self.restore_background(p, status_y, self.status_height + self.border);
		self.draw_status_bar(p, scale, ui);
		self.draw_key_bar(p, scale, ui);
		bands
	}

	/// Repaints pixel rows `y..y + height` with the window background: the
	/// border rim, then the wallpaper or the theme background inside it.
	pub(super) fn restore_background(&mut self, p: &mut impl Pen, y: usize, height: usize) {
		self.restore_background_from(p, y, height, 0);
	}

	/// [`restore_background`](Self::restore_background) for the columns from
	/// `left` to the right edge.
	pub(super) fn restore_background_from(
		&mut self,
		p: &mut impl Pen,
		y: usize,
		height: usize,
		left: usize,
	) {
		let (border, edge, bg) = (self.border, self.theme.border, self.window_background());
		let Some(paper) = self.wallpaper.as_mut() else {
			return fill(p, (y, height), left, border, (edge, bg));
		};
		let image = paper.inside(p.size(), border, bg, self.wallpaper_strength);
		wallpaper(p, (y, height), left, border, edge, image);
	}
}

impl App {
	/// The theme's background as drawn: at the window's opacity where the
	/// renderer shows alpha, and opaque elsewhere.
	pub(super) fn window_background(&self) -> u32 {
		let opacity = self.preferences.opacity;
		crate::render::translucency::background(self.theme.bg, opacity, self.shows_alpha)
	}
}

/// Whether the window system keeps the window's pixels between presents.
/// X11 windows without backing store lose them when mapped or exposed, so
/// every present must send the whole image.
pub(super) fn keeps_contents(window: &Window) -> bool {
	use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
	!matches!(
		window.window_handle().map(|handle| handle.as_raw()),
		Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_))
	)
}

/// Copies the back buffer to the window. With `bands`, only those pixel rows
/// changed; they are copied alone when the window buffer still holds the
/// previous frame (age 1), and with `damage_only` reported as the only
/// damage.
pub(super) fn present(
	mut buffer: softbuffer::Buffer<'_, Arc<Window>, Arc<Window>>,
	pixels: &[u32],
	width: usize,
	bands: Option<&[(usize, usize)]>,
	damage_only: bool,
) {
	let len = buffer.len().min(pixels.len());
	match bands {
		Some(bands) if buffer.age() == 1 => {
			for &(start, end) in bands {
				let range = (start * width).min(len)..(end * width).min(len);
				copy_opaque(&pixels[range.clone()], &mut buffer[range]);
			}
			let rects: Vec<softbuffer::Rect> = bands
				.iter()
				.filter_map(|&(start, end)| {
					Some(softbuffer::Rect {
						x: 0,
						y: start as u32,
						width: NonZeroU32::new(width as u32)?,
						height: NonZeroU32::new(end.saturating_sub(start) as u32)?,
					})
				})
				.collect();
			if !damage_only {
				let _ = buffer.present();
			} else if !rects.is_empty() {
				let _ = buffer.present_with_damage(&rects);
			}
		}
		_ => {
			copy_opaque(&pixels[..len], &mut buffer[..len]);
			let _ = buffer.present();
		}
	}
}
