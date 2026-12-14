//! Colors shared by Minimal tabs, the command palette and search.
use super::{
	blend::blend,
	header::{HeaderColors, HeaderTab},
};
use crate::ui::{
	bevel::Look,
	contrast::{TEXT, UI, readable},
};

/// Keep the theme's text legible even when its blue is particularly bright.
pub(super) fn selection(colors: HeaderColors) -> u32 {
	let wash = blend(colors.bar, colors.accent, 56);
	readable(wash, colors.bar, &[colors.fg], TEXT)
}

pub(super) fn accent(colors: HeaderColors, surface: u32) -> u32 {
	readable(colors.accent, colors.fg, &[surface], UI)
}

/// Respect per-tab colors set by programs, and the ordinary hover state.
pub(super) fn tab_fill(colors: HeaderColors, tab: &HeaderTab) -> Option<u32> {
	if colors.look == Look::Minimal && tab.active && tab.fill == Some(colors.raised) {
		Some(selection(colors))
	} else {
		tab.fill
	}
}
