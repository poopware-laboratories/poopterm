//! A mockup of the whole window chrome, drawn from the same models the
//! window uses, for before-and-after screenshots of chrome redesigns.
//! Ignored: run it by hand with `POOPTERM_MOCKUP_DIR` set to where the PNGs
//! go and `POOPTERM_MOCKUP_LOOK` to `flat`, `bevel` or `minimal`
//! (`cargo test --release -- --ignored chrome_mockup`).
mod desktop_tests;

use super::{
	settings_hit::SettingsPage,
	settings_nav::{NAV_WIDTH, compose_nav},
	settings_pen::Pen,
	settings_rows_tests::editor,
	settings_view::{compose_layout_settings, compose_main_settings},
};
use crate::{
	input::shortcuts::Shortcuts,
	render::{
		glyphs::FontSet,
		header::draw_header,
		painter::{ButtonStyle, Painter},
		popover::draw_popover,
		scene::Scene,
		sidebar::draw_sidebar,
		status_bar::draw_status_bar,
	},
	shell_integration::ShellIntegration,
	term::status::{Progress, ProgressState},
	theme::{Theme, ThemeKind},
	ui::{
		bevel::Look,
		chrome_colors::{ChromeColors, chrome_colors},
		header::{HeaderInput, TabInfo, header},
		overlays::{Place, palette_page, search_box, search_buttons, shortcut_hints},
		search_controls::SearchControl,
		sidebar::{SidebarInput, SidebarState, sidebar},
		status_bar::{StatusInput, status_bar},
		tabs::{Marker, TabStripOptions, VerticalTabOptions, tab_layout_for_look, vertical_tab_layout},
	},
};

const SCALE: usize = 2;
const WINDOW: (usize, usize) = (900, 560);
const TAB_HEIGHT: usize = 40;
const STATUS_HEIGHT: usize = 26;

fn fonts() -> FontSet {
	FontSet::load_ui()
}

fn tabs() -> Vec<TabInfo> {
	let tab = |title: &str, marker, progress, panes| TabInfo {
		title: title.to_owned(),
		style: Default::default(),
		marker,
		progress,
		panes,
	};
	let building = Progress {
		state: ProgressState::Normal,
		percent: Some(60),
	};
	vec![
		tab("~/poopterm", None, None, 2),
		tab("cargo build", Some(Marker::Working), Some(building), 1),
		tab("vim main.rs", None, None, 1),
		tab("htop", Some(Marker::Done), None, 1),
	]
}

/// Sample terminal output, in theme colors, from `top`.
fn terminal(p: &mut Scene, fonts: &mut FontSet, theme: &Theme, (left, top): (usize, usize)) {
	let px = 14.0 * SCALE as f32;
	let ascent = fonts.mono_glyph('M', px).metrics.height as i32;
	let lines: [&[(&str, u32)]; 7] = [
		&[
			("~/poopterm ", theme.palette[3]),
			("❯ cargo build --release", theme.fg),
		],
		&[
			("   Compiling ", theme.palette[2]),
			("poopterm v26.11.87", theme.fg),
		],
		&[
			("    Finished ", theme.palette[2]),
			("`release` profile [optimized]", theme.fg),
		],
		&[("~/poopterm ", theme.palette[3]), ("❯ ls src", theme.fg)],
		&[(
			"app  bench  fonts  gpu  render  term  ui  vt",
			theme.palette[4],
		)],
		&[
			("styles ", theme.fg),
			("bold ", theme.palette[1]),
			("italic ", theme.palette[5]),
		],
		&[("~/poopterm ", theme.palette[3]), ("❯ ", theme.fg)],
	];
	let advance = fonts.mono_glyph('M', px).metrics.advance_width.ceil() as usize;
	for (row, spans) in lines.iter().enumerate() {
		let mut x = left;
		let y = top + row * 20 * SCALE;
		for &(text, color) in spans.iter() {
			p.mono_text(x, y, text, px, ascent, color);
			x += text.chars().count() * advance;
		}
	}
}

/// The macOS window buttons, drawn as the system draws them.
fn traffic_lights(p: &mut Scene) {
	for (index, color) in [0xff5f57, 0xfebc2e, 0x28c840].into_iter().enumerate() {
		let size = 12 * SCALE;
		let x = (14 + index * 20) * SCALE;
		let y = (TAB_HEIGHT * SCALE - size) / 2;
		p.round_rect(x, y, size, size, size / 2, color);
	}
}

fn status(
	p: &mut Scene,
	fonts: &mut FontSet,
	(theme, look): (&Theme, Look),
	(left, width): (usize, usize),
) {
	let shell = ShellIntegration::default();
	let input = StatusInput {
		look,
		link: None,
		host: None,
		place: Some("s1oplus"),
		cwd: "poopterm",
		shell: &shell,
		size: (100, 30),
		theme: theme.kind.name(),
		broadcast: false,
		paused: false,
	};
	let height = STATUS_HEIGHT * SCALE;
	let rect = (left, p.height - height, width, height);
	let model = status_bar(&input, rect, (SCALE, 12.0 * SCALE as f32), theme);
	draw_status_bar(p, fonts, &model);
}

/// The window with tabs across the top and the command palette open.
fn compact(theme: &Theme, look: Look) -> Scene {
	let (width, height) = (WINDOW.0 * SCALE, WINDOW.1 * SCALE);
	let mut p = Scene::new(width, height);
	let fonts = &mut fonts();
	p.fill(theme.bg);
	let tabs = tabs();
	let options = TabStripOptions {
		left_reserve: 80 * SCALE,
		right_reserve: 0,
		scroll: 0,
		show_plus: true,
		show_settings: true,
		active_tab: 0,
		compact_tabs: false,
	};
	let layout = tab_layout_for_look(width, tabs.len(), SCALE, options, look);
	let hovered = layout.tab_x(2) + 20 * SCALE;
	let mut model = header(&HeaderInput {
		layout: &layout,
		tabs: &tabs,
		count: tabs.len(),
		active: 0,
		cursor: (hovered as f64, 20.0 * SCALE as f64),
		bounds: (0, TAB_HEIGHT * SCALE),
		px: 13.0 * SCALE as f32,
		theme,
	});
	model.colors.look = look;
	draw_header(&mut p, fonts, &model);
	traffic_lights(&mut p);
	terminal(
		&mut p,
		fonts,
		theme,
		(10 * SCALE, (TAB_HEIGHT + 10) * SCALE),
	);
	let place = Place {
		window: (width, height),
		top: TAB_HEIGHT * SCALE,
		scale: SCALE,
	};
	let (mut palette, _) = palette_page(
		place,
		("", false),
		look.toolbar_px(SCALE) * 0.86,
		theme,
		(look, 0),
	);
	palette.add_hints(shortcut_hints(&shortcuts(true), true));
	draw_popover(&mut p, fonts, &palette);
	status(&mut p, fonts, (theme, look), (0, width));
	p
}

/// The window with the tab sidebar and the search box open.
fn vertical(theme: &Theme, look: Look) -> Scene {
	let (width, height) = (WINDOW.0 * SCALE, WINDOW.1 * SCALE);
	let mut p = Scene::new(width, height);
	let fonts = &mut fonts();
	p.fill(theme.bg);
	let tabs = tabs();
	let top = TAB_HEIGHT * SCALE;
	let options = VerticalTabOptions {
		top_reserve: top,
		status_height: STATUS_HEIGHT * SCALE,
		scroll: 0,
		active_tab: 0,
		compact_tabs: false,
		show_plus: true,
		show_settings: true,
	};
	let layout = vertical_tab_layout(height, tabs.len(), SCALE, options);
	let state = SidebarState {
		tabs: tabs.clone(),
		first_visible: 0,
		count: tabs.len(),
		active: 0,
		target: None,
	};
	let mut model = sidebar(&SidebarInput {
		layout: &layout,
		state: &state,
		bounds: (top, height - top),
		px: 13.0 * SCALE as f32,
		theme,
	});
	// The title bar above the sidebar is the chrome's, as on macOS.
	p.rect(0, 0, width, top, chrome_colors(theme).chrome);
	p.rect(0, top - SCALE, width, SCALE, chrome_colors(theme).hairline);
	traffic_lights(&mut p);
	model.style.colors.look = look;
	draw_sidebar(&mut p, fonts, &model);
	let left = layout.sidebar_width;
	terminal(&mut p, fonts, theme, (left + 10 * SCALE, top + 10 * SCALE));
	let place = Place {
		window: (width, height),
		top,
		scale: SCALE,
	};
	let mut search = search_box(place, ("cargo", 3, 1), 14.0 * SCALE as f32, theme);
	search.buttons = search_buttons(place, true, Some(SearchControl::Next));
	search.style.colors.look = look;
	draw_popover(&mut p, fonts, &search);
	status(&mut p, fonts, (theme, look), (left, width - left));
	p
}

/// The shortcuts shown in a macOS or Linux palette, whatever the host.
fn shortcuts(mac: bool) -> Shortcuts {
	Shortcuts::from_config(if mac {
		"shortcut_new_tab = super+t\nshortcut_close_tab = super+w"
	} else {
		"shortcut_new_tab = ctrl+shift+n\nshortcut_close_tab = ctrl+shift+w"
	})
}

/// The Settings window on `page`, the Appearance page or the Layout page.
fn settings(theme: &Theme, look: Look, page_shown: SettingsPage) -> Scene {
	let (width, height) = ((760 + NAV_WIDTH) * SCALE, 640 * SCALE);
	let mut fonts = fonts();
	let mut p = Scene::new(width, height);
	let style = ButtonStyle {
		scale: SCALE,
		background: theme.bg,
		border: theme.border,
		accent: theme.palette[4],
		look,
	};
	let colors = ChromeColors {
		look,
		..chrome_colors(theme)
	};
	let px = 18.0 * SCALE as f32;
	let ascent = fonts.primary().horizontal_line_metrics(px).unwrap().ascent as i32;
	let mut pen = Pen {
		fonts: &mut fonts,
		px,
		ascent,
		color: theme.fg,
		scale: SCALE,
	};
	p.fill(if look == Look::Minimal {
		theme.bg
	} else {
		theme.border
	});
	p.rect(
		2 * SCALE,
		2 * SCALE,
		width - 4 * SCALE,
		height - 4 * SCALE,
		theme.bg,
	);
	let cursor = (-1.0, -1.0);
	compose_nav(&mut pen, &mut p, (page_shown, cursor), (&colors, theme.fg));
	let nav = NAV_WIDTH * SCALE;
	let mut page = Scene::new(width - nav, height);
	let mut editor = editor();
	editor.theme = theme.kind;
	editor.preferences.chrome_style = look;
	if page_shown == SettingsPage::Layout {
		compose_layout_settings(&editor, style, &mut page, &mut pen);
	} else {
		compose_main_settings(&editor, style, &mut page, &mut pen);
	}
	pen.footer(
		&mut page,
		style,
		("Save", 120),
		"Change preferences, then click Save.",
		&|_, _, _, _| false,
	);
	p.commands.extend(page.moved((nav, 0)).commands);
	p
}

fn save(scene: &Scene, path: &std::path::Path) {
	let (width, height) = (scene.width, scene.height);
	let mut pixels = vec![0; width * height];
	scene.replay(&mut Painter::new(&mut pixels, width, height), &mut fonts());
	save_pixels(&pixels, (width, height), path);
}

fn save_pixels(pixels: &[u32], (width, height): (usize, usize), path: &std::path::Path) {
	let bytes: Vec<u8> = pixels
		.iter()
		.flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8])
		.collect();
	let (w, h) = (width as u32, height as u32);
	image::save_buffer(path, &bytes, w, h, image::ColorType::Rgb8).unwrap();
}

#[test]
#[ignore = "writes screenshots; run by hand with POOPTERM_MOCKUP_DIR"]
fn chrome_mockup() {
	let dir = std::path::PathBuf::from(std::env::var("POOPTERM_MOCKUP_DIR").unwrap());
	std::fs::create_dir_all(&dir).unwrap();
	let look = match std::env::var("POOPTERM_MOCKUP_LOOK").as_deref() {
		Ok(name) => Look::named(name).unwrap(),
		Err(_) => Look::Flat,
	};
	for (name, kind) in [("dark", ThemeKind::Poop), ("light", ThemeKind::MacOsLight)] {
		let theme = Theme::from_kind(kind);
		save(
			&compact(&theme, look),
			&dir.join(format!("{name}-tabs-palette.png")),
		);
		save(
			&vertical(&theme, look),
			&dir.join(format!("{name}-sidebar-search.png")),
		);
		save(
			&settings(&theme, look, SettingsPage::Main),
			&dir.join(format!("{name}-settings.png")),
		);
		save(
			&settings(&theme, look, SettingsPage::Layout),
			&dir.join(format!("{name}-settings-layout.png")),
		);
	}
}
