//! Hiding the pointer while the user types, as XTSMPOINTER's mode says:
//! never (0), when no program tracks the mouse (1), or always, shown again
//! on leaving the window (2) or not (3). Moving the pointer shows it.
use super::pointer_hiding::{PointerHiding, is_modifier};
use winit::keyboard::{Key, NamedKey, SmolStr};

fn letter() -> Key {
	Key::Character(SmolStr::new("a"))
}

#[test]
fn mode_0_never_hides() {
	let mut pointer = PointerHiding::default();
	assert_eq!(pointer.typed(0, false, &letter()), None);
	assert_eq!(pointer.typed(0, true, &letter()), None);
	assert_eq!(pointer.moved(), None);
}

#[test]
fn mode_1_hides_only_without_mouse_tracking() {
	let mut pointer = PointerHiding::default();
	assert_eq!(pointer.typed(1, true, &letter()), None);
	assert_eq!(pointer.typed(1, false, &letter()), Some(false));
}

#[test]
fn modes_2_and_3_hide_even_while_the_mouse_is_tracked() {
	for mode in [2, 3] {
		let mut pointer = PointerHiding::default();
		assert_eq!(pointer.typed(mode, true, &letter()), Some(false), "{mode}");
	}
}

#[test]
fn modes_past_3_hide_as_3_does() {
	// The terminal only stores 0 to 3; anything else is treated as the
	// strongest mode rather than trusted.
	let mut pointer = PointerHiding::default();
	assert_eq!(pointer.typed(9, true, &letter()), Some(false));
	assert_eq!(pointer.left(9), None);
}

#[test]
fn hiding_twice_asks_the_window_once() {
	let mut pointer = PointerHiding::default();
	assert_eq!(pointer.typed(1, false, &letter()), Some(false));
	assert_eq!(pointer.typed(1, false, &letter()), None);
}

#[test]
fn moving_shows_a_hidden_pointer_once() {
	let mut pointer = PointerHiding::default();
	pointer.typed(1, false, &letter());
	assert_eq!(pointer.moved(), Some(true));
	assert_eq!(pointer.moved(), None);
	assert_eq!(pointer.typed(1, false, &letter()), Some(false));
}

#[test]
fn a_shown_pointer_needs_no_change_on_moving() {
	assert_eq!(PointerHiding::default().moved(), None);
}

#[test]
fn modifiers_alone_do_not_hide() {
	// Holding Shift or Control to click is not typing.
	let mut pointer = PointerHiding::default();
	for named in [
		NamedKey::Shift,
		NamedKey::Control,
		NamedKey::Alt,
		NamedKey::Super,
	] {
		assert_eq!(
			pointer.typed(2, false, &Key::Named(named)),
			None,
			"{named:?}"
		);
	}
	assert_eq!(
		pointer.typed(2, false, &Key::Named(NamedKey::Enter)),
		Some(false)
	);
}

#[test]
fn modifier_keys_are_told_from_others() {
	assert!(is_modifier(&Key::Named(NamedKey::Shift)));
	assert!(is_modifier(&Key::Named(NamedKey::CapsLock)));
	assert!(!is_modifier(&Key::Named(NamedKey::ArrowUp)));
	assert!(!is_modifier(&Key::Named(NamedKey::Escape)));
	assert!(!is_modifier(&letter()));
}

#[test]
fn leaving_the_window_shows_the_pointer_in_modes_up_to_2() {
	for mode in [1, 2] {
		let mut pointer = PointerHiding::default();
		pointer.typed(mode, false, &letter());
		assert_eq!(pointer.left(mode), Some(true), "{mode}");
		assert_eq!(pointer.moved(), None, "{mode}");
	}
}

#[test]
fn leaving_the_window_keeps_it_hidden_in_mode_3() {
	let mut pointer = PointerHiding::default();
	pointer.typed(3, false, &letter());
	assert_eq!(pointer.left(3), None);
	assert_eq!(pointer.moved(), Some(true));
}

#[test]
fn leaving_with_the_pointer_shown_changes_nothing() {
	assert_eq!(PointerHiding::default().left(1), None);
}
