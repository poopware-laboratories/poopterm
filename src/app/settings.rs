//! The Settings window: editable preferences, saving, and input handling.
use super::{
	settings_fonts::{FEATURE_CHOICES, FontPicker, selected_weight, weight_choices},
	settings_hit::{SettingsPage, SettingsTarget, font_list_rows},
	settings_nav::NAV_WIDTH,
	settings_shape::{Shape, scrolled, shape},
	settings_view::*,
	*,
};
use crate::input::shortcuts::{ShortcutAction, Shortcuts};
use crate::ui::{bevel::Look, frame::WindowFrame};
use crate::{
	render::backend,
	ui::{
		diagnostics::{Diagnostics, report},
		diagnostics_page::{Section, copied, gather},
		font_size::{SETTINGS_MAX, SETTINGS_MIN, SETTINGS_STEP},
	},
};
use winit::{dpi::LogicalSize, event::MouseScrollDelta};

/// Unsaved preference edits shown in the Settings window.
pub(crate) struct SettingsEditor {
	pub(crate) theme: ThemeKind,
	pub(crate) palette_overrides: [Option<u32>; 8],
	pub(crate) preferences: Preferences,
	/// The chrome style picked here since the last save, if any.
	pub(crate) picked_style: Option<Look>,
	pub(crate) wallpaper_path: Option<PathBuf>,
	pub(crate) wallpaper_strength: usize,
	pub(crate) status: String,
	pub(crate) page: SettingsPage,
	pub(crate) recording_shortcut: Option<ShortcutAction>,
	pub(crate) shortcuts: Shortcuts,
	/// Installed families are listed when the Fonts page first opens.
	pub(crate) fonts: FontPicker,
	/// OpenType features selected on the Fonts page.
	pub(crate) font_features: Vec<[u8; 4]>,
	/// The regular weight selected on the Fonts page.
	pub(crate) font_weight: u16,
	/// The Diagnostics section shown.
	pub(crate) diagnostics_section: Section,
	/// What Copy report came to, empty until it is clicked.
	pub(crate) copied: String,
}

/// Snapshot overrides once when opening Settings, so browsing previews does no file I/O.
pub(super) fn palette_overrides(text: &str) -> [Option<u32>; 8] {
	std::array::from_fn(|i| crate::theme::parse_color(&config::value(text, &format!("color{i}"))?))
}

impl SettingsEditor {
	/// Applies the choice of a segmented control: the tab position or the
	/// chrome style. Other targets are handled by the window.
	pub(super) fn choose(&mut self, target: SettingsTarget) {
		match target {
			SettingsTarget::SetVerticalTabs(side) => self.preferences.vertical_tabs = side,
			SettingsTarget::SetChromeStyle(look) => {
				self.preferences.chrome_style = look;
				self.picked_style = Some(look);
			}
			_ => {}
		}
	}

	pub(super) fn load() -> Self {
		let text = std::fs::read_to_string(config_path()).unwrap_or_default();
		let value = |key| config::value(&text, key);
		Self {
			theme: Theme::from_config(&text, std::env::var("POOPTERM_THEME").ok().as_deref(), None).kind,
			palette_overrides: palette_overrides(&text),
			preferences: Preferences::parse(&text),
			picked_style: None,
			wallpaper_path: value("wallpaper")
				.filter(|path| !path.is_empty())
				.map(PathBuf::from),
			wallpaper_strength: value("wallpaper_strength")
				.and_then(|value| value.parse().ok())
				.unwrap_or(35)
				.clamp(0, 100),
			status: "Change preferences, then click Save.".into(),
			page: SettingsPage::Main,
			recording_shortcut: None,
			shortcuts: Shortcuts::from_config(&text),
			fonts: FontPicker::new(Vec::new(), &value("font_family").unwrap_or_default()),
			font_features: crate::fonts::features::configured()
				.unwrap_or_else(|| crate::fonts::features::DEFAULT.to_vec()),
			font_weight: crate::fonts::parse_weight(value("font_weight").as_deref()),
			diagnostics_section: Section::default(),
			copied: String::new(),
		}
	}

	/// Shows `page`, listing the installed fonts the first time the Fonts
	/// page opens.
	pub(super) fn open(&mut self, page: SettingsPage) {
		self.page = page;
		self.recording_shortcut = None;
		self.copied.clear();
		if page == SettingsPage::Fonts && self.fonts.families.is_empty() {
			self.fonts.families = crate::fonts::system_fonts().monospace_families();
			if std::env::var_os("POOPTERM_FONT").is_some()
				|| read_config_value("font_path").is_some_and(|path| !path.trim().is_empty())
			{
				self.status = "POOPTERM_FONT or font_path overrides the font chosen here.".into();
			}
		}
	}

	/// Applies a `−` (`step < 0`) or `+` click on the stepper in `row`.
	fn step(&mut self, row: usize, step: isize) {
		let up = step > 0;
		let prefs = &mut self.preferences;
		match row {
			FONT_ROW => {
				prefs.font_size = prefs
					.font_size
					.stepped(SETTINGS_STEP, up, SETTINGS_MIN, SETTINGS_MAX)
			}
			SCROLLBACK_ROW => {
				prefs.scrollback_lines = if up {
					(prefs.scrollback_lines + 1000).min(100_000)
				} else {
					prefs.scrollback_lines.saturating_sub(1000)
				}
			}
			STRENGTH_ROW => {
				self.wallpaper_strength = if up {
					(self.wallpaper_strength + 5).min(100)
				} else {
					self.wallpaper_strength.saturating_sub(5)
				}
			}
			PADDING_ROW => {
				prefs.padding = if up {
					(prefs.padding + 1).min(32)
				} else {
					prefs.padding.saturating_sub(1)
				}
			}
			OPACITY_ROW => {
				prefs.opacity = if up {
					(prefs.opacity + 5).min(100)
				} else {
					prefs.opacity.saturating_sub(5).max(60)
				}
			}
			_ => {}
		}
	}
}

impl App {
	pub(super) fn open_settings_window(&mut self, event_loop: &ActiveEventLoop) {
		if let Some(window) = &self.settings_window {
			window.focus_window();
			return;
		}
		// The terminal's keyboard is not Settings'.
		self.with_phone(|phone| phone.asked = false);
		self.settings_editor = SettingsEditor::load();
		let attributes = crate::platform::identify(Window::default_attributes())
			.with_title("Poopterm Settings")
			.with_inner_size(LogicalSize::new(
				(DEFAULT_SIZE.0 + NAV_WIDTH) as f64,
				DEFAULT_SIZE.1 as f64,
			))
			.with_min_inner_size(LogicalSize::new(
				(MIN_SIZE.0 + NAV_WIDTH) as f64,
				MIN_SIZE.1 as f64,
			));
		// pr-check: window glue: on a phone Settings covers the screen and lays out round its insets
		#[cfg(target_os = "ios")]
		let attributes =
			attributes.with_inner_size(winit::dpi::PhysicalSize::new(self.width, self.height));
		// pr-check: end window glue
		let window = Arc::new(
			event_loop
				.create_window(attributes)
				.expect("failed to create settings window"),
		);
		#[cfg(target_os = "ios")]
		crate::ios_scene::adopt(&window);
		let renderer = renderer::Renderer::new(window.clone(), self.preferences.renderer);
		let (mut surface, _) = renderer.expect("settings surface");
		let size = window.inner_size();
		surface.resize(size.width.max(1), size.height.max(1));
		self.settings_width = size.width;
		self.settings_height = size.height;
		self.settings_surface = Some(surface);
		self.settings_window = Some(window.clone());
		window.request_redraw();
	}

	/// Opens the settings window on the About page, for the command palette
	/// and the macOS app menu alike.
	pub(super) fn open_about(&mut self, event_loop: &ActiveEventLoop) {
		// pr-check: window glue: opening the settings window needs the real event loop
		self.open_settings_window(event_loop);
		self.settings_editor.page = super::settings_hit::SettingsPage::About;
		if let Some(window) = &self.settings_window {
			window.request_redraw();
		}
		// pr-check: end window glue
	}

	pub(super) fn close_settings_window(&mut self) {
		self.settings_window = None;
		self.settings_surface = None;
		// pr-check: window glue: the terminal takes the keyboard back on a phone
		if let Some(window) = self.window.clone().filter(|_| self.touch_ui()) {
			window.focus_window();
		}
		// pr-check: end window glue
		self.with_phone(|phone| phone.asked = phone.active());
	}

	pub(super) fn redraw_settings(&self) {
		if let Some(window) = &self.settings_window {
			window.request_redraw();
		}
	}
}

impl SettingsEditor {
	/// The `config.toml` keys Save writes, and their values.
	pub(super) fn saved_values(&self) -> Vec<(&'static str, String)> {
		let editor = self;
		let preferences = editor.preferences;
		let wallpaper_path = editor.wallpaper_path.as_ref().map_or_else(
			|| "\"\"".to_owned(),
			|path| quote_config_string(&path.to_string_lossy()),
		);
		let mut values = vec![
			("theme", format!("\"{}\"", editor.theme.name())),
			("font_size", preferences.font_size.to_string()),
			("scrollback_lines", preferences.scrollback_lines.to_string()),
			("restore_sessions", preferences.restore_sessions.to_string()),
			("opacity", preferences.opacity.to_string()),
			("blur", preferences.blur.to_string()),
			("show_tabs", preferences.show_tabs.to_string()),
			("vertical_tabs", preferences.vertical_tabs.to_string()),
			("compact_tabs", preferences.compact_tabs.to_string()),
			(
				"window_frame",
				format!("\"{}\"", preferences.window_frame.name()),
			),
			(
				"show_new_tab_button",
				preferences.show_new_tab_button.to_string(),
			),
			(
				"show_settings_button",
				preferences.show_settings_button.to_string(),
			),
			("show_bottom_bar", preferences.show_bottom_bar.to_string()),
			("padding", preferences.padding.to_string()),
			("wallpaper", wallpaper_path),
			("wallpaper_strength", editor.wallpaper_strength.to_string()),
			("font_family", quote_config_string(&editor.fonts.chosen)),
			("font_weight", editor.font_weight.to_string()),
			(
				"font_features",
				crate::fonts::features::config_value(&editor.font_features),
			),
		];
		// Only a style picked here is written: the file may name one this
		// window does not offer.
		if let Some(look) = editor.picked_style {
			values.push(("chrome_style", format!("\"{}\"", look.name())));
		}
		for action in ShortcutAction::ALL {
			values.push((
				action.config_key(),
				quote_config_string(&editor.shortcuts.get(action).binding()),
			));
		}
		values
	}
}

impl App {
	pub(super) fn save_settings_config(&mut self) {
		let editor = &self.settings_editor;
		let preferences = editor.preferences;
		let saved_features = crate::fonts::features::configured()
			.unwrap_or_else(|| crate::fonts::features::DEFAULT.to_vec());
		let font_changed = read_config_value("font_family").unwrap_or_default().trim()
			!= editor.fonts.chosen
			|| crate::fonts::configured_weight() != editor.font_weight
			|| saved_features != editor.font_features;
		let result = config::save(&config_path(), &editor.saved_values());
		if let Err(error) = result {
			self.settings_editor.status = format!("Could not save: {error}");
		} else {
			self.settings_editor.picked_style = None;
			self.apply_saved_settings(preferences, font_changed);
		}
		self.redraw_settings();
		self.request_redraw();
	}

	fn apply_saved_settings(&mut self, preferences: Preferences, font_changed: bool) {
		if preferences.font_size != self.preferences.font_size {
			self.font_points = preferences.font_size;
		}
		self.preferences = preferences;
		self.with_phone(|phone| phone.setting = preferences.touch_ui);
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		self.apply_decorations();
		self.theme = Theme::load();
		self.shortcuts = Shortcuts::load();
		self.wallpaper_strength = self.settings_editor.wallpaper_strength;
		self.wallpaper = None;
		let mut status = "Saved. Settings applied.".to_owned();
		if let Some(path) = &self.settings_editor.wallpaper_path {
			match Wallpaper::load(path) {
				Ok(wallpaper) => self.wallpaper = Some(wallpaper),
				Err(error) => status = format!("Wallpaper could not be loaded: {error}"),
			}
		}
		if let Some(window) = self.window.clone() {
			self.apply_window_effects(&window, preferences);
		}
		// pr-check: window glue: sends each terminal's dark or light report (mode 2031) to its PTY
		for session in self.all_sessions() {
			let replies = {
				let mut term = session.term();
				term.set_theme(self.theme);
				term.set_scrollback_limit(preferences.scrollback_lines);
				std::mem::take(&mut term.responses)
			};
			replies.iter().for_each(|reply| session.write(reply));
		}
		// pr-check: end window glue
		if font_changed {
			self.fonts = crate::render::glyphs::FontSet::load();
		}
		self.apply_scale();
		self.selection = None;
		self.end_search();
		self.resize(self.width, self.height);
		self.ensure_active_tab_visible();
		let page = self.settings_editor.page;
		let fonts = std::mem::take(&mut self.settings_editor.fonts);
		self.settings_editor = SettingsEditor::load();
		self.settings_editor.page = page;
		self.settings_editor.fonts = fonts;
		self.settings_editor.status = status;
	}

	pub(super) fn settings_window_event(&mut self, event: WindowEvent) {
		self.settings_mods.update(&event);
		match event {
			WindowEvent::CloseRequested => self.close_settings_window(),
			WindowEvent::Resized(size) => {
				self.settings_width = size.width.max(1);
				self.settings_height = size.height.max(1);
				if let Some(surface) = self.settings_surface.as_mut() {
					surface.resize(self.settings_width, self.settings_height);
				}
				self.draw_settings();
			}
			WindowEvent::CursorMoved { position, .. } => {
				self.settings_cursor_pos = (position.x, position.y);
				self.redraw_settings();
			}
			WindowEvent::MouseInput {
				state: ElementState::Pressed,
				button: MouseButton::Left,
				..
			} => self.settings_click(),
			WindowEvent::Touch(touch) => {
				use crate::input::touch::{Action, phase};
				let at = (touch.location.x, touch.location.y);
				let action = self
					.settings_touches
					.event(phase(touch.phase), touch.id, at);
				match action {
					Some(Action::Click(x, y)) => {
						self.settings_cursor_pos = (x, y);
						self.settings_click();
					}
					// A finger moving up shows more of the page below.
					Some(Action::Scroll(pixels)) => self.scroll_settings(-pixels),
					None => {}
				}
			}
			WindowEvent::MouseWheel { delta, .. } if self.settings_editor.page == SettingsPage::Fonts => {
				let scale = self.settings_scale();
				let lines = match delta {
					MouseScrollDelta::LineDelta(_, y) => -y.round() as isize,
					MouseScrollDelta::PixelDelta(position) => {
						-(position.y / (FONT_LIST_STRIDE * scale) as f64).round() as isize
					}
				};
				let visible = font_list_rows(self.settings_height as usize, scale);
				self.settings_editor.fonts.scroll_by(lines, visible);
				self.redraw_settings();
			}
			WindowEvent::MouseWheel { delta, .. } => {
				let pixels = match delta {
					MouseScrollDelta::LineDelta(_, y) => -f64::from(y) * 40.0 * self.settings_scale() as f64,
					MouseScrollDelta::PixelDelta(position) => -position.y,
				};
				self.scroll_settings(pixels);
			}
			WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
				self.settings_key(&event)
			}
			WindowEvent::RedrawRequested => self.draw_settings(),
			_ => {}
		}
	}

	/// Scrolls the Settings page `pixels` further down (up when negative),
	/// as far as it goes.
	fn scroll_settings(&mut self, pixels: f64) {
		let scale = self.settings_scale();
		let size = (self.settings_width as usize, self.settings_height as usize);
		let shape = self.settings_shape();
		let visible = shape.page(size, scale).3;
		let extent = shape.extent(visible, scale);
		let scroll = scrolled(self.settings_scroll, pixels, visible, extent);
		if scroll != self.settings_scroll {
			self.settings_scroll = scroll;
			self.redraw_settings();
		}
	}

	/// How the Settings window is shared between its list and its page,
	/// clear of what the system keeps of the screen.
	pub(super) fn settings_shape(&self) -> Shape {
		let width = self.settings_width as usize;
		// iOS gives the window no close button; Done is ours to draw.
		let closable = !cfg!(target_os = "ios");
		shape(
			width,
			self.settings_scale(),
			(self.safe.0, self.safe.1),
			closable,
		)
		.beside(self.sides)
	}

	pub(super) fn settings_scale(&self) -> usize {
		self
			.settings_window
			.as_ref()
			.map_or(1, |window| window.scale_factor().round() as usize)
			.max(1)
	}

	fn settings_click(&mut self) {
		let point = (
			self.settings_cursor_pos.0.max(0.0) as usize,
			self.settings_cursor_pos.1.max(0.0) as usize,
		);
		self.settings_focus = None;
		self.settings_press(point);
	}

	/// Does what a click at physical `point` does in the Settings window.
	pub(super) fn settings_press(&mut self, point: (usize, usize)) {
		let scale = self.settings_scale();
		let size = (self.settings_width as usize, self.settings_height as usize);
		let page = (self.settings_editor.page, self.settings_scroll);
		let target = (self.settings_shape()).target(point, size, scale, page);
		if matches!(target, Some(SettingsTarget::Open(_))) {
			// Another page starts at its top.
			(self.settings_focus, self.settings_scroll) = (None, 0);
		}
		// pr-check: window glue: puts the report on the real clipboard
		if target == Some(SettingsTarget::CopyReport) {
			let written = clipboard_write(&report(&self.diagnostics()));
			self.settings_editor.copied = copied(written);
			return self.redraw_settings();
		}
		// pr-check: end window glue
		let editor = &mut self.settings_editor;
		match target {
			Some(SettingsTarget::Open(page)) => editor.open(page),
			Some(SettingsTarget::FontRow(row)) => {
				if let Some(entry) = editor.fonts.entry_at(row) {
					editor.fonts.select(entry);
					let weights = crate::fonts::weights_for(&editor.fonts.chosen);
					if let Some(weight) = selected_weight(&weights, editor.font_weight) {
						editor.font_weight = weight;
					}
					editor.status = "Font selected. Click Save to apply.".into();
				}
			}
			Some(SettingsTarget::FontWeight(index)) => {
				let weight = self
					.font_preview
					.as_ref()
					.and_then(|preview| weight_choices(&preview.weights).get(index).copied());
				if let Some(weight) = weight {
					editor.font_weight = weight;
					editor.status = "Weight changed. Click Save to apply.".into();
				}
			}
			Some(SettingsTarget::FontFeature(index)) => {
				if let Some(&tag) = FEATURE_CHOICES.get(index)
					&& self
						.font_preview
						.as_ref()
						.is_some_and(|preview| preview.available.contains(&tag))
				{
					FontPicker::toggle_feature(&mut editor.font_features, tag);
					editor.status = "Feature changed. Click Save to apply.".into();
				}
			}
			Some(SettingsTarget::SetShortcut(action)) => {
				editor.recording_shortcut = Some(action);
				editor.status = format!("Press a key chord for {}. Esc cancels.", action.label());
			}
			Some(SettingsTarget::Save) => return self.save_settings_config(),
			Some(SettingsTarget::Done) => return self.close_settings_window(),
			Some(SettingsTarget::ChooseWallpaper) => self.choose_wallpaper(),
			Some(SettingsTarget::ClearWallpaper) => {
				editor.wallpaper_path = None;
				editor.status = "Wallpaper cleared. Click Save to apply.".into();
			}
			Some(SettingsTarget::ToggleRestore) => {
				editor.preferences.restore_sessions = !editor.preferences.restore_sessions
			}
			Some(SettingsTarget::ToggleBlur) => editor.preferences.blur = !editor.preferences.blur,
			Some(SettingsTarget::ToggleTabs) => {
				editor.preferences.show_tabs = !editor.preferences.show_tabs
			}
			Some(target @ (SettingsTarget::SetVerticalTabs(_) | SettingsTarget::SetChromeStyle(_))) => {
				editor.choose(target)
			}
			Some(SettingsTarget::ToggleCompactTabs) => {
				editor.preferences.compact_tabs = !editor.preferences.compact_tabs
			}
			Some(SettingsTarget::ToggleNewTabButton) => {
				editor.preferences.show_new_tab_button = !editor.preferences.show_new_tab_button
			}
			Some(SettingsTarget::ToggleSettingsButton) => {
				editor.preferences.show_settings_button = !editor.preferences.show_settings_button
			}
			Some(SettingsTarget::ToggleWindowFrame) => {
				editor.preferences.window_frame = if editor.preferences.window_frame.is_frameless() {
					WindowFrame::Normal
				} else {
					WindowFrame::Frameless
				}
			}
			Some(SettingsTarget::ToggleBottomBar) => {
				editor.preferences.show_bottom_bar = !editor.preferences.show_bottom_bar
			}
			Some(SettingsTarget::Step(row, step)) => editor.step(row, step),
			Some(SettingsTarget::Theme(step)) => editor.theme = step_theme(editor.theme, step),
			Some(SettingsTarget::Section(section)) => editor.diagnostics_section = section,
			Some(SettingsTarget::CopyReport) | None => {}
		}
		self.redraw_settings();
	}

	/// What the Diagnostics page shows now.
	pub(super) fn diagnostics(&self) -> Diagnostics {
		// pr-check: window glue: reads the real renderer, environment and warnings
		let variable = std::env::var(backend::VARIABLE).ok();
		let preference = backend::preference(self.preferences.renderer, variable.as_deref());
		let gpu = self.renderer.as_ref().and_then(renderer::Renderer::facts);
		let home = crate::config::home_dir();
		let (drawing, frames) = (self.drawing.clone(), self.recent_frames.counts());
		let recent = crate::warnings::recent();
		// pr-check: end window glue
		// pr-check: window glue: gathers the shells and hands everything to the page model
		let processes = super::diagnostics_data::processes(self);
		let fonts = super::diagnostics_data::fonts(self);
		gather(
			drawing,
			frames,
			preference,
			gpu.as_ref(),
			recent,
			home,
			processes,
			fonts,
		)
		// pr-check: end window glue
	}

	fn choose_wallpaper(&mut self) {
		#[cfg(target_os = "ios")]
		{
			let result = self
				.settings_window
				.as_ref()
				.ok_or_else(|| "Settings window is closed".to_owned())
				.and_then(|window| crate::ios_photos::choose(window));
			self.settings_editor.status = match result {
				Ok(()) => "Choose a photo from your library…".into(),
				Err(error) => format!("Could not open Photos: {error}"),
			};
			self.redraw_settings();
		}
		#[cfg(not(target_os = "ios"))]
		{
			let picked = self.settings_window.as_ref().and_then(|window| {
				rfd::FileDialog::new()
					.set_title("Choose a terminal wallpaper")
					.add_filter("Wallpaper images", &["png", "jpg", "jpeg", "webp"])
					.set_parent(window.as_ref())
					.pick_file()
			});
			let Some(path) = picked else {
				return;
			};
			let editor = &mut self.settings_editor;
			match Wallpaper::load(&path) {
				Ok(_) => {
					editor.wallpaper_path = Some(path);
					editor.status = "Wallpaper selected. Click Save to apply.".into();
				}
				Err(error) => editor.status = format!("Could not use wallpaper: {error}"),
			}
		}
	}

	#[cfg(target_os = "ios")]
	pub(super) fn wallpaper_imported(&mut self, imported: Result<PathBuf, String>) {
		self.settings_editor.status =
			match imported.and_then(|path| Wallpaper::load(&path).map(|_| path)) {
				Ok(path) => {
					self.settings_editor.wallpaper_path = Some(path);
					"Photo selected. Tap Save to apply.".into()
				}
				Err(error) => format!("Could not use wallpaper: {error}"),
			};
		self.redraw_settings();
	}

	#[cfg(target_os = "ios")]
	pub(super) fn wallpaper_picker_cancelled(&mut self) {
		self.settings_editor.status = "No photo selected.".into();
		self.redraw_settings();
	}
}
