//! Drawing the Settings window. Row positions are logical pixels, multiplied by
//! the window scale; `settings_hit.rs` hit-tests clicks against the same
//! constants.
use super::*;
use super::{
	settings_diagnostics::compose_diagnostics,
	settings_focus::{draw_ring, focus_order},
	settings_font_preview::rect as preview_rect,
	settings_fonts::{
		FEATURE_COLUMNS, FEATURE_STRIDE, FEATURE_TOP, WEIGHT_LABEL_TOP, WEIGHT_TOP, feature_choices,
		feature_rect, selected_weight, weight_choices, weight_rect,
	},
	settings_hit::{SettingsPage, font_list_rows},
	settings_nav::{NAV_WIDTH, compose_nav},
	settings_pen::{Pen, blur_switch_rect},
	settings_shape::{Shape, clamp_scroll, compose_top},
};
use crate::input::shortcuts::ShortcutAction;
use crate::render::{
	painter::ButtonStyle,
	scene::{Rect, Scene},
};
use crate::ui::{
	about::{Tone, about_lines},
	bevel::Look,
	chrome_colors::{ChromeColors, chrome_colors},
	settings_layout::{MAIN, MIN_HEIGHT, NARROW},
};

pub(super) const THEME_ROW: usize = MAIN.theme;
/// The picked theme's credit, between the picker and the wallpaper label.
pub(super) const THEME_CREDIT_ROW: usize = MAIN.credit;
pub(super) const WALLPAPER_ROW: usize = MAIN.wallpaper;
pub(super) const FONT_ROW: usize = MAIN.font;
pub(super) const SCROLLBACK_ROW: usize = MAIN.scrollback;
pub(super) const RESTORE_ROW: usize = MAIN.restore;
pub(super) const STRENGTH_ROW: usize = MAIN.strength;
pub(super) const OPACITY_ROW: usize = MAIN.opacity;
pub(super) const SHOW_TABS_ROW: usize = 104;
pub(super) const VERTICAL_TABS_ROW: usize = 152;
pub(super) const NEW_TAB_BUTTON_ROW: usize = 200;
pub(super) const SETTINGS_BUTTON_ROW: usize = 248;
pub(super) const BOTTOM_BAR_ROW: usize = 296;
pub(super) const COMPACT_TABS_ROW: usize = 344;
pub(super) const PADDING_ROW: usize = 392;
pub(super) const FRAME_ROW: usize = 440;
pub(super) const CHROME_STYLE_ROW: usize = 488;
/// The chrome style control's segments, left to right, and their labels.
/// Bevel is left out on purpose: only `config.toml` turns it on.
pub(super) const CHROME_STYLES: [Look; 2] = [Look::Flat, Look::Minimal];
const CHROME_STYLE_LABELS: [&str; 2] = ["Flat", "Minimal"];
/// Shortcut rows sit closer than other pages' rows so all ten clear the
/// footer at the smallest window size.
pub(super) const SHORTCUT_ROWS: [(ShortcutAction, usize); 10] = rows(ShortcutAction::TABS);
/// The pane shortcuts' rows, spaced as the Shortcuts page's.
pub(super) const PANE_ROWS: [(ShortcutAction, usize); 8] = rows(ShortcutAction::PANES);
/// The clipboard and tab cycling shortcuts' rows, spaced the same.
pub(super) const CLIPBOARD_ROWS: [(ShortcutAction, usize); 6] = rows(ShortcutAction::CLIPBOARD);

/// `actions` with the tops of their rows, 44 logical pixels apart.
const fn rows<const N: usize>(actions: [ShortcutAction; N]) -> [(ShortcutAction, usize); N] {
	let mut rows = [(ShortcutAction::NewTab, 0); N];
	let mut i = 0;
	while i < N {
		rows[i] = (actions[i], 104 + 44 * i);
		i += 1;
	}
	rows
}
/// Top of the Fonts page's list and the distance between its rows.
pub(super) const FONT_LIST_TOP: usize = 104;
pub(super) const FONT_LIST_STRIDE: usize = 44;
/// The family list's right edge, leaving the rest of the page for preview.
pub(super) const FONT_LIST_RIGHT: usize = 320;
/// Default and minimum Settings window size, in logical pixels.
pub(super) const DEFAULT_SIZE: (usize, usize) = (760, 640);
pub(super) const MIN_SIZE: (usize, usize) = (680, MIN_HEIGHT);
/// Height of a settings row's controls.
pub(super) const ROW_HEIGHT: usize = 40;

/// Themes in the order the Settings picker cycles through them.
pub(super) const THEMES: [ThemeKind; 35] = [
	ThemeKind::MacOsDark,
	ThemeKind::MacOsLight,
	ThemeKind::Nord,
	ThemeKind::RosePine,
	ThemeKind::RosePineMoon,
	ThemeKind::RosePineDawn,
	ThemeKind::CatppuccinLatte,
	ThemeKind::CatppuccinFrappe,
	ThemeKind::CatppuccinMacchiato,
	ThemeKind::CatppuccinMocha,
	ThemeKind::Bark,
	ThemeKind::AmoledBlack,
	ThemeKind::Dracula,
	ThemeKind::Alucard,
	ThemeKind::GruvboxDark,
	ThemeKind::GruvboxLight,
	ThemeKind::TokyoNight,
	ThemeKind::TokyoNightStorm,
	ThemeKind::TokyoNightLight,
	ThemeKind::SolarizedDark,
	ThemeKind::SolarizedLight,
	ThemeKind::OneDark,
	ThemeKind::OneHalfLight,
	ThemeKind::KanagawaWave,
	ThemeKind::KanagawaDragon,
	ThemeKind::KanagawaLotus,
	ThemeKind::EverforestDark,
	ThemeKind::AyuDark,
	ThemeKind::AyuMirage,
	ThemeKind::AyuLight,
	ThemeKind::Sonokai,
	ThemeKind::NightOwl,
	ThemeKind::LightOwl,
	ThemeKind::Poop,
	ThemeKind::Custom,
];

/// Returns the theme `step` positions away from `current` in [`THEMES`].
pub(super) fn step_theme(current: ThemeKind, step: isize) -> ThemeKind {
	let index = THEMES
		.iter()
		.position(|&theme| theme == current)
		.unwrap_or(0);
	THEMES[(index as isize + step).rem_euclid(THEMES.len() as isize) as usize]
}

fn theme_label(kind: ThemeKind) -> String {
	match kind {
		ThemeKind::MacOsDark => "Dark Mode".to_owned(),
		ThemeKind::MacOsLight => "Light Mode".to_owned(),
		ThemeKind::Nord => "Nord".to_owned(),
		ThemeKind::RosePine => "Rosé Pine".to_owned(),
		ThemeKind::RosePineMoon => "Rosé Pine Moon".to_owned(),
		ThemeKind::RosePineDawn => "Rosé Pine Dawn".to_owned(),
		ThemeKind::Bark => "Bark".to_owned(),
		ThemeKind::AmoledBlack => "AMOLED Black".to_owned(),
		ThemeKind::Dracula => "Dracula".to_owned(),
		ThemeKind::Alucard => "Alucard (Dracula Light)".to_owned(),
		ThemeKind::GruvboxDark => "Gruvbox Dark".to_owned(),
		ThemeKind::GruvboxLight => "Gruvbox Light".to_owned(),
		ThemeKind::Custom => "Custom".to_owned(),
		_ => crate::theme_community::entry(kind).map_or_else(
			|| kind.name().replace("catppuccin-", "Catppuccin "),
			|entry| entry.label.to_owned(),
		),
	}
}

pub(super) fn wallpaper_picker_label(ios: bool) -> &'static str {
	if ios { "Photos…" } else { "Choose image…" }
}

impl App {
	pub(super) fn draw_settings(&mut self) {
		let scale = self
			.settings_window
			.as_ref()
			.map_or(1, |window| window.scale_factor().round() as usize)
			.max(1);
		let Some(renderer) = self.settings_surface.take() else {
			return;
		};
		let (width, height) = (self.settings_width as usize, self.settings_height as usize);
		// pr-check: window glue: draws the settings window's frame, which needs its window
		let mut scene = Scene::new(width, height);
		self.compose_settings(&mut scene, scale);
		self.settings_surface = self.show_settings(renderer, &scene);
		// pr-check: end window glue
	}

	fn compose_settings(&mut self, p: &mut Scene, scale: usize) {
		let (width, height) = (p.width, p.height);
		p.fill(if self.preferences.chrome_style == Look::Minimal {
			self.theme.bg
		} else {
			self.theme.border
		});
		p.rect(
			2 * scale,
			2 * scale,
			width.saturating_sub(4 * scale),
			height.saturating_sub(4 * scale),
			self.theme.bg,
		);
		// The page is drawn as if it stood alone, then moved beside or under the list.
		// A page taller than the room for it shows the band it is scrolled to.
		let shape = self.settings_shape();
		let (px, py, pw, ph) = shape.page((width, height), scale);
		let extent = shape.extent(ph, scale);
		let scroll = clamp_scroll(self.settings_scroll, ph, extent);
		let mut page = Scene::new(pw, extent);
		self.compose_page(&mut page, scale, (px as f64, py as f64 - scroll as f64));
		self.compose_list(p, scale, shape);
		p.commands
			.extend(page.band(scroll, ph).moved((px, py)).commands);
		// The focused control gets a ring in the accent, last so nothing covers it.
		let focused = self
			.settings_focus
			.and_then(|at| self.settings_focus_order(p, scale).get(at).copied());
		if let Some(rect) = focused {
			let (_, accent) = crate::ui::contrast::tab_text_colors(&self.theme);
			draw_ring(p, rect, scale, accent);
		}
	}

	/// The focusable rectangles of `scene`, drawn at `scale`, in Tab order.
	fn settings_focus_order(&self, scene: &Scene, scale: usize) -> Vec<Rect> {
		let size = (self.settings_width as usize, self.settings_height as usize);
		let (page, scroll) = (self.settings_editor.page, self.settings_scroll);
		let shape = self.settings_shape();
		// Across the top, the list comes first by position alone.
		let nav = if shape == Shape::Side {
			NAV_WIDTH * scale
		} else {
			0
		};
		focus_order(scene, nav, |point| {
			shape.target(point, size, scale, (page, scroll)).is_some()
		})
	}

	/// What the keyboard can focus right now, from a fresh drawing of the
	/// window.
	pub(super) fn settings_focus_rects(&mut self) -> Vec<Rect> {
		let scale = self.settings_scale();
		let (width, height) = (self.settings_width as usize, self.settings_height as usize);
		let saved = self.settings_focus.take();
		let mut scene = Scene::new(width, height);
		self.compose_settings(&mut scene, scale);
		self.settings_focus = saved;
		self.settings_focus_order(&scene, scale)
	}

	/// The list of pages, at the left or across the top as `shape` says.
	fn compose_list(&mut self, p: &mut Scene, scale: usize, shape: Shape) {
		let style = self.button_style(scale);
		let px = 18.0 * scale as f32;
		let ascent = (self.ui_fonts.primary())
			.horizontal_line_metrics(px)
			.map_or(self.ascent, |metrics| metrics.ascent.round() as i32);
		let colors = ChromeColors {
			look: self.preferences.chrome_style,
			..chrome_colors(&self.theme)
		};
		let mut pen = Pen {
			fonts: &mut self.ui_fonts,
			px,
			ascent,
			color: self.theme.fg,
			scale,
		};
		let (active, cursor) = (self.settings_editor.page, self.settings_cursor_pos);
		if shape == Shape::Side {
			return compose_nav(&mut pen, p, (active, cursor), (&colors, self.theme.fg));
		}
		compose_top(
			&mut pen,
			p,
			shape,
			(active, cursor),
			(&colors, self.theme.fg, style),
		);
	}

	/// The open page, as if it stood alone; it goes at `origin` in the window.
	fn compose_page(&mut self, p: &mut Scene, scale: usize, origin: (f64, f64)) {
		let px = 18.0 * scale as f32;
		let ascent = self
			.ui_fonts
			.primary()
			.horizontal_line_metrics(px)
			.map_or(self.ascent, |metrics| metrics.ascent.round() as i32);
		let style = self.button_style(scale);
		let cursor = (
			self.settings_cursor_pos.0 - origin.0,
			self.settings_cursor_pos.1 - origin.1,
		);
		let hovered = |x: usize, y: usize, w: usize, h: usize| {
			cursor.0 >= x as f64
				&& cursor.0 < (x + w) as f64
				&& cursor.1 >= y as f64
				&& cursor.1 < (y + h) as f64
		};
		if self.settings_editor.page == SettingsPage::Fonts {
			self.refresh_font_preview(scale, p.width);
		}
		let diagnostics =
			(self.settings_editor.page == SettingsPage::Diagnostics).then(|| self.diagnostics());
		let editor = &self.settings_editor;
		let colors = crate::ui::diagnostics_colors::diagnostics_colors(&self.theme);
		let mut pen = Pen {
			fonts: &mut self.ui_fonts,
			px,
			ascent,
			color: self.theme.fg,
			scale,
		};
		if let Some(diagnostics) = diagnostics {
			let (section, status) = (editor.diagnostics_section, &editor.copied);
			return compose_diagnostics(
				&diagnostics,
				section,
				status,
				&colors,
				style,
				p,
				&mut pen,
				&hovered,
			);
		}
		let x = 24 * scale;
		match editor.page {
			SettingsPage::About => {
				let colors = (self.theme.fg, chrome_colors(&self.theme).muted);
				compose_about(&mut pen, p, colors);
				return;
			}
			SettingsPage::Shortcuts => {
				let hint = "Click a binding, then press the new key chord. Esc cancels.";
				let rows = &SHORTCUT_ROWS[..];
				let page = ("Keyboard shortcuts", hint, rows);
				compose_shortcuts(editor, page, style, p, &mut pen, &hovered);
			}
			SettingsPage::Panes => {
				let hint = "Split a tab into panes and move between them. Click to change.";
				let rows = &PANE_ROWS[..];
				let page = ("Pane shortcuts", hint, rows);
				compose_shortcuts(editor, page, style, p, &mut pen, &hovered);
			}
			SettingsPage::Clipboard => {
				let hint = "Copy, paste, quick select and move between tabs. Click to change.";
				let page = ("Clipboard and tab shortcuts", hint, &CLIPBOARD_ROWS[..]);
				compose_shortcuts(editor, page, style, p, &mut pen, &hovered);
			}
			SettingsPage::Layout => compose_layout_settings(editor, style, p, &mut pen),
			SettingsPage::Fonts => {
				pen.text(p, x, 28, "Fonts", 1.0);
				let visible = font_list_rows(p.height, scale);
				let fonts = &editor.fonts;
				let hint = if fonts.len() > visible {
					"Monospace fonts on this system. Scroll or use ↑ ↓ for more."
				} else {
					"Monospace fonts installed on this system."
				};
				pen.hint(p, hint);
				let selected = fonts.selected();
				let list_width = FONT_LIST_RIGHT * scale;
				for row in 0..visible {
					let Some(entry) = fonts.entry_at(row) else {
						break;
					};
					let top = FONT_LIST_TOP + row * FONT_LIST_STRIDE;
					let rect = (
						x,
						top * scale,
						list_width.saturating_sub(24 * scale),
						ROW_HEIGHT * scale,
					);
					let lit = selected == Some(entry) || hovered(rect.0, rect.1, rect.2, rect.3);
					p.button(rect, style, lit);
					let label = pen.fit(fonts.label(entry), rect.2.saturating_sub(32 * scale), 0.82);
					pen.text(p, x + 16 * scale, top + 9, &label, 0.82);
				}
				let (px, py, pw, ph) = preview_rect(p.width, scale);
				pen.text(p, px, 84, "Preview", 0.78);
				p.round_rect(px, py, pw, ph, 6 * scale, self.theme.border);
				if let Some(preview) = &self.font_preview {
					p.image(
						preview.bitmap.clone(),
						(px as isize, py as isize),
						(px, py, px + pw, py + ph),
						(1, 1),
					);
				}
				pen.text(p, px, 270, "Features", 0.78);
				let available = self
					.font_preview
					.as_ref()
					.map(|preview| preview.available.as_slice())
					.unwrap_or(&[]);
				let choices = feature_choices(available);
				let note = "More in config.toml";
				let note_width = pen.width(note, 0.62);
				if available.len() > choices.len() && pw > note_width {
					let muted = chrome_colors(&self.theme).muted;
					pen.tinted(p, px + pw - note_width, 272, note, 0.62, muted);
				}
				if choices.is_empty() {
					pen.text(p, px, 292, "No optional features in this font.", 0.7);
				} else {
					let accent = crate::ui::contrast::tab_text_colors(&self.theme).1;
					for (shown, (_, tag)) in choices.iter().enumerate() {
						let Some(rect) = feature_rect(shown, p.width, scale) else {
							break;
						};
						let selected = editor.font_features.contains(tag);
						p.button(
							rect,
							style,
							selected || hovered(rect.0, rect.1, rect.2, rect.3),
						);
						let label = String::from_utf8_lossy(tag);
						let color = if selected { accent } else { self.theme.fg };
						let y = FEATURE_TOP + (shown / FEATURE_COLUMNS) * FEATURE_STRIDE + 6;
						pen.tinted(p, rect.0 + 8 * scale, y, &label, 0.72, color);
					}
				}
				let weights = self
					.font_preview
					.as_ref()
					.map(|preview| weight_choices(&preview.weights))
					.unwrap_or_default();
				if !weights.is_empty() {
					pen.text(p, px, WEIGHT_LABEL_TOP, "Weight", 0.78);
					let selected = selected_weight(&weights, editor.font_weight);
					let accent = crate::ui::contrast::tab_text_colors(&self.theme).1;
					for (index, &weight) in weights.iter().enumerate() {
						let Some(rect) = weight_rect(index, p.width, scale) else {
							break;
						};
						let lit = selected == Some(weight);
						p.button(rect, style, lit || hovered(rect.0, rect.1, rect.2, rect.3));
						let label = weight.to_string();
						let color = if lit { accent } else { self.theme.fg };
						let text_x = rect.0 + rect.2.saturating_sub(pen.width(&label, 0.68)) / 2;
						pen.tinted(p, text_x, WEIGHT_TOP + 6, &label, 0.68, color);
					}
				}
			}
			SettingsPage::Main => compose_main_settings(editor, style, p, &mut pen),
			// Drawn above, with its own footer.
			SettingsPage::Diagnostics => return,
		}
		pen.footer(p, style, ("Save", 120), &editor.status, &hovered);
	}
}

/// The About page: its lines centered, in `(strong, muted)` colors.
pub(super) fn compose_about(pen: &mut Pen, p: &mut Scene, (strong, muted): (u32, u32)) {
	let version = (env!("CARGO_PKG_VERSION"), env!("POOPTERM_CODENAME"));
	for line in about_lines(version.0, version.1) {
		let color = if line.tone == Tone::Strong {
			strong
		} else {
			muted
		};
		pen.centered_row(p, (line.row, line.size, color), &line.text);
	}
}

/// The Layout page: tab position, switches for the bars and buttons, and
/// the terminal's padding.
pub(super) fn compose_layout_settings(
	editor: &SettingsEditor,
	style: ButtonStyle,
	p: &mut Scene,
	pen: &mut Pen,
) {
	let x = 24 * pen.scale;
	pen.text(p, x, 28, "Layout", 1.0);
	pen.hint(
		p,
		"Tabs, toolbar buttons, the bottom bar, and the window frame.",
	);
	if style.look == Look::Minimal {
		settings_minimal::layout_groups(p, style, pen.color);
	}
	let prefs = editor.preferences;
	for (row, label, enabled) in [
		(SHOW_TABS_ROW, "Show tabs", prefs.show_tabs),
		(
			NEW_TAB_BUTTON_ROW,
			"Show new tab button",
			prefs.show_new_tab_button,
		),
		(
			SETTINGS_BUTTON_ROW,
			"Show settings button",
			prefs.show_settings_button,
		),
		(BOTTOM_BAR_ROW, "Show bottom bar", prefs.show_bottom_bar),
		(COMPACT_TABS_ROW, "Compact tabs", prefs.compact_tabs),
		(
			FRAME_ROW,
			"Square window (no title bar)",
			prefs.window_frame.is_frameless(),
		),
	] {
		pen.text(p, x, row + 8, label, 0.82);
		pen.switch(p, style, row, enabled);
	}
	pen.text(p, x, VERTICAL_TABS_ROW + 8, "Tab position", 0.82);
	let labels = ["Top", "Side"];
	pen.segmented(
		p,
		style,
		VERTICAL_TABS_ROW,
		&labels,
		usize::from(prefs.vertical_tabs),
	);
	pen.text(p, x, CHROME_STYLE_ROW + 8, "Chrome style", 0.82);
	let chosen = CHROME_STYLES
		.iter()
		.position(|&look| look == prefs.chrome_style);
	pen.segmented(
		p,
		style,
		CHROME_STYLE_ROW,
		&CHROME_STYLE_LABELS,
		chosen.unwrap_or(CHROME_STYLES.len()),
	);
	pen.text(p, x, PADDING_ROW + 8, "Padding", 0.82);
	pen.stepper(p, style, PADDING_ROW, &format!("{} px", prefs.padding));
}

/// The main page: theme, wallpaper, steppers and session restore.
/// A page of shortcut `rows` under its title and hint, each row's action
/// with its binding on a button, or a prompt while it is being recorded.
pub(super) fn compose_shortcuts(
	editor: &SettingsEditor,
	(title, hint, rows): (&str, &str, &[(ShortcutAction, usize)]),
	style: ButtonStyle,
	p: &mut Scene,
	pen: &mut Pen,
	hovered: &dyn Fn(usize, usize, usize, usize) -> bool,
) {
	let x = 24 * pen.scale;
	pen.text(p, x, 28, title, 1.0);
	pen.hint(p, hint);
	for &(action, row) in rows {
		let recording = editor.recording_shortcut == Some(action);
		let label = match recording {
			true => "Press keys…".to_owned(),
			false => (editor.shortcuts.get(action)).display(cfg!(target_os = "macos")),
		};
		pen.text(p, x, row + 10, action.label(), 0.78);
		pen.wide_button(p, style, row, &label, recording, hovered);
	}
}

pub(super) fn compose_main_settings(
	editor: &SettingsEditor,
	style: ButtonStyle,
	p: &mut Scene,
	pen: &mut Pen,
) {
	let (width, s) = (p.width, pen.scale);
	let x = 24 * s;
	let content_w = width.saturating_sub(48 * s);
	if style.look == Look::Minimal {
		pen.text(p, x, 24, "Appearance", 1.0);
		settings_minimal::swatches(p, editor, s);
	} else {
		pen.text(p, x, 24, "Settings", 1.0);
		pen.text(p, x, MAIN.heading, "Appearance", 0.82);
	}
	pen.text(p, x, MAIN.theme_label, "Color theme", 0.76);

	let button_w = 48 * s;
	let theme_y = THEME_ROW * s;
	for (bx, label) in [(x, "‹"), (x + content_w.saturating_sub(button_w), "›")] {
		p.button((bx, theme_y, button_w, ROW_HEIGHT * s), style, false);
		pen.text(p, bx + 18 * s, THEME_ROW + 7, label, 1.0);
	}
	let theme_x = x + button_w + 8 * s;
	let theme_w = content_w.saturating_sub(2 * button_w + 16 * s);
	p.button((theme_x, theme_y, theme_w, ROW_HEIGHT * s), style, false);
	pen.text(
		p,
		theme_x + 12 * s,
		THEME_ROW + 9,
		&theme_label(editor.theme),
		0.82,
	);
	let credit = pen.fit(&editor.theme.credit().line(), content_w, 0.62);
	pen.text(p, x, THEME_CREDIT_ROW, &credit, 0.62);

	pen.text(p, x, MAIN.wallpaper_label, "Background wallpaper", 0.76);
	for (bx, bw, label) in [
		(x, 152 * s, wallpaper_picker_label(cfg!(target_os = "ios"))),
		(x + 164 * s, 96 * s, "Clear"),
	] {
		p.button((bx, WALLPAPER_ROW * s, bw, 32 * s), style, false);
		pen.text(p, bx + 12 * s, WALLPAPER_ROW + 6, label, 0.68);
	}
	let wallpaper_name: String = editor
		.wallpaper_path
		.as_ref()
		.and_then(|path| path.file_name())
		.and_then(|name| name.to_str())
		.unwrap_or("No wallpaper selected")
		.chars()
		.take(32)
		.collect();
	let name_x = x + 272 * s;
	let wallpaper_name = pen.fit(&wallpaper_name, width.saturating_sub(name_x + 24 * s), 0.66);
	pen.text(p, name_x, WALLPAPER_ROW + 6, &wallpaper_name, 0.66);

	let prefs = editor.preferences;
	let mut steppers = vec![
		(FONT_ROW, "Font size", prefs.font_size.to_string()),
		(
			SCROLLBACK_ROW,
			"Scrollback lines",
			prefs.scrollback_lines.to_string(),
		),
		(
			STRENGTH_ROW,
			"Wallpaper strength",
			format!("{}%", editor.wallpaper_strength),
		),
	];
	if crate::render::translucency::ADJUSTABLE {
		// A narrow page shortens the label to make room for the blur switch.
		let label = match width / s.max(1) < NARROW {
			true => "Opacity",
			false => "Window opacity",
		};
		steppers.push((OPACITY_ROW, label, format!("{}%", prefs.opacity)));
		let switch = blur_switch_rect(width, OPACITY_ROW, s);
		let label_x = switch.0.saturating_sub(48 * s);
		pen.text(p, label_x, OPACITY_ROW + 8, "Blur", 0.82);
		pen.switch_at(p, style, (switch, OPACITY_ROW), prefs.blur);
	}
	for (row, label, value) in steppers {
		pen.text(p, x, row + 8, label, 0.82);
		pen.stepper(p, style, row, &value);
	}

	pen.text(p, x, RESTORE_ROW + 8, "Restore tabs on launch", 0.82);
	pen.switch(p, style, RESTORE_ROW, prefs.restore_sessions);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_picker_lists_every_theme_once_with_custom_last() {
		let mut kind = ThemeKind::MacOsDark;
		loop {
			let count = THEMES.iter().filter(|&&listed| listed == kind).count();
			assert_eq!(count, 1, "{}", kind.name());
			kind = kind.next();
			if kind == ThemeKind::MacOsDark {
				break;
			}
		}
		assert_eq!(THEMES.last(), Some(&ThemeKind::Custom));
	}

	#[test]
	fn the_picker_offers_the_new_themes_by_name() {
		for (kind, label) in [
			(ThemeKind::Dracula, "Dracula"),
			(ThemeKind::Alucard, "Alucard (Dracula Light)"),
			(ThemeKind::GruvboxDark, "Gruvbox Dark"),
			(ThemeKind::GruvboxLight, "Gruvbox Light"),
		] {
			assert!(THEMES.contains(&kind), "{label}");
			assert_eq!(theme_label(kind), label);
		}
		assert_eq!(step_theme(ThemeKind::AmoledBlack, 1), ThemeKind::Dracula);
		assert_eq!(
			step_theme(ThemeKind::GruvboxDark, 1),
			ThemeKind::GruvboxLight
		);
		assert_eq!(step_theme(ThemeKind::Dracula, -1), ThemeKind::AmoledBlack);
	}

	#[test]
	fn the_credit_sits_between_the_picker_and_the_wallpaper_label() {
		// The picker ends at THEME_ROW + ROW_HEIGHT; the credit's small text
		// is about 12 high and ends before the wallpaper label.
		const { assert!(THEME_CREDIT_ROW >= THEME_ROW + ROW_HEIGHT) };
		const { assert!(THEME_CREDIT_ROW + 14 <= MAIN.wallpaper_label) };
	}

	#[test]
	fn every_picked_theme_has_a_credit_line() {
		for kind in THEMES {
			let line = kind.credit().line();
			assert!(line.starts_with("by "), "{line}");
			assert!(line.contains(kind.credit().license), "{line}");
		}
	}

	#[test]
	fn theme_picker_includes_nord_and_every_rose_pine_variant() {
		assert_eq!(THEMES[2], ThemeKind::Nord);
		assert_eq!(THEMES[3], ThemeKind::RosePine);
		assert_eq!(THEMES[4], ThemeKind::RosePineMoon);
		assert_eq!(THEMES[5], ThemeKind::RosePineDawn);
		assert_eq!(theme_label(ThemeKind::Nord), "Nord");
		assert_eq!(theme_label(ThemeKind::RosePine), "Rosé Pine");
		assert_eq!(theme_label(ThemeKind::RosePineMoon), "Rosé Pine Moon");
		assert_eq!(theme_label(ThemeKind::RosePineDawn), "Rosé Pine Dawn");
		assert_eq!(step_theme(ThemeKind::MacOsLight, 1), ThemeKind::Nord);
		assert_eq!(step_theme(ThemeKind::Nord, 1), ThemeKind::RosePine);
		assert_eq!(step_theme(ThemeKind::RosePine, 1), ThemeKind::RosePineMoon);
		assert_eq!(
			step_theme(ThemeKind::RosePineMoon, 1),
			ThemeKind::RosePineDawn
		);
		assert_eq!(
			step_theme(ThemeKind::RosePineDawn, 1),
			ThemeKind::CatppuccinLatte
		);
	}

	#[test]
	fn theme_picker_steps_back_and_forth_through_new_variants() {
		assert_eq!(step_theme(ThemeKind::Nord, -1), ThemeKind::MacOsLight);
		assert_eq!(step_theme(ThemeKind::Nord, 1), ThemeKind::RosePine);
		assert_eq!(step_theme(ThemeKind::RosePine, -1), ThemeKind::Nord);
		assert_eq!(step_theme(ThemeKind::RosePine, 1), ThemeKind::RosePineMoon);
		assert_eq!(step_theme(ThemeKind::RosePineMoon, -1), ThemeKind::RosePine);
		assert_eq!(
			step_theme(ThemeKind::RosePineMoon, 1),
			ThemeKind::RosePineDawn
		);
		assert_eq!(
			step_theme(ThemeKind::RosePineDawn, -1),
			ThemeKind::RosePineMoon
		);
		assert_eq!(
			step_theme(ThemeKind::RosePineDawn, 1),
			ThemeKind::CatppuccinLatte
		);
	}

	#[test]
	fn the_picker_steps_through_the_community_themes_in_cycle_order() {
		assert_eq!(THEMES.len(), 35);
		let first = ThemeKind::TokyoNight;
		assert_eq!(step_theme(ThemeKind::GruvboxLight, 1), first);
		assert_eq!(step_theme(first, -1), ThemeKind::GruvboxLight);
		assert_eq!(step_theme(ThemeKind::LightOwl, 1), ThemeKind::Poop);
		let mut kind = first;
		for entry in &crate::theme_community::COMMUNITY {
			assert_eq!(kind, entry.kind);
			assert_eq!(theme_label(kind), entry.label);
			assert_eq!(step_theme(step_theme(kind, 1), -1), kind);
			kind = step_theme(kind, 1);
		}
		assert_eq!(kind, ThemeKind::Poop);
	}

	#[test]
	fn theme_picker_wraps_in_both_directions() {
		assert_eq!(step_theme(ThemeKind::MacOsDark, -1), ThemeKind::Custom);
		assert_eq!(step_theme(ThemeKind::Custom, 1), ThemeKind::MacOsDark);
		assert_eq!(step_theme(ThemeKind::Poop, 1), ThemeKind::Custom);
		assert_eq!(step_theme(ThemeKind::CatppuccinMocha, 1), ThemeKind::Bark);
		assert_eq!(step_theme(ThemeKind::Bark, 1), ThemeKind::AmoledBlack);
	}
}
