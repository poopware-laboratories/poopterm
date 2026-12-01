use super::*;

#[test]
fn a_return_from_the_keyboard_is_a_carriage_return() {
	assert_eq!(commit_bytes("\n"), b"\r");
}

#[test]
fn plain_text_is_unchanged_including_non_ascii() {
	assert_eq!(commit_bytes("hello"), b"hello");
	assert_eq!(commit_bytes("é漢😀"), "é漢😀".as_bytes());
	assert_eq!(commit_bytes(""), b"");
}

#[test]
fn text_with_line_breaks_keeps_each_one_as_a_single_carriage_return() {
	assert_eq!(commit_bytes("a\nb\n"), b"a\rb\r");
	assert_eq!(commit_bytes("a\r\nb"), b"a\rb", "a CR LF pair is one break");
	assert_eq!(commit_bytes("\n\n"), b"\r\r", "empty lines stay");
	assert_eq!(commit_bytes("a\rb"), b"a\rb", "a lone CR is already right");
}

#[test]
fn a_carriage_return_before_a_line_feed_only_collapses_with_that_one() {
	assert_eq!(commit_bytes("\r\r\n"), b"\r\r");
	assert_eq!(commit_bytes("\r\n\n"), b"\r\r");
}

fn character(text: &str) -> Key {
	Key::Character(text.into())
}

#[test]
fn the_return_character_the_on_screen_keyboard_reports_is_the_enter_key() {
	for text in ["\n", "\r", "\r\n"] {
		assert_eq!(
			soft_key(character(text)),
			Key::Named(NamedKey::Enter),
			"{text:?}"
		);
	}
}

#[test]
fn other_keys_are_left_alone() {
	for key in [
		character("a"),
		character(" "),
		character("\t"),
		character("\n\n"),
		character("é"),
		Key::Named(NamedKey::Enter),
		Key::Named(NamedKey::Backspace),
	] {
		assert_eq!(soft_key(key.clone()), key);
	}
}

#[test]
fn the_enter_key_encodes_as_a_carriage_return_like_a_hardware_return() {
	use crate::input::keys::encode_key;
	let none = crate::input::keys::Modifiers::default();
	let modes = crate::input::keys::KeyModes::default();
	let typed = encode_key(&soft_key(character("\n")), none, modes);
	assert_eq!(typed, Some(b"\r".to_vec()));
	let plain = encode_key(&character("\n"), none, modes);
	assert_ne!(plain, typed, "left as a character it was not that");
}

fn keys(text: &str) -> Vec<Key> {
	match route(text, true) {
		Commit::Keys(keys) => keys,
		other => panic!("{text:?} went as {other:?}"),
	}
}

#[test]
fn committed_text_goes_to_the_terminal_as_bytes_when_nothing_else_wants_it() {
	assert_eq!(route("ls -l\n", false), Commit::Bytes(b"ls -l\r".to_vec()));
	assert_eq!(route("", false), Commit::Bytes(Vec::new()));
}

#[test]
fn committed_text_is_typed_key_by_key_for_an_overlay_or_a_held_ctrl() {
	// Squeekboard and Maliit commit each letter as text (Wayland's
	// text-input), so the palette, search and the key bar's Ctrl see them
	// as keys.
	assert_eq!(keys("c"), vec![character("c")]);
	assert_eq!(keys("ab"), vec![character("a"), character("b")]);
	assert_eq!(
		keys("é漢😀"),
		vec![character("é"), character("漢"), character("😀")]
	);
	assert_eq!(keys(""), Vec::<Key>::new());
}

#[test]
fn line_breaks_typed_key_by_key_are_one_enter_each() {
	let enter = Key::Named(NamedKey::Enter);
	assert_eq!(keys("\n"), vec![enter.clone()]);
	assert_eq!(
		keys("a\r\nb"),
		vec![character("a"), enter.clone(), character("b")]
	);
	assert_eq!(keys("\r\r\n"), vec![enter.clone(), enter.clone()]);
	assert_eq!(keys("\n\n"), vec![enter.clone(), enter]);
}

#[test]
fn a_long_commit_typed_key_by_key_stops_at_the_bound() {
	let long = "x".repeat(MAX_KEYS + 10);
	assert_eq!(keys(&long).len(), MAX_KEYS);
	assert_eq!(keys(&"y".repeat(MAX_KEYS)).len(), MAX_KEYS);
	assert_eq!(
		route(&long, false),
		Commit::Bytes(long.clone().into_bytes()),
		"the terminal takes all of it, as it takes a paste"
	);
}

#[test]
fn typed_key_by_key_a_commit_says_what_its_bytes_say() {
	// The palette or search sees the same text the terminal would have.
	for text in ["ls", "a\nb", "a\r\nb", "é\n漢\r\n😀", "\r", "x\r\n\r\ny"] {
		let typed: String = keys(text)
			.iter()
			.map(|key| match key {
				Key::Character(ch) => ch.to_string(),
				Key::Named(NamedKey::Enter) => "\r".into(),
				other => panic!("{other:?}"),
			})
			.collect();
		assert_eq!(typed.into_bytes(), commit_bytes(text), "{text:?}");
	}
}

#[test]
fn each_key_typed_from_a_commit_is_one_character_and_never_a_line_break() {
	for text in ["abc", "\n\n", "é漢😀\r\n", "tab\tchar"] {
		for key in keys(text) {
			if let Key::Character(ch) = &key {
				assert_eq!(ch.chars().count(), 1, "{ch:?} from {text:?}");
				assert!(!matches!(ch.as_str(), "\n" | "\r"), "{text:?}");
			}
		}
	}
}

#[test]
fn a_tab_or_escape_committed_stays_a_character_for_the_overlay_to_ignore() {
	assert_eq!(keys("\t"), vec![character("\t")]);
	assert_eq!(keys("\u{1b}"), vec![character("\u{1b}")]);
}
