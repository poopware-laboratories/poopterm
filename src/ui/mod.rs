//! Window-system-independent UI models: selection, search and tab layout.
pub(crate) mod about;
#[cfg(test)]
mod about_tests;
pub(crate) mod bevel;
pub(crate) mod bevel_controls;
#[cfg(test)]
mod bevel_controls_tests;
#[cfg(test)]
mod bevel_tests;
#[cfg(test)]
mod bevel_theme_tests;
pub(crate) mod broadcast;
pub(crate) mod chrome_colors;
#[cfg(test)]
mod chrome_colors_tests;
pub(crate) mod click_select;
#[cfg(test)]
mod click_select_property_tests;
#[cfg(test)]
mod click_select_tests;
pub(crate) mod close_prompt;
#[cfg(test)]
mod close_prompt_tests;
pub(crate) mod contrast;
pub(crate) mod copy;
pub(crate) mod cursor_blink;
#[cfg_attr(
	target_vendor = "apple",
	allow(dead_code, reason = "macOS keeps its own title bar; iOS has none")
)]
pub(crate) mod decorations;
#[cfg(test)]
mod decorations_tests;
pub(crate) mod diagnostics;
pub(crate) mod diagnostics_colors;
#[cfg(test)]
mod diagnostics_colors_tests;
pub(crate) mod diagnostics_fonts;
pub(crate) mod diagnostics_page;
#[cfg(test)]
mod diagnostics_page_property_tests;
#[cfg(test)]
mod diagnostics_page_tests;
pub(crate) mod diagnostics_processes;
#[cfg(test)]
mod diagnostics_property_tests;
#[cfg(test)]
mod diagnostics_tests;
pub(crate) mod drag;
#[cfg(test)]
mod drag_tests;
pub(crate) mod export;
#[cfg(test)]
mod export_tests;
pub(crate) mod font_size;
#[cfg(test)]
mod font_size_tests;
pub(crate) mod frame;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod grid_pixel_tests;
pub(crate) mod header;
#[cfg(test)]
mod header_line_tests;
pub(crate) mod header_target;
#[cfg(test)]
mod header_target_property_tests;
#[cfg(test)]
mod header_target_tests;
#[cfg(test)]
mod header_tests;
#[cfg(test)]
mod header_window_tests;
pub(crate) mod hint_mode;
#[cfg(test)]
mod hint_mode_tests;
pub(crate) mod hints;
#[cfg(test)]
mod hints_property_tests;
#[cfg(test)]
mod hints_tests;
pub(crate) mod hover;
#[cfg(test)]
mod hover_double_tests;
#[cfg(test)]
mod hover_tests;
pub(crate) mod insets;
pub(crate) mod key_bar;
pub(crate) mod layout;
pub(crate) mod links;
#[cfg(all(test, unix))]
mod links_resolve_tests;
pub(crate) mod locator;
#[cfg(test)]
mod locator_tests;
pub(crate) mod metrics;
#[cfg(test)]
mod metrics_tests;
pub(crate) mod mouse_leave;
pub(crate) mod mouse_report;
#[cfg(test)]
mod mouse_report_tests;
pub(crate) mod overlays;
#[cfg(test)]
mod overlays_tests;
#[cfg(test)]
mod palette_page_tests;
pub(crate) mod pane_sessions;
#[cfg(test)]
mod pane_sessions_tests;
pub(crate) mod panes;
#[cfg(test)]
mod panes_table_tests;
#[cfg(test)]
mod panes_tests;
pub(crate) mod pointer_hiding;
#[cfg(test)]
mod pointer_hiding_tests;
pub(crate) mod recent_frames;
pub(crate) mod scale;
pub(crate) mod search;
pub(crate) mod search_controls;
#[cfg(test)]
mod search_controls_tests;
pub(crate) mod selection;
#[cfg(test)]
mod selection_tests;
pub(crate) mod settings_layout;
#[cfg(test)]
mod settings_layout_tests;
pub(crate) mod sidebar;
#[cfg(test)]
mod sidebar_tests;
pub(crate) mod status_bar;
#[cfg(test)]
mod status_bar_tests;
pub(crate) mod tabs;
#[cfg(test)]
mod tabs_arrows_tests;
#[cfg(test)]
mod tabs_horizontal_edge_tests;
#[cfg(test)]
mod tabs_horizontal_tests;
#[cfg(test)]
mod tabs_minimal_tests;
#[cfg(test)]
mod tabs_vertical_edge_tests;
#[cfg(test)]
mod tabs_vertical_tests;
#[cfg(test)]
mod tabs_window_reserve_tests;
pub(crate) mod touch_ui;
pub(crate) mod ui_font;
#[cfg(test)]
mod ui_font_drawn_tests;
#[cfg(test)]
mod ui_font_tests;
#[cfg_attr(
	target_vendor = "apple",
	allow(dead_code, reason = "macOS keeps its own window buttons; iOS has none")
)]
pub(crate) mod window_controls;
#[cfg(test)]
mod window_controls_property_tests;
#[cfg(test)]
mod window_controls_tests;
pub(crate) mod window_pointer;
#[cfg(test)]
mod window_pointer_property_tests;
#[cfg(test)]
mod window_pointer_tests;
pub(crate) mod zoom;
