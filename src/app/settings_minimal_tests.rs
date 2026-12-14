//! Settings in Minimal, from the page list to the palette for the pending theme.
use super::{
	settings_hit::SettingsPage,
	settings_nav::{ITEMS, NAV_WIDTH, compose_nav, item_rect},
	settings_pen::segmented_rect,
	settings_pen_tests::{record_in, texts},
	settings_rows_tests::editor,
	settings_view::{CHROME_STYLE_ROW, THEMES, compose_layout_settings, compose_main_settings},
};
use crate::{
	render::{optical::cap_ink, scene::Command},
	theme::{Theme, ThemeKind},
	ui::{bevel::Look, chrome_colors::chrome_colors, settings_layout::MAIN},
};

#[test]
fn minimal_nav_fills_the_edge_and_centers_every_page_at_each_scale() {
	let theme = Theme::from_kind(ThemeKind::MacOsLight);
	let mut colors = chrome_colors(&theme);
	colors.look = Look::Minimal;
	for s in [1, 2, 3] {
		let commands = record_in((948, 640), s, |pen, p, _| {
			compose_nav(
				pen,
				p,
				(SettingsPage::Layout, (-1., -1.)),
				(&colors, theme.fg),
			);
		});
		assert!(commands.contains(&Command::Rect(
			(0, 0, NAV_WIDTH * s, 640 * s),
			colors.chrome
		)));
		let selected = item_rect(1, s);
		let fill = commands
			.iter()
			.find_map(|cmd| match cmd {
				Command::RoundRect(rect, _, color) if *rect == selected => Some(*color),
				_ => None,
			})
			.unwrap();
		assert_ne!(fill, colors.chrome);
		assert_ne!(fill, colors.hover);
		assert!(fill & 0xff > fill >> 16, "blue accent on the current page");
		for (index, &(_, label)) in ITEMS.iter().enumerate() {
			let (_, top, _, h) = item_rect(index, s);
			let (y, px, ascent) = commands
				.iter()
				.find_map(|cmd| match cmd {
					Command::Text {
						at,
						text,
						px,
						ascent,
						..
					} if text == label => Some((at.1, *px, *ascent)),
					_ => None,
				})
				.unwrap();
			record_in((948, 640), s, |pen, _, _| {
				let ink = cap_ink(pen.fonts, px);
				let center = (y as i32 + ascent - ink.rise) as usize + ink.height / 2;
				assert!(center.abs_diff(top + h / 2) <= 1, "{label} at {s}x");
			});
		}
	}
}

#[test]
fn minimal_theme_preview_follows_the_pending_theme_before_save() {
	let mut model = editor();
	for kind in THEMES {
		model.theme = kind;
		let theme = Theme::from_kind(kind);
		for s in [1, 2] {
			let commands = record_in((320, 640), s, |pen, p, mut style| {
				style.look = Look::Minimal;
				compose_main_settings(&model, style, p, pen);
			});
			let labels = texts(&commands);
			assert_eq!(labels[0].0, "Appearance");
			assert_eq!(labels[1].0, "Color theme");
			let swatches: Vec<_> = commands
				.iter()
				.filter_map(|cmd| match cmd {
					Command::RoundRect(rect, radius, color) if rect.1 < MAIN.theme_label * s => {
						Some((*rect, *radius, *color))
					}
					_ => None,
				})
				.collect();
			let mut end = 0;
			assert_eq!(swatches.len(), theme.palette.len());
			for (((x, y, w, h), r, actual), expected) in swatches.into_iter().zip(theme.palette) {
				assert_eq!(actual, expected, "{kind:?} at {s}x");
				assert_eq!((w, h), (2 * r, 2 * r));
				assert!(y >= MAIN.heading * s && y + h <= MAIN.theme_label * s);
				assert!(x > end && x + w <= (320 - 24) * s);
				end = x + w;
			}
		}
	}
}

#[test]
fn minimal_layout_keeps_the_style_label_clear_of_its_control_on_narrow_screens() {
	let model = editor();
	for width in [320, 360, 390, 440, 760] {
		for look in [Look::Flat, Look::Bevel, Look::Minimal] {
			let commands = record_in((width, 640), 1, |pen, p, mut style| {
				style.look = look;
				compose_layout_settings(&model, style, p, pen);
			});
			let (at, label, px) = commands
				.iter()
				.find_map(|cmd| match cmd {
					Command::Text { at, text, px, .. } if text == "Style" || text == "Chrome style" => {
						Some((at, text, px))
					}
					_ => None,
				})
				.unwrap();
			let (left, _, _, _) = segmented_rect(width, CHROME_STYLE_ROW, 1);
			record_in((width, 640), 1, |pen, _, _| {
				let length = label
					.chars()
					.map(|ch| pen.fonts.advance(ch, *px))
					.sum::<usize>();
				assert!(at.0 + length + 8 <= left, "{look:?} at {width} px");
			});
		}
	}
}

#[test]
fn minimal_primary_action_stays_legible_and_focusable_in_every_theme() {
	use super::settings_pen::footer_rect;
	use crate::{
		render::scene::Scene,
		ui::contrast::{TEXT, ratio},
	};
	for kind in THEMES {
		let theme = Theme::from_kind(kind);
		let mut faces = Vec::new();
		for hover in [false, true] {
			let s = 2;
			let rect = footer_rect((320 * s, 600 * s), 120, s);
			let commands = record_in((320, 600), s, |pen, p, mut style| {
				style.look = Look::Minimal;
				style.background = theme.bg;
				style.accent = theme.palette[4];
				pen.color = theme.fg;
				pen.footer(
					p,
					style,
					("Save", 120),
					"Click Save to apply your preferences.",
					&|x, y, w, h| {
						assert_eq!((x, y, w, h), rect);
						hover
					},
				);
			});
			let mut scene = Scene::new(320 * s, 600 * s);
			scene.commands = commands;
			assert_eq!(scene.focus_rects(), [rect]);
			let face = scene
				.commands
				.iter()
				.find_map(|cmd| match cmd {
					Command::RoundRect(where_, _, face) if *where_ == rect => Some(*face),
					_ => None,
				})
				.expect("the primary action uses its accent fill");
			if !hover {
				assert_eq!(face, theme.palette[4]);
			}
			faces.push(face);
			let mut labels = 0;
			for cmd in &scene.commands {
				let Command::Text {
					text,
					at,
					color,
					px,
					ascent,
					..
				} = cmd
				else {
					continue;
				};
				labels += 1;
				let primary = text == "Save";
				let bg = if primary { face } else { theme.bg };
				assert!(ratio(*color, bg) >= TEXT, "{kind:?}: {text} at {hover:?}");
				record_in((320, 600), s, |pen, _, _| {
					let w = text
						.chars()
						.map(|c| pen.fonts.advance(c, *px))
						.sum::<usize>();
					let ink = crate::render::optical::text_ink(pen.fonts, text, *px);
					let middle = (at.1 as i32 + *ascent - ink.rise) as usize + ink.height / 2;
					assert!(middle.abs_diff(rect.1 + rect.3 / 2) <= 2 * s);
					if primary {
						assert!((at.0 + w / 2).abs_diff(rect.0 + rect.2 / 2) <= 1);
					} else {
						assert!(at.0 + w + 8 * s <= rect.0);
					}
				});
			}
			assert_eq!(labels, 2);
		}
		assert_ne!(faces[0], faces[1], "{kind:?}");
	}
}

#[test]
fn minimal_layout_groups_leave_separators_in_the_gaps_between_rows() {
	use super::settings_view::{COMPACT_TABS_ROW, PADDING_ROW, ROW_HEIGHT, SHOW_TABS_ROW};
	let model = editor();
	for (width, s) in [(320, 1), (760, 2), (680, 3)] {
		let commands = record_in((width, 600), s, |pen, p, mut style| {
			style.look = Look::Minimal;
			compose_layout_settings(&model, style, p, pen);
		});
		let groups: Vec<_> = commands
			.iter()
			.filter_map(|cmd| match cmd {
				Command::RoundRect(rect, _, _) if rect.2 > (width - 40) * s => Some(*rect),
				_ => None,
			})
			.collect();
		assert_eq!(groups.len(), 2);
		assert!(groups[0].1 + groups[0].3 < groups[1].1);
		let rows = [
			(SHOW_TABS_ROW, COMPACT_TABS_ROW),
			(PADDING_ROW, CHROME_STYLE_ROW),
		];
		for ((left, top, w, h), (first, last)) in groups.into_iter().zip(rows) {
			assert_eq!(left * 2 + w, width * s);
			assert_eq!(top, first * s);
			assert_eq!(top + h, (last + ROW_HEIGHT) * s);
			let lines: Vec<_> = commands
				.iter()
				.filter_map(|cmd| match cmd {
					Command::Rect((x, y, len, t), _) if (top..top + h).contains(y) => {
						assert!(*x > left && x + len < left + w && *t == s);
						Some(*y)
					}
					_ => None,
				})
				.collect();
			let mut boundaries = (first..last).step_by(48);
			for y in lines {
				let row = boundaries.next().unwrap();
				assert!(y > (row + ROW_HEIGHT) * s && y < (row + 48) * s);
			}
			assert_eq!(boundaries.next(), None);
		}
	}
}

#[test]
fn minimal_swatches_respect_color_overrides_and_the_amoled_exception() {
	let config = r##"
		color0 = "#010203"
		color1 = "invalid"
		color3 = "#bebe15"
		color7 = "#1380ff"
		color8 = "#555555"
	"##;
	let mut model = editor();
	model.palette_overrides = super::settings::palette_overrides(config);
	for kind in [
		ThemeKind::Custom,
		ThemeKind::TokyoNight,
		ThemeKind::AmoledBlack,
	] {
		model.theme = kind;
		let theme = Theme::from_config(config, Some(kind.name()), None);
		let commands = record_in((760, 640), 1, |pen, p, mut style| {
			style.look = Look::Minimal;
			compose_main_settings(&model, style, p, pen);
		});
		let colors: Vec<_> = commands
			.iter()
			.filter_map(|cmd| match cmd {
				Command::RoundRect(rect, _, fill) if rect.1 == MAIN.heading => Some(*fill),
				_ => None,
			})
			.collect();
		assert_eq!(colors, theme.palette, "{kind:?}");
	}
}
