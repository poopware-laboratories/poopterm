//! Tests of the Layout page's chrome style control: a Flat | Minimal
//! segmented control below the window frame switch, where clicks reach it,
//! what it shows, what choosing a segment changes, and that the bevelled
//! style is left to `config.toml`.
use super::{
	SettingsEditor,
	settings_hit::{LAYOUT_TOGGLES, SettingsPage, SettingsTarget, settings_target},
	settings_pen::segment_rect,
	settings_pen_tests::{record, texts},
	settings_rows_tests::editor,
	settings_view::{
		CHROME_STYLE_ROW, DEFAULT_SIZE, FRAME_ROW, MIN_SIZE, PADDING_ROW, ROW_HEIGHT,
		VERTICAL_TABS_ROW, compose_layout_settings,
	},
};
use crate::{config::Preferences, render::scene::Command, ui::bevel::Look};

const SIZE: (usize, usize) = (760, 640);

fn layout(x: usize, y: usize) -> Option<SettingsTarget> {
	settings_target((x, y), SIZE, 1, SettingsPage::Layout)
}

#[test]
fn the_chrome_style_control_switches_at_the_edges_of_each_segment() {
	let y = CHROME_STYLE_ROW + 20;
	for (left, right, look) in [(580, 657, Look::Flat), (658, 735, Look::Minimal)] {
		for x in [left, right] {
			assert_eq!(layout(x, y), Some(SettingsTarget::SetChromeStyle(look)));
		}
	}
}

#[test]
fn the_chrome_style_control_answers_nowhere_off_its_track() {
	let (top, bottom) = (CHROME_STYLE_ROW + 6, CHROME_STYLE_ROW + 6 + 28);
	assert_eq!(layout(579, CHROME_STYLE_ROW + 20), None);
	assert_eq!(layout(736, CHROME_STYLE_ROW + 20), None);
	assert_eq!(layout(650, top - 1), None);
	assert_eq!(layout(650, bottom), None);
	assert_eq!(layout(300, CHROME_STYLE_ROW + 20), None, "over the label");
}

#[test]
fn the_chrome_style_control_is_a_layout_page_control_only() {
	for page in [
		SettingsPage::Main,
		SettingsPage::Shortcuts,
		SettingsPage::Fonts,
		SettingsPage::About,
	] {
		let target = settings_target((650, CHROME_STYLE_ROW + 20), SIZE, 1, page);
		assert!(
			!matches!(target, Some(SettingsTarget::SetChromeStyle(_))),
			"{page:?}"
		);
	}
}

#[test]
fn the_chrome_style_control_works_at_twice_the_scale() {
	let at = |x| {
		let y = (CHROME_STYLE_ROW + 20) * 2;
		settings_target((x, y), (SIZE.0 * 2, SIZE.1 * 2), 2, SettingsPage::Layout)
	};
	assert_eq!(at(1170), Some(SettingsTarget::SetChromeStyle(Look::Flat)));
	assert_eq!(
		at(1400),
		Some(SettingsTarget::SetChromeStyle(Look::Minimal))
	);
}

#[test]
fn the_chrome_style_row_sits_below_every_other_layout_row() {
	let mut rows: Vec<usize> = LAYOUT_TOGGLES.iter().map(|&(row, _)| row).collect();
	rows.extend([VERTICAL_TABS_ROW, PADDING_ROW]);
	for row in rows {
		assert!(CHROME_STYLE_ROW >= row + ROW_HEIGHT, "{row} overlaps it");
	}
	assert_eq!(
		CHROME_STYLE_ROW,
		FRAME_ROW + 48,
		"one row's step below the frame switch"
	);
}

#[test]
fn the_chrome_style_row_clears_the_footer_in_the_smallest_window() {
	const { assert!(CHROME_STYLE_ROW + ROW_HEIGHT <= MIN_SIZE.1 - 52) };
	const { assert!(CHROME_STYLE_ROW + ROW_HEIGHT <= DEFAULT_SIZE.1 - 52) };
}

#[test]
fn the_layout_page_labels_the_chrome_style_row_and_both_segments() {
	let commands = record(1, |pen, p, style| {
		compose_layout_settings(&editor(), style, p, pen)
	});
	let texts = texts(&commands);
	let at_row = |text: &str| {
		texts
			.iter()
			.any(|(t, (_, y))| t == text && (CHROME_STYLE_ROW..CHROME_STYLE_ROW + ROW_HEIGHT).contains(y))
	};
	assert!(at_row("Chrome style"), "{texts:?}");
	assert!(at_row("Flat") && at_row("Minimal"), "{texts:?}");
	assert!(!texts.iter().any(|(t, _)| t == "Bevel"), "{texts:?}");
}

/// The color the segment `index` of the chrome style control is labeled
/// in, with `look` chosen.
fn label_color(look: Look, index: usize) -> u32 {
	let mut editor = editor();
	editor.preferences.chrome_style = look;
	let commands = record(1, |pen, p, style| {
		compose_layout_settings(&editor, style, p, pen)
	});
	let segment = segment_rect(900, CHROME_STYLE_ROW, 1, index, 2);
	commands
		.iter()
		.find_map(|command| match command {
			Command::Text { at, color, .. }
				if (segment.0..segment.0 + segment.2).contains(&at.0)
					&& (segment.1..segment.1 + segment.3).contains(&at.1) =>
			{
				Some(*color)
			}
			_ => None,
		})
		.expect("the segment has a label")
}

#[test]
fn the_chosen_style_is_the_segment_drawn_in_full_strength() {
	assert_ne!(label_color(Look::Flat, 0), label_color(Look::Flat, 1));
	assert_eq!(label_color(Look::Flat, 0), label_color(Look::Minimal, 1));
	assert_eq!(label_color(Look::Flat, 1), label_color(Look::Minimal, 0));
}

#[test]
fn choosing_a_segment_sets_the_style_the_editor_will_save() {
	let mut editor = editor();
	for look in [Look::Minimal, Look::Flat, Look::Minimal] {
		editor.choose(SettingsTarget::SetChromeStyle(look));
		assert_eq!(editor.preferences.chrome_style, look);
	}
}

#[test]
fn choosing_anything_else_leaves_the_style_alone() {
	let mut editor = editor();
	editor.preferences.chrome_style = Look::Bevel;
	editor.choose(SettingsTarget::SetVerticalTabs(true));
	editor.choose(SettingsTarget::ToggleCompactTabs);
	assert_eq!(editor.preferences.chrome_style, Look::Bevel);
}

/// `text` after `editor` saves its settings over it.
fn saved_over(editor: &SettingsEditor, text: &str) -> String {
	crate::config::updated(text, &editor.saved_values())
}

/// The `chrome_style` lines of `text`, as written.
fn style_lines(text: &str) -> Vec<&str> {
	text
		.lines()
		.filter(|line| line.starts_with("chrome_style"))
		.collect()
}

#[test]
fn a_picked_style_is_saved_and_reads_back() {
	for look in [Look::Flat, Look::Minimal] {
		let mut editor = editor();
		editor.choose(SettingsTarget::SetChromeStyle(look));
		for before in [
			"",
			"chrome_style = \"bevel\"\n",
			"chrome_style = \"aqua\"\n",
		] {
			let after = saved_over(&editor, before);
			assert_eq!(style_lines(&after).len(), 1, "{after}");
			assert_eq!(Preferences::parse(&after).chrome_style, look, "{after}");
		}
	}
}

#[test]
fn saving_other_settings_keeps_the_style_as_the_file_has_it() {
	for line in [
		"chrome_style = \"bevel\"",
		"chrome_style = \" Bevel \" # only here",
		"chrome_style = \"minimal\"",
		"chrome_style = \"from a later version\"",
	] {
		let text = format!("padding = 8\n{line}\nunknown = 1\n");
		// As opened on this file, and as opened before the line was written.
		for opened_on in [text.as_str(), ""] {
			let mut editor = editor();
			editor.preferences = Preferences::parse(opened_on);
			editor.choose(SettingsTarget::SetVerticalTabs(true));
			editor.preferences.padding = 20;
			let after = saved_over(&editor, &text);
			assert_eq!(style_lines(&after), [line], "{after}");
			let saved = Preferences::parse(&after);
			assert_eq!(saved.chrome_style, Preferences::parse(&text).chrome_style);
			assert_eq!((saved.padding, saved.vertical_tabs), (20, true));
			assert!(after.contains("unknown = 1"), "{after}");
		}
	}
}

#[test]
fn saving_never_writes_a_style_nobody_picked() {
	let after = saved_over(&editor(), "");
	assert!(style_lines(&after).is_empty(), "{after}");
	assert_eq!(Preferences::parse(&after).chrome_style, Look::Flat);
	assert!(after.contains("padding = "), "the rest is saved: {after}");
}

#[test]
fn no_click_anywhere_in_settings_picks_the_bevelled_style() {
	const PAGES: [SettingsPage; 8] = [
		SettingsPage::Main,
		SettingsPage::Layout,
		SettingsPage::Shortcuts,
		SettingsPage::Panes,
		SettingsPage::Clipboard,
		SettingsPage::About,
		SettingsPage::Fonts,
		SettingsPage::Diagnostics,
	];
	let mut picked = Vec::new();
	for page in PAGES {
		for y in (0..SIZE.1).step_by(4) {
			for x in (0..SIZE.0).step_by(4) {
				if let Some(SettingsTarget::SetChromeStyle(look)) = settings_target((x, y), SIZE, 1, page)
					&& !picked.contains(&look)
				{
					picked.push(look);
				}
			}
		}
	}
	assert_eq!(picked, [Look::Flat, Look::Minimal]);
}

#[test]
fn the_command_palette_offers_no_chrome_style() {
	for query in ["bevel", "chrome", "style", "minimal"] {
		let found = crate::ui::overlays::palette_matches(query);
		assert!(found.is_empty(), "{query}: {found:?}");
	}
}

#[test]
fn a_style_set_in_the_file_shows_as_neither_segment() {
	for (chosen, filled) in [
		(Look::Flat, Some(0)),
		(Look::Minimal, Some(1)),
		(Look::Bevel, None),
	] {
		for drawn_in in [Look::Flat, Look::Bevel, Look::Minimal] {
			let mut model = editor();
			model.preferences.chrome_style = chosen;
			let commands = record(1, |pen, p, mut style| {
				style.look = drawn_in;
				compose_layout_settings(&model, style, p, pen)
			});
			let fills = |index: usize| {
				let (x, y, w, h) = segment_rect(900, CHROME_STYLE_ROW, 1, index, 2);
				commands.iter().any(|command| match command {
					Command::RoundRect(rect, ..) => *rect == (x, y, w, h),
					Command::Rect((left, top, width, _), _) => {
						// A glossy face is drawn in bands inside its segment.
						(y..y + h).contains(top) && *left >= x && left + width <= x + w
					}
					_ => false,
				})
			};
			for index in [0, 1] {
				assert_eq!(
					fills(index),
					filled == Some(index),
					"{chosen:?} in {drawn_in:?}"
				);
			}
		}
	}
}

/// The Layout page's controls in Tab order, on a page `SIZE` large, with
/// what activating each one (a click at its center) does.
fn tab_order() -> Vec<Option<SettingsTarget>> {
	use crate::render::scene::Scene;
	let commands = record(1, |pen, p, style| {
		(p.width, p.height) = SIZE;
		compose_layout_settings(&editor(), style, p, pen)
	});
	let mut scene = Scene::new(SIZE.0, SIZE.1);
	scene.commands = commands;
	let at = |(x, y): (usize, usize)| settings_target((x, y), SIZE, 1, SettingsPage::Layout);
	super::settings_focus::focus_order(&scene, 0, |point| at(point).is_some())
		.into_iter()
		.map(|(x, y, w, h)| at((x + w / 2, y + h / 2)))
		.collect()
}

#[test]
fn the_keyboard_reaches_both_chrome_styles_last() {
	let order = tab_order();
	let flat = Some(SettingsTarget::SetChromeStyle(Look::Flat));
	let minimal = Some(SettingsTarget::SetChromeStyle(Look::Minimal));
	let n = order.len();
	assert!(n >= 2, "{order:?}");
	assert_eq!(&order[n - 2..], &[flat, minimal], "{order:?}");
	// After the window frame switch, the row just above it.
	let frame = order
		.iter()
		.position(|target| *target == Some(SettingsTarget::ToggleWindowFrame));
	assert!(frame.is_some_and(|frame| frame < n - 2), "{order:?}");
}

#[test]
fn each_chrome_style_is_focused_once() {
	let order = tab_order();
	for look in [Look::Flat, Look::Minimal] {
		let count = order
			.iter()
			.filter(|&&target| target == Some(SettingsTarget::SetChromeStyle(look)))
			.count();
		assert_eq!(count, 1, "{look:?} in {order:?}");
	}
}

#[test]
fn minimal_centers_stepper_values_and_signs_on_the_button_row() {
	use super::settings_pen_tests::{buttons, record_in};
	for (width, s) in [(390, 1), (680, 2), (840, 3)] {
		let commands = record_in((width, 640), s, |pen, p, mut style| {
			style.look = Look::Minimal;
			pen.stepper(p, style, PADDING_ROW, "18 px");
		});
		let pair = buttons(&commands);
		let ((lx, ly, lw, lh), _) = pair[0];
		let ((rx, ry, rw, rh), _) = pair[1];
		assert_eq!(lh, 28 * s);
		assert_eq!((ly, lh), (ry, rh));
		assert_eq!(ly + lh / 2, (PADDING_ROW + ROW_HEIGHT / 2) * s);
		for (label, center) in [
			("−", lx + lw / 2),
			("+", rx + rw / 2),
			("18 px", (lx + lw + rx) / 2),
		] {
			let (at, px) = commands
				.iter()
				.find_map(|cmd| match cmd {
					Command::Text { at, text, px, .. } if text == label => Some((at, px)),
					_ => None,
				})
				.unwrap();
			record_in((width, 640), s, |pen, _, _| {
				let advance = label
					.chars()
					.map(|c| pen.fonts.advance(c, *px))
					.sum::<usize>();
				assert!(
					(at.0 + advance / 2).abs_diff(center) <= 1,
					"{label} at {s}x"
				);
			});
		}
	}
}

#[test]
fn minimal_style_fits_and_responds_on_both_phone_and_desktop() {
	use super::settings_pen_tests::record_in;
	for width in [320, 390, 680, 900] {
		for s in [1, 2, 3] {
			let mut model = editor();
			model.preferences.chrome_style = Look::Minimal;
			let commands = record_in((width, 640), s, |pen, p, mut style| {
				style.look = Look::Minimal;
				compose_layout_settings(&model, style, p, pen);
			});
			for (index, (look, name)) in [(Look::Flat, "Flat"), (Look::Minimal, "Minimal")]
				.into_iter()
				.enumerate()
			{
				let rect = segment_rect(width * s, CHROME_STYLE_ROW, s, index, 2);
				let (at, px, ascent) = commands
					.iter()
					.find_map(|cmd| match cmd {
						Command::Text {
							text,
							at,
							px,
							ascent,
							..
						} if text == name => Some((*at, *px, *ascent)),
						_ => None,
					})
					.unwrap();
				record_in((width, 640), s, |pen, _, _| {
					let advance = name
						.chars()
						.map(|c| pen.fonts.advance(c, px))
						.sum::<usize>();
					assert!(
						at.0 >= rect.0 && at.0 + advance <= rect.0 + rect.2,
						"{name} at {s}x"
					);
					let ink = crate::render::optical::cap_ink(pen.fonts, px);
					let top = (at.1 as i32 + ascent - ink.rise) as usize;
					assert!(
						(top + ink.height / 2).abs_diff(rect.1 + rect.3 / 2) <= 1,
						"{name} baseline"
					);
				});
				let at = super::settings_focus::center(rect);
				assert_eq!(
					settings_target(at, (width * s, 640 * s), s, SettingsPage::Layout),
					Some(SettingsTarget::SetChromeStyle(look))
				);
			}
		}
	}
}

#[test]
fn minimal_labels_share_a_baseline_with_and_without_descenders() {
	for s in [1, 2, 3] {
		let commands = super::settings_pen_tests::record_in((900, 640), s, |pen, p, mut style| {
			style.look = Look::Minimal;
			compose_layout_settings(&editor(), style, p, pen);
			pen.stepper(p, style, VERTICAL_TABS_ROW, "9 px");
			pen.stepper(p, style, VERTICAL_TABS_ROW, "9 mm");
		});
		let baseline = |label: &str| {
			let found = commands.iter().find_map(|command| match command {
				Command::Text {
					text, at, ascent, ..
				} if text == label => Some(at.1 as i32 + ascent),
				_ => None,
			});
			found.unwrap_or_else(|| panic!("{label} is drawn"))
		};
		assert_eq!(baseline("Top"), baseline("Side"), "at {s}x");
		assert_eq!(baseline("9 px"), baseline("9 mm"), "at {s}x");
	}
}
