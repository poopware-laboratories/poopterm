//! Scene and pixel tests for Minimal chrome.
use super::{
	bevel_scene_tests::chrome_scenes,
	chrome_scene_tests::{assert_inside, fonts, info, texts, themes},
	header::{body, draw_header},
	painter::Painter,
	popover::draw_popover,
	scene::{Command, Scene},
	status_bar::draw_status_bar,
	window_icons::WindowIcon,
};
use crate::{
	theme::{Theme, ThemeKind},
	ui::{
		bevel::Look,
		contrast::{TEXT, ratio},
		header::{HeaderInput, TabInfo, header},
		overlays::{Place, command_palette, search_box},
		tabs::{Marker, TabStripOptions, tab_layout_for_look},
	},
};

fn icons(scene: &Scene, needle: WindowIcon) -> Vec<(usize, usize)> {
	scene
		.commands
		.iter()
		.filter_map(|cmd| match cmd {
			Command::Icon { at, icon, .. } if *icon == needle => Some(*at),
			_ => None,
		})
		.collect()
}

fn header_scene(
	tabs: &[TabInfo],
	active: usize,
	scale: usize,
	cursor: (f64, f64),
	theme: &Theme,
) -> Scene {
	let width = 900 * scale;
	let opts = TabStripOptions {
		left_reserve: 0,
		right_reserve: 0,
		scroll: 0,
		show_plus: true,
		show_settings: true,
		active_tab: active,
		compact_tabs: false,
	};
	let layout = tab_layout_for_look(width, tabs.len(), scale, opts, Look::Minimal);
	let mut header = header(&HeaderInput {
		layout: &layout,
		tabs,
		count: tabs.len(),
		active,
		cursor,
		bounds: (0, 40 * scale),
		px: 13.0 * scale as f32,
		theme,
	});
	header.colors.look = Look::Minimal;
	let mut scene = Scene::new(width, 40 * scale);
	draw_header(&mut scene, &mut fonts(), &header);
	scene
}

fn pixels(scene: &Scene, mut pixels: Vec<u32>) -> Vec<u32> {
	scene.replay(
		&mut Painter::new(&mut pixels, scene.width, scene.height),
		&mut fonts(),
	);
	pixels
}

#[test]
fn minimal_header_marks_the_shell_without_overwriting_activity_or_pane_controls() {
	let theme = Theme::from_kind(ThemeKind::Nord);
	let mut tabs = [info("Shell"), info("build"), info("serve")];
	tabs[0].panes = 2;
	tabs[1].marker = Some(Marker::Working);
	tabs[2].marker = Some(Marker::Bell);
	for s in [1, 2] {
		let scene = header_scene(&tabs, 0, s, (-1., -1.), &theme);
		assert_eq!(icons(&scene, WindowIcon::Prompt), [(20 * s, 14 * s)]);
		assert_eq!(icons(&scene, WindowIcon::Settings), [(868 * s, 14 * s)]);
		assert_eq!(icons(&scene, WindowIcon::Close).len(), 1);
		assert!(texts(&scene).contains(&"!"));
		assert!(
			scene
				.commands
				.iter()
				.any(|cmd| matches!(cmd,Command::RoundRect((_,_,w,h),..)
			if *w==6*s && *h==6*s)),
			"working dot"
		);
		// The pane icon starts 44 points in from the end, before close.
		let title = scene
			.commands
			.iter()
			.find_map(|cmd| match cmd {
				Command::Text { text, clip, .. } if text == "Shell" => Some(clip),
				_ => None,
			})
			.unwrap();
		assert!(title.0 >= 32 * s);
		assert!(title.0 + title.2 <= (208 - 44) * s);
		let hover = header_scene(&tabs, 0, s, ((250 * s) as f64, (18 * s) as f64), &theme);
		assert_eq!(icons(&hover, WindowIcon::Close).len(), 2);
	}
}

#[test]
fn minimal_header_repainting_a_changed_strip_equals_a_fresh_frame() {
	let mut tabs = [info("local"), info("test"), info("ssh")];
	let theme = Theme::from_kind(ThemeKind::MacOsLight);
	for s in [1, 2] {
		let make = |tabs: &[TabInfo], active, cursor| header_scene(tabs, active, s, cursor, &theme);
		let idle = make(&tabs, 0, (-1., -1.));
		let before = pixels(&idle, vec![0; idle.width * idle.height]);
		tabs[0].marker = Some(Marker::Done);
		tabs[1].style.color = Some(0x258654);
		let changed = make(&tabs, 1, ((195 * s) as f64, (20 * s) as f64));
		let full = pixels(&changed, vec![0; idle.width * idle.height]);
		assert_ne!(before, full);
		assert!(
			pixels(&changed, before) == full,
			"old hover or active pixels leaked at {s}x"
		);
		let single = make(&tabs[2..], 0, (-1., -1.));
		assert!(icons(&single, WindowIcon::Close).is_empty());
		assert!(pixels(&single, full) == pixels(&single, vec![0; idle.width * idle.height]));
		tabs[0].marker = None;
		tabs[1].style.color = None;
	}
}

#[test]
fn minimal_active_tabs_have_readable_text_in_every_theme() {
	let tabs = [info("active"), info("other")];
	for theme in themes() {
		let scene = header_scene(&tabs, 0, 1, (-1., -1.), &theme);
		let rect = body(8, 200, (0, 40), 1);
		let fill = scene
			.commands
			.iter()
			.find_map(|cmd| match cmd {
				Command::RoundRect(r, _, fill) if *r == rect => Some(*fill),
				_ => None,
			})
			.unwrap();
		assert_ne!(fill, theme.bg, "{:?} has no selection", theme.kind);
		assert!(ratio(fill, theme.fg) >= TEXT, "{:?}", theme.kind);
	}
}

#[test]
fn minimal_chrome_stays_in_its_damage_regions() {
	for theme in themes() {
		for scale in [1, 2] {
			for (what, scene, bounds) in chrome_scenes(&theme, scale, Look::Minimal) {
				assert_inside(&scene, bounds, &format!("{:?} {what} x{scale}", theme.kind));
			}
		}
	}
}

#[test]
fn minimal_search_and_palette_have_an_inline_icon_but_rename_does_not() {
	let theme = Theme::from_kind(ThemeKind::MacOsDark);
	for scale in [1, 2] {
		let place = Place {
			window: (900 * scale, 560 * scale),
			top: 40 * scale,
			scale,
		};
		let px = 14. * scale as f32;
		let find = search_box(place, ("cargo", 12, 2), px, &theme);
		let palette = command_palette(place, ("tab", false), px, &theme);
		let rename = command_palette(place, ("work", true), px, &theme);
		for (mut panel, has_search, text) in [
			(find, true, "cargo"),
			(palette, true, "tab"),
			(rename, false, "work"),
		] {
			panel.style.colors.look = Look::Minimal;
			let mut scene = Scene::new(place.window.0, place.window.1);
			draw_popover(&mut scene, &mut fonts(), &panel);
			assert_inside(&scene, panel.rect, text);
			let icon = icons(&scene, WindowIcon::Search);
			assert_eq!(icon.len(), usize::from(has_search));
			let field = panel.field.rect;
			let at = scene
				.commands
				.iter()
				.find_map(|c| match c {
					Command::Text {
						text: value, at, ..
					} if value == text => Some(at),
					_ => None,
				})
				.unwrap();
			if let Some((x, y)) = icon.first() {
				assert!(x + 12 * scale < at.0);
				assert_eq!(y + 6 * scale, field.1 + field.3 / 2);
			}
			assert!(
				!scene
					.commands
					.iter()
					.any(|cmd| matches!(cmd,Command::RoundRect(r,..) if *r==field)),
				"no second frame around the input"
			);
		}
	}
}

#[test]
fn minimal_palette_keeps_keycaps_clear_of_command_text() {
	let theme = Theme::from_kind(ThemeKind::MacOsLight);
	let place = Place {
		window: (400, 300),
		top: 40,
		scale: 1,
	};
	let mut panel = command_palette(place, ("tab", false), 14., &theme);
	panel.add_hints(|_| Some("Ctrl+Shift+PageDown".into()));
	panel.style.colors.look = Look::Minimal;
	let mut scene = Scene::new(400, 300);
	draw_popover(&mut scene, &mut fonts(), &panel);
	assert_inside(&scene, panel.rect, "narrow palette");
	let caps: Vec<_> = scene
		.commands
		.iter()
		.filter_map(|cmd| match cmd {
			Command::RoundRect(r, ..) if r.3 == 20 => Some(r),
			_ => None,
		})
		.collect();
	assert_eq!(caps.len(), panel.rows.len());
	for (i, (x, y, w, h)) in caps.iter().enumerate() {
		let (left, top, width, height) = panel.rows[i].rect;
		assert_eq!(y + h / 2, top + height / 2);
		assert!(x + *w <= left + width);
		assert!(*x >= left + width / 2);
	}
}

#[test]
fn minimal_keycaps_preserve_contrast_on_selected_and_unselected_rows() {
	let place = Place {
		window: (720, 480),
		top: 40,
		scale: 1,
	};
	for theme in themes() {
		let mut panel = command_palette(place, ("tab", false), 14., &theme);
		panel.style.colors.look = Look::Minimal;
		panel.add_hints(|_| Some("Ctrl+T".to_owned()));
		let mut scene = Scene::new(720, 480);
		draw_popover(&mut scene, &mut fonts(), &panel);
		let mut caps = 0;
		for pair in scene.commands.windows(2) {
			if let [
				Command::RoundRect(rect, _, bg),
				Command::Text { text, color, .. },
			] = pair
				&& text == "Ctrl+T"
			{
				assert_eq!(rect.3, 20);
				let contrast = ratio(*bg, *color);
				assert!(
					contrast >= TEXT,
					"{:?} on row {caps} at {contrast:.2}",
					theme.kind
				);
				caps += 1;
			}
		}
		assert_eq!(caps, panel.rows.len());
	}
}

#[test]
fn minimal_status_drops_the_folder_before_truncating_a_short_directory() {
	use crate::{
		shell_integration::ShellIntegration,
		ui::status_bar::{StatusInput, status_bar},
	};
	let theme = Theme::from_kind(ThemeKind::MacOsLight);
	let shell = ShellIntegration::default();
	let input = StatusInput {
		look: Look::Minimal,
		link: None,
		host: None,
		place: None,
		cwd: "src",
		shell: &shell,
		size: (80, 24),
		theme: theme.kind.name(),
		broadcast: false,
		paused: false,
	};
	for scale in [1, 2] {
		let mut fonts = fonts();
		let px = Look::Minimal.toolbar_px(scale) * 0.76;
		let right = "80 × 24"
			.chars()
			.map(|c| fonts.advance(c, px))
			.sum::<usize>();
		for (room, folder) in [(35, false), (36, true), (130, true)] {
			let width = right + (48 + room) * scale;
			let rect = (0, 0, width, 26 * scale);
			let bar = status_bar(&input, rect, (scale, px), &theme);
			let mut scene = Scene::new(width, rect.3);
			draw_status_bar(&mut scene, &mut fonts, &bar);
			assert_inside(&scene, rect, "folder");
			assert_eq!(icons(&scene, WindowIcon::Folder).len(), usize::from(folder));
			assert!(texts(&scene).contains(&"80 × 24"));
			if !folder || room > 36 {
				assert!(texts(&scene).contains(&"src"));
			}
		}
	}
}

#[test]
fn minimal_hovering_a_link_restores_the_footer_without_leaving_folder_pixels() {
	use crate::{
		shell_integration::ShellIntegration,
		ui::status_bar::{StatusInput, status_bar},
	};
	let theme = Theme::from_kind(ThemeKind::TokyoNight);
	let shell = ShellIntegration::default();
	let input = StatusInput {
		look: Look::Minimal,
		link: None,
		host: None,
		place: Some("remote"),
		cwd: "project",
		shell: &shell,
		size: (100, 24),
		theme: theme.kind.name(),
		broadcast: true,
		paused: false,
	};
	let rect = (0, 0, 900, 26);
	let make = |input: &StatusInput| {
		let mut scene = Scene::new(rect.2, rect.3);
		let model = status_bar(input, rect, (1, 12.), &theme);
		draw_status_bar(&mut scene, &mut fonts(), &model);
		scene
	};
	let idle = make(&input);
	let hovered = make(&StatusInput {
		link: Some("https://example.org"),
		host: None,
		..input
	});
	assert!(icons(&hovered, WindowIcon::Folder).is_empty());
	let blank = vec![0; rect.2 * rect.3];
	let before = pixels(&idle, blank.clone());
	let full = pixels(&hovered, blank);
	let partial = pixels(&hovered, before.clone());
	assert!(partial == full);
	assert!(before == pixels(&idle, partial));
	assert!(before[..rect.2].iter().all(|pixel| *pixel == theme.bg));
}
