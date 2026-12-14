//! Tests for the clipboard and tab cycling shortcuts: their defaults on
//! each platform, overrides from the config, exact matching, and how they
//! sit beside the other actions.
use super::{
	keys::Modifiers,
	shortcuts::{Shortcut, ShortcutAction, Shortcuts},
};
use winit::keyboard::{Key, NamedKey};

const MAC: bool = cfg!(target_os = "macos");
const CLIPBOARD: [ShortcutAction; 6] = ShortcutAction::CLIPBOARD;

fn chr(value: &str) -> Key {
	Key::Character(value.into())
}

fn tab() -> Key {
	Key::Named(NamedKey::Tab)
}

fn mods(chord: &str) -> Modifiers {
	Modifiers {
		ctrl: chord.contains("ctrl"),
		shift: chord.contains("shift"),
		alt: chord.contains("alt"),
		super_key: chord.contains("super"),
	}
}

/// The clipboard action `key` with `chord` runs in `shortcuts`.
fn action(shortcuts: &Shortcuts, key: &Key, chord: &str) -> Option<ShortcutAction> {
	shortcuts.matching(&CLIPBOARD, key, mods(chord))
}

#[test]
fn copy_and_paste_default_to_the_platform_chords() {
	let shortcuts = Shortcuts::from_config("");
	let primary = if MAC { "super" } else { "ctrl+shift" };
	assert_eq!(
		action(&shortcuts, &chr("c"), primary),
		Some(ShortcutAction::Copy)
	);
	assert_eq!(
		action(&shortcuts, &chr("V"), primary),
		Some(ShortcutAction::Paste)
	);
	let (copy, paste) = (shortcuts.copy.binding(), shortcuts.paste.binding());
	if MAC {
		assert_eq!((copy.as_str(), paste.as_str()), ("super+c", "super+v"));
	} else {
		assert_eq!(
			(copy.as_str(), paste.as_str()),
			("ctrl+shift+c", "ctrl+shift+v")
		);
	}
}

#[test]
fn ctrl_tab_cycles_forward_and_with_shift_back_off_mac() {
	let shortcuts = Shortcuts::for_platform("", false);
	assert_eq!(
		action(&shortcuts, &tab(), "ctrl"),
		Some(ShortcutAction::NextTab)
	);
	assert_eq!(
		action(&shortcuts, &tab(), "ctrl+shift"),
		Some(ShortcutAction::PreviousTab)
	);
	assert_eq!(shortcuts.next_tab.display(false), "Ctrl+Tab");
	assert_eq!(shortcuts.previous_tab.display(true), "⌃⇧Tab");
}

#[test]
fn chords_with_other_modifiers_are_left_to_the_program() {
	let shortcuts = Shortcuts::from_config("");
	// Plain Tab and Ctrl+C are the shell's: completion and interrupt.
	for (key, chord) in [
		(tab(), ""),
		(tab(), "shift"),
		(tab(), "ctrl+alt"),
		(chr("c"), "ctrl"),
		(chr("v"), "ctrl"),
		(chr("c"), "ctrl+shift+alt"),
		(chr("x"), if MAC { "super" } else { "ctrl+shift" }),
	] {
		assert_eq!(
			action(&shortcuts, &key, chord),
			None,
			"{key:?} with {chord:?}"
		);
	}
}

#[test]
fn the_config_rebinds_each_one() {
	let shortcuts = Shortcuts::from_config(
		"shortcut_copy = \"alt+c\"\nshortcut_paste = \"alt+v\"\n\
		 shortcut_previous_tab = \"alt+left\"\nshortcut_next_tab = \"alt+right\"\n",
	);
	let right = Key::Named(NamedKey::ArrowRight);
	let left = Key::Named(NamedKey::ArrowLeft);
	assert_eq!(
		action(&shortcuts, &chr("c"), "alt"),
		Some(ShortcutAction::Copy)
	);
	assert_eq!(
		action(&shortcuts, &chr("v"), "alt"),
		Some(ShortcutAction::Paste)
	);
	assert_eq!(
		action(&shortcuts, &left, "alt"),
		Some(ShortcutAction::PreviousTab)
	);
	assert_eq!(
		action(&shortcuts, &right, "alt"),
		Some(ShortcutAction::NextTab)
	);
	// The old chords are free for the program again.
	assert_eq!(action(&shortcuts, &tab(), "ctrl"), None);
	let primary = if MAC { "super" } else { "ctrl+shift" };
	assert_eq!(action(&shortcuts, &chr("c"), primary), None);
}

#[test]
fn unusable_bindings_fall_back_to_the_defaults() {
	let shortcuts = Shortcuts::from_config("shortcut_copy = \"\"\nshortcut_next_tab = \"ctrl+\"\n");
	let defaults = Shortcuts::from_config("");
	assert_eq!(shortcuts.copy, defaults.copy);
	assert_eq!(shortcuts.next_tab, defaults.next_tab);
}

#[test]
fn the_clipboard_actions_come_last_with_their_own_labels_and_keys() {
	let all = ShortcutAction::ALL;
	assert_eq!(all[18..], CLIPBOARD);
	let named: Vec<_> = CLIPBOARD
		.iter()
		.map(|action| (action.label(), action.config_key()))
		.collect();
	assert_eq!(
		named,
		[
			("Copy", "shortcut_copy"),
			("Paste", "shortcut_paste"),
			("Previous tab", "shortcut_previous_tab"),
			("Next tab", "shortcut_next_tab"),
			("Quick select", "shortcut_quick_select"),
			("Settings", "shortcut_settings"),
		]
	);
}

#[test]
fn setting_one_is_read_back_and_conflicts_with_the_others() {
	let mut shortcuts = Shortcuts::from_config("");
	let chord = Shortcut::parse("ctrl+alt+c").unwrap();
	shortcuts.set(ShortcutAction::Copy, chord.clone());
	assert_eq!(shortcuts.get(ShortcutAction::Copy), &chord);
	assert_eq!(shortcuts.conflict(ShortcutAction::Copy, &chord), None);
	assert_eq!(
		shortcuts.conflict(ShortcutAction::Search, &chord),
		Some(ShortcutAction::Copy)
	);
	// Taking the new tab chord for Next tab is reported against New tab.
	let new_tab = shortcuts.new_tab.clone();
	assert_eq!(
		shortcuts.conflict(ShortcutAction::NextTab, &new_tab),
		Some(ShortcutAction::NewTab)
	);
}

#[test]
fn matching_takes_the_first_action_listed_when_two_share_a_chord() {
	let mut shortcuts = Shortcuts::from_config("");
	let shared = Shortcut::parse("alt+p").unwrap();
	shortcuts.set(ShortcutAction::Paste, shared.clone());
	shortcuts.set(ShortcutAction::NextTab, shared);
	let p = chr("p");
	assert_eq!(action(&shortcuts, &p, "alt"), Some(ShortcutAction::Paste));
	let reversed = [ShortcutAction::NextTab, ShortcutAction::Paste];
	assert_eq!(
		shortcuts.matching(&reversed, &p, mods("alt")),
		Some(ShortcutAction::NextTab)
	);
	assert_eq!(shortcuts.matching(&[], &p, mods("alt")), None);
}

#[test]
fn quick_select_can_be_moved() {
	let shortcuts = Shortcuts::for_platform("", false);
	let space = Key::Named(NamedKey::Space);
	assert_eq!(
		action(&shortcuts, &space, "ctrl+shift"),
		Some(ShortcutAction::QuickSelect)
	);
	assert_eq!(
		action(&shortcuts, &space, "ctrl"),
		None,
		"Ctrl+Space stays the program's"
	);
	assert_eq!(shortcuts.quick_select.display(false), "Ctrl+Shift+Space");
	let moved = Shortcuts::from_config("shortcut_quick_select = \"alt+h\"\n");
	assert_eq!(
		action(&moved, &chr("h"), "alt"),
		Some(ShortcutAction::QuickSelect)
	);
	assert_eq!(action(&moved, &space, "ctrl+shift"), None);
}

#[test]
fn desktop_input_defaults_use_command_on_mac_and_control_elsewhere() {
	for mac in [true, false] {
		let shortcuts = Shortcuts::for_platform("", mac);
		for action in ShortcutAction::ALL {
			let shortcut = shortcuts.get(action);
			assert_eq!(shortcut.binding().contains("super+"), mac, "{action:?}");
			assert_eq!(shortcut.binding().contains("ctrl+"), !mac, "{action:?}");
			assert_eq!(shortcuts.conflict(action, shortcut), None, "{action:?}");
		}
		let shifted = mods(if mac { "super+shift" } else { "ctrl+shift" });
		assert!(shortcuts.command_palette.matches(&chr("P"), shifted));
		assert!(shortcuts.cycle_theme.matches(&chr("T"), shifted));
		assert!(
			shortcuts
				.quick_select
				.matches(&Key::Named(NamedKey::Space), shifted)
		);
	}
}

#[test]
fn desktop_input_settings_uses_an_exact_chord_and_respects_overrides() {
	for (mac, primary, other) in [(true, "super", "ctrl"), (false, "ctrl", "super")] {
		let shortcuts = Shortcuts::for_platform("", mac);
		let comma = chr(",");
		assert!(shortcuts.settings.matches(&comma, mods(primary)));
		assert!(!shortcuts.settings.matches(&comma, mods(other)));
		assert!(!shortcuts.settings.matches(&chr("."), mods(primary)));
		for extra in ["alt", "shift", other] {
			assert!(
				!shortcuts
					.settings
					.matches(&comma, mods(&format!("{primary}+{extra}")))
			);
		}
		let moved = Shortcuts::for_platform("shortcut_settings = \"alt+s\"", mac);
		assert!(moved.settings.matches(&chr("s"), mods("alt")));
		assert!(!moved.settings.matches(&comma, mods(primary)));
	}
}

#[test]
fn desktop_input_mac_keeps_explicit_control_bindings() {
	let shortcuts = Shortcuts::for_platform(
		"shortcut_command_palette = \"ctrl+shift+p\"\nshortcut_next_tab = \"ctrl+tab\"",
		true,
	);
	assert!(
		shortcuts
			.command_palette
			.matches(&chr("P"), mods("ctrl+shift"))
	);
	assert!(
		!shortcuts
			.command_palette
			.matches(&chr("P"), mods("super+shift"))
	);
	assert_eq!(
		action(&shortcuts, &tab(), "ctrl"),
		Some(ShortcutAction::NextTab)
	);
}

#[test]
fn desktop_input_numbered_tabs_require_only_the_primary_modifier() {
	for (mac, primary, other) in [(true, "super", "ctrl"), (false, "ctrl", "super")] {
		let target = |key: &str, held| super::shortcuts::numbered_tab(&chr(key), mods(held), mac);
		assert_eq!(target("1", primary), Some(0));
		assert_eq!(target("9", primary), Some(8));
		for invalid in ["0", "10", "a", "", "１"] {
			assert_eq!(target(invalid, primary), None);
		}
		for held in [
			"",
			other,
			"super+ctrl",
			"ctrl+alt",
			"super+alt",
			"ctrl+shift",
			"super+shift",
		] {
			assert_eq!(target("2", held), None, "{held}");
		}
	}
}

#[test]
fn desktop_input_mac_tab_cycle_leaves_the_app_switcher_and_panes_free() {
	let shortcuts = Shortcuts::for_platform("", true);
	for (key, expected) in [
		("{", ShortcutAction::PreviousTab),
		("}", ShortcutAction::NextTab),
	] {
		assert_eq!(action(&shortcuts, &chr(key), "super+shift"), Some(expected));
		assert_eq!(action(&shortcuts, &chr(key), "super"), None);
		assert_eq!(action(&shortcuts, &chr(key), "ctrl+shift"), None);
	}
	for chord in ["super", "super+shift", "ctrl", "ctrl+shift"] {
		assert_eq!(action(&shortcuts, &tab(), chord), None);
	}
	for key in ["[", "]"] {
		assert_eq!(action(&shortcuts, &chr(key), "super"), None);
		assert!(shortcuts.panes.command(&chr(key), mods("super")).is_some());
	}
}

#[test]
fn settings_binding_can_be_recorded_and_detected_as_a_conflict() {
	let mut shortcuts = Shortcuts::for_platform("", true);
	let comma = Shortcut::from_event(&chr(","), mods("super")).unwrap();
	assert_eq!(comma.binding(), "super+,");
	assert_eq!(comma.display(true), "⌘,");
	assert_eq!(shortcuts.conflict(ShortcutAction::Settings, &comma), None);
	assert_eq!(
		shortcuts.conflict(ShortcutAction::Paste, &comma),
		Some(ShortcutAction::Settings)
	);
	let replacement = Shortcut::from_event(&chr("S"), mods("super+shift")).unwrap();
	shortcuts.set(ShortcutAction::Settings, replacement.clone());
	assert_eq!(shortcuts.conflict(ShortcutAction::Paste, &comma), None);
	assert_eq!(shortcuts.get(ShortcutAction::Settings), &replacement);
	assert_eq!(
		shortcuts.conflict(ShortcutAction::NewTab, &replacement),
		Some(ShortcutAction::Settings)
	);
}

#[test]
fn settings_and_tab_defaults_survive_config_serialization() {
	for mac in [true, false] {
		let shortcuts = Shortcuts::for_platform("", mac);
		let values = [
			ShortcutAction::Settings,
			ShortcutAction::NextTab,
			ShortcutAction::PreviousTab,
		]
		.map(|action| {
			(
				action.config_key(),
				crate::config::quote_config_string(&shortcuts.get(action).binding()),
			)
		});
		let text = crate::config::updated("unknown = 1\n", &values);
		let elsewhere = Shortcuts::for_platform(&text, !mac);
		assert_eq!(elsewhere.settings, shortcuts.settings);
		assert_eq!(elsewhere.next_tab, shortcuts.next_tab);
		assert_eq!(elsewhere.previous_tab, shortcuts.previous_tab);
	}
}

#[test]
fn desktop_input_switching_windows_clears_modifiers_released_elsewhere() {
	use winit::{event::WindowEvent, keyboard::ModifiersState as State};
	let mut held = Modifiers::default();
	for (state, expected) in [
		(State::ALT, "alt"),
		(State::SUPER, "super"),
		(State::CONTROL | State::SHIFT, "ctrl+shift"),
		(State::all(), "ctrl+alt+shift+super"),
	] {
		held.update(&WindowEvent::ModifiersChanged(state.into()));
		assert_eq!(held, mods(expected));
		held.update(&WindowEvent::RedrawRequested);
		assert_eq!(held, mods(expected));
		held.update(&WindowEvent::Focused(false));
		assert_eq!(held, Modifiers::default());
		held.update(&WindowEvent::Focused(true));
		assert!(
			!Shortcuts::for_platform("", true)
				.paste
				.matches(&chr("v"), held)
		);
	}
}

#[test]
fn modifier_reports_replace_previous_state_and_survive_focus_gain() {
	use winit::{event::WindowEvent, keyboard::ModifiersState as State};
	let mut terminal = mods("ctrl+alt");
	let mut settings = Modifiers::default();
	settings.update(&WindowEvent::ModifiersChanged(State::SUPER.into()));
	settings.update(&WindowEvent::Focused(true));
	assert_eq!(settings, mods("super"));
	terminal.update(&WindowEvent::Focused(false));
	assert_eq!(terminal, Modifiers::default());
	assert!(
		Shortcuts::for_platform("", true)
			.settings
			.matches(&chr(","), settings)
	);
	settings.update(&WindowEvent::ModifiersChanged(State::SHIFT.into()));
	assert_eq!(settings, mods("shift"));
	settings.update(&WindowEvent::ModifiersChanged(State::empty().into()));
	assert_eq!(settings, Modifiers::default());
}

#[test]
fn a_chord_bound_in_the_config_is_taken_from_the_action_it_is_a_default_of() {
	// Every new default a config written before it could already use.
	for (mac, chord, loses) in [
		(false, "ctrl+,", ShortcutAction::Settings),
		(true, "super+,", ShortcutAction::Settings),
		(true, "super+shift+p", ShortcutAction::CommandPalette),
		(true, "super+shift+t", ShortcutAction::CycleTheme),
		(true, "super+shift+space", ShortcutAction::QuickSelect),
		(true, "super+shift+}", ShortcutAction::NextTab),
		(true, "super+shift+{", ShortcutAction::PreviousTab),
	] {
		let bound = Shortcut::parse(chord).unwrap();
		for keeps in ShortcutAction::ALL {
			if keeps == loses {
				continue;
			}
			let text = format!("{} = \"{chord}\"", keeps.config_key());
			let shortcuts = Shortcuts::for_platform(&text, mac);
			assert_eq!(shortcuts.get(keeps), &bound, "{keeps:?}");
			assert_ne!(shortcuts.get(loses), &bound, "{keeps:?} over {loses:?}");
			assert_eq!(shortcuts.conflict(keeps, &bound), None, "{keeps:?}");
		}
	}
}

#[test]
fn an_action_without_a_chord_answers_no_key_and_says_so() {
	let shortcuts = Shortcuts::for_platform("shortcut_search = \"ctrl+,\"", false);
	assert!(shortcuts.search.matches(&chr(","), mods("ctrl")));
	for held in ["", "ctrl", "super", "ctrl+shift"] {
		for key in [
			chr(","),
			chr(""),
			tab(),
			Key::Unidentified(winit::keyboard::NativeKey::Unidentified),
		] {
			assert!(
				!shortcuts.settings.matches(&key, mods(held)),
				"{held} {key:?}"
			);
		}
	}
	for mac in [true, false] {
		assert_eq!(shortcuts.settings.display(mac), "Not set");
		let hints = crate::ui::overlays::shortcut_hints(&shortcuts, mac);
		assert_eq!(hints("Settings"), None);
		assert_eq!(hints("New tab"), Some(shortcuts.new_tab.display(mac)));
	}
}

#[test]
fn an_action_without_a_chord_survives_a_save_and_gets_its_default_back() {
	let text = "shortcut_search = \"ctrl+,\"\n";
	let shortcuts = Shortcuts::for_platform(text, false);
	let saved = ShortcutAction::ALL.map(|action| {
		let binding = shortcuts.get(action).binding();
		(
			action.config_key(),
			crate::config::quote_config_string(&binding),
		)
	});
	let text = crate::config::updated(text, &saved);
	let bindings = |text: &str| {
		let shortcuts = Shortcuts::for_platform(text, false);
		ShortcutAction::ALL.map(|action| shortcuts.get(action).clone())
	};
	let before = ShortcutAction::ALL.map(|action| shortcuts.get(action).clone());
	assert_eq!(bindings(&text), before);
	// Moving search away frees the chord for Settings again.
	let search = [("shortcut_search", "\"ctrl+shift+f\"".to_owned())];
	let freed = crate::config::updated(&text, &search);
	assert_eq!(bindings(&freed), bindings(""));
}

#[test]
fn two_actions_bound_to_one_chord_on_purpose_both_keep_it() {
	let text = "shortcut_settings = \"alt+s\"\nshortcut_search = \"alt+s\"";
	for mac in [true, false] {
		let shortcuts = Shortcuts::for_platform(text, mac);
		assert_eq!(shortcuts.settings, shortcuts.search);
		assert!(shortcuts.settings.matches(&chr("s"), mods("alt")));
	}
}
