//! The font list on the Settings window's Fonts page: entries, selection
//! and scrolling, independent of drawing.

/// Entry 0 is the bundled font (an empty `font_family`); the rest are the
/// installed monospace families.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FontPicker {
	pub(crate) families: Vec<String>,
	/// The `font_family` value being edited; empty for the bundled font.
	pub(crate) chosen: String,
	/// First entry shown.
	pub(crate) scroll: usize,
}

pub(super) const BUNDLED_LABEL: &str = "Bundled (DejaVu Sans Mono)";

/// Feature switches shown beside the preview, in display order. Only those
/// the selected family actually offers are drawn.
pub(super) const FEATURE_CHOICES: [[u8; 4]; 12] = [
	*b"calt", *b"liga", *b"dlig", *b"zero", *b"ss01", *b"ss02", *b"ss03", *b"ss04", *b"cv01",
	*b"cv02", *b"cv03", *b"cv04",
];
pub(super) const FEATURE_TOP: usize = 294;
pub(super) const FEATURE_STRIDE: usize = 32;
pub(super) const FEATURE_HEIGHT: usize = 28;
pub(super) const FEATURE_COLUMNS: usize = 2;
/// The weight row under the feature switches: its label, then up to nine
/// slots for CSS weight numbers.
pub(super) const WEIGHT_LABEL_TOP: usize = 498;
pub(super) const WEIGHT_TOP: usize = 514;
pub(super) const WEIGHT_HEIGHT: usize = 28;
pub(super) const WEIGHT_SLOTS: usize = 9;

/// The switches to draw for `available`, as `(static choice index, tag)`.
pub(crate) fn feature_choices(available: &[[u8; 4]]) -> Vec<(usize, [u8; 4])> {
	FEATURE_CHOICES
		.iter()
		.copied()
		.enumerate()
		.filter(|(_, tag)| available.contains(tag))
		.take(FEATURE_COLUMNS * 6)
		.collect()
}

/// The rectangle of the `position`th drawn feature switch, in a page
/// `width` physical pixels wide.
pub(crate) fn feature_rect(
	position: usize,
	width: usize,
	scale: usize,
) -> Option<(usize, usize, usize, usize)> {
	if position >= FEATURE_COLUMNS * 6 {
		return None;
	}
	let x = crate::app::settings_font_preview::LEFT * scale;
	let room = width.saturating_sub((crate::app::settings_font_preview::LEFT + 24) * scale);
	let column = room / FEATURE_COLUMNS;
	let left = x + (position % FEATURE_COLUMNS) * column;
	let top = FEATURE_TOP + (position / FEATURE_COLUMNS) * FEATURE_STRIDE;
	Some((
		left,
		top * scale,
		column.saturating_sub(8 * scale),
		FEATURE_HEIGHT * scale,
	))
}

/// The weights to draw, lightest first: at most [`WEIGHT_SLOTS`].
pub(crate) fn weight_choices(weights: &[u16]) -> Vec<u16> {
	weights.iter().copied().take(WEIGHT_SLOTS).collect()
}

/// The rectangle of the `position`th weight button, in a page `width`
/// physical pixels wide. The row always has [`WEIGHT_SLOTS`] places, so
/// the hit test does not need to know how many cuts the family has.
pub(crate) fn weight_rect(
	position: usize,
	width: usize,
	scale: usize,
) -> Option<(usize, usize, usize, usize)> {
	if position >= WEIGHT_SLOTS {
		return None;
	}
	let left = crate::app::settings_font_preview::LEFT * scale;
	let room = width.saturating_sub((crate::app::settings_font_preview::LEFT + 24) * scale);
	let gap = 4 * scale;
	let each = room.saturating_sub(gap * (WEIGHT_SLOTS - 1)) / WEIGHT_SLOTS;
	(each > 0).then(|| {
		(
			left + position * (each + gap),
			WEIGHT_TOP * scale,
			each,
			WEIGHT_HEIGHT * scale,
		)
	})
}

/// The weight slot at `(x, y)`, if any. Slots past the family's weights
/// are still reported, so a click there can be ignored.
pub(crate) fn weight_at((x, y): (usize, usize), width: usize, scale: usize) -> Option<usize> {
	(0..WEIGHT_SLOTS).find(|&position| {
		weight_rect(position, width, scale)
			.is_some_and(|(left, top, w, h)| (left..left + w).contains(&x) && (top..top + h).contains(&y))
	})
}

/// The shown weight closest to `current`, for highlighting the cut the
/// terminal would choose when the config asks for one a family lacks.
pub(crate) fn selected_weight(weights: &[u16], current: u16) -> Option<u16> {
	weights
		.iter()
		.copied()
		.min_by_key(|&weight| weight.abs_diff(current))
}

/// The position of the feature switch at `(x, y)`, if any.
pub(crate) fn feature_at((x, y): (usize, usize), width: usize, scale: usize) -> Option<usize> {
	let left = crate::app::settings_font_preview::LEFT * scale;
	let top = FEATURE_TOP * scale;
	let room = width.saturating_sub((crate::app::settings_font_preview::LEFT + 24) * scale);
	let column_width = (room / FEATURE_COLUMNS).max(1);
	if x < left || y < top {
		return None;
	}
	let column = (x - left) / column_width;
	let row = (y - top) / (FEATURE_STRIDE * scale);
	let within = (y - top) % (FEATURE_STRIDE * scale);
	if column >= FEATURE_COLUMNS || row >= 6 || within >= FEATURE_HEIGHT * scale {
		return None;
	}
	Some(row * FEATURE_COLUMNS + column)
}

impl FontPicker {
	pub(crate) fn new(families: Vec<String>, chosen: &str) -> Self {
		Self {
			families,
			chosen: chosen.trim().to_owned(),
			scroll: 0,
		}
	}

	pub(crate) fn len(&self) -> usize {
		self.families.len() + 1
	}

	pub(crate) fn label(&self, entry: usize) -> &str {
		match entry {
			0 => BUNDLED_LABEL,
			_ => self.families.get(entry - 1).map_or("", String::as_str),
		}
	}

	/// Toggles `tag` in the feature list edited by Settings.
	pub(crate) fn toggle_feature(features: &mut Vec<[u8; 4]>, tag: [u8; 4]) {
		if let Some(index) = features.iter().position(|&feature| feature == tag) {
			features.remove(index);
		} else {
			features.push(tag);
		}
	}

	/// The chosen entry; `None` for a configured family that is not installed.
	pub(crate) fn selected(&self) -> Option<usize> {
		if self.chosen.is_empty() {
			return Some(0);
		}
		self
			.families
			.iter()
			.position(|family| family.eq_ignore_ascii_case(&self.chosen))
			.map(|index| index + 1)
	}

	/// Chooses `entry` if it exists.
	pub(crate) fn select(&mut self, entry: usize) {
		if entry < self.len() {
			self.chosen = match entry {
				0 => String::new(),
				_ => self.families[entry - 1].clone(),
			};
		}
	}

	/// Moves the choice by `step` entries, clamped, scrolling it into view
	/// of a list showing `visible` entries.
	pub(crate) fn step(&mut self, step: isize, visible: usize) {
		let from = self.selected().unwrap_or(0);
		let to = from.saturating_add_signed(step).min(self.len() - 1);
		self.select(to);
		if to < self.scroll {
			self.scroll = to;
		} else if visible > 0 && to >= self.scroll + visible {
			self.scroll = to + 1 - visible;
		}
	}

	/// Scrolls by `lines` entries, keeping a full list in view.
	pub(crate) fn scroll_by(&mut self, lines: isize, visible: usize) {
		let max = self.len().saturating_sub(visible);
		self.scroll = self.scroll.saturating_add_signed(lines).min(max);
	}

	/// The entry at visible row `row`, if there is one.
	pub(crate) fn entry_at(&self, row: usize) -> Option<usize> {
		let entry = self.scroll + row;
		(entry < self.len()).then_some(entry)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn picker(chosen: &str) -> FontPicker {
		let families = ["Fira Code", "Iosevka", "JetBrains Mono", "Roboto Mono"];
		FontPicker::new(families.map(str::to_owned).to_vec(), chosen)
	}

	#[test]
	fn the_bundled_font_comes_first_and_matches_an_empty_family() {
		let fonts = picker("");
		assert_eq!(fonts.len(), 5);
		assert_eq!(fonts.label(0), BUNDLED_LABEL);
		assert_eq!(fonts.label(2), "Iosevka");
		assert_eq!(fonts.selected(), Some(0));
		assert_eq!(picker(" iosevka ").selected(), Some(2));
		assert_eq!(picker("Not Installed").selected(), None);
	}

	#[test]
	fn selecting_sets_the_family_to_save() {
		let mut fonts = picker("Iosevka");
		fonts.select(4);
		assert_eq!(fonts.chosen, "Roboto Mono");
		fonts.select(0);
		assert_eq!(fonts.chosen, "");
		fonts.select(99);
		assert_eq!(fonts.chosen, "");
	}

	#[test]
	fn stepping_clamps_and_keeps_the_choice_visible() {
		let mut fonts = picker("");
		fonts.step(-1, 2);
		assert_eq!((fonts.selected(), fonts.scroll), (Some(0), 0));
		fonts.step(3, 2);
		assert_eq!((fonts.selected(), fonts.scroll), (Some(3), 2));
		fonts.step(10, 2);
		assert_eq!((fonts.selected(), fonts.scroll), (Some(4), 3));
		fonts.step(-4, 2);
		assert_eq!((fonts.selected(), fonts.scroll), (Some(0), 0));
		// An uninstalled family steps from the top.
		let mut missing = picker("Gone");
		missing.step(1, 2);
		assert_eq!(missing.selected(), Some(1));
	}

	#[test]
	fn scrolling_stays_within_the_list() {
		let mut fonts = picker("");
		fonts.scroll_by(-3, 2);
		assert_eq!(fonts.scroll, 0);
		fonts.scroll_by(10, 2);
		assert_eq!(fonts.scroll, 3);
		assert_eq!(fonts.entry_at(1), Some(4));
		assert_eq!(fonts.entry_at(2), None);
		fonts.scroll_by(10, 10);
		assert_eq!(fonts.scroll, 0, "a list that fits does not scroll");
	}
}

#[cfg(test)]
mod feature_tests {
	use super::*;

	#[test]
	fn toggling_adds_and_removes_a_feature() {
		let mut features = vec![*b"calt", *b"zero"];
		FontPicker::toggle_feature(&mut features, *b"ss01");
		assert_eq!(features, [*b"calt", *b"zero", *b"ss01"]);
		FontPicker::toggle_feature(&mut features, *b"zero");
		assert_eq!(features, [*b"calt", *b"ss01"]);
		FontPicker::toggle_feature(&mut features, *b"calt");
		assert_eq!(features, [*b"ss01"]);
	}

	#[test]
	fn the_choices_are_unique_four_character_tags() {
		for (index, tag) in FEATURE_CHOICES.iter().enumerate() {
			assert_eq!(tag.len(), 4);
			assert!(
				!FEATURE_CHOICES[..index].contains(tag),
				"{}",
				String::from_utf8_lossy(tag)
			);
		}
	}
}

#[cfg(test)]
mod layout_tests {
	use super::*;

	#[test]
	fn the_choices_follow_the_font_and_the_display_order() {
		let offered = [*b"zero", *b"calt", *b"cv02"];
		assert_eq!(
			feature_choices(&offered),
			[(0, *b"calt"), (3, *b"zero"), (9, *b"cv02")]
		);
		assert!(feature_choices(&[]).is_empty());
	}

	#[test]
	fn only_the_first_twelve_choices_fit_the_panel() {
		let offered = FEATURE_CHOICES;
		assert_eq!(feature_choices(&offered).len(), 12);
		assert_eq!(feature_choices(&offered)[11].1, *b"cv04");
	}

	#[test]
	fn a_feature_rectangle_is_on_the_preview_side() {
		let (x, y, w, h) = feature_rect(0, 760, 1).unwrap();
		assert_eq!((x, y, h), (340, FEATURE_TOP, FEATURE_HEIGHT));
		assert_eq!(w, 396 / 2 - 8);
		let (x, y, w, h) = feature_rect(1, 760, 1).unwrap();
		assert_eq!((x, y, h), (340 + 198, FEATURE_TOP, FEATURE_HEIGHT));
		assert_eq!(w, 198 - 8);
		let (_, y, ..) = feature_rect(2, 760, 1).unwrap();
		assert_eq!(y, FEATURE_TOP + FEATURE_STRIDE);
		assert_eq!(feature_rect(12, 760, 1), None);
		assert_eq!(feature_rect(99, 760, 1), None);
	}

	#[test]
	fn feature_rectangles_scale_with_the_window() {
		let (x, y, w, h) = feature_rect(0, 1520, 2).unwrap();
		assert_eq!((x, y, h), (680, FEATURE_TOP * 2, FEATURE_HEIGHT * 2));
		assert_eq!(w, (792 / 2) - 16);
	}

	#[test]
	fn each_rectangle_center_maps_back_to_its_position() {
		for position in 0..12 {
			let (x, y, w, h) = feature_rect(position, 760, 1).unwrap();
			assert_eq!(
				feature_at((x + w / 2, y + h / 2), 760, 1),
				Some(position),
				"{position}"
			);
			let (x, y, w, h) = feature_rect(position, 1520, 2).unwrap();
			assert_eq!(
				feature_at((x + w / 2, y + h / 2), 1520, 2),
				Some(position),
				"scaled {position}"
			);
		}
	}

	#[test]
	fn the_gaps_and_margins_are_not_switches() {
		assert_eq!(feature_at((320, FEATURE_TOP), 760, 1), None);
		assert_eq!(feature_at((340, FEATURE_TOP - 1), 760, 1), None);
		assert_eq!(
			feature_at((340, FEATURE_TOP + FEATURE_HEIGHT + 1), 760, 1),
			None
		);
		assert_eq!(
			feature_at((340, FEATURE_TOP + 6 * FEATURE_STRIDE), 760, 1),
			None
		);
	}
}

#[cfg(test)]
mod layout_more_tests {
	use super::*;

	#[test]
	fn every_offered_feature_is_drawn_once_in_display_order() {
		let offered = FEATURE_CHOICES;
		let choices = feature_choices(&offered);
		for (index, (tag_index, tag)) in choices.iter().enumerate() {
			assert_eq!(*tag, FEATURE_CHOICES[*tag_index]);
			assert!(!choices[..index].iter().any(|(_, other)| other == tag));
		}
	}

	#[test]
	fn an_unoffered_feature_is_not_drawn() {
		let offered = [*b"zero", *b"cv04"];
		assert_eq!(feature_choices(&offered), [(3, *b"zero"), (11, *b"cv04")]);
		assert!(feature_choices(&[*b"ccmp"]).is_empty());
	}

	#[test]
	fn choices_keep_the_display_order_even_when_the_font_lists_differently() {
		assert_eq!(
			feature_choices(&[*b"cv04", *b"zero", *b"calt"]),
			[(0, *b"calt"), (3, *b"zero"), (11, *b"cv04")]
		);
	}

	#[test]
	fn a_narrow_page_has_no_negative_feature_rectangles() {
		for width in [0, 100, 300, 340, 364, 400] {
			for position in 0..12 {
				let rect = feature_rect(position, width, 1).unwrap();
				assert!(rect.2 < width + 1, "{width} {position} {rect:?}");
			}
		}
	}

	#[test]
	fn feature_rectangles_do_not_overlap_their_neighbors() {
		let mut previous = None;
		for position in 0..12 {
			let rect = feature_rect(position, 760, 1).unwrap();
			if position % FEATURE_COLUMNS == 0 {
				previous = None;
			}
			if let Some((left, top, width, _)) = previous {
				assert!(rect.0 >= left + width, "{position}");
				assert_eq!(rect.1, top);
			}
			previous = Some(rect);
		}
	}

	#[test]
	fn the_feature_grid_uses_two_columns_and_six_rows() {
		for position in 0..12 {
			let (x, y, ..) = feature_rect(position, 760, 1).unwrap();
			let column = if position % 2 == 0 { 0 } else { 1 };
			assert_eq!(x, 340 + column * (396 / 2), "{position}");
			assert_eq!(y, FEATURE_TOP + (position / 2) * FEATURE_STRIDE);
		}
	}

	#[test]
	fn a_feature_click_outside_the_grid_is_not_a_switch() {
		for position in [12, 13, 20, 100] {
			assert_eq!(feature_rect(position, 760, 1), None);
		}
		assert_eq!(
			feature_at((340, FEATURE_TOP + 6 * FEATURE_STRIDE), 760, 1),
			None
		);
		assert_eq!(
			feature_at((340, FEATURE_TOP + 5 * FEATURE_STRIDE + 1), 760, 1),
			Some(10)
		);
	}

	#[test]
	fn feature_at_handles_every_scale_consistently() {
		for scale in [1, 2, 3] {
			for position in 0..12 {
				let (x, y, w, h) = feature_rect(position, 760 * scale, scale).unwrap();
				assert_eq!(
					feature_at((x + w / 2, y + h / 2), 760 * scale, scale),
					Some(position)
				);
			}
		}
	}
}

#[cfg(test)]
mod layout_last_tests {
	use super::*;

	#[test]
	fn duplicate_offered_features_are_drawn_once() {
		assert_eq!(
			feature_choices(&[*b"calt", *b"calt", *b"zero"]),
			[(0, *b"calt"), (3, *b"zero")]
		);
	}

	#[test]
	fn every_feature_at_its_center_is_the_same_at_scale_one_and_three() {
		for position in 0..12 {
			let (x, y, _w, h) = feature_rect(position, 760, 1).unwrap();
			assert_eq!(feature_at((x, y + h / 2), 760, 1), Some(position));
			let (x, y, w, h) = feature_rect(position, 2280, 3).unwrap();
			assert_eq!(feature_at((x + w / 2, y + h / 2), 2280, 3), Some(position));
		}
	}

	#[test]
	fn a_page_narrower_than_the_preview_still_has_no_panics() {
		for width in 0..=340 {
			for position in 0..12 {
				let rect = feature_rect(position, width, 1);
				assert!(rect.is_some());
			}
		}
	}
}

#[cfg(test)]
mod ratio_last_tests {
	use super::*;

	#[test]
	fn a_feature_position_round_trips_at_the_last_cell() {
		let (x, y, w, h) = feature_rect(11, 760, 1).unwrap();
		assert_eq!(feature_at((x + w / 2, y + h / 2), 760, 1), Some(11));
	}
}

#[cfg(test)]
mod weight_tests {
	use super::*;

	#[test]
	fn weight_choices_keep_the_familys_order_and_fit_the_row() {
		assert_eq!(weight_choices(&[400, 700]), [400, 700]);
		assert_eq!(weight_choices(&[]), Vec::<u16>::new());
		let many: Vec<u16> = (1..=12).map(|weight| weight * 50).collect();
		let shown = weight_choices(&many);
		assert_eq!(shown.len(), WEIGHT_SLOTS);
		assert_eq!(shown[0], 50);
		assert_eq!(shown[WEIGHT_SLOTS - 1], 450);
	}

	#[test]
	fn a_weight_button_sits_below_the_features() {
		let (x, y, w, h) = weight_rect(0, 760, 1).unwrap();
		assert_eq!((x, y), (340, WEIGHT_TOP));
		assert_eq!(h, WEIGHT_HEIGHT);
		assert_eq!(w, (396 - 4 * (WEIGHT_SLOTS - 1)) / WEIGHT_SLOTS);
		let (_, last_y, ..) = weight_rect(WEIGHT_SLOTS - 1, 760, 1).unwrap();
		assert_eq!(last_y, y);
		let (_, _, _, feature_h) = feature_rect(11, 760, 1).unwrap();
		assert!(y >= FEATURE_TOP + 5 * FEATURE_STRIDE + feature_h);
	}

	#[test]
	fn the_weight_row_scales_and_stays_inside_the_page() {
		for scale in [1, 2, 3] {
			let width = 760 * scale;
			let mut right = 0;
			for position in 0..WEIGHT_SLOTS {
				let (x, y, w, h) = weight_rect(position, width, scale).unwrap();
				assert_eq!(y, WEIGHT_TOP * scale);
				assert_eq!(h, WEIGHT_HEIGHT * scale);
				assert!(x >= right, "overlap at {position}");
				right = x + w;
			}
			assert!(right <= width.saturating_sub(20 * scale));
			assert_eq!(weight_rect(WEIGHT_SLOTS, width, scale), None);
		}
	}

	#[test]
	fn every_weight_slot_is_the_one_a_click_finds() {
		for scale in [1, 2] {
			for position in 0..WEIGHT_SLOTS {
				let (x, y, w, h) = weight_rect(position, 760 * scale, scale).unwrap();
				assert_eq!(
					weight_at((x + w / 2, y + h / 2), 760 * scale, scale),
					Some(position)
				);
				assert_eq!(weight_at((x, y), 760 * scale, scale), Some(position));
			}
			assert_eq!(
				weight_at((339 * scale, WEIGHT_TOP * scale), 760 * scale, scale),
				None
			);
			assert_eq!(
				weight_at((340 * scale, WEIGHT_TOP * scale - 1), 760 * scale, scale),
				None
			);
		}
	}

	#[test]
	fn the_weight_hit_test_ignores_the_gaps_and_the_end() {
		let (x, y, w, h) = weight_rect(0, 760, 1).unwrap();
		assert_eq!(weight_at((x + w, y + h / 2), 760, 1), None, "the gap");
		assert_eq!(weight_at((x + w / 2, y + h), 760, 1), None, "below");
		assert_eq!(weight_at((x, y + h), 760, 1), None, "below");
		assert_eq!(weight_at((759, y + h / 2), 760, 1), None, "past the row");
	}

	#[test]
	fn a_narrow_weight_row_is_empty_rather_than_negative() {
		for width in [0, 100, 200, 340, 364, 380, 400] {
			for position in 0..WEIGHT_SLOTS {
				if let Some((x, _, w, _)) = weight_rect(position, width, 1) {
					assert!(x + w <= width, "{width} at {position}");
				}
			}
		}
	}

	#[test]
	fn the_selected_weight_is_the_closest_cut_lightest_on_a_tie() {
		assert_eq!(selected_weight(&[400, 700], 400), Some(400));
		assert_eq!(selected_weight(&[400, 700], 650), Some(700));
		assert_eq!(selected_weight(&[400, 700], 550), Some(400));
		assert_eq!(selected_weight(&[300, 500], 400), Some(300));
		assert_eq!(selected_weight(&[], 400), None);
	}

	#[test]
	fn the_weight_row_clears_the_footer_at_the_smallest_window() {
		let (width, height) = crate::app::settings_view::MIN_SIZE;
		let (_, y, _, h) = weight_rect(0, width, 1).unwrap();
		assert!(y + h <= height - 52, "the footer starts at 548");
	}
	#[test]
	fn the_weight_row_fits_the_supported_window_sizes() {
		for (width, height) in [crate::app::settings_view::MIN_SIZE, (760, 640), (1000, 800)] {
			for scale in [1, 2, 3] {
				let width = width * scale;
				let height = height * scale;
				for position in 0..WEIGHT_SLOTS {
					let (x, y, w, h) = weight_rect(position, width, scale).unwrap();
					assert!(x >= 340 * scale, "{width}x{height} at {position}");
					assert!(x + w <= width.saturating_sub(20 * scale));
					assert!(y + h <= height - 52 * scale, "the footer");
				}
			}
		}
	}

	#[test]
	fn the_weight_row_is_clear_of_the_family_list_and_features() {
		let (x, y, _, _) = weight_rect(0, 760, 1).unwrap();
		assert!(x >= crate::app::settings_view::FONT_LIST_RIGHT);
		let (_, _, _, feature_height) = feature_rect(11, 760, 1).unwrap();
		let feature_bottom = FEATURE_TOP + 5 * FEATURE_STRIDE + feature_height;
		assert!(y > feature_bottom, "the weight row overlaps the sixth row");
	}

	#[test]
	fn weight_slots_have_room_for_a_three_digit_label_at_the_minimum_size() {
		let width = crate::app::settings_view::MIN_SIZE.0;
		for position in 0..WEIGHT_SLOTS {
			let (_, _, w, _) = weight_rect(position, width, 1).unwrap();
			assert!(w >= 26, "slot {position} is {w} pixels wide");
		}
	}

	#[test]
	fn weight_slots_are_evenly_spaced_and_never_overlap_at_scale_three() {
		let width = 760 * 3;
		let mut previous = 0;
		for position in 0..WEIGHT_SLOTS {
			let (x, _, w, _) = weight_rect(position, width, 3).unwrap();
			assert!(x >= previous);
			previous = x + w;
		}
	}

	#[test]
	fn the_weight_hit_test_uses_each_slots_own_bounds() {
		for scale in [1, 2, 3] {
			let width = 760 * scale;
			for position in 0..WEIGHT_SLOTS {
				let (x, y, w, h) = weight_rect(position, width, scale).unwrap();
				assert_eq!(weight_at((x, y), width, scale), Some(position));
				assert_eq!(
					weight_at((x + w - 1, y + h - 1), width, scale),
					Some(position)
				);
				assert_eq!(weight_at((x, y + h), width, scale), None);
				assert_eq!(weight_at((x + w, y), width, scale), None);
			}
		}
	}

	#[test]
	fn a_narrow_page_has_no_weight_hit_targets() {
		for width in [0, 100, 200, 300, 340, 364, 380] {
			assert_eq!(weight_at((width, WEIGHT_TOP), width, 1), None);
		}
	}

	#[test]
	fn the_weight_label_sits_on_the_same_left_edge_as_the_buttons() {
		let (x, y, _, h) = weight_rect(0, 760, 1).unwrap();
		assert_eq!(x, crate::app::settings_font_preview::LEFT);
		assert_eq!(y, WEIGHT_TOP);
		assert!(WEIGHT_LABEL_TOP < y);
		assert_eq!(h, WEIGHT_HEIGHT);
	}

	#[test]
	fn the_closest_weight_prefers_an_exact_match() {
		for weights in [vec![100, 400, 700, 900], vec![300, 600], vec![400]] {
			for &weight in &weights {
				assert_eq!(selected_weight(&weights, weight), Some(weight));
			}
		}
	}

	#[test]
	fn the_closest_weight_handles_extremes_without_overflow() {
		assert_eq!(selected_weight(&[1, 1000], 0), Some(1));
		assert_eq!(selected_weight(&[1, 1000], 1001), Some(1000));
		assert_eq!(selected_weight(&[1, 1000], u16::MAX), Some(1000));
	}

	#[test]
	fn weight_choices_preserve_the_database_order() {
		let weights = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000];
		let shown = weight_choices(&weights);
		assert_eq!(shown, [100, 200, 300, 400, 500, 600, 700, 800, 900]);
		assert_eq!(weight_choices(&[400])[0], 400);
	}
}
