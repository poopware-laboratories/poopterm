//! A palette page must show the same command that a click or Enter will run.
use super::{
	bevel::Look,
	overlays::{
		Place, palette_matches, palette_page, palette_row_at, selected_command, shortcut_hints,
	},
};
use crate::{
	input::shortcuts::Shortcuts,
	theme::{Theme, ThemeKind},
};

fn place(scale: usize, height: usize) -> Place {
	Place {
		window: (800 * scale, height * scale),
		top: 40 * scale,
		scale,
	}
}

#[test]
fn minimal_palette_is_short_with_a_count_that_tracks_the_selection() {
	let theme = Theme::from_kind(ThemeKind::Nord);
	for scale in [1, 2, 3] {
		let place = place(scale, 900);
		let count = palette_matches("").len();
		for (index, start) in [
			(0, 0),
			(7, 0),
			(8, 8),
			(count - 1, count - 8),
			(usize::MAX, count - 8),
		] {
			let (panel, first) = palette_page(place, ("", false), 14., &theme, (Look::Minimal, index));
			assert_eq!(first, start);
			assert_eq!(panel.rows.len(), 8);
			assert!(panel.rect.3 < 320 * scale);
			let given = index.min(count - 1) + 1;
			assert_eq!(panel.field.trailing, Some(format!("{given} of {count}")));
			let selected = panel
				.rows
				.iter()
				.filter(|r| r.selected)
				.map(|r| r.text)
				.collect::<Vec<_>>();
			assert_eq!(selected, [selected_command("", index).unwrap()]);
		}
	}
}

#[test]
fn minimal_palette_maps_every_visible_row_back_to_its_command() {
	let theme = Theme::from_kind(ThemeKind::MacOsLight);
	let shortcuts = Shortcuts::from_config("shortcut_settings = alt+b");
	let hint = shortcut_hints(&shortcuts, true);
	for (scale, height) in [(1, 200), (2, 500), (3, 890)] {
		let place = place(scale, height);
		for query in ["", "tab", "s", "copy", "settings"] {
			let matches = palette_matches(query);
			for selected in 0..matches.len() {
				let page = (Look::Minimal, selected);
				let (mut panel, first) = palette_page(place, (query, false), 14., &theme, page);
				panel.add_hints(&hint);
				assert!(panel.rect.1 + panel.rect.3 <= place.window.1);
				assert!(panel.rows[selected - first].selected);
				for (n, row) in panel.rows.iter().enumerate() {
					let (x, y, w, h) = row.rect;
					let at = ((x + w / 2) as f64, (y + h / 2) as f64);
					let clicked = palette_row_at(place, (query, false), false, at, &theme, page);
					assert_eq!(clicked, Some(first + n));
					assert_eq!(row.text, matches[clicked.unwrap()]);
					assert_eq!(row.hint, hint(row.text));
				}
			}
		}
	}
}

#[test]
fn minimal_palette_leaves_notes_and_the_field_out_of_paging() {
	let place = place(2, 600);
	let theme = Theme::from_kind(ThemeKind::Poop);
	let page = (Look::Minimal, 27);
	for input in [("hello", true), ("no such command", false)] {
		let (panel, first) = palette_page(place, input, 14., &theme, page);
		assert_eq!(first, 0);
		assert!(panel.rows.is_empty());
		assert!(panel.field.trailing.is_none());
		let (rect, _) = panel.note.unwrap();
		let at = (rect.0 as f64, rect.1 as f64);
		assert_eq!(palette_row_at(place, input, false, at, &theme, page), None);
	}
	let (filtered, first) = palette_page(place, ("tab", false), 14., &theme, page);
	assert_eq!(first, 0);
	assert_eq!(filtered.rows.len(), palette_matches("tab").len());
	assert!(filtered.field.trailing.is_none());
	let field = filtered.field.rect;
	let at = (field.0 as f64, field.1 as f64);
	assert_eq!(
		palette_row_at(place, ("tab", false), false, at, &theme, page),
		None
	);
}

#[test]
fn taller_palettes_still_use_the_available_height() {
	let theme = Theme::from_kind(ThemeKind::Poop);
	for look in [Look::Flat, Look::Bevel] {
		let (panel, first) = palette_page(place(1, 600), ("", false), 14., &theme, (look, 0));
		assert_eq!(first, 0);
		assert!(panel.rows.len() > 8);
		assert!(panel.field.trailing.is_none());
	}
}

#[test]
fn minimal_palette_wheel_clamps_to_the_filtered_list_with_no_wraparound() {
	use super::overlays::palette_wheel;
	let tabs = palette_matches("tab");
	let last = tabs.len() - 1;
	assert!(last > 1);
	for (start, lines, expected) in [
		(0, 1, 0),
		(1, 1, 0),
		(0, -1, 1),
		(last, -1, last),
		(last, 1, last - 1),
		(0, isize::MIN, last),
		(last, isize::MAX, 0),
	] {
		let selected = palette_wheel("tab", start, lines);
		assert_eq!(selected, expected);
		assert_eq!(selected_command("tab", selected), Some(tabs[expected]));
	}
	assert_eq!(palette_wheel("No such action", 27, -1), 0);
	assert_eq!(palette_wheel("Settings", 27, 1), 0);
}

#[test]
fn minimal_touchpad_scrolling_past_a_page_preserves_keyboard_and_click_targets() {
	use super::overlays::palette_wheel;
	use crate::input::scroll::ScrollAccumulator;
	let mut wheel = ScrollAccumulator::default();
	let theme = Theme::from_kind(ThemeKind::MacOsDark);
	let place = place(2, 560);
	let mut current = 7;
	for (pixels, expected) in [(-9., 7), (-15., 7), (-16., 8), (-80., 10), (120., 7)] {
		current = palette_wheel("", current, wheel.pixels(pixels, 40.));
		assert_eq!(current, expected);
		let page = (Look::Minimal, current);
		let (panel, first) = palette_page(place, ("", false), 26., &theme, page);
		let row = &panel.rows[current - first];
		assert!(row.selected);
		assert_eq!(Some(row.text), selected_command("", current));
		let (x, y, width, height) = row.rect;
		let cursor = ((x + width - 1) as f64, (y + height - 1) as f64);
		assert_eq!(
			palette_row_at(place, ("", false), false, cursor, &theme, page),
			Some(current)
		);
	}
}

#[test]
fn minimal_last_row_clears_the_status_bar_and_system_inset_in_short_windows() {
	let theme = Theme::from_kind(ThemeKind::MacOsLight);
	let selected = palette_matches("").len() - 1;
	for scale in [1, 2, 3] {
		for look in [Look::Flat, Look::Bevel, Look::Minimal] {
			let window = place(scale, 380);
			let page = (look, selected);
			let footer = 26 * scale;
			for inset in [0, 22 * scale, 124 * scale] {
				let area = window.above_bottom(footer + inset);
				let (panel, first) = palette_page(area, ("", false), 13., &theme, page);
				let edge = window.window.1 - footer - inset;
				assert!(panel.rect.1 + panel.rect.3 <= edge);
				let last = panel.rows.last().unwrap();
				assert!(last.selected);
				assert_eq!(last.text, selected_command("", selected).unwrap());
				assert_eq!(first + panel.rows.len(), selected + 1);
				let x = last.rect.0 as f64;
				let at = |y| palette_row_at(area, ("", false), false, (x, y as f64), &theme, page);
				assert_eq!(at(last.rect.1 + last.rect.3 - 1), Some(selected));
				assert_eq!(at(edge), None);
				assert_eq!(at(window.window.1 - footer), None);
			}
		}
	}
}

#[test]
fn minimal_palette_reserving_no_bottom_bar_is_a_noop_and_resizes_saturate() {
	let window = place(2, 480);
	for (bottom, height) in [(0, 960), (80, 880), (960, 0), (usize::MAX, 0)] {
		let area = window.above_bottom(bottom);
		assert_eq!(area.window, (1600, height));
		assert_eq!(area.top, 80);
		assert_eq!(area.scale, 2);
	}
}
