//! The key bar: its layout, taps, and the Ctrl that holds for one key.
use super::*;

fn ctrl() -> Modifiers {
	Modifiers {
		ctrl: true,
		..Modifiers::default()
	}
}

#[test]
fn the_keys_share_the_width_left_to_right_inside_the_bar() {
	let rects = key_rects((100, 2000), 1206, 3);
	assert_eq!(rects.len(), KEYS.len());
	let order: Vec<BarKey> = rects.iter().map(|&(_, key)| key).collect();
	assert_eq!(order, KEYS.map(|(key, _)| key));
	for pair in rects.windows(2) {
		let ((x0, _, w0, _), _) = pair[0];
		let ((x1, _, _, _), _) = pair[1];
		assert_eq!(x1, x0 + w0 + 18, "a gap of 6 points between keys");
	}
	let ((x, y, w, h), _) = rects[0];
	assert_eq!((x, y, h), (100 + 18, 2000 + 18, (44 - 12) * 3));
	let ((last_x, _, last_w, _), _) = rects[KEYS.len() - 1];
	assert!(last_x + last_w <= 100 + 1206, "inside the bar");
	assert!(w > 100, "wide enough to tap: {w}");
}

#[test]
fn a_bar_too_narrow_for_its_gaps_has_keys_of_no_width_and_no_panic() {
	let rects = key_rects((0, 0), 10, 3);
	assert!(rects.iter().all(|&((_, _, w, _), _)| w == 0));
	assert_eq!(key_at((5, 20), &rects), None);
}

#[test]
fn a_tap_finds_the_key_under_it_and_none_between() {
	let rects = key_rects((0, 0), 1206, 3);
	for &((x, y, w, h), key) in &rects {
		assert_eq!(key_at((x + w / 2, y + h / 2), &rects), Some(key));
		assert_eq!(key_at((x, y), &rects), Some(key), "its corner");
	}
	let ((x, y, w, _), _) = rects[0];
	assert_eq!(key_at((x + w + 1, y + 5), &rects), None, "the gap after it");
	assert_eq!(key_at((x + 5, 0), &rects), None, "above the keys");
}

#[test]
fn the_hide_key_remains_a_tappable_target_at_iphone_16e_width() {
	let rects = key_rects((0, 0), 1170, 3);
	let (rect, key) = *rects.last().unwrap();
	assert_eq!(key, BarKey::Hide);
	assert!(rect.2 >= 96, "at least 32 points wide: {}", rect.2);
	assert_eq!(
		key_at((rect.0 + rect.2 / 2, rect.1 + rect.3 / 2), &rects),
		Some(key)
	);
}

#[test]
fn the_named_keys_send_what_a_keyboard_would() {
	let mut bar = KeyBar::default();
	let cases = [
		(BarKey::Esc, NamedKey::Escape),
		(BarKey::Tab, NamedKey::Tab),
		(BarKey::Left, NamedKey::ArrowLeft),
		(BarKey::Down, NamedKey::ArrowDown),
		(BarKey::Up, NamedKey::ArrowUp),
		(BarKey::Right, NamedKey::ArrowRight),
	];
	for (key, named) in cases {
		assert_eq!(
			bar.press(key),
			Press::Send(Key::Named(named), Modifiers::default())
		);
	}
}

#[test]
fn ctrl_holds_for_the_next_key_only() {
	let mut bar = KeyBar::default();
	assert_eq!(bar.press(BarKey::Ctrl), Press::Latched(true));
	assert!(bar.ctrl());
	let c = Key::Character("c".into());
	assert_eq!(bar.take(&c, Modifiers::default()), ctrl(), "ctrl+c");
	assert!(!bar.ctrl(), "spent");
	assert_eq!(bar.take(&c, Modifiers::default()), Modifiers::default());
}

#[test]
fn ctrl_pressed_twice_lets_go() {
	let mut bar = KeyBar::default();
	bar.press(BarKey::Ctrl);
	assert_eq!(bar.press(BarKey::Ctrl), Press::Latched(false));
	assert_eq!(
		bar.take(&Key::Character("c".into()), Modifiers::default()),
		Modifiers::default()
	);
}

#[test]
fn ctrl_then_an_arrow_sends_ctrl_with_it() {
	let mut bar = KeyBar::default();
	bar.press(BarKey::Ctrl);
	assert_eq!(
		bar.press(BarKey::Left),
		Press::Send(Key::Named(NamedKey::ArrowLeft), ctrl())
	);
	assert!(!bar.ctrl());
}

#[test]
fn ctrl_then_a_capital_is_ctrl_shift_so_ctrl_p_opens_the_palette() {
	let mut bar = KeyBar::default();
	bar.press(BarKey::Ctrl);
	let shifted = bar.take(&Key::Character("P".into()), Modifiers::default());
	assert_eq!(
		shifted,
		Modifiers {
			ctrl: true,
			shift: true,
			..Modifiers::default()
		}
	);
	let palette = crate::input::shortcuts::Shortcut::parse("ctrl+shift+p").unwrap();
	assert!(palette.matches(&Key::Character("P".into()), shifted));
	bar.press(BarKey::Ctrl);
	let lower = bar.take(&Key::Character("p".into()), Modifiers::default());
	assert!(!lower.shift, "a small letter is plain ctrl");
	for word in ["Pa", "É", "1"] {
		bar.press(BarKey::Ctrl);
		assert!(
			!bar
				.take(&Key::Character(word.into()), Modifiers::default())
				.shift,
			"{word}"
		);
	}
}

#[test]
fn modifiers_already_held_are_kept() {
	let mut bar = KeyBar::default();
	bar.press(BarKey::Ctrl);
	let alt = Modifiers {
		alt: true,
		..Modifiers::default()
	};
	let held = bar.take(&Key::Character("x".into()), alt);
	assert!(held.alt && held.ctrl);
}

#[test]
fn the_palette_key_opens_it_and_lets_ctrl_go() {
	let mut bar = KeyBar::default();
	bar.press(BarKey::Ctrl);
	assert_eq!(bar.press(BarKey::Palette), Press::Palette);
	assert!(!bar.ctrl());
}

#[test]
fn the_hide_key_has_an_explicit_keyboard_dismiss_action() {
	let mut bar = KeyBar::default();
	bar.press(BarKey::Ctrl);
	assert_eq!(bar.press(BarKey::Hide), Press::HideKeyboard);
	assert!(!bar.ctrl(), "hiding clears a pending modifier");
}

#[test]
fn the_bar_shows_only_in_the_touch_ui_with_the_keyboard_up() {
	let up = Keyboard::Inset {
		bottom: 1000,
		home: 102,
	};
	assert!(
		shown(true, up),
		"the keyboard covers more than the home indicator"
	);
	let away = Keyboard::Inset {
		bottom: 102,
		home: 102,
	};
	assert!(!shown(true, away), "only the home indicator: keyboard away");
	assert!(!shown(false, up), "a desktop has a keyboard of its own");
	assert!(!shown(true, Keyboard::Inset { bottom: 0, home: 0 }));
	assert!(shown(true, Keyboard::Asked(true)), "a Wayland phone");
	assert!(!shown(true, Keyboard::Asked(false)), "hidden with its key");
	assert!(!shown(false, Keyboard::Asked(true)));
}

#[test]
fn the_keyboard_is_known_by_its_inset_where_the_system_reports_one() {
	assert_eq!(
		Keyboard::of(true, (1000, 102), false),
		Keyboard::Inset {
			bottom: 1000,
			home: 102
		},
		"iOS: what was asked does not matter, the inset does"
	);
	assert_eq!(
		Keyboard::of(false, (0, 0), true),
		Keyboard::Asked(true),
		"Wayland fits the window above the keyboard and reports nothing"
	);
	assert!(!Keyboard::of(false, (1000, 102), false).up());
	assert!(Keyboard::of(true, (1000, 102), false).up());
}

#[test]
fn every_key_has_a_short_label() {
	for (_, label) in KEYS {
		assert!((1..=4).contains(&label.chars().count()), "{label}");
	}
}

#[test]
fn the_bar_adds_its_height_to_the_bottom_only_while_it_shows() {
	assert_eq!(bottom_with_bar(true, 1000, 3), 1000 + 44 * 3);
	assert_eq!(bottom_with_bar(false, 102, 3), 102, "keyboard away");
	assert_eq!(
		bottom_with_bar(true, 0, 2),
		88,
		"a Wayland phone: no inset of its own"
	);
	assert_eq!(bottom_with_bar(false, 0, 2), 0, "a desktop");
}

#[test]
fn the_strip_sits_right_above_the_keyboard_and_inside_the_sides() {
	// An iPhone on its side: 2622×1206, the keyboard 600 pixels tall.
	let rect = strip((2622, 1206), 600, (186, 186), 3);
	assert_eq!(rect, (186, 1206 - 600 - 132, 2622 - 372, 132));
	let portrait = strip((1206, 2622), 1000, (0, 0), 3);
	assert_eq!(
		portrait.1 + portrait.3,
		2622 - 1000,
		"its bottom is the keyboard's top"
	);
}

#[test]
fn a_strip_in_a_window_too_small_stays_inside_it() {
	let (x, y, w, h) = strip((100, 50), 400, (80, 80), 3);
	assert_eq!((x, y, w), (80, 0, 0));
	assert!(h <= 50);
}

#[test]
fn on_a_wayland_phone_the_bar_sits_on_the_window_bottom_above_the_keyboard() {
	// The compositor fits a PinePhone's window above squeekboard: 720
	// wide at 2, no inset of its own.
	let (width, height) = (720, 820);
	let bottom = bottom_with_bar(shown(true, Keyboard::Asked(true)), 0, 2);
	assert_eq!(bottom, 88, "the grid stops above the bar");
	let (x, y, w, h) = strip((width, height), 0, (0, 0), 2);
	assert_eq!((x, y, w, h), (0, height - 88, width, 88));
	let rects = key_rects((x, y), w, 2);
	for ((kx, ky, kw, kh), key) in &rects {
		assert!(*kx >= x && kx + kw <= x + w, "{key:?} inside the bar");
		assert!(*ky >= y && ky + kh <= y + h, "{key:?} inside the bar");
		assert!(*kw >= 60, "{key:?} is {kw} pixels: a finger's width at 2");
	}
}

#[test]
fn every_point_of_every_key_is_that_keys_and_the_gaps_are_nobodys() {
	let rects = key_rects((0, 1000), 720, 2);
	for &((x, y, w, h), key) in &rects {
		for point in [(x, y), (x + w - 1, y + h - 1), (x + w / 2, y + h / 2)] {
			assert_eq!(key_at(point, &rects), Some(key), "{point:?}");
		}
		assert_eq!(
			key_at((x + w, y + h / 2), &rects),
			None,
			"the gap after {key:?}"
		);
		assert_eq!(key_at((x, y + h), &rects), None, "below {key:?}");
	}
	assert_eq!(key_at((0, 1000), &rects), None, "the bar's own margin");
}

#[test]
fn a_bar_for_a_phone_on_its_side_keeps_its_height_and_widens_its_keys() {
	let portrait = key_rects((0, 0), 720, 2);
	let landscape = key_rects((0, 0), 1440, 2);
	for (((_, _, narrow, tall), a), ((_, _, wide, tall2), b)) in portrait.iter().zip(&landscape) {
		assert_eq!(a, b);
		assert_eq!(tall, tall2);
		assert!(wide > narrow);
	}
}

#[test]
fn the_keyboard_comes_from_its_inset_whatever_the_terminal_asked_on_a_phone_system() {
	for asked in [false, true] {
		for (bottom, home) in [(0, 0), (102, 102), (1000, 102), (50, 102)] {
			let keyboard = Keyboard::of(true, (bottom, home), asked);
			assert_eq!(
				keyboard.up(),
				bottom > home,
				"{bottom} over {home}, asked {asked}"
			);
		}
	}
}

#[test]
fn elsewhere_the_keyboard_is_up_exactly_while_asked_whatever_the_insets() {
	for asked in [false, true] {
		for insets in [(0, 0), (102, 102), (1000, 102)] {
			let keyboard = Keyboard::of(false, insets, asked);
			assert_eq!(keyboard, Keyboard::Asked(asked));
			assert_eq!(keyboard.up(), asked);
		}
	}
}

#[test]
fn the_bar_height_grows_with_the_scale_and_adds_to_any_inset() {
	for scale in 1..=4 {
		for bottom in [0, 34 * scale, 1000] {
			assert_eq!(bottom_with_bar(true, bottom, scale), bottom + 44 * scale);
			assert_eq!(bottom_with_bar(false, bottom, scale), bottom);
		}
	}
}
