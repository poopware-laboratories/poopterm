//! xterm's last DEC private modes: extended reverse wraparound (?1045),
//! and the modes that describe fixed behavior, which DECRQM reports as
//! permanently set or reset: scrolling to the bottom on output (?1010) and
//! on a key press (?1011), UTF-8 (?1020) and the widths of East Asian
//! ambiguous characters (?1021), emoji with variation selectors (?1022)
//! and private-use characters (?1023).
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal(cols: usize, rows: usize) -> Term {
	Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn send(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn decrqm(term: &mut Term, mode: u16) -> String {
	send(term, &format!("\x1b[?{mode}$p"));
	String::from_utf8(term.responses.pop().unwrap()).unwrap()
}

fn cursor(term: &Term) -> (usize, usize) {
	(term.cx, term.cy)
}

#[test]
fn fixed_behavior_is_reported_permanently_set() {
	// A key press shows the live screen, the stream is always UTF-8 and
	// private-use characters take one cell.
	let mut t = terminal(5, 3);
	for mode in [1011, 1020, 1023] {
		assert_eq!(decrqm(&mut t, mode), format!("\x1b[?{mode};3$y"));
	}
}

#[test]
fn fixed_behavior_is_reported_permanently_reset() {
	// Output leaves a scrolled-back view where it is, ambiguous characters
	// take one cell, and VS15/VS16 do not change an emoji's width.
	let mut t = terminal(5, 3);
	for mode in [1010, 1021, 1022] {
		assert_eq!(decrqm(&mut t, mode), format!("\x1b[?{mode};4$y"));
	}
}

#[test]
fn permanent_modes_ignore_set_and_reset() {
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?1010;1021;1022h\x1b[?1011;1020;1023l");
	assert_eq!(decrqm(&mut t, 1010), "\x1b[?1010;4$y");
	assert_eq!(decrqm(&mut t, 1011), "\x1b[?1011;3$y");
	assert_eq!(decrqm(&mut t, 1020), "\x1b[?1020;3$y");
}

#[test]
fn permanent_modes_are_not_saved_by_xtsave() {
	// XTSAVE keeps modes that can change; restoring these does nothing.
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?1011;1021s");
	assert!(t.saved_modes.is_empty());
}

#[test]
fn ansi_modes_still_report_permanently_reset_only() {
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[1011$p\x1b[13$p");
	let replies = std::mem::take(&mut t.responses);
	assert_eq!(
		replies,
		[b"\x1b[1011;0$y".to_vec(), b"\x1b[13;4$y".to_vec()]
	);
}

#[test]
fn extended_reverse_wrap_is_off_and_reported() {
	let mut t = terminal(5, 3);
	assert_eq!(decrqm(&mut t, 1045), "\x1b[?1045;2$y");
	send(&mut t, "\x1b[?1045h");
	assert_eq!(decrqm(&mut t, 1045), "\x1b[?1045;1$y");
}

#[test]
fn extended_reverse_wrap_goes_from_the_top_to_the_bottom() {
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?1045h\x1b[H\x08");
	assert_eq!(cursor(&t), (4, 2));
	send(&mut t, "\x08");
	assert_eq!(cursor(&t), (3, 2), "elsewhere it moves one column left");
}

#[test]
fn extended_reverse_wrap_keeps_ordinary_reverse_wrap() {
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?1045h\x1b[3H\x08");
	assert_eq!(cursor(&t), (4, 1));
}

#[test]
fn extended_reverse_wrap_works_without_mode_45() {
	// It imitates xterm's original reverse wraparound, which wrapped on
	// its own.
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?45l\x1b[?1045h\x1b[2H\x08");
	assert_eq!(cursor(&t), (4, 0));
	send(&mut t, "\x1b[H\x08");
	assert_eq!(cursor(&t), (4, 2));
}

#[test]
fn extended_reverse_wrap_needs_autowrap() {
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?7l\x1b[?1045h\x1b[H\x08");
	assert_eq!(cursor(&t), (0, 0));
}

#[test]
fn extended_reverse_wrap_stays_inside_the_scrolling_region() {
	let mut t = terminal(5, 6);
	send(&mut t, "\x1b[?1045h\x1b[2;4r\x1b[2H\x08");
	assert_eq!(cursor(&t), (4, 3));
}

#[test]
fn extended_reverse_wrap_above_the_region_stops_where_cursor_down_does() {
	// From above the region, cursor down stops at its bottom margin; the
	// wrap mirrors ordinary reverse wrap stopping where cursor up does.
	let mut t = terminal(5, 6);
	send(&mut t, "\x1b[?1045h\x1b[3;4r\x1b[H\x08");
	assert_eq!(cursor(&t), (4, 3));
	send(&mut t, "\x1b[r\x1b[H\x08");
	assert_eq!(
		cursor(&t),
		(4, 5),
		"without a region it reaches the last row"
	);
}

#[test]
fn extended_reverse_wrap_lands_on_the_right_margin() {
	let mut t = terminal(8, 3);
	send(&mut t, "\x1b[?1045h\x1b[?69h\x1b[3;6s\x1b[1;3H\x08");
	assert_eq!(cursor(&t), (5, 2));
}

#[test]
fn turning_extended_reverse_wrap_off_stops_at_the_top() {
	let mut t = terminal(5, 3);
	send(&mut t, "\x1b[?1045h\x1b[?1045l\x1b[H\x08");
	assert_eq!(cursor(&t), (0, 0));
}

#[test]
fn extended_reverse_wrap_survives_xtsave_and_ends_with_ris() {
	let mut t = terminal(5, 3);
	send(
		&mut t,
		"\x1b[?1045h\x1b[?1045s\x1b[?1045l\x1b[?1045r\x1b[H\x08",
	);
	assert_eq!(cursor(&t), (4, 2));
	send(&mut t, "\x1bc\x08");
	assert_eq!(cursor(&t), (0, 0));
}
