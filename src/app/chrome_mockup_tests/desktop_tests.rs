//! Desktop previews using the window's own grid, chrome and platform button layouts.
use super::*;
use crate::{
	config::Preferences,
	parser::Parser,
	render::grid::{GridView, draw_grid},
	term::{Frame, Term},
	ui::{
		header::{WindowState, add_window_buttons},
		layout::layout,
		scale::chrome,
		window_controls::{ButtonLayout, place},
	},
};

/// Replay a short session through the parser, including colors and a bar cursor.
fn session(theme: Theme, (cols, rows): (usize, usize)) -> Frame {
	let mut term = Term::new(cols, rows, theme, "/".into());
	let prompt =
		"\x1b[34m~/Developer/poopterm\x1b[0m  \x1b[35mfeat/minimal-ui\x1b[0m\r\n\x1b[32m❯\x1b[0m ";
	let lines = [
		prompt,
		"git diff --stat\r\n",
		" src/render/header.rs     | 24 \x1b[32m++++++++++++++++++\x1b[31m------\x1b[0m\r\n",
		" src/render/popover.rs    | 16 \x1b[32m++++++++++++\x1b[31m----\x1b[0m\r\n",
		" src/ui/tabs.rs           |  8 \x1b[32m+++++\x1b[31m---\x1b[0m\r\n",
		" 3 files changed, 35 insertions(+), 13 deletions(-)\r\n\r\n",
		prompt,
		"cargo test --quiet --bin poopterm minimal\r\n\r\n",
		"running 34 tests\r\n",
		"\x1b[32m..................................\x1b[0m\r\n",
		"test result: \x1b[32mok\x1b[0m. 34 passed; 0 failed; 0 ignored\r\n\r\n",
		prompt,
		"\x1b[6 q",
	];
	let mut parser = Parser::new();
	for line in lines {
		parser.advance(&mut term, line.as_bytes());
	}
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	frame
}

fn desktop(theme: Theme, look: Look, platform: &str, palette: bool) -> (Vec<u32>, (usize, usize)) {
	let mac = platform == "macOS";
	let chrome = chrome(SCALE as f64, mac);
	let prefs = Preferences {
		padding: 18,
		chrome_style: look,
		show_bottom_bar: true,
		..Preferences::default()
	};
	let area = layout(&chrome, SCALE, &prefs, 0);
	let cell = (9 * SCALE, 21 * SCALE);
	let size = (94, 19);
	let (width, height) = area.window_size(size, cell);
	let frame = session(theme, size);
	let mut pixels = vec![theme.bg; width * height];
	let mut painter = Painter::new(&mut pixels, width, height);
	let view = GridView {
		frame: &frame,
		origin: (area.left, area.top),
		cell,
		px: 15. * SCALE as f32,
		ascent: 16 * SCALE as i32,
		scale: SCALE,
		default_bg: theme.bg,
		link_color: theme.palette[4],
		selection_colors: crate::ui::contrast::selection_colors(theme.bg),
		match_colors: (theme.bg, theme.palette[3]),
		selection: None,
		search_match: None,
		focused: true,
		padding: None,
		dim: None,
	};
	draw_grid(&mut painter, &mut FontSet::ui(None), &view, None);
	let mut scene = Scene::new(width, height);
	let mut ui = fonts();
	let px = look.toolbar_px(SCALE);
	let layout = if mac {
		ButtonLayout::default()
	} else {
		match platform {
			"GNOME" => ButtonLayout::parse(":close"),
			_ => ButtonLayout::fallback(),
		}
	};
	let controls = place(&layout, width, SCALE);
	let mut tabs = tabs();
	tabs.truncate(3);
	tabs[0].title = "poopterm".into();
	tabs[0].panes = 1;
	tabs[2].title = "notes.md".into();
	let options = TabStripOptions {
		left_reserve: if mac {
			80 * SCALE
		} else {
			controls.left_reserve
		},
		right_reserve: controls.right_reserve,
		scroll: 0,
		show_plus: true,
		show_settings: true,
		active_tab: 0,
		compact_tabs: false,
	};
	let layout = tab_layout_for_look(width, tabs.len(), SCALE, options, look);
	let cursor = (-1., -1.);
	let mut bar = header(&HeaderInput {
		layout: &layout,
		tabs: &tabs,
		count: tabs.len(),
		active: 0,
		cursor,
		bounds: (0, chrome.tab_height),
		px: px * 0.82,
		theme: &theme,
	});
	let state = WindowState {
		maximized: false,
		focused: true,
		pressed: None,
	};
	add_window_buttons(&mut bar, &controls, state, cursor);
	bar.colors.look = look;
	draw_header(&mut scene, &mut ui, &bar);
	if mac {
		traffic_lights(&mut scene);
	}
	let input = StatusInput {
		look,
		link: None,
		host: None,
		place: None,
		cwd: "poopterm",
		shell: &ShellIntegration::default(),
		size,
		theme: theme.kind.name(),
		broadcast: false,
		paused: false,
	};
	let rect = (0, height - area.status_height, width, area.status_height);
	let footer = status_bar(&input, rect, (SCALE, px * 0.76), &theme);
	draw_status_bar(&mut scene, &mut ui, &footer);
	if palette {
		let anchor = Place {
			window: (width, height),
			top: area.top,
			scale: SCALE,
		};
		let (mut panel, _) = palette_page(
			anchor.above_bottom(area.status_height),
			("", false),
			px * 0.86,
			&theme,
			(look, 1),
		);
		panel.add_hints(shortcut_hints(&shortcuts(mac), mac));
		draw_popover(&mut scene, &mut ui, &panel);
	}
	scene.replay(&mut painter, &mut ui);
	(pixels, (width, height))
}

#[test]
#[ignore = "writes the desktop comparison PNGs under POOPTERM_MOCKUP_DIR"]
fn desktop_preview() {
	let dir = std::path::PathBuf::from(std::env::var("POOPTERM_MOCKUP_DIR").unwrap());
	std::fs::create_dir_all(&dir).unwrap();
	let dark = Theme::from_kind(ThemeKind::TokyoNight);
	let light = Theme::from_kind(ThemeKind::MacOsLight);
	for (name, platform, theme, look, palette) in [
		("flat", "macOS", dark, Look::Flat, false),
		("macos", "macOS", dark, Look::Minimal, false),
		("linux", "KDE", light, Look::Minimal, false),
		("palette", "GNOME", light, Look::Minimal, true),
	] {
		let (pixels, size) = desktop(theme, look, platform, palette);
		save_pixels(&pixels, size, &dir.join(format!("{name}.png")));
	}
	save(
		&settings(&light, Look::Minimal, SettingsPage::Layout),
		&dir.join("settings.png"),
	);
	save(
		&settings(&dark, Look::Minimal, SettingsPage::Main),
		&dir.join("appearance.png"),
	);
}
