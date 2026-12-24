//! Main-window frame composition: background, tab bar, grid, overlays, status bar.
use super::*;
use super::{
	canvas::{DrawKey, Plan, pane_keys},
	renderer::after_shown,
	repaint::keeps_contents,
};
use std::time::{Duration, Instant};

use crate::{
	render::{
		grid::{GridView, draw_grid},
		painter::{ButtonStyle, Painter},
		pen::Pen,
		popover::draw_popover,
		scene::paint,
		status_bar::draw_status_bar,
	},
	ui::{
		close_prompt::close_prompt,
		overlays::{Place, palette_page, search_box, search_buttons, shortcut_hints},
		status_bar::{StatusInput, status_bar, status_rect},
	},
};

/// Toolbar text, which keeps its size regardless of the terminal font.
#[derive(Clone, Copy)]
pub(super) struct UiFont {
	pub px: f32,
}

impl App {
	/// The whole-number scale the window chrome is drawn at.
	pub(super) fn scale(&self) -> usize {
		chrome_scale(self.chrome_factor())
	}

	/// The display factor grown with large fonts, which the chrome follows.
	pub(super) fn chrome_factor(&self) -> f64 {
		chrome_factor(self.factor(), self.font_points)
	}

	/// The window's display scale factor.
	// pr-check: window glue: only a real window has a scale factor
	pub(super) fn factor(&self) -> f64 {
		self.window.as_ref().map_or(1.0, |w| w.scale_factor())
	}
	// pr-check: end window glue

	pub(super) fn ui_font(&self, scale: usize) -> UiFont {
		UiFont {
			px: self.preferences.chrome_style.toolbar_px(scale),
		}
	}

	pub(super) fn button_style(&self, scale: usize) -> ButtonStyle {
		ButtonStyle {
			scale,
			background: self.theme.bg,
			border: self.theme.border,
			accent: self.theme.palette[4],
			look: self.preferences.chrome_style,
		}
	}

	pub(super) fn draw(&mut self) {
		let started = Instant::now();
		self.pacer.drawn(started);
		// pr-check: window glue: once a frame, not once an output wake (thousands a second in a flood)
		self.update_window_title();
		// pr-check: end window glue
		self.refresh_search_if_dirty();
		self.fonts.trim();
		self.ui_fonts.trim();
		let Some(mut renderer) = self.renderer.take() else {
			return;
		};
		// pr-check: window glue: only a real window has a renderer to ask
		self.shows_alpha = renderer.shows_alpha();
		// pr-check: end window glue
		let size = (self.width as usize, self.height as usize);
		self.sessions[self.active].term().snapshot(&mut self.frame);
		let now = Instant::now();
		crate::ui::cursor_blink::hide_when_off(&mut self.frame, &self.cursor_blink, now, self.focused);
		// pr-check: window glue: copies a split tab's live panes for the tested canvas
		let places = self.is_split().then(|| self.tab_places(self.active));
		if let Some(places) = &places {
			self.snapshot_panes(places);
			for frame in &mut self.pane_frames {
				crate::ui::cursor_blink::hide_when_off(frame, &self.cursor_blink, now, self.focused);
			}
		}
		// pr-check: end window glue
		let key = self.draw_key();
		#[cfg(any(
			target_os = "linux",
			target_os = "freebsd",
			target_vendor = "apple",
			windows
		))]
		if let renderer::Renderer::Gpu(gpu) = renderer {
			let showing = Instant::now();
			self.renderer = self.draw_on_gpu(gpu, key, size);
			self.timed(true, showing.elapsed(), started);
			return;
		}
		// pr-check: window glue: hands the window's grids to the tested canvas plans
		let plan = match &places {
			Some(places) => {
				let keys = pane_keys(places, key);
				(self.canvas).plan_panes(&self.pane_frames, &keys, places, size)
			}
			None => (self.canvas).plan(&self.frame, key, size, self.wallpaper.is_none()),
		};
		// pr-check: end window glue
		// Debug aid for visual checks: compare against full redraws.
		let plan = if self.full_redraw_only {
			Plan::Full
		} else {
			plan
		};
		let mut pixels = std::mem::take(&mut self.canvas.pixels);
		let mut painter = Painter::new(&mut pixels, size.0, size.1);
		let painting = Instant::now();
		let bands = match &plan {
			Plan::Full => {
				self.compose(&mut painter, None);
				None
			}
			Plan::Partial(damage) => Some(self.compose_damaged(&mut painter, damage)),
			Plan::Panes(rows) => Some(self.compose_panes_damaged(&mut painter, rows)),
		};
		self.painted(painting.elapsed());
		self.canvas.pixels = pixels;
		let damage = match &plan {
			Plan::Full | Plan::Panes(_) => None,
			Plan::Partial(damage) => Some(damage),
		};
		let damage_only = self.window.as_deref().is_some_and(keeps_contents);
		let showing = Instant::now();
		let shown = renderer.present(
			&self.frame,
			damage,
			&self.canvas.pixels,
			size.0,
			bands.as_deref(),
			damage_only,
		);
		self.timed(false, showing.elapsed(), started);
		// pr-check: window glue: tells the tested canvas what the window now shows
		match places {
			Some(places) => {
				let keys = pane_keys(&places, key);
				(self.canvas).remember_panes(&mut self.pane_frames, keys, places);
			}
			None => self.canvas.remember(&mut self.frame, key),
		}
		// pr-check: end window glue
		let again = || self.schedule_redraw();
		self.renderer = after_shown(renderer, shown, again, renderer::Renderer::after_presenter);
	}

	// pr-check: window glue: hands a real window's frame times to the tested frame_stats::Recorder
	/// Software painted for `took` this frame (the whole of it if `whole`),
	/// for the frame statistics.
	pub(super) fn painted(&mut self, took: Duration) {
		if let Some(recorder) = &mut self.frame_stats {
			recorder.painted(took);
		}
	}
	// pr-check: end window glue

	// pr-check: window glue: hands a real window's frame and GPU times to the tested RecentFrames and Recorder
	/// The frame begun at `started` is done, shown in `showing`.
	fn timed(&mut self, gpu: bool, showing: Duration, started: Instant) {
		let time = self
			.renderer
			.as_ref()
			.and_then(renderer::Renderer::gpu_time);
		self.recent_frames.push_drawn(gpu, time);
		if let Some(recorder) = &mut self.frame_stats {
			recorder.finish(gpu, showing, started, Instant::now());
		}
	}
	// pr-check: end window glue

	/// The selection in rows of the frame being drawn; it is kept in lines.
	fn selection_rows(&self) -> Option<Selection> {
		selection_rows(&self.frame, self.selection)
	}

	/// Inputs besides the grid's content that change how it is drawn.
	fn draw_key(&self) -> DrawKey {
		DrawKey {
			session: self.sessions[self.active].id,
			focused: self.focused,
			selection: self.selection_rows(),
			search_match: self.search_matches.get(self.search_match_index).copied(),
			overlay: self.search_active || self.command_palette || self.hint_mode.is_some(),
		}
	}

	/// The whole frame with any pen, software's painter or the GPU's
	/// quads, with the grid's `rows` (all of them for `None`).
	pub(super) fn compose(&mut self, p: &mut impl Pen, rows: Option<&[bool]>) {
		let height = p.size().1;
		self.restore_background(p, 0, height);
		let scale = self.scale();
		let ui = self.ui_font(scale);
		self.draw_tab_bar(p, ui);
		self.draw_terminal(p, scale, rows);
		self.draw_hints(p);
		if self.search_active {
			self.draw_search_box(p, scale, ui);
		}
		if self.command_palette {
			self.draw_command_palette(p, scale, ui);
		}
		self.draw_status_bar(p, scale, ui);
		self.draw_key_bar(p, scale, ui);
	}

	/// The keys above a phone's on-screen keyboard, while it is up:
	/// Ctrl lit while it holds.
	pub(super) fn draw_key_bar(&mut self, p: &mut impl Pen, scale: usize, ui: UiFont) {
		use crate::ui::key_bar::{KEYS, key_rects, strip};
		if !self.key_bar_shown() {
			return;
		}
		let (x, y, w, h) = strip(p.size(), self.safe.1, self.sides, scale);
		let style = self.button_style(scale);
		let (chrome, fg) = (
			crate::ui::chrome_colors::chrome_colors(&self.theme).chrome,
			self.theme.fg,
		);
		let ctrl = self.key_bar.ctrl();
		// pr-check: window glue: paints the tested key bar layout into the real frame
		paint(p, &mut self.ui_fonts, |s, fonts| {
			s.rect(x, y, w, h, chrome);
			for (rect, key) in key_rects((x, y), w, scale) {
				let lit = ctrl && key == crate::ui::key_bar::BarKey::Ctrl;
				s.button(rect, style, lit);
				let label = KEYS.iter().find(|(k, _)| *k == key).map_or("", |(_, l)| l);
				let center = (rect.0 + rect.2 / 2, rect.1 + rect.3 / 2);
				crate::render::header::centered_text(s, fonts, label, center, ui.px * 0.8, fg);
			}
		});
		// pr-check: end window glue
	}

	/// The space around the grid, inside the border and between the chrome,
	/// that edge cell backgrounds extend into.
	pub(super) fn padding_area(&self, width: usize, height: usize) -> crate::graphics::Rect {
		padding_area(
			width,
			height,
			self.border + self.sidebar_extent(),
			self.padding_top,
			self.status_height,
			self.border,
		)
	}

	/// How the window draws `frame` as its grid, edge backgrounds reaching
	/// into `padding`.
	pub(super) fn grid_view<'a>(
		&self,
		frame: &'a Frame,
		scale: usize,
		padding: crate::graphics::Rect,
	) -> GridView<'a> {
		GridView {
			frame,
			origin: (self.grid_left(), self.top),
			cell: (self.cw, self.ch),
			px: self.px,
			ascent: self.ascent,
			scale,
			default_bg: self.theme.bg,
			link_color: self.theme.palette[4],
			selection_colors: selection_colors(self.theme.bg),
			match_colors: (self.theme.bg, self.theme.palette[3]),
			selection: self.selection_rows(),
			search_match: self.search_matches.get(self.search_match_index).copied(),
			focused: self.focused,
			padding: Some(padding),
			dim: None,
		}
	}

	pub(super) fn draw_terminal(&mut self, p: &mut impl Pen, scale: usize, rows: Option<&[bool]>) {
		if self.is_split() {
			// Only whole frames: a split tab's partial ones draw its panes.
			self.draw_panes(p, scale, None);
			return;
		}
		let (width, height) = p.size();
		let padding = self.padding_area(width, height);
		let view = self.grid_view(&self.frame, scale, padding);
		draw_grid(p, &mut self.fonts, &view, rows);
		if rows.is_some() {
			// Partial redraws restore the padding above and below the grid
			// every frame; it takes the first and last rows' backgrounds.
			crate::render::padding::extend_above(p, &view);
			crate::render::padding::extend_below(p, &view);
		}
	}

	pub(super) fn overlay_place(&self, window: (usize, usize), scale: usize) -> Place {
		Place {
			window,
			top: self.top,
			scale,
		}
		.above_bottom(self.status_height + self.bottom_inset())
	}

	fn draw_search_box(&mut self, p: &mut impl Pen, scale: usize, ui: UiFont) {
		let place = self.overlay_place(p.size(), scale);
		// pr-check: window glue: hands the search state to the tested search box model
		let found = (self.search_matches.len(), self.search_match_index);
		let query = (self.search_query.as_str(), found.0, found.1);
		let mut popover = search_box(place, query, ui.px * 0.86, &self.theme);
		popover.buttons = search_buttons(place, self.search_case_sensitive, self.search_hover);
		popover.style.colors.look = self.preferences.chrome_style;
		paint(p, &mut self.ui_fonts, |s, f| draw_popover(s, f, &popover));
		// pr-check: end window glue
	}

	fn draw_command_palette(&mut self, p: &mut impl Pen, scale: usize, ui: UiFont) {
		let place = self.overlay_place(p.size(), scale);
		let page = (self.preferences.chrome_style, self.command_selected);
		// pr-check: window glue: hands the palette state to the tested palette model
		let query = (self.command_query.as_str(), self.renaming_tab);
		let mut popover = match &self.closing {
			Some(request) => close_prompt(place, &request.message, ui.px * 0.86, &self.theme),
			None => palette_page(place, query, ui.px * 0.86, &self.theme, page).0,
		};
		popover.add_hints(shortcut_hints(&self.shortcuts, cfg!(target_os = "macos")));
		popover.style.colors.look = self.preferences.chrome_style;
		paint(p, &mut self.ui_fonts, |s, f| draw_popover(s, f, &popover));
		// pr-check: end window glue
	}

	pub(super) fn draw_status_bar(&mut self, p: &mut impl Pen, scale: usize, ui: UiFont) {
		if !self.preferences.show_bottom_bar {
			return;
		}
		let (width, height) = p.size();
		let (border, bottom) = (self.border, self.bottom_inset());
		let rect = status_rect(
			(width, height),
			self.status_height,
			border,
			bottom,
			self.sides,
		);
		let term = self.sessions[self.active].term();
		let home = crate::config::home_dir();
		let cwd = crate::ui::status_bar::cwd_label(&term.cwd, home.as_deref());
		// Say when the user acts as someone else or somewhere else.
		let place = term.contexts.label().or_else(|| {
			let local = crate::term::iterm::hostname();
			term.iterm.remote_label(local).map(str::to_owned)
		});
		let host = term.status_line.text();
		// pr-check: window glue: hands the live terminal's state to the tested status bar model
		let input = StatusInput {
			look: self.preferences.chrome_style,
			link: self.hovered_link.as_deref(),
			host: Some(&host),
			place: place.as_deref(),
			cwd,
			shell: &term.shell,
			// pr-check: end window glue
			// pr-check: window glue: the same, the size and paused state the view shows
			size: (term.cols, term.rows),
			theme: self.theme.kind.name(),
			broadcast: self.broadcast,
			paused: self.sessions[self.active].paused(),
		};
		// pr-check: end window glue
		let bar = status_bar(&input, rect, (scale, ui.px * 0.76), &self.theme);
		drop(term);
		paint(p, &mut self.ui_fonts, |s, f| draw_status_bar(s, f, &bar));
	}
}

/// The space around the grid in a `width`×`height` window, inside the
/// border: `left` pixels of border and sidebar, `top` pixels of chrome
/// above it, and `status` plus the border below.
fn padding_area(
	width: usize,
	height: usize,
	left: usize,
	top: usize,
	status: usize,
	border: usize,
) -> crate::graphics::Rect {
	let bottom = height.saturating_sub(status + border);
	crate::graphics::Rect {
		x: left,
		y: top,
		width: width.saturating_sub(left + border),
		height: bottom.saturating_sub(top),
	}
}

/// `selection`, kept in lines, as rows of `frame`: the lines scrolled into
/// history are before its first row.
fn selection_rows(frame: &Frame, selection: Option<Selection>) -> Option<Selection> {
	let history_base = frame.top_line - frame.first_row;
	selection?.in_rows(history_base)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{graphics::Rect, parser::Parser};

	fn rect(x: usize, y: usize, width: usize, height: usize) -> Rect {
		Rect {
			x,
			y,
			width,
			height,
		}
	}

	#[test]
	fn the_grid_area_sits_inside_the_border_between_the_chrome() {
		// An 800×600 window: one pixel of border, five above the grid and
		// a 26 pixel status bar (and the border) below it.
		assert_eq!(padding_area(800, 600, 1, 5, 26, 1), rect(1, 5, 798, 568));
	}

	#[test]
	fn the_sidebar_and_side_insets_move_the_grid_right_and_narrow_it() {
		// 220 pixels of vertical tabs, a phone's 33 pixel left inset and the
		// border.
		let left = 1 + 220 + 33;
		assert_eq!(
			padding_area(800, 600, left, 5, 26, 1),
			rect(left, 5, 800 - left - 1, 568)
		);
	}

	#[test]
	fn a_window_with_no_room_for_the_grid_saturates_to_nothing() {
		// Narrower than the sidebar and the border beside it.
		assert_eq!(padding_area(10, 600, 240, 5, 26, 1), rect(240, 5, 0, 568));
		// Shorter than the status bar, the chrome above and the border.
		assert_eq!(padding_area(800, 20, 1, 5, 26, 1), rect(1, 5, 798, 0));
		// Exactly the chrome on every side: a zero-sized area, not a panic.
		assert_eq!(padding_area(241, 32, 240, 5, 26, 1), rect(240, 5, 0, 0));
	}

	#[test]
	fn the_grid_area_never_leaves_the_window_or_overlaps_the_chrome() {
		let (left, top, status, border) = (240, 5, 26, 1);
		for width in 0..600 {
			let area = padding_area(width, 300, left, top, status, border);
			assert!(area.width == 0 || area.x + area.width <= width, "{width}");
		}
		for height in 0..600 {
			let area = padding_area(800, height, left, top, status, border);
			assert!(
				area.height == 0 || area.y + area.height <= height,
				"{height}"
			);
			if height >= top + status + border {
				assert_eq!(area.y + area.height + status + border, height, "{height}");
			}
		}
	}

	#[test]
	fn a_window_with_only_a_border_has_no_chrome_to_clear() {
		// No status bar and no padding: the grid takes the window inside the rim.
		assert_eq!(padding_area(100, 50, 1, 0, 0, 1), rect(1, 0, 98, 49));
		// A zero-sized window is all chrome: nothing left, and no panic.
		assert_eq!(padding_area(0, 0, 1, 0, 0, 1), rect(1, 0, 0, 0));
	}

	#[test]
	fn the_grid_width_and_height_depend_on_their_own_side_only() {
		let tall = padding_area(800, 600, 1, 5, 26, 1);
		let narrow = padding_area(100, 600, 1, 5, 26, 1);
		assert_eq!(tall.height, narrow.height);
		let short = padding_area(800, 100, 1, 5, 26, 1);
		assert_eq!(tall.width, short.width);
	}

	#[test]
	fn a_wider_window_never_shrinks_the_grid() {
		let mut previous = 0;
		for width in 0..200 {
			let area = padding_area(width, 300, 20, 5, 26, 1);
			assert!(area.width >= previous, "{width}");
			previous = area.width;
		}
	}

	#[test]
	fn every_kind_of_selection_maps_with_the_frames_history_base() {
		let mut frame = Frame::default();
		frame.top_line = 20;
		frame.first_row = 4;
		let base = 16;
		let at = CellPoint::new;
		let selections = [
			Selection {
				start: at(base, 0),
				end: at(base + 3, 5),
				block: false,
			},
			Selection {
				start: at(base - 4, 2),
				end: at(base + 1, 7),
				block: false,
			},
			Selection {
				start: at(base - 4, 6),
				end: at(base + 1, 2),
				block: true,
			},
			Selection {
				start: at(base - 9, 0),
				end: at(base - 5, 3),
				block: false,
			},
		];
		for selection in selections {
			assert_eq!(
				selection_rows(&frame, Some(selection)),
				selection.in_rows(base),
				"{selection:?}"
			);
		}
	}

	#[test]
	fn a_frame_numbers_its_lines_from_the_history_base() {
		// A three-row terminal with a short scrollback evicts lines as it
		// prints, so its frame's first row is not line 0.
		let mut term = Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
		term.scrollback_limit = 4;
		let mut parser = Parser::new();
		for line in 0..12 {
			parser.advance(&mut term, format!("line {line}\r\n").as_bytes());
		}
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		assert!(term.history_base > 0);
		let history_base = frame.top_line - frame.first_row;
		assert_eq!(history_base, term.history_base);

		// A selection kept in lines lands one row below the top of the
		// screen, whatever the history base.
		let line = history_base + 1;
		let selection = Selection {
			start: CellPoint::new(line, 0),
			end: CellPoint::new(line + 1, 4),
			block: false,
		};
		let rows = selection_rows(&frame, Some(selection)).unwrap();
		assert_eq!(rows.start, CellPoint::new(1, 0));
		assert_eq!(rows.end, CellPoint::new(2, 4));
		assert_eq!(selection_rows(&frame, None), None);
	}
}
