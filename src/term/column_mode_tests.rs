//! DECCOLM (`CSI ? 3 h/l`), allowed by `?40` and kept from clearing by
//! DECNCSM (`?95`). The window keeps its size, as with other requests to
//! resize it; the mode's effects on the screen are DEC's: erase, margins
//! reset, cursor home.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn text(term: &Term) -> Vec<String> {
	(0..term.rows)
		.map(|y| {
			term.grid[y]
				.iter()
				.map(|cell| cell.ch)
				.collect::<String>()
				.trim_end()
				.to_owned()
		})
		.collect()
}

fn decrqm(term: &mut Term, mode: u16) -> String {
	feed(term, &format!("\x1b[?{mode}$p"));
	String::from_utf8(term.responses.pop().unwrap()).unwrap()
}

/// A screen with text, margins on all four sides, origin mode, and the
/// cursor away from home.
fn scribbled() -> Term {
	let mut t = terminal();
	feed(
		&mut t,
		"abc\r\ndef\r\nghi\x1b[2;3r\x1b[?69h\x1b[2;5s\x1b[3;4H",
	);
	t
}

#[test]
fn without_mode_40_deccolm_changes_nothing() {
	for action in ['h', 'l'] {
		let mut t = scribbled();
		let before = (
			text(&t),
			t.cx,
			t.cy,
			t.scroll_top,
			t.scroll_bottom,
			t.left_margin,
			t.right_margin,
		);
		feed(&mut t, &format!("\x1b[?3{action}"));
		let after = (
			text(&t),
			t.cx,
			t.cy,
			t.scroll_top,
			t.scroll_bottom,
			t.left_margin,
			t.right_margin,
		);
		assert_eq!(after, before, "{action}");
		assert_eq!(decrqm(&mut t, 3), "\x1b[?3;2$y", "{action}");
	}
}

#[test]
fn with_mode_40_deccolm_erases_resets_margins_and_homes_the_cursor() {
	for action in ['h', 'l'] {
		let mut t = scribbled();
		feed(&mut t, &format!("\x1b[?40h\x1b[?3{action}"));
		assert_eq!(text(&t), ["", "", "", ""], "{action}");
		assert_eq!((t.cx, t.cy), (0, 0), "{action}");
		assert_eq!((t.scroll_top, t.scroll_bottom), (0, 3), "{action}");
		assert_eq!((t.left_margin, t.right_margin), (0, 9), "{action}");
		assert!(t.lr_margin_mode, "DECLRMM itself stays set");
		assert_eq!(t.cols, 10, "the window keeps its size");
	}
}

#[test]
fn decrqm_reports_the_column_mode_that_was_selected() {
	let mut t = terminal();
	assert_eq!(decrqm(&mut t, 3), "\x1b[?3;2$y");
	feed(&mut t, "\x1b[?40h\x1b[?3h");
	assert_eq!(decrqm(&mut t, 3), "\x1b[?3;1$y");
	feed(&mut t, "\x1b[?3l");
	assert_eq!(decrqm(&mut t, 3), "\x1b[?3;2$y");
	feed(&mut t, "\x1b[?3h\x1b[?40l\x1b[?3l");
	assert_eq!(
		decrqm(&mut t, 3),
		"\x1b[?3;1$y",
		"mode 40 off keeps 132 columns"
	);
}

#[test]
fn modes_40_and_95_are_reported_and_start_reset() {
	let mut t = terminal();
	for mode in [40, 95] {
		assert_eq!(decrqm(&mut t, mode), format!("\x1b[?{mode};2$y"));
		feed(&mut t, &format!("\x1b[?{mode}h"));
		assert_eq!(decrqm(&mut t, mode), format!("\x1b[?{mode};1$y"));
		feed(&mut t, &format!("\x1b[?{mode}l"));
		assert_eq!(decrqm(&mut t, mode), format!("\x1b[?{mode};2$y"));
	}
}

#[test]
fn decncsm_keeps_the_text_but_still_homes_and_resets_margins() {
	let mut t = scribbled();
	feed(&mut t, "\x1b[?40h\x1b[?95h\x1b[?3h");
	assert_eq!(text(&t), ["abc", "def", "ghi", ""]);
	assert_eq!((t.cx, t.cy), (0, 0));
	assert_eq!(
		(t.scroll_top, t.scroll_bottom, t.left_margin, t.right_margin),
		(0, 3, 0, 9)
	);
}

#[test]
fn the_erase_fills_as_ed_2_does_and_ends_a_pending_wrap() {
	let mut t = terminal();
	feed(&mut t, "\x1b[41m0123456789\x1b[?40h\x1b[?3h");
	assert!(!t.wrap_pending);
	let mut erased = terminal();
	feed(&mut erased, "\x1b[41m0123456789\x1b[2J");
	assert!(
		t.grid[0] == erased.grid[0],
		"same cells as ED 2, current background included"
	);
	feed(&mut t, "x");
	assert_eq!(text(&t)[0], "x", "printed at home, not wrapped");
}

#[test]
fn ris_resets_all_three_modes() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?40h\x1b[?95h\x1b[?3h\x1bc");
	for mode in [3, 40, 95] {
		assert_eq!(decrqm(&mut t, mode), format!("\x1b[?{mode};2$y"), "{mode}");
	}
}

#[test]
fn xtsave_and_xtrestore_bring_the_modes_back() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[?40h\x1b[?95h\x1b[?40;95s\x1b[?40l\x1b[?95l\x1b[?40;95r",
	);
	assert_eq!(decrqm(&mut t, 40), "\x1b[?40;1$y");
	assert_eq!(decrqm(&mut t, 95), "\x1b[?95;1$y");
}

#[test]
fn several_modes_in_one_sequence_apply_in_order() {
	let mut t = scribbled();
	// 40 before 3 allows the switch in the same sequence.
	feed(&mut t, "\x1b[?40;3h");
	assert_eq!(text(&t), ["", "", "", ""]);
	let mut t = scribbled();
	feed(&mut t, "\x1b[?3;40h");
	assert_eq!(text(&t)[0], "abc", "3 before 40 is not allowed yet");
}
