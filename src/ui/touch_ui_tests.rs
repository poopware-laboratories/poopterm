//! When the phone UI is on: the `touch_ui` setting, the output's size,
//! and which devices have been used.
use super::*;

const NOTHING: Seen = Seen {
	touch: false,
	pointer: false,
};
const FINGER: Seen = Seen {
	touch: true,
	pointer: false,
};
const BOTH: Seen = Seen {
	touch: true,
	pointer: true,
};

#[test]
fn the_setting_reads_its_three_names_ignoring_case_and_spaces() {
	assert_eq!(TouchUi::named("auto"), Some(TouchUi::Auto));
	assert_eq!(TouchUi::named(" ON "), Some(TouchUi::On));
	assert_eq!(TouchUi::named("Off"), Some(TouchUi::Off));
	for unknown in ["", "yes", "true", "phone", "o n"] {
		assert_eq!(TouchUi::named(unknown), None, "{unknown:?}");
	}
	assert_eq!(TouchUi::default(), TouchUi::Auto);
}

#[test]
fn on_and_off_hold_whatever_a_desktop_system_sees() {
	for phone_os in [false] {
		for narrow in [false, true] {
			for seen in [NOTHING, FINGER, BOTH] {
				let device = Device {
					phone_os,
					narrow,
					seen,
				};
				assert!(active(TouchUi::On, device), "{device:?}");
				assert!(!active(TouchUi::Off, device), "{device:?}");
			}
		}
	}
}

#[test]
fn a_phone_system_always_has_it_as_ios_always_did() {
	let device = Device {
		phone_os: true,
		narrow: false,
		seen: BOTH,
	};
	for setting in [TouchUi::Auto, TouchUi::On, TouchUi::Off] {
		assert!(
			active(setting, device),
			"{setting:?}: its only keyboard is on screen"
		);
	}
}

#[test]
fn auto_is_on_for_a_narrow_output_even_before_a_touch() {
	let device = Device {
		phone_os: false,
		narrow: true,
		seen: NOTHING,
	};
	assert!(active(TouchUi::Auto, device));
}

#[test]
fn auto_turns_on_at_the_first_touch_while_no_pointer_has_moved() {
	let mut device = Device {
		phone_os: false,
		narrow: false,
		seen: NOTHING,
	};
	assert!(!active(TouchUi::Auto, device), "a desktop until touched");
	device.seen = FINGER;
	assert!(active(TouchUi::Auto, device), "a tablet: touch, no mouse");
	device.seen = BOTH;
	assert!(
		!active(TouchUi::Auto, device),
		"a laptop's touch screen keeps the desktop UI once the mouse moved"
	);
	device.seen = Seen {
		touch: false,
		pointer: true,
	};
	assert!(!active(TouchUi::Auto, device));
}

#[test]
fn an_output_is_narrow_when_its_short_side_is_under_600_logical_pixels() {
	// A PinePhone (720×1440 at 2) and a Librem 5 (720×1440 at 2).
	assert!(narrow((720, 1440), 2.0));
	assert!(narrow((1440, 720), 2.0), "a phone on its side");
	// A OnePlus 6 at 2.5 and 3.
	assert!(narrow((1080, 2280), 2.5));
	assert!(narrow((1080, 2280), 3.0));
	// Exactly 600 is a small tablet, not a phone.
	assert!(!narrow((1200, 1920), 2.0));
	assert!(narrow((1198, 1920), 2.0));
	// Desktops and a 10-inch tablet.
	assert!(!narrow((1920, 1080), 1.0));
	assert!(!narrow((2560, 1600), 2.0));
	assert!(!narrow((1280, 800), 1.0), "a Xoom-sized tablet at 1");
}

#[test]
fn an_output_of_unknown_size_or_scale_is_not_narrow() {
	assert!(!narrow((0, 0), 1.0), "an output reporting no mode yet");
	assert!(!narrow((0, 1440), 2.0));
	for factor in [0.0, -1.0, f64::NAN, f64::INFINITY] {
		assert!(!narrow((720, 1440), factor), "{factor}");
	}
}

#[test]
fn several_outputs_are_narrow_only_when_all_of_them_are() {
	assert!(all_narrow([((720, 1440), 2.0)]));
	assert!(
		!all_narrow([((720, 1440), 2.0), ((1920, 1080), 1.0)]),
		"a phone docked to a monitor"
	);
	assert!(all_narrow([((720, 1440), 2.0), ((1080, 2280), 3.0)]));
	assert!(!all_narrow([]), "no output known yet");
}

fn phone(setting: TouchUi, device: Device) -> Phone {
	Phone {
		setting,
		device,
		asked: false,
	}
}

const DESKTOP: Device = Device {
	phone_os: false,
	narrow: false,
	seen: NOTHING,
};
const LINUX_PHONE: Device = Device {
	phone_os: false,
	narrow: true,
	seen: NOTHING,
};
const IOS: Device = Device {
	phone_os: true,
	narrow: true,
	seen: NOTHING,
};
/// The bottom and home indicator insets with no keyboard, and with one.
const AWAY: (usize, usize) = (102, 102);
const UP: (usize, usize) = (1000, 102);

#[test]
fn the_keyboard_is_known_by_its_inset_on_a_phone_system_and_by_asking_elsewhere() {
	let mut ios = phone(TouchUi::Auto, IOS);
	assert!(ios.bar_shown(UP), "the inset says it is up, asked or not");
	assert!(!ios.bar_shown(AWAY));
	ios.asked = true;
	assert!(!ios.bar_shown(AWAY), "asking does not raise it on iOS");
	let mut linux = phone(TouchUi::Auto, LINUX_PHONE);
	assert!(!linux.bar_shown((0, 0)));
	linux.asked = true;
	assert!(linux.bar_shown((0, 0)), "Wayland: up once asked for");
	let mut desktop = phone(TouchUi::Auto, DESKTOP);
	desktop.asked = true;
	assert!(!desktop.bar_shown((0, 0)), "no bar without the touch UI");
}

#[test]
fn the_window_allows_the_input_method_only_in_the_touch_ui_while_asked() {
	let mut linux = phone(TouchUi::Auto, LINUX_PHONE);
	assert!(!linux.ime());
	linux.asked = true;
	assert!(linux.ime());
	let mut desktop = phone(TouchUi::Off, LINUX_PHONE);
	desktop.asked = true;
	assert!(!desktop.ime(), "a desktop's input method is left as it was");
}

#[test]
fn a_tap_on_the_grid_asks_for_the_keyboard_in_the_touch_ui_only() {
	let mut linux = phone(TouchUi::Auto, LINUX_PHONE);
	assert!(!linux.tapped_grid(), "first ask: nothing to raise again");
	assert!(linux.asked);
	assert!(
		linux.tapped_grid(),
		"asked already: the keyboard may have been swiped away, raise it again"
	);
	let mut desktop = phone(TouchUi::Auto, DESKTOP.with(FINGER).with_pointer());
	assert!(!desktop.tapped_grid());
	assert!(
		!desktop.asked,
		"a laptop's touch screen keeps its keyboard away"
	);
}

impl Device {
	fn with(self, seen: Seen) -> Self {
		Self { seen, ..self }
	}

	fn with_pointer(mut self) -> Self {
		self.seen.pointer = true;
		self
	}
}

#[test]
fn nothing_changes_when_nothing_did() {
	for device in [DESKTOP, LINUX_PHONE, IOS] {
		let same = phone(TouchUi::Auto, device);
		assert_eq!(effects(same, same, UP), Effects::default(), "{device:?}");
	}
}

#[test]
fn asking_for_the_keyboard_on_a_wayland_phone_allows_the_input_method_and_makes_room() {
	let before = phone(TouchUi::Auto, LINUX_PHONE);
	let mut after = before;
	after.asked = true;
	assert_eq!(
		effects(before, after, (0, 0)),
		Effects {
			ime: Some(true),
			relayout: true,
			free_size: false,
		}
	);
	assert_eq!(
		effects(after, before, (0, 0)),
		Effects {
			ime: Some(false),
			relayout: true,
			free_size: false,
		},
		"hiding it takes the bar away again"
	);
}

#[test]
fn asking_on_ios_sets_the_input_method_and_leaves_the_layout_to_the_inset() {
	let before = phone(TouchUi::Auto, IOS);
	let mut after = before;
	after.asked = true;
	let change = effects(before, after, AWAY);
	assert_eq!(change.ime, Some(true));
	assert!(
		!change.relayout,
		"the keyboard's inset relays it out when it moves"
	);
}

#[test]
fn the_first_touch_on_a_tablet_turns_the_touch_ui_on_and_frees_the_window_size() {
	let before = phone(TouchUi::Auto, DESKTOP);
	let mut after = before;
	after.device.seen = FINGER;
	assert_eq!(
		effects(before, after, (0, 0)),
		Effects {
			ime: None,
			relayout: true,
			free_size: true,
		},
		"nothing asked yet: no input method, but the size is free"
	);
	let mut moved = after;
	moved.device.seen = BOTH;
	assert_eq!(
		effects(after, moved, (0, 0)),
		Effects {
			ime: None,
			relayout: true,
			free_size: false,
		},
		"a mouse turns it off again; the window keeps its free size"
	);
}

#[test]
fn turning_the_touch_ui_off_while_asked_lets_the_input_method_go() {
	let mut before = phone(TouchUi::Auto, DESKTOP.with(FINGER));
	before.asked = true;
	let mut after = before;
	after.device.seen.pointer = true;
	let change = effects(before, after, (0, 0));
	assert_eq!(change.ime, Some(false));
	assert!(change.relayout, "the bar goes");
}

#[test]
fn a_desktop_window_keeps_its_minimum_size_and_a_phone_has_none() {
	assert_eq!(min_window_size(false), Some((480.0, 240.0)));
	assert_eq!(
		min_window_size(true),
		None,
		"a phone is 360 wide; Phosh would scale a larger minimum down"
	);
}

/// Every state the touch UI can be in.
fn every_phone() -> Vec<Phone> {
	let mut all = Vec::new();
	for setting in [TouchUi::Auto, TouchUi::On, TouchUi::Off] {
		for phone_os in [false, true] {
			for narrow in [false, true] {
				for (touch, pointer) in [(false, false), (true, false), (false, true), (true, true)] {
					for asked in [false, true] {
						let seen = Seen { touch, pointer };
						let device = Device {
							phone_os,
							narrow,
							seen,
						};
						all.push(Phone {
							setting,
							device,
							asked,
						});
					}
				}
			}
		}
	}
	all
}

const INSETS: [(usize, usize); 4] = [(0, 0), AWAY, UP, (40, 0)];

#[test]
fn the_input_method_is_never_allowed_outside_the_touch_ui() {
	for phone in every_phone() {
		if phone.ime() {
			assert!(phone.active(), "{phone:?}");
			assert!(phone.asked, "{phone:?}");
		}
	}
}

#[test]
fn on_a_desktop_system_the_bar_shows_exactly_while_the_input_method_is_allowed() {
	for phone in every_phone().into_iter().filter(|p| !p.device.phone_os) {
		for insets in INSETS {
			assert_eq!(
				phone.bar_shown(insets),
				phone.ime(),
				"{phone:?} at {insets:?}: Wayland reports no keyboard inset"
			);
		}
	}
}

#[test]
fn on_a_phone_system_the_bar_follows_the_keyboards_inset_alone() {
	for phone in every_phone().into_iter().filter(|p| p.device.phone_os) {
		for (bottom, home) in INSETS {
			assert_eq!(phone.bar_shown((bottom, home)), bottom > home, "{phone:?}");
		}
	}
}

#[test]
fn effects_set_the_input_method_exactly_when_it_changes() {
	let all = every_phone();
	for &before in &all {
		for &after in &all {
			let change = effects(before, after, (0, 0));
			match change.ime {
				Some(allowed) => {
					assert_ne!(before.ime(), after.ime(), "{before:?} → {after:?}");
					assert_eq!(allowed, after.ime());
				}
				None => assert_eq!(before.ime(), after.ime(), "{before:?} → {after:?}"),
			}
		}
	}
}

#[test]
fn the_window_is_freed_only_as_the_touch_ui_comes_on_and_then_relaid_out() {
	let all = every_phone();
	for &before in &all {
		for &after in &all {
			let change = effects(before, after, AWAY);
			assert_eq!(
				change.free_size,
				!before.active() && after.active(),
				"{before:?} → {after:?}"
			);
			if change.free_size {
				assert!(change.relayout, "the new size needs a new layout");
			}
		}
	}
}

#[test]
fn a_change_relays_out_both_ways_or_neither() {
	let all = every_phone();
	for &before in &all {
		for &after in &all {
			for insets in INSETS {
				assert_eq!(
					effects(before, after, insets).relayout,
					effects(after, before, insets).relayout,
					"{before:?} ⇄ {after:?} at {insets:?}"
				);
			}
		}
	}
}

#[test]
fn no_change_has_no_effect_in_any_state() {
	for phone in every_phone() {
		for insets in INSETS {
			assert_eq!(
				effects(phone, phone, insets),
				Effects::default(),
				"{phone:?}"
			);
		}
	}
}

/// Applies `change` to `phone` and returns the effects.
fn step(phone: &mut Phone, change: impl FnOnce(&mut Phone)) -> Effects {
	let before = *phone;
	change(phone);
	effects(before, *phone, (0, 0))
}

#[test]
fn a_pinephone_session_from_launch_to_settings_and_back() {
	let mut phone = Phone {
		setting: TouchUi::Auto,
		device: LINUX_PHONE,
		asked: false,
	};
	// Launch: the keyboard comes up, ready to type.
	let launch = step(&mut phone, |p| p.asked = p.active());
	assert_eq!(launch.ime, Some(true));
	assert!(launch.relayout, "room for the bar");
	assert!(!launch.free_size, "it never had a minimum size");
	// The user hides it with the bar's key.
	let hide = step(&mut phone, |p| p.asked = false);
	assert_eq!((hide.ime, hide.relayout), (Some(false), true));
	// A tap on the terminal brings it back, not "again".
	let mut again = true;
	let tap = step(&mut phone, |p| again = p.tapped_grid());
	assert!(!again);
	assert_eq!(tap.ime, Some(true));
	// Settings take it, and closing them gives it back.
	let open = step(&mut phone, |p| p.asked = false);
	assert_eq!(open.ime, Some(false));
	let close = step(&mut phone, |p| p.asked = p.active());
	assert_eq!(close.ime, Some(true));
	// Touching and tapping again change nothing but raising it again.
	assert_eq!(
		step(&mut phone, |p| p.device.seen.touch = true),
		Effects::default()
	);
	let tap = step(&mut phone, |p| again = p.tapped_grid());
	assert!(again, "swiped away by the compositor, raised again");
	assert_eq!(tap, Effects::default());
}

#[test]
fn a_laptop_with_a_touch_screen_keeps_its_desktop_ui_once_the_mouse_moved() {
	let mut phone = Phone {
		setting: TouchUi::Auto,
		device: DESKTOP,
		asked: false,
	};
	// Launch on a desktop: nothing to ask for.
	assert_eq!(
		step(&mut phone, |p| p.asked = p.active()),
		Effects::default()
	);
	assert!(!phone.asked);
	// The mouse moves first, then a finger touches: still the desktop.
	assert_eq!(
		step(&mut phone, |p| p.device.seen.pointer = true),
		Effects::default()
	);
	assert_eq!(
		step(&mut phone, |p| p.device.seen.touch = true),
		Effects::default()
	);
	assert!(!phone.tapped_grid());
	assert!(!phone.active() && !phone.asked);
}

#[test]
fn the_setting_changed_in_the_config_applies_at_once() {
	let mut phone = Phone {
		setting: TouchUi::Auto,
		device: DESKTOP,
		asked: false,
	};
	let on = step(&mut phone, |p| p.setting = TouchUi::On);
	assert!(on.relayout && on.free_size);
	assert_eq!(on.ime, None, "the keyboard waits for a tap");
	phone.tapped_grid();
	let off = step(&mut phone, |p| p.setting = TouchUi::Off);
	assert_eq!(off.ime, Some(false), "turning it off lets the keyboard go");
	assert!(off.relayout && !off.free_size);
}

#[test]
fn ios_keeps_its_keyboard_whatever_the_config_says() {
	let mut phone = Phone {
		setting: TouchUi::Auto,
		device: IOS,
		asked: true,
	};
	for setting in [TouchUi::Off, TouchUi::On, TouchUi::Auto] {
		assert_eq!(
			step(&mut phone, |p| p.setting = setting),
			Effects::default()
		);
		assert!(phone.ime(), "{setting:?}");
	}
}

#[test]
fn real_phones_and_tablets_are_told_apart_at_their_usual_scales() {
	// (name, mode, scale, narrow)
	let devices = [
		("PinePhone", (720, 1440), 2.0, true),
		("PinePhone Pro", (720, 1440), 2.0, true),
		("Librem 5", (720, 1440), 2.0, true),
		("Librem 5 at 1.75", (720, 1440), 1.75, true),
		("OnePlus 6", (1080, 2280), 2.5, true),
		("Pixel 3a", (1080, 2220), 2.75, true),
		("Fairphone 5", (1224, 2700), 3.0, true),
		("PineTab2", (800, 1280), 1.0, false),
		("PineTab2 at 1.5", (800, 1280), 1.5, true),
		("Motorola Xoom", (1280, 800), 1.0, false),
		("Lenovo Tab M10", (1200, 1920), 1.5, false),
		("Pinebook Pro", (1920, 1080), 1.0, false),
		("A 4K monitor at 2", (3840, 2160), 2.0, false),
	];
	for (name, mode, scale, expected) in devices {
		assert_eq!(narrow(mode, scale), expected, "{name}");
	}
}

#[test]
fn a_huge_scale_makes_any_output_narrow_and_a_tiny_one_none() {
	assert!(narrow((3840, 2160), 4.0), "540 logical pixels");
	assert!(!narrow((720, 1440), 0.5), "1440 logical pixels");
	assert!(
		narrow((1, 1), 1.0),
		"a 1-pixel output is narrow, not unknown"
	);
	assert!(!narrow((u32::MAX, u32::MAX), 1.0));
}
