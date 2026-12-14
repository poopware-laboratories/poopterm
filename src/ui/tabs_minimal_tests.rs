//! The Minimal header shares its geometry with mouse hit testing.
use super::{
	bevel::Look,
	header_target::{HeaderTarget, header_target},
	tabs::{TabLayout, TabStripOptions, tab_layout_for_look},
	window_controls::{ButtonLayout, place},
};

fn options() -> TabStripOptions {
	TabStripOptions {
		left_reserve: 0,
		right_reserve: 0,
		scroll: 0,
		show_plus: true,
		show_settings: true,
		active_tab: 0,
		compact_tabs: false,
	}
}

fn hit(layout: &TabLayout, count: usize, x: usize) -> Option<HeaderTarget> {
	let bar = (0, 36 * layout.scale);
	header_target(layout, count, bar, (x as f64, (bar.1 / 2) as f64))
}

#[test]
fn minimal_tabs_leave_a_drag_area_after_the_new_tab_control() {
	for scale in [1, 2, 3] {
		for count in 1..=4 {
			let width = 1200 * scale;
			let opts = TabStripOptions {
				left_reserve: 80 * scale,
				..options()
			};
			let layout = tab_layout_for_look(width, count, scale, opts, Look::Minimal);
			assert_eq!(layout.start, 88 * scale, "after the traffic lights");
			for i in 0..count {
				assert_eq!(layout.tab_width(i), 200 * scale);
				assert_eq!(
					hit(&layout, count, layout.tab_x(i)),
					Some(HeaderTarget::Tab {
						index: i,
						close: false
					})
				);
			}
			let end = layout.tab_x(count - 1) + layout.width;
			assert_eq!(layout.plus_x, end + layout.gap);
			assert_eq!(hit(&layout, count, end), Some(HeaderTarget::Bar));
			assert_eq!(
				hit(&layout, count, layout.plus_x),
				Some(HeaderTarget::NewTab)
			);
			assert_eq!(
				hit(&layout, count, layout.plus_x + layout.plus_w),
				Some(HeaderTarget::Bar)
			);
			assert_eq!(
				hit(&layout, count, width - 20 * scale),
				Some(HeaderTarget::Settings)
			);
		}
	}
}

#[test]
fn minimal_tabs_shrink_equally_before_adding_arrows() {
	for scale in [1, 2, 3] {
		// Five 120-point tabs, four six-point gutters and 100 for margins and buttons.
		let exact = 724 * scale;
		for width in exact..=exact + 200 * scale {
			let layout = tab_layout_for_look(width, 5, scale, options(), Look::Minimal);
			assert_eq!(layout.arrow_w, 0);
			assert_eq!(layout.visible_count, 5);
			for index in 0..5 {
				assert_eq!(layout.tab_width(index), 120 * scale + (width - exact) / 5);
			}
			assert!(layout.plus_x + layout.plus_w <= layout.settings_x);
		}
		let opts = TabStripOptions {
			scroll: 99,
			..options()
		};
		let overflow = tab_layout_for_look(exact - 1, 5, scale, opts, Look::Minimal);
		assert!(overflow.arrow_w > 0);
		assert_eq!(overflow.first_visible + overflow.visible_count, 5);
		assert_eq!(
			hit(&overflow, 5, overflow.left_arrow_x),
			Some(HeaderTarget::ScrollLeft)
		);
		assert_eq!(hit(&overflow, 5, overflow.right_arrow_x), None);
		assert!(overflow.right_arrow_x + overflow.arrow_w <= overflow.plus_x);
		let end = overflow.tab_x(4) + overflow.tab_width(4);
		assert!(end <= overflow.right_arrow_x);
	}
}

#[test]
fn minimal_tabs_clear_left_and_right_window_buttons_with_any_tools() {
	for desktop in [
		"appmenu:close",
		":minimize,maximize,close",
		"close:minimize,maximize",
		":",
	] {
		for (show_plus, show_settings) in [(true, true), (true, false), (false, true), (false, false)] {
			for count in [1, 3, 40] {
				let bounds = place(&ButtonLayout::parse(desktop), 1000, 1);
				let options = TabStripOptions {
					left_reserve: bounds.left_reserve,
					right_reserve: bounds.right_reserve,
					show_plus,
					show_settings,
					..options()
				};
				let layout = tab_layout_for_look(1000, count, 1, options, Look::Minimal);
				let last = layout.visible_count - 1;
				let end = layout.tab_x(last) + layout.tab_width(last);
				assert!(layout.start >= bounds.left_reserve);
				assert!(end <= 1000 - bounds.right_reserve);
				assert_eq!(layout.plus_w > 0, show_plus);
				assert_eq!(layout.settings_w > 0, show_settings);
				if show_plus {
					assert!(end <= layout.plus_x);
					assert!(layout.plus_x + layout.plus_w <= layout.settings_x);
				}
				if show_settings {
					assert!(end <= layout.settings_x);
					assert!(layout.settings_x + layout.settings_w <= 1000 - bounds.right_reserve);
				}
			}
		}
	}
}

#[test]
fn minimal_keeps_compact_tabs_and_places_plus_after_the_expanded_tab() {
	for active_tab in 0..3 {
		let options = TabStripOptions {
			compact_tabs: true,
			active_tab,
			..options()
		};
		let layout = tab_layout_for_look(1100, 3, 1, options, Look::Minimal);
		assert!(layout.tab_width(active_tab) > layout.tab_width((active_tab + 1) % 3));
		assert_eq!(
			layout.plus_x,
			layout.tab_x(2) + layout.tab_width(2) + layout.gap
		);
	}
}

#[test]
fn minimal_single_tab_saturates_when_the_window_is_too_narrow() {
	let layout = tab_layout_for_look(180, 1, 1, options(), Look::Minimal);
	assert_eq!(layout.width, 80);
	assert_eq!(layout.arrow_w, 0);
	assert_eq!(layout.tab_x(0), 8);
	for width in [0, 1, 99, 100] {
		let tiny = tab_layout_for_look(width, 1, 1, options(), Look::Minimal);
		assert_eq!(tiny.width, 0);
		assert_eq!(tiny.visible_count, 1);
		assert!(tiny.plus_x <= width);
	}
}
