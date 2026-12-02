//! Tests that every tab and button in the header shares one center line
//! and one height, as the minimalist tab bar draws them.
use super::{
	header::{HeaderInput, TabInfo, header},
	scale::chrome,
	tabs::{TabStripOptions, tab_layout_with_compaction},
};
use crate::{
	render::header::{TabShape, body},
	term::tab_style::TabStyle,
	theme::{Theme, ThemeKind},
};

fn info(title: &str) -> TabInfo {
	TabInfo {
		title: title.to_owned(),
		style: TabStyle::default(),
		marker: None,
		progress: None,
		panes: 1,
	}
}

/// The vertical middle of `(y, height)`, doubled so odd heights stay exact.
fn middle((y, height): (usize, usize)) -> usize {
	2 * y + height
}

/// Draws the model of a header `bar` tall at `top`, `count` tabs wide
/// enough to overflow into arrows when `count` is large.
fn check_center_line(scale: usize, top: usize, bar: usize, count: usize) {
	let theme = Theme::from_kind(ThemeKind::MacOsDark);
	let options = TabStripOptions {
		left_reserve: 0,
		right_reserve: 0,
		scroll: 0,
		show_plus: true,
		show_settings: true,
		active_tab: 0,
		compact_tabs: false,
	};
	let layout = tab_layout_with_compaction(1200 * scale, count, scale, options);
	let tabs: Vec<_> = (0..layout.visible_count)
		.map(|i| info(&format!("tab {i}")))
		.collect();
	let input = HeaderInput {
		layout: &layout,
		tabs: &tabs,
		count,
		active: 0,
		cursor: (-1.0, -1.0),
		bounds: (top, bar),
		px: 13.0 * scale as f32,
		theme: &theme,
	};
	let model = header(&input);
	let line = middle((top, bar));
	for tab in &model.tabs {
		let (_, y, _, height) = body(tab.x, tab.width, (top, bar), scale);
		assert_eq!(height, 26 * scale, "tab height at {scale}x");
		assert!(
			middle((y, height)).abs_diff(line) <= 1,
			"tab off the line at {scale}x"
		);
	}
	assert!(!model.buttons.is_empty());
	for button in &model.buttons {
		let (_, y, _, height) = button.rect;
		assert_eq!(height, 26 * scale, "{:?} height at {scale}x", button.icon);
		assert!(
			middle((y, height)).abs_diff(line) <= 1,
			"{:?} off the line at {scale}x",
			button.icon
		);
	}
}

#[test]
fn tabs_and_buttons_share_the_bars_center_line() {
	for scale in [1, 2, 3] {
		check_center_line(scale, 0, 36 * scale, 3);
	}
}

#[test]
fn arrows_join_the_center_line_when_tabs_overflow() {
	check_center_line(1, 0, 36, 40);
	check_center_line(2, 0, 72, 40);
}

#[test]
fn a_header_lower_in_the_window_keeps_its_center_line() {
	// Under a macOS title bar or an iOS status bar.
	check_center_line(1, 40, 36, 3);
	check_center_line(2, 94, 80, 3);
}

#[test]
fn an_odd_bar_height_puts_the_spare_row_below() {
	check_center_line(1, 0, 37, 3);
	let (_, y, _, height) = body(0, 100, (0, 37), 1);
	assert_eq!((y, 37 - y - height), (5, 6));
}

#[test]
fn the_active_tab_is_a_pill_like_the_others() {
	let theme = Theme::from_kind(ThemeKind::MacOsDark);
	let options = TabStripOptions {
		left_reserve: 0,
		right_reserve: 0,
		scroll: 0,
		show_plus: false,
		show_settings: false,
		active_tab: 1,
		compact_tabs: false,
	};
	let layout = tab_layout_with_compaction(800, 3, 1, options);
	let tabs = vec![info("a"), info("b"), info("c")];
	let input = HeaderInput {
		layout: &layout,
		tabs: &tabs,
		count: 3,
		active: 1,
		cursor: (-1.0, -1.0),
		bounds: (0, 36),
		px: 13.0,
		theme: &theme,
	};
	let model = header(&input);
	assert!(model.tabs.iter().all(|tab| tab.shape == TabShape::Floating));
	assert!(model.tabs[1].active && model.tabs[1].fill.is_some());
}

#[test]
fn the_linux_bar_is_36_pixels_and_the_macos_one_keeps_its_title_bar_height() {
	for (factor, scale) in [(1.0, 1), (2.0, 2), (3.0, 3)] {
		assert_eq!(chrome(factor, false).tab_height, 36 * scale, "{factor}");
		let mac = chrome(factor, true);
		assert_eq!(
			(mac.titlebar_height, mac.tab_height),
			(40 * scale, 40 * scale)
		);
	}
}
