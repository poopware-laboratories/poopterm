//! Application state and the winit event loop.
mod actions;
#[cfg_attr(
	not(any(test, target_os = "linux", target_os = "freebsd")),
	expect(dead_code, reason = "only Wayland and X11 windows are blurred here")
)]
mod blur;
mod canvas;
#[cfg(test)]
mod chrome_mockup_tests;
mod closing;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod decorations;
mod diagnostics_data;
mod draw;
#[cfg(any(
	target_os = "linux",
	target_os = "freebsd",
	target_vendor = "apple",
	windows
))]
mod draw_gpu;
mod draw_panes;
mod draw_tabs;
mod draw_vertical_tabs;
mod effects;
mod frame_pacer;
mod frame_stats;
#[cfg(any(
	target_os = "linux",
	target_os = "freebsd",
	target_vendor = "apple",
	windows
))]
mod gpu;
mod handler;
mod hints;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod job_cwd;
mod keyboard;
mod mouse;
mod mouse_tabs;
mod notifications;
mod output;
mod panes;
mod phone;
mod present_bands;
#[cfg(test)]
mod present_bands_property_tests;
#[cfg(test)]
mod present_bands_tests;
mod renderer;
mod repaint;
mod search;
mod settings;
#[cfg(test)]
mod settings_about_tests;
#[cfg(test)]
mod settings_blur_tests;
#[cfg(test)]
mod settings_chrome_style_tests;
#[cfg(test)]
mod settings_clipboard_tests;
mod settings_diagnostics;
#[cfg(test)]
mod settings_diagnostics_property_tests;
#[cfg(test)]
mod settings_diagnostics_tests;
mod settings_draw;
mod settings_focus;
#[cfg(test)]
mod settings_focus_tests;
mod settings_font_preview;
mod settings_fonts;
#[cfg(test)]
mod settings_header_tests;
mod settings_hit;
mod settings_keys;
mod settings_minimal;
#[cfg(test)]
mod settings_minimal_tests;
#[cfg(test)]
mod settings_narrow_tests;
pub(super) mod settings_nav;
#[cfg(test)]
mod settings_nav_tests;
#[cfg(test)]
mod settings_panes_tests;
mod settings_pen;
#[cfg(test)]
mod settings_pen_bevel_tests;
#[cfg(test)]
mod settings_pen_tests;
#[cfg(test)]
mod settings_phone_tests;
#[cfg(test)]
mod settings_rows_tests;
#[cfg(test)]
mod settings_scroll_tests;
mod settings_shape;
#[cfg(test)]
mod settings_shape_tests;
mod settings_view;
mod tabs;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod wayland;
mod window_pointer;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod x11;

use std::{error::Error, num::NonZeroU32, path::PathBuf, sync::Arc};

use winit::{
	event::{ElementState, MouseButton, WindowEvent},
	event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
	keyboard::{Key, NamedKey},
	window::Window,
};

use crate::{
	clipboard::*,
	config::{
		self, Preferences, config_path, quote_config_string, read_config_value, save_config_theme,
	},
	input::{
		keys::Modifiers, mouse::MouseButtonCode, scroll::ScrollAccumulator, shortcuts::Shortcuts,
	},
	pty::{Seen, Session, UserEvent, spawn_session},
	render::glyphs::FontSet,
	session_store::restored_session_dirs,
	term::{Frame, Term, TermGuard},
	theme::{Theme, ThemeKind},
	ui::{
		contrast::selection_colors,
		frame::{WindowFrame, has_titlebar},
		layout::{Layout, layout},
		scale::{chrome, chrome_factor, chrome_scale, font_px},
		search::find_matches,
		search_controls::SearchControl,
		selection::{CellPoint, Selection},
		tabs::{
			TabLayout, TabStripOptions, VerticalTabLayout, VerticalTabOptions, compact_sidebar_width,
			sidebar_width, tab_layout_for_look,
		},
		window_controls::{ButtonLayout, Placement, place},
		window_pointer::Presses,
		zoom::{zoom_action, zoomed},
	},
	wallpaper::Wallpaper,
};

pub(crate) use settings::SettingsEditor;

pub(crate) struct App {
	/// Blur behind the main window, once wanted; dropped before it.
	#[cfg(any(target_os = "linux", target_os = "freebsd"))]
	blur: Option<blur::Compositor>,
	theme: Theme,
	preferences: Preferences,
	/// The terminal font size in points: Settings' size, changed by zoom.
	font_points: crate::ui::font_size::FontSize,
	/// What the vertical tab sidebar last drew, for partial redraws.
	sidebar_shown: Option<crate::ui::sidebar::SidebarState>,
	wallpaper: Option<Wallpaper>,
	wallpaper_strength: usize,
	fonts: FontSet,
	ui_fonts: FontSet,
	px: f32,
	cw: usize,
	ch: usize,
	ascent: i32,
	margin: usize,
	top: usize,
	/// The first pixel row of the padding above the grid, under the chrome.
	padding_top: usize,
	titlebar_height: usize,
	/// Top and bottom pixels the system keeps (iOS); see `Chrome::safe`.
	safe: (usize, usize),
	/// Left and right pixels the system keeps (iOS, on its side).
	sides: (usize, usize),
	/// Pixels an iPad window's controls take at the top left (iPadOS 26).
	corner: usize,
	/// The home indicator's pixels at the bottom (iOS), which `safe` leaves
	/// out while the keyboard reaches higher.
	home: usize,
	tab_height: usize,
	status_height: usize,
	border: usize,
	/// The scale factor the sizes above were made for.
	sized_for: f64,

	/// Each tab's focused pane.
	sessions: Vec<Session>,
	/// Each tab's panes, and the sessions of those it does not focus.
	splits: Vec<panes::TabPanes>,
	active: usize,
	tab_scroll: usize,
	/// The window buttons the header draws: none until the window draws
	/// its own title bar.
	window_buttons: ButtonLayout,
	/// The frame the window was made with; macOS keeps it until restart.
	window_frame: WindowFrame,
	/// The window draws its own title bar and resize edges.
	client_decorations: bool,
	/// Whether the compositor offers to draw the title bar; `None` when
	/// unknown, as on X11.
	#[cfg(any(target_os = "linux", target_os = "freebsd"))]
	server_decorations: Option<bool>,
	/// The buttons the desktop asks for, once it has said.
	#[cfg(any(target_os = "linux", target_os = "freebsd"))]
	desktop_buttons: Option<ButtonLayout>,
	/// The window button held down, and the last press on the bar.
	window_presses: Presses,
	next_session_id: u64,
	proxy: EventLoopProxy<UserEvent>,

	window: Option<Arc<Window>>,
	reported_title: String,
	renderer: Option<renderer::Renderer>,
	settings_window: Option<Arc<Window>>,
	settings_surface: Option<renderer::Renderer>,
	settings_width: u32,
	settings_height: u32,
	settings_cursor_pos: (f64, f64),
	settings_editor: SettingsEditor,
	/// The Fonts page's rendered preview.
	font_preview: Option<settings_font_preview::FontPreview>,
	width: u32,
	height: u32,
	mods: Modifiers,
	/// The Tab that finishes an Alt+Tab switch back to this window.
	switch_tab: crate::input::keys::SwitchTab,
	/// Modifiers held in the Settings window, which has its own focus.
	settings_mods: Modifiers,
	shortcuts: Shortcuts,
	cursor_pos: (f64, f64),
	/// The finger being followed, on touch screens.
	touches: crate::input::touch::Touches,
	/// The finger being followed in the Settings window.
	settings_touches: crate::input::touch::Touches,
	/// How far the Settings page is scrolled down, in pixels, where the
	/// window is shorter than the page (a phone on its side).
	settings_scroll: usize,
	/// The keys above a phone's on-screen keyboard, and whether Ctrl holds.
	key_bar: crate::ui::key_bar::KeyBar,
	/// The touch UI: whether it shows, and the on-screen keyboard asked for.
	phone: crate::ui::touch_ui::Phone,
	held_button: Option<MouseButtonCode>,
	/// `TERM` and terminfo path for new shells.
	term_env: crate::terminfo::TermEnv,
	scroll: ScrollAccumulator,
	/// Whether the main window has keyboard focus.
	focused: bool,
	/// Whether the main window is hidden from view.
	occluded: bool,
	notifications: notifications::Notifications,
	/// Hyperlink target under the pointer, shown in the status bar.
	hovered_link: Option<String>,
	/// The pointer shape last set on the window.
	pointer_icon: winit::window::CursorIcon,
	/// Whether typing hid the pointer (XTSMPOINTER).
	pointer_hiding: crate::ui::pointer_hiding::PointerHiding,
	pacer: frame_pacer::FramePacer,
	/// The blinking cursor's clock, and when it next shows or hides.
	cursor_blink: crate::ui::cursor_blink::CursorBlink,
	blink_deadline: Option<std::time::Instant>,
	/// When the foreground jobs were last asked for their names.
	job_poll: std::time::Instant,
	/// How the main window draws, for the Diagnostics page: set when the
	/// window opens, and when the GPU gives it up.
	drawing: crate::ui::diagnostics::Drawing,
	/// The active terminal's visible screen, copied for rendering.
	frame: Frame,
	/// Each pane's visible screen in a split tab, in slot order.
	pane_frames: Vec<Frame>,
	/// Back buffer holding the last frame, for partial redraws.
	canvas: canvas::Canvas,
	/// `POOPTERM_FULL_REDRAW` set: never redraw partially (for visual checks).
	full_redraw_only: bool,
	/// Whether the renderer shows the frames' alpha, so the background is
	/// drawn at the window's opacity (`render::translucency`).
	shows_alpha: bool,
	/// `POOPTERM_FRAME_STATS` set: frame timings, saved on exit.
	frame_stats: Option<frame_stats::Recorder>,
	/// How the last frames were drawn, for the Diagnostics page.
	recent_frames: crate::ui::recent_frames::RecentFrames,
	/// In lines, which count evicted history, so it stays on its text.
	selection: Option<Selection>,
	/// Where the selection being dragged with the mouse started, in lines,
	/// and whether it is a block.
	drag_anchor: Option<(CellPoint, bool)>,
	/// Presses in a row, for double and triple clicks.
	clicks: crate::ui::click_select::Clicks,
	search_active: bool,
	search_dirty: bool,
	search_query: String,
	search_matches: Vec<Selection>,
	search_match_index: usize,
	/// Letters match only in the case typed.
	search_case_sensitive: bool,
	/// The search box's button under the pointer.
	search_hover: Option<SearchControl>,
	command_palette: bool,
	command_query: String,
	/// The palette's selected row, which Enter runs.
	command_selected: usize,
	/// The Settings control the keyboard has focused, in Tab order.
	settings_focus: Option<usize>,
	renaming_tab: bool,
	/// Whether typing goes to every pane of the active tab.
	broadcast: bool,
	/// Light or dark, as the desktop last said; `None` until it has.
	appearance: Option<crate::theme_follow::Appearance>,
	/// Quick select's labels while they are shown.
	hint_mode: Option<crate::ui::hint_mode::HintMode>,
	/// A close waiting for the user to say yes, shown in the palette's place.
	closing: Option<crate::ui::close_prompt::CloseRequest>,
}

impl App {
	/// Locks the active terminal. Drop the guard before locking again.
	pub(super) fn active_term(&self) -> TermGuard<'_> {
		self.sessions[self.active].term()
	}

	pub(super) fn active_session(&self) -> &Session {
		&self.sessions[self.active]
	}

	pub(super) fn cycle_theme(&mut self) {
		self.apply_theme(self.theme.kind.next());
	}

	pub(super) fn apply_theme(&mut self, kind: ThemeKind) {
		if let Err(error) = save_config_theme(kind) {
			crate::warnings::warning!("could not save theme config: {error}");
		}
		self.show_theme(Theme::load_for(self.appearance));
	}

	/// Shows the theme for the desktop's new `appearance`.
	pub(super) fn follow_appearance(&mut self, appearance: Option<crate::theme_follow::Appearance>) {
		// pr-check: window glue: shows what the tested choice picks for the desktop
		self.appearance = appearance;
		self.show_theme(Theme::load_for(appearance));
		// pr-check: end window glue
	}

	/// Draws every terminal and the window in `theme`.
	fn show_theme(&mut self, theme: Theme) {
		// pr-check: window glue: hands the loaded theme to every terminal and the window
		self.theme = theme;
		for session in self.all_sessions() {
			// A program that asked (mode 2031) hears of a dark or light
			// change now: the parser thread only sends replies after output.
			let replies = {
				let mut term = session.term();
				term.set_theme(self.theme);
				std::mem::take(&mut term.responses)
			};
			replies.iter().for_each(|reply| session.write(reply));
		}
		self.canvas.invalidate();
		self.request_redraw();
		// pr-check: end window glue
	}

	pub(super) fn request_redraw(&self) {
		if let Some(window) = &self.window {
			window.request_redraw();
		}
	}

	/// Sets the terminal font size in physical pixels and recomputes cell metrics.
	pub(super) fn set_font_px(&mut self, px: f32) {
		self.px = px;
		let font = self.fonts.primary();
		if let Some(metrics) = font.horizontal_line_metrics(px) {
			self.ascent = metrics.ascent.round() as i32;
			self.ch = metrics.new_line_size.ceil() as usize;
		}
		self.cw = font.metrics('M', px).advance_width.ceil() as usize;
		self.fonts.clear();
	}

	/// Sizes the font and the window chrome for the window's scale factor:
	/// when it opens, when the factor changes, and after settings changes.
	pub(super) fn apply_scale(&mut self) {
		let factor = self.factor();
		// pr-check: window glue: copies the sizes ui::scale computed into App
		self.sized_for = factor;
		let mut chrome = chrome(
			self.chrome_factor(),
			has_titlebar(self.window_frame, cfg!(target_os = "macos")),
		);
		(chrome.safe, chrome.sides) = ((self.safe.0, self.bottom_inset()), self.sides);
		(self.border, self.titlebar_height, self.tab_height) =
			(chrome.border, chrome.titlebar_height, chrome.tab_height);
		self.set_font_px(font_px(self.font_points, factor));
		let layout = self.layout();
		(self.margin, self.status_height) = (layout.margin, layout.status_height);
		(self.top, self.padding_top) = (layout.top, layout.padding_top);
		// pr-check: end window glue
	}

	/// Pixels at the bottom kept from the grid and status bar: the
	/// system's (home indicator, keyboard) and the key bar above the
	/// keyboard while it shows.
	pub(super) fn bottom_inset(&self) -> usize {
		crate::ui::key_bar::bottom_with_bar(self.key_bar_shown(), self.safe.1, self.scale())
	}

	/// The grid's place in the window with the current chrome and settings.
	pub(super) fn layout(&self) -> Layout {
		let mut chrome = chrome(
			self.chrome_factor(),
			has_titlebar(self.window_frame, cfg!(target_os = "macos")),
		);
		(chrome.safe, chrome.sides) = ((self.safe.0, self.bottom_inset()), self.sides);
		layout(
			&chrome,
			self.scale(),
			&self.preferences,
			self.sidebar_width(),
		)
	}

	/// Width of the vertical tab sidebar, or 0 when it is not shown.
	pub(super) fn sidebar_width(&self) -> usize {
		vertical_sidebar_width(
			self.preferences.show_tabs,
			self.preferences.vertical_tabs,
			self.sidebar_is_rail(),
			self.scale(),
		)
	}

	/// Whether the vertical tabs show as the icon rail (`ui::tabs::sidebar_is_rail`).
	pub(super) fn sidebar_is_rail(&self) -> bool {
		let compact = self.preferences.compact_tabs;
		crate::ui::tabs::sidebar_is_rail(compact, self.width as usize, self.scale())
	}

	/// From the window's left edge to the sidebar's right one, the system's
	/// left inset included (a phone on its side); 0 without a sidebar.
	pub(super) fn sidebar_extent(&self) -> usize {
		crate::ui::layout::sidebar_extent(self.sidebar_width(), self.sides.0)
	}

	pub(super) fn grid_left(&self) -> usize {
		self.margin + self.sidebar_width() + self.sides.0
	}

	/// Tells a terminal about the window showing it and the user's settings.
	pub(super) fn describe_window(&self, term: &mut Term) {
		// pr-check: window glue: copies the window's cell size and settings into a terminal
		term.cell_width = self.cw;
		term.cell_height = self.ch;
		term.scale = self.factor() as f32;
		term.reduce_motion = self.preferences.reduce_motion;
		// pr-check: end window glue
	}

	pub(super) fn resize(&mut self, w: u32, h: u32) {
		let Some((w, h)) = drawable_size(w, h) else {
			return;
		};
		// Also reached after font, wallpaper and settings changes.
		self.canvas.invalidate();
		// pr-check: window glue: a new size reflows the lines a selection points into
		if (w, h) != (self.width, self.height) {
			self.selection = None;
		}
		// pr-check: end window glue
		self.width = w;
		self.height = h;
		// pr-check: window glue: the system's insets as the real window reports them
		#[cfg(target_os = "ios")]
		if let Some(window) = &self.window {
			let insets = crate::ios_window::insets(window, self.factor());
			self.home = insets.home;
			if (insets.safe, insets.sides, insets.corner) != (self.safe, self.sides, self.corner) {
				(self.safe, self.sides, self.corner) = (insets.safe, insets.sides, insets.corner);
				self.apply_scale();
				self.redraw_settings();
			}
		}
		// pr-check: end window glue
		self.ensure_active_tab_visible();
		self.fit_panes();

		if let Some(renderer) = self.renderer.as_mut() {
			renderer.resize(self.width, self.height);
		}
		if let Some(win) = &self.window {
			win.request_redraw();
		}
	}
}

/// Opens the main window and runs the event loop until the last tab closes.
pub(crate) fn run() -> Result<(), Box<dyn Error>> {
	// Lay out the cgroup tree while the window is built, so restored tabs
	// can be created in their leaves instead of moved in after starting.
	#[cfg(target_os = "linux")]
	crate::cgroup::warm();
	let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
	let proxy = event_loop.create_proxy();
	#[cfg(target_os = "ios")]
	crate::ios_photos::register(proxy.clone());

	let theme = Theme::load();
	let settings_editor = SettingsEditor::load();
	let preferences = settings_editor.preferences;
	let wallpaper_strength = settings_editor.wallpaper_strength;
	let wallpaper = read_config_value("wallpaper")
		.filter(|path| !path.is_empty())
		.and_then(|path| match Wallpaper::load(&PathBuf::from(path)) {
			Ok(wallpaper) => Some(wallpaper),
			Err(error) => {
				crate::warnings::warning!("wallpaper ignored: {error}");
				None
			}
		});
	let mut term_env = crate::terminfo::resolve(read_config_value("term").as_deref());
	term_env.extra = crate::shell_integration::inject::prepare(
		&crate::pty::login_shell::login_shell(),
		read_config_value("shell_integration").as_deref(),
	);
	let mut sessions = Vec::new();
	let (initial_cols, initial_rows) = (100, 30);
	for (index, cwd) in restored_session_dirs().into_iter().enumerate() {
		sessions.push(spawn_session(
			index as u64 + 1,
			initial_cols,
			initial_rows,
			theme,
			proxy.clone(),
			cwd,
			&term_env,
		)?);
	}
	let next_session_id = sessions.len() as u64 + 1;
	let splits = sessions
		.iter()
		.map(|s| panes::TabPanes::new(s.id))
		.collect();
	let mut app = App {
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		blur: None,
		theme,
		font_points: preferences.font_size,
		preferences,
		sidebar_shown: None,
		wallpaper,
		wallpaper_strength,
		fonts: FontSet::load(),
		ui_fonts: FontSet::load_ui(),
		px: 18.0,
		cw: 10,
		ch: 20,
		ascent: 15,
		margin: 8,
		top: 8,
		padding_top: 0,
		titlebar_height: 0,
		safe: (0, 0),
		sides: (0, 0),
		corner: 0,
		home: 0,
		tab_height: 46,
		status_height: 26,
		border: 1,
		sized_for: 1.0,
		sessions,
		splits,
		active: 0,
		tab_scroll: 0,
		window_buttons: ButtonLayout::default(),
		window_frame: preferences.window_frame,
		client_decorations: false,
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		server_decorations: None,
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		desktop_buttons: None,
		window_presses: Presses::default(),
		next_session_id,
		proxy,
		window: None,
		reported_title: String::new(),
		renderer: None,
		settings_window: None,
		settings_surface: None,
		settings_width: 0,
		settings_height: 0,
		settings_cursor_pos: (0.0, 0.0),
		settings_editor,
		font_preview: None,
		width: 0,
		height: 0,
		mods: Modifiers::default(),
		switch_tab: crate::input::keys::SwitchTab::default(),
		settings_mods: Modifiers::default(),
		shortcuts: Shortcuts::load(),
		cursor_pos: (0.0, 0.0),
		touches: Default::default(),
		settings_touches: Default::default(),
		settings_scroll: 0,
		key_bar: Default::default(),
		phone: crate::ui::touch_ui::Phone {
			setting: preferences.touch_ui,
			device: crate::ui::touch_ui::Device {
				phone_os: cfg!(target_os = "ios"),
				..Default::default()
			},
			asked: false,
		},
		held_button: None,
		term_env,
		scroll: ScrollAccumulator::default(),
		focused: true,
		occluded: false,
		notifications: notifications::Notifications::default(),
		hovered_link: None,
		pointer_icon: winit::window::CursorIcon::Default,
		pointer_hiding: Default::default(),
		drawing: crate::ui::diagnostics::Drawing::Gpu,
		pacer: frame_pacer::FramePacer::new(std::time::Duration::from_micros(16_667)),
		cursor_blink: crate::ui::cursor_blink::CursorBlink::new(std::time::Instant::now()),
		job_poll: std::time::Instant::now(),
		blink_deadline: None,
		frame: Frame::default(),
		pane_frames: Vec::new(),
		canvas: canvas::Canvas::new(),
		full_redraw_only: std::env::var_os("POOPTERM_FULL_REDRAW").is_some(),
		shows_alpha: false,
		recent_frames: Default::default(),
		frame_stats: frame_stats::Recorder::from_env(std::env::var_os(frame_stats::VARIABLE)),
		selection: None,
		drag_anchor: None,
		clicks: Default::default(),
		search_active: false,
		search_dirty: false,
		search_query: String::new(),
		search_matches: Vec::new(),
		search_match_index: 0,
		search_case_sensitive: false,
		search_hover: None,
		command_palette: false,
		command_query: String::new(),
		command_selected: 0,
		settings_focus: None,
		renaming_tab: false,
		broadcast: false,
		appearance: None,
		hint_mode: None,
		closing: None,
	};

	// iOS 27 needs the scene delegate UIKit will ask for as it starts.
	#[cfg(target_os = "ios")]
	crate::ios_scene::register();
	event_loop.run_app(&mut app)?;
	Ok(())
}

/// Width of the vertical tab sidebar in `scale` pixels: none unless tabs
/// are shown down the side, the icon rail when `rail`, else the full one.
fn vertical_sidebar_width(shown: bool, vertical: bool, rail: bool, scale: usize) -> usize {
	if !shown || !vertical {
		return 0;
	}
	if rail {
		compact_sidebar_width(scale)
	} else {
		sidebar_width(scale)
	}
}

/// The size to lay the window out for after it reports `w`×`h`: `None` when
/// there is no room to draw (a minimized window, or one still moving onto
/// its screen), else at least one pixel each way.
fn drawable_size(w: u32, h: u32) -> Option<(u32, u32)> {
	crate::ui::layout::drawable((w, h)).then(|| (w.max(1), h.max(1)))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_vertical_tabs_that_show_have_a_sidebar() {
		for scale in [1, 2, 3] {
			assert_eq!(vertical_sidebar_width(false, false, false, scale), 0);
			assert_eq!(
				vertical_sidebar_width(false, true, false, scale),
				0,
				"hidden tabs"
			);
			assert_eq!(
				vertical_sidebar_width(true, false, false, scale),
				0,
				"the horizontal strip"
			);
		}
	}

	#[test]
	fn the_rail_is_narrower_than_the_full_sidebar() {
		for scale in [0, 1, 2, 3] {
			let full = vertical_sidebar_width(true, true, false, scale);
			let rail = vertical_sidebar_width(true, true, true, scale);
			assert_eq!(full, sidebar_width(scale));
			assert_eq!(rail, compact_sidebar_width(scale));
			assert!(rail < full, "{scale}: {rail} < {full}");
		}
	}

	#[test]
	fn the_rail_follows_the_same_show_rule() {
		for scale in [1, 2, 3] {
			assert_eq!(vertical_sidebar_width(false, false, true, scale), 0);
			assert_eq!(vertical_sidebar_width(false, true, true, scale), 0);
			assert_eq!(vertical_sidebar_width(true, false, true, scale), 0);
		}
	}

	#[test]
	fn the_sidebar_grows_with_the_scale_from_one() {
		let full = |s| vertical_sidebar_width(true, true, false, s);
		let rail = |s| vertical_sidebar_width(true, true, true, s);
		// A scale below one is drawn as one.
		assert_eq!((full(0), rail(0)), (full(1), rail(1)));
		for scale in 2..4 {
			assert!(full(scale) > full(scale - 1), "{scale}");
			assert!(rail(scale) > rail(scale - 1), "{scale}");
		}
	}

	#[test]
	fn a_window_with_no_room_to_draw_is_left_alone() {
		// Minimized windows and ones still moving onto their screen report
		// a zero side: keep the size the terminals were laid out for.
		for size in [(0, 0), (0, 1080), (1920, 0)] {
			assert_eq!(drawable_size(size.0, size.1), None, "{size:?}");
		}
	}

	#[test]
	fn one_zero_side_is_enough_to_skip_the_resize() {
		for size in [(0, 1), (1, 0), (0, u32::MAX), (u32::MAX, 0)] {
			assert_eq!(drawable_size(size.0, size.1), None, "{size:?}");
		}
	}

	#[test]
	fn a_drawable_window_keeps_its_size_at_one_pixel_or_more() {
		for size in [(1, 1), (800, 600), (1920, 1080), (u32::MAX, u32::MAX)] {
			assert_eq!(drawable_size(size.0, size.1), Some(size), "{size:?}");
		}
	}
}
