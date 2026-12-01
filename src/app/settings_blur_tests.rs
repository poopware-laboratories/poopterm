//! Tests of the blur switch beside the Settings main page's opacity
//! stepper: where it is drawn and clicked, what it shows, and that it
//! keeps clear of the stepper and the labels.
use super::{
	settings_hit::{SettingsPage, SettingsTarget, settings_target},
	settings_pen::{blur_switch_rect, switch_hit, switch_rect},
	settings_pen_tests::{record_in, texts},
	settings_rows_tests::editor,
	settings_view::{MIN_SIZE, OPACITY_ROW, ROW_HEIGHT, compose_main_settings},
};
use crate::{
	render::{scene::Command, translucency::ADJUSTABLE},
	ui::settings_layout::controls,
};

/// A phone's page, and the smallest and a larger desktop one.
const PAGES: [(usize, usize); 3] = [(402, 666), MIN_SIZE, (1000, 800)];

fn page(size: (usize, usize), scale: usize, blur: bool) -> Vec<Command> {
	let mut editor = editor();
	editor.preferences.blur = blur;
	record_in(size, scale, |pen, p, style| {
		compose_main_settings(&editor, style, p, pen)
	})
}

fn at(commands: &[Command], label: &str) -> Option<(usize, usize)> {
	let found = texts(commands).into_iter().find(|(text, _)| text == label);
	found.map(|(_, at)| at)
}

#[test]
fn the_blur_switch_stands_just_left_of_the_opacity_stepper() {
	for scale in [1, 2, 3] {
		for (width, _) in PAGES {
			let s = scale;
			let (x, y, w, h) = blur_switch_rect(width * s, OPACITY_ROW, s);
			let minus = (width - controls(width)) * s;
			assert_eq!(x + w, minus - 16 * s, "{width} x{s}");
			// Sized and centered as every switch.
			let (_, sy, sw, sh) = switch_rect(width * s, OPACITY_ROW, s);
			assert_eq!((y, w, h), (sy, sw, sh), "{width} x{s}");
		}
	}
}

#[test]
fn a_page_narrower_than_the_switch_never_panics() {
	for width in [0, 1, 100, 200] {
		blur_switch_rect(width, OPACITY_ROW, 2);
		settings_target((0, OPACITY_ROW), (width, 100), 2, SettingsPage::Main);
	}
}

#[test]
fn clicking_the_switch_toggles_blur_where_opacity_can_be_set() {
	for scale in [1, 2] {
		for size in PAGES {
			let s = scale;
			let window = (size.0 * s, size.1 * s);
			let target = |x, y| settings_target((x, y), window, s, SettingsPage::Main);
			let (x, y, w, h) = blur_switch_rect(window.0, OPACITY_ROW, s);
			let want = ADJUSTABLE.then_some(SettingsTarget::ToggleBlur);
			assert_eq!(target(x + w / 2, y + h / 2), want, "{size:?} x{s}");
			// Eight pixels either side and the whole row, as any switch.
			assert_eq!(target(x - 8 * s, OPACITY_ROW * s), want);
			let bottom = (OPACITY_ROW + ROW_HEIGHT) * s - 1;
			assert_eq!(target(x + w + 8 * s - 1, bottom), want);
			assert_eq!(target(x - 8 * s - 1, y), None, "left of it");
			assert_eq!(target(x + w + 8 * s, y), None, "before the minus");
			assert_ne!(target(x, bottom + 1), want.or(Some(SettingsTarget::Save)));
		}
	}
}

#[test]
fn the_stepper_beside_the_switch_still_steps_opacity() {
	if !ADJUSTABLE {
		return;
	}
	for (width, height) in PAGES {
		let minus = width - controls(width);
		let target = settings_target((minus, OPACITY_ROW), (width, height), 1, SettingsPage::Main);
		assert_eq!(target, Some(SettingsTarget::Step(OPACITY_ROW, -1)));
	}
}

#[test]
fn the_switch_answers_only_on_the_main_page() {
	let (x, y, ..) = blur_switch_rect(MIN_SIZE.0, OPACITY_ROW, 1);
	for page in [
		SettingsPage::Layout,
		SettingsPage::Shortcuts,
		SettingsPage::About,
		SettingsPage::Fonts,
	] {
		let target = settings_target((x, y), MIN_SIZE, 1, page);
		assert_ne!(target, Some(SettingsTarget::ToggleBlur), "{page:?}");
	}
}

#[test]
fn the_switch_is_drawn_labelled_between_the_row_label_and_the_stepper() {
	for scale in [1, 2] {
		for size in PAGES {
			let commands = page(size, scale, false);
			let (x, ..) = blur_switch_rect(size.0 * scale, OPACITY_ROW, scale);
			let label = at(&commands, "Blur");
			assert_eq!(label.is_some(), ADJUSTABLE, "{size:?} x{scale}");
			let Some(label) = label else {
				continue;
			};
			assert_eq!(label, (x - 48 * scale, (OPACITY_ROW + 8) * scale));
			// A narrow page shortens the row's label to make room.
			let name = match size.0 < 560 {
				true => "Opacity",
				false => "Window opacity",
			};
			let name = at(&commands, name).expect("the row's label");
			assert!(name.0 < label.0);
		}
	}
}

#[test]
fn the_knob_sits_right_when_blur_is_on_and_left_when_off() {
	let knob = |blur| {
		let (x, y, w, h) = blur_switch_rect(MIN_SIZE.0, OPACITY_ROW, 1);
		let pills = page(MIN_SIZE, 1, blur).into_iter();
		let mut drawn = pills.filter_map(|command| match command {
			Command::RoundRect(rect, ..) if rect.0 >= x && rect.0 + rect.2 <= x + w => Some(rect),
			_ => None,
		});
		drawn.rfind(|rect| rect.1 >= y && rect.1 + rect.3 <= y + h)
	};
	if !ADJUSTABLE {
		return assert_eq!(knob(true), None);
	}
	let (off, on) = (knob(false).expect("off"), knob(true).expect("on"));
	assert!(on.0 > off.0, "{on:?} against {off:?}");
	assert_eq!((on.1, on.2, on.3), (off.1, off.2, off.3));
}

#[test]
fn the_keyboard_can_focus_the_switch() {
	let mut editor = editor();
	editor.preferences.blur = true;
	let mut rects = Vec::new();
	record_in(MIN_SIZE, 1, |pen, p, style| {
		compose_main_settings(&editor, style, p, pen);
		rects = p.focus_rects();
	});
	let hit = switch_hit(MIN_SIZE.0, OPACITY_ROW, 1);
	let (x, ..) = blur_switch_rect(MIN_SIZE.0, OPACITY_ROW, 1);
	let want = (x - 8, OPACITY_ROW, hit.2, hit.3);
	assert_eq!(rects.contains(&want), ADJUSTABLE, "{rects:?}");
}
