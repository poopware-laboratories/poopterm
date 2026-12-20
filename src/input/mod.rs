//! Keyboard, mouse and touch input for the PTY, plus configurable shortcuts.
pub(crate) mod click;
#[cfg(test)]
mod clipboard_shortcuts_tests;
pub(crate) mod commit;
#[cfg_attr(
	not(any(target_os = "ios", test)),
	expect(dead_code, reason = "only iOS reads hardware key presses")
)]
pub(crate) mod hardware_keys;
#[cfg(test)]
mod key_bytes_tests;
pub(crate) mod keyboard_modes;
#[cfg(test)]
mod keyboard_modes_tests;
pub(crate) mod keypad;
pub(crate) mod keys;
#[cfg(test)]
mod kitty_events_tests;
pub(crate) mod kitty_key_codes;
#[cfg(test)]
mod kitty_key_codes_tests;
pub(crate) mod kitty_keys;
#[cfg(test)]
mod kitty_keys_tests;
#[cfg(test)]
mod kitty_legacy_tests;
pub(crate) mod modify;
#[cfg(test)]
mod modify_tests;
pub(crate) mod mouse;
pub(crate) mod mouse_leave;
pub(crate) mod pane_shortcuts;
#[cfg(test)]
mod pane_shortcuts_tests;
pub(crate) mod paste;
#[cfg(test)]
mod paste_tests;
pub(crate) mod scroll;
#[cfg(test)]
mod shortcut_actions_tests;
pub(crate) mod shortcuts;
pub(crate) mod touch;
pub(crate) mod typed_key;
#[cfg(test)]
mod typed_key_tests;
#[cfg_attr(
	not(any(target_os = "ios", test)),
	expect(dead_code, reason = "only iOS's keyboard asks")
)]
pub(crate) mod typing;
#[cfg(test)]
mod vt52_keys_tests;
