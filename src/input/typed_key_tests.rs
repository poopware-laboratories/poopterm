//! A typed key, as the app hands it to the kitty keyboard encoder.
use super::keys::Modifiers;
use super::kitty_key_codes::Place;
use super::kitty_keys::Kind;
use super::typed_key::Typed;
use winit::keyboard::{Key, NamedKey};

const CTRL: Modifiers = Modifiers {
	ctrl: true,
	shift: false,
	alt: false,
	super_key: false,
};

#[test]
fn a_keyboard_key_keeps_everything_the_window_said() {
	let typed = Typed::new(
		Key::Character("С".into()),
		Some(Key::Character("с".into())),
		Some('c'),
		Place::Standard,
		Some("С".into()),
	);
	assert!(!typed.repeat, "a press until the window says it repeats");
	let event = typed.kitty(CTRL, Kind::Release);
	assert_eq!(event.key, &Key::Character("С".into()));
	assert_eq!(event.unshifted, Some(&Key::Character("с".into())));
	assert_eq!(
		(event.base, event.place, event.mods),
		(Some('c'), Place::Standard, CTRL)
	);
	assert_eq!((event.kind, event.text), (Kind::Release, Some("С")));
}

#[test]
fn a_key_from_the_key_bar_or_an_input_method_has_no_layout() {
	let typed = Typed::plain(Key::Named(NamedKey::Enter));
	assert_eq!(typed.key, Key::Named(NamedKey::Enter));
	assert!(!typed.repeat);
	assert_eq!((typed.unshifted.clone(), typed.base), (None, None));
	assert_eq!((typed.place, typed.text.clone()), (Place::Standard, None));
	let event = typed.kitty(Modifiers::default(), Kind::Press);
	assert_eq!(
		(event.kind, event.text, event.base),
		(Kind::Press, None, None)
	);
}

#[test]
fn the_keypad_place_reaches_the_encoder() {
	let typed = Typed::new(Key::Character("5".into()), None, None, Place::Numpad, None);
	let event = typed.kitty(Modifiers::default(), Kind::Repeat);
	assert_eq!((event.place, event.kind), (Place::Numpad, Kind::Repeat));
	let bytes = super::kitty_keys::key_bytes(
		super::kitty_keys::ALL_KEYS | super::kitty_keys::EVENT_TYPES,
		&event,
		Default::default(),
	);
	assert_eq!(bytes.as_deref(), Some(&b"\x1b[57404;1:2u"[..]));
}
