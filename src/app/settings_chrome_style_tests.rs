//! Tests of the Layout page's chrome style control: a Flat | Bevel | Minimal
//! segmented control below the window frame switch, where clicks reach it,
//! what it shows, and what choosing a segment changes.
use super::{
	settings_hit::{LAYOUT_TOGGLES, SettingsPage, SettingsTarget, settings_target},
	settings_pen::segment_rect,
	settings_pen_tests::{record, texts},
	settings_rows_tests::editor,
	settings_view::{
		CHROME_STYLE_ROW, DEFAULT_SIZE, FRAME_ROW, MIN_SIZE, PADDING_ROW, ROW_HEIGHT,
		VERTICAL_TABS_ROW, compose_layout_settings,
	},
};
use crate::ui::bevel::Look;

const SIZE: (usize, usize) = (760, 640);

fn layout(x: usize, y: usize) -> Option<SettingsTarget> {
	settings_target((x, y), SIZE, 1, SettingsPage::Layout)
}

#[test]
fn the_chrome_style_control_switches_at_the_edges_of_each_segment() {
	let y = CHROME_STYLE_ROW + 20;
	for (left, right, look) in [
		(528, 597, Look::Flat),
		(598, 665, Look::Bevel),
		(666, 735, Look::Minimal),
	] {
		for x in [left, right] {
			assert_eq!(layout(x, y), Some(SettingsTarget::SetChromeStyle(look)));
		}
	}
}

#[test]
fn the_chrome_style_control_answers_nowhere_off_its_track() {
	let (top, bottom) = (CHROME_STYLE_ROW + 6, CHROME_STYLE_ROW + 6 + 28);
	assert_eq!(layout(527, CHROME_STYLE_ROW + 20), None);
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
	assert_eq!(at(1300), Some(SettingsTarget::SetChromeStyle(Look::Bevel)));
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
fn the_layout_page_labels_the_chrome_style_row_and_all_three_segments() {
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
	assert!(
		at_row("Flat") && at_row("Bevel") && at_row("Minimal"),
		"{texts:?}"
	);
}

/// The color the segment `index` of the chrome style control is labeled
/// in, with `look` chosen.
fn label_color(look: Look, index: usize) -> u32 {
	let mut editor = editor();
	editor.preferences.chrome_style = look;
	let commands = record(1, |pen, p, style| {
		compose_layout_settings(&editor, style, p, pen)
	});
	let segment = segment_rect(900, CHROME_STYLE_ROW, 1, index, 3);
	commands
		.iter()
		.find_map(|command| match command {
			crate::render::scene::Command::Text { at, color, .. }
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
	assert_eq!(label_color(Look::Flat, 0), label_color(Look::Bevel, 1));
	assert_eq!(label_color(Look::Flat, 1), label_color(Look::Bevel, 0));
}

#[test]
fn choosing_a_segment_sets_the_style_the_editor_will_save() {
	let mut editor = editor();
	for look in [Look::Bevel, Look::Minimal, Look::Flat] {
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

#[test]
fn the_saved_style_reads_back_from_the_config_line_it_writes() {
	for look in [Look::Flat, Look::Bevel, Look::Minimal] {
		let (key, value) = super::settings::chrome_style_entry(look);
		let line = format!("{key} = {value}");
		assert_eq!(
			crate::config::Preferences::parse(&line).chrome_style,
			look,
			"{line}"
		);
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
fn the_keyboard_reaches_all_three_chrome_styles_last() {
	let order = tab_order();
	let flat = Some(SettingsTarget::SetChromeStyle(Look::Flat));
	let bevel = Some(SettingsTarget::SetChromeStyle(Look::Bevel));
	let minimal = Some(SettingsTarget::SetChromeStyle(Look::Minimal));
	let n = order.len();
	assert!(n >= 3, "{order:?}");
	assert_eq!(&order[n - 3..], &[flat, bevel, minimal], "{order:?}");
	// After the window frame switch, the row just above it.
	let frame = order
		.iter()
		.position(|target| *target == Some(SettingsTarget::ToggleWindowFrame));
	assert!(frame.is_some_and(|frame| frame < n - 3), "{order:?}");
}

#[test]
fn each_chrome_style_is_focused_once() {
	let order = tab_order();
	for look in [Look::Flat, Look::Bevel, Look::Minimal] {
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
	use crate::render::scene::Command;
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
	use crate::render::scene::Command;
	for width in [320, 390, 680, 900] {
		for s in [1, 2, 3] {
			let mut model = editor();
			model.preferences.chrome_style = Look::Minimal;
			let commands = record_in((width, 640), s, |pen, p, mut style| {
				style.look = Look::Minimal;
				compose_layout_settings(&model, style, p, pen);
			});
			for (index, (look, name)) in [
				(Look::Flat, "Flat"),
				(Look::Bevel, "Bevel"),
				(Look::Minimal, "Minimal"),
			]
			.into_iter()
			.enumerate()
			{
				let rect = segment_rect(width * s, CHROME_STYLE_ROW, s, index, 3);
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
					let ink = crate::render::optical::text_ink(pen.fonts, name, px);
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
