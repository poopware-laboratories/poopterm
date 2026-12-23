//! Tests of the bevelled chrome as recorded scenes, in every built-in theme
//! and at two scales: each piece draws only inside its own region, keeps
//! its text as text, and draws lit shapes where the flat look draws flat
//! ones. The GPU's tests replay the same scenes as quads.
use super::{
	chrome_scene_tests::{assert_inside, fonts, info, texts, themes},
	header::draw_header,
	popover::draw_popover,
	scene::{Command, Rect, Scene},
	sidebar::draw_sidebar,
	status_bar::draw_status_bar,
};
use crate::{
	shell_integration::ShellIntegration,
	term::status::{Progress, ProgressState},
	theme::Theme,
	ui::{
		bevel::Look,
		header::{HeaderInput, TabInfo, header},
		overlays::{Place, command_palette, search_box, search_buttons},
		search_controls::SearchControl,
		sidebar::{SidebarInput, SidebarState, SidebarTarget, sidebar},
		status_bar::{StatusInput, status_bar},
		tabs::{
			Marker, TabStripOptions, VerticalTabOptions, tab_layout_with_compaction, vertical_tab_layout,
		},
	},
};

/// Tabs with every part a tab can show: a split, progress, a marker, a tint.
fn tabs() -> Vec<TabInfo> {
	let mut tabs = vec![
		info("Shell"),
		info("cargo build"),
		info("vim"),
		info("htop"),
	];
	tabs[0].panes = 2;
	tabs[1].progress = Some(Progress {
		state: ProgressState::Normal,
		percent: Some(40),
	});
	tabs[1].marker = Some(Marker::Working);
	tabs[2].style.color = Some(0x20a060);
	tabs[3].marker = Some(Marker::Bell);
	tabs
}

/// Every bevelled piece of the chrome for `theme` at `scale` in `look`,
/// each with what it is and the region it must stay inside: the header
/// with the active tab tinted or not and a tab hovered, the sidebar as
/// rows and as a rail, the status bar, and the palette and search box.
pub(crate) fn chrome_scenes(theme: &Theme, scale: usize, look: Look) -> Vec<(String, Scene, Rect)> {
	let (width, height) = (960 * scale, 360 * scale);
	let tabs = tabs();
	let mut scenes = Vec::new();
	for active in [0, 2] {
		let options = TabStripOptions {
			left_reserve: 0,
			right_reserve: 0,
			scroll: 0,
			show_plus: true,
			show_settings: true,
			active_tab: active,
			compact_tabs: false,
		};
		let layout = tab_layout_with_compaction(width, tabs.len(), scale, options);
		let bar = 40 * scale;
		let hovered = (layout.tab_x(1) + 10 * scale) as f64;
		let mut model = header(&HeaderInput {
			layout: &layout,
			tabs: &tabs,
			count: tabs.len(),
			active,
			cursor: (hovered, 20.0 * scale as f64),
			bounds: (0, bar),
			px: 13.0 * scale as f32,
			theme,
		});
		model.colors.look = look;
		model.buttons[0].hovered = true;
		model.buttons[1].hovered = true;
		model.buttons[1].pressed = true;
		let mut scene = Scene::new(width, height);
		draw_header(&mut scene, &mut fonts(), &model);
		scenes.push((
			format!("header, tab {active} active"),
			scene,
			(0, 0, width, bar),
		));
	}
	for rail in [false, true] {
		let options = VerticalTabOptions {
			top_reserve: 0,
			status_height: 26 * scale,
			scroll: 0,
			active_tab: 0,
			compact_tabs: rail,
			show_plus: true,
			show_settings: true,
		};
		let layout = vertical_tab_layout(height, tabs.len(), scale, options);
		let state = SidebarState {
			tabs: tabs.clone(),
			first_visible: 0,
			count: tabs.len(),
			active: 0,
			target: Some(SidebarTarget::Tab {
				index: 1,
				close: false,
			}),
		};
		let mut model = sidebar(&SidebarInput {
			layout: &layout,
			state: &state,
			bounds: (0, height),
			px: 12.0 * scale as f32,
			theme,
		});
		model.style.colors.look = look;
		let mut scene = Scene::new(width, height);
		draw_sidebar(&mut scene, &mut fonts(), &model);
		scenes.push((format!("sidebar, rail {rail}"), scene, model.area));
	}
	let shell = ShellIntegration::default();
	let input = StatusInput {
		look,
		link: None,
		host: None,
		place: Some("root@box"),
		cwd: "poopterm",
		shell: &shell,
		size: (80, 24),
		theme: theme.kind.name(),
		broadcast: false,
		paused: false,
	};
	let rect = (0, height - 26 * scale, width, 26 * scale);
	let bar = status_bar(&input, rect, (scale, 12.0 * scale as f32), theme);
	let mut scene = Scene::new(width, height);
	draw_status_bar(&mut scene, &mut fonts(), &bar);
	scenes.push(("status bar".to_owned(), scene, rect));
	let place = Place {
		window: (width, height),
		top: 40 * scale,
		scale,
	};
	let px = 13.0 * scale as f32;
	let mut search = search_box(place, ("cargo", 3, 1), px, theme);
	search.buttons = search_buttons(place, true, Some(SearchControl::Next));
	for (what, mut model) in [
		("palette", command_palette(place, ("", false), px, theme)),
		("search box", search),
	] {
		model.style.colors.look = look;
		let mut scene = Scene::new(width, height);
		draw_popover(&mut scene, &mut fonts(), &model);
		scenes.push((what.to_owned(), scene, model.rect));
	}
	scenes
}

#[test]
fn every_bevelled_piece_draws_only_inside_its_region_in_every_theme() {
	for theme in themes() {
		for scale in [1, 2] {
			for (what, scene, bounds) in chrome_scenes(&theme, scale, Look::Bevel) {
				assert_inside(&scene, bounds, &format!("{:?} x{scale} {what}", theme.kind));
			}
		}
	}
}

#[test]
fn bevelled_titles_are_still_recorded_as_text() {
	let theme = &themes()[0];
	let scenes = chrome_scenes(theme, 1, Look::Bevel);
	let header = &scenes[0].1;
	let texts = texts(header);
	for title in ["Shell", "cargo build", "vim", "htop"] {
		assert!(
			texts.iter().any(|text| text.starts_with(title)),
			"{title} not in {texts:?}"
		);
	}
}

/// How many plain rectangles `scene` records: the bevel's gradients are
/// drawn as bands of them.
fn bands(scene: &Scene) -> usize {
	let rect = |command: &&Command| matches!(command, Command::Rect(..));
	scene.commands.iter().filter(rect).count()
}

#[test]
fn the_bevel_draws_its_gradients_where_the_flat_look_draws_flat_fills() {
	let theme = &themes()[0];
	let flat = chrome_scenes(theme, 1, Look::Flat);
	let bevel = chrome_scenes(theme, 1, Look::Bevel);
	for ((what, flat, _), (_, bevel, _)) in flat.iter().zip(&bevel) {
		assert!(
			bands(bevel) > bands(flat),
			"{what}: {} against {}",
			bands(bevel),
			bands(flat)
		);
	}
}

#[test]
fn both_looks_record_the_same_text() {
	for theme in themes().iter().take(3) {
		let flat = chrome_scenes(theme, 1, Look::Flat);
		let bevel = chrome_scenes(theme, 1, Look::Bevel);
		for ((what, flat, _), (_, bevel, _)) in flat.iter().zip(&bevel) {
			assert_eq!(texts(flat), texts(bevel), "{:?} {what}", theme.kind);
		}
	}
}

#[test]
fn the_bevel_scales_its_bands_with_the_display() {
	// At twice the scale a gradient has twice the rows to shade, so the
	// header's bar is drawn in at least as many bands.
	let theme = &themes()[0];
	let one = &chrome_scenes(theme, 1, Look::Bevel)[0].1;
	let two = &chrome_scenes(theme, 2, Look::Bevel)[0].1;
	assert!(
		bands(two) >= bands(one),
		"{} against {}",
		bands(two),
		bands(one)
	);
}
