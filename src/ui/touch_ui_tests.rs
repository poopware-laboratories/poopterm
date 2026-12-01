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
