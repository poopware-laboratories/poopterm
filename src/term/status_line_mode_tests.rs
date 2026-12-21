//! The DEC status line against the terminal's other state: conformance
//! levels, line feed and insert modes, C1 controls, the alternate screen,
//! saved cursors and tab stops, and input split across reads.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn row(term: &Term, y: usize) -> String {
	let text: String = term.grid[y].iter().map(|cell| cell.ch).collect();
	text.trim_end().to_owned()
}

#[test]
fn an_invalid_conformance_level_keeps_writing_the_status_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}\x1b[70\"pa");
	assert_eq!(t.status_line.text(), "a");
	assert_eq!(row(&t, 0), "");
	assert_eq!(t.conformance, 5);
}

#[test]
fn decanm_among_other_modes_ignores_the_whole_sequence() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}\x1b[?7;2l");
	assert!(t.auto_wrap);
	assert!(!t.vt52.on);
}

#[test]
fn c1_motion_controls_are_ignored() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[2;3H\x1b[2$~\x1b[1$}a\u{84}\u{85}\u{8d}\u{88}b",
	);
	assert_eq!(t.status_line.text(), "ab");
	assert_eq!((t.cx, t.cy), (2, 1));
	assert!(!t.tab_stops[2]);
}

#[test]
fn line_feeds_are_ignored_even_in_newline_mode() {
	let mut t = terminal();
	feed(&mut t, "\x1b[20h\x1b[2$~\x1b[1$}a\nb");
	assert_eq!(t.status_line.text(), "ab");
	assert_eq!((t.cx, t.cy), (0, 0));
}

#[test]
fn input_split_across_reads_writes_what_one_read_does() {
	let input = "\x1b[2$~\x1b[1$}中e\u{301}\x1b[5Gx\x1b(0q\x1b(B\x1b[2;7Hy\x1b[0$}z";
	let mut whole = terminal();
	feed(&mut whole, input);
	let mut split = terminal();
	let mut parser = Parser::new();
	for byte in input.as_bytes() {
		parser.advance(&mut split, std::slice::from_ref(byte));
	}
	assert_eq!(split.status_line, whole.status_line);
	assert_eq!(whole.status_line.text(), "中e\u{301} x─y");
	assert_eq!(
		(row(&split, 0), row(&whole, 0)),
		("z".to_owned(), "z".to_owned())
	);
}

#[test]
fn insert_mode_makes_room_for_a_wide_character() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}abc\x1b[G\x1b[4h中");
	assert_eq!(t.status_line.text(), "中abc");
}

#[test]
fn insert_mode_pushes_text_off_the_end_of_the_line() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[2$~\x1b[1$}abcdefghijklmnopqrst\x1b[G\x1b[4hxy",
	);
	assert_eq!(t.status_line.text(), "xyabcdefghijklmnopqr");
}

#[test]
fn the_alternate_screen_can_be_entered_while_writing_status() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}\x1b[?1049ha\x1b[0$}b");
	assert_eq!(t.status_line.text(), "a");
	assert_eq!(row(&t, 0), "b");
	feed(&mut t, "\x1b[?1049l");
	assert_eq!(row(&t, 0), "");
}

#[test]
fn selecting_the_same_display_twice_changes_nothing() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[2$~\x1b[1$}\x1b[1$}a\x1b[0$}\x1b[0$}b\x1b[1$}c",
	);
	assert_eq!(t.status_line.text(), "ac");
	assert_eq!(row(&t, 0), "b");
}

#[test]
fn a_full_reset_leaves_a_status_line_that_can_be_chosen_again() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}a\x1bc\x1b[2$~\x1b[1$}bc");
	assert_eq!(t.status_line.text(), "bc");
}

#[test]
fn saving_the_cursor_on_the_status_line_is_ignored() {
	for (save, restore) in [("\x1b7", "\x1b8"), ("\x1b[s", "\x1b[u")] {
		let mut t = terminal();
		feed(
			&mut t,
			&format!("{save}\x1b[3;6H\x1b[2$~\x1b[1$}}{save}\x1b[0$}}{restore}"),
		);
		assert_eq!((t.cx, t.cy), (0, 0), "{save:?}");
	}
}

#[test]
fn setting_a_tab_stop_on_the_status_line_is_ignored() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;3H\x1b[2$~\x1b[1$}\x1bH");
	assert!(!t.tab_stops[2]);
}

#[test]
fn clearing_one_tab_stop_uses_the_main_cursor_column() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;9H\x1b[2$~\x1b[1$}\x1b[0g");
	assert!(!t.tab_stops[8]);
	assert!(t.tab_stops[16]);
}

#[test]
fn the_vt300_level_is_the_first_with_a_status_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[63\"p\x1b[2$~\x1b[1$}a");
	assert_eq!(t.status_line.text(), "a");
}

#[test]
fn vt52_mode_cannot_select_a_status_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2l\x1b[2$~\x1b<\x1b[1$}a");
	assert_eq!(t.status_line.kind(), 0);
	assert_eq!(row(&t, 0), "a");
}

#[test]
fn a_line_no_longer_host_writable_cannot_be_selected() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$~\x1b[1$}a");
	assert_eq!(row(&t, 0), "a");
}

#[test]
fn national_replacement_sets_apply_to_the_status_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?42h\x1b(K\x1b[2$~\x1b[1$}{|}");
	assert_eq!(t.status_line.text(), "äöü");
}

#[test]
fn malformed_utf8_writes_the_replacement_character() {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[2$~\x1b[1$}a\xffb");
	assert_eq!(t.status_line.text(), "a\u{fffd}b");
}

#[test]
fn an_emoji_presentation_selector_joins_its_character() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}\u{2764}\u{fe0f}ok");
	assert_eq!(t.status_line.text(), "\u{2764}\u{fe0f}ok");
}

#[test]
fn a_resize_of_the_height_alone_keeps_the_line_and_its_cursor() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}abc");
	t.resize(20, 10);
	feed(&mut t, "d");
	assert_eq!(t.status_line.text(), "abcd");
}
