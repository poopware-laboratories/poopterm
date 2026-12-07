//! `?41`, xterm's more(1) fix: a TAB right after text filled a line to its
//! last column wraps first and then tabs on the next line, so the tab
//! is not lost. Without it the TAB leaves the cursor, and the pending wrap,
//! where they are.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal(cols: usize, rows: usize) -> Term {
	Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn row(term: &Term, y: usize) -> String {
	term.grid[y][..term.cols]
		.iter()
		.map(|cell| cell.ch)
		.collect()
}

#[test]
fn with_the_fix_a_tab_after_a_full_line_tabs_on_the_next() {
	let mut term = terminal(20, 3);
	feed(&mut term, "\x1b[?41h");
	feed(&mut term, &"x".repeat(20));
	feed(&mut term, "\t1");
	assert_eq!(
		row(&term, 1),
		format!("{}1{}", " ".repeat(8), " ".repeat(11))
	);
	assert_eq!((term.cx, term.cy), (9, 1));
	assert!(term.grid.wrapped(0), "the full line wrapped into the next");
}

#[test]
fn without_the_fix_the_tab_keeps_the_pending_wrap() {
	// esctest's DECSET_MoreFix, second half: the next character wraps.
	let mut term = terminal(20, 3);
	feed(&mut term, &"x".repeat(20));
	feed(&mut term, "\t2");
	assert_eq!(row(&term, 0), "x".repeat(20));
	assert_eq!(row(&term, 1), format!("2{}", " ".repeat(19)));
	assert_eq!((term.cx, term.cy), (1, 1));
}

#[test]
fn the_fix_can_be_turned_off_again() {
	let mut term = terminal(10, 3);
	feed(&mut term, "\x1b[?41h\x1b[?41l");
	feed(&mut term, &"x".repeat(10));
	feed(&mut term, "\t");
	assert_eq!((term.cx, term.cy), (9, 0));
	assert!(term.wrap_pending);
}

#[test]
fn a_tab_without_a_pending_wrap_is_unchanged_by_the_fix() {
	let mut term = terminal(20, 2);
	feed(&mut term, "\x1b[?41habc\t");
	assert_eq!((term.cx, term.cy), (8, 0));
	// At the last column but with nothing printed there, it stays.
	feed(&mut term, "\x1b[1;20H\t");
	assert_eq!((term.cx, term.cy), (19, 0));
	assert!(!term.wrap_pending);
}

#[test]
fn the_fix_wraps_from_the_bottom_row_by_scrolling() {
	let mut term = terminal(10, 2);
	feed(&mut term, "\x1b[?41h\x1b[2;1H");
	feed(&mut term, &"y".repeat(10));
	feed(&mut term, "\tz");
	assert_eq!(row(&term, 0), "y".repeat(10));
	assert_eq!(row(&term, 1), format!("{}z ", " ".repeat(8)));
}

#[test]
fn without_autowrap_the_fix_does_nothing() {
	let mut term = terminal(10, 2);
	feed(&mut term, "\x1b[?41h\x1b[?7l");
	feed(&mut term, &"x".repeat(10));
	feed(&mut term, "\t");
	assert_eq!((term.cx, term.cy), (9, 0));
}

#[test]
fn the_fix_wraps_to_the_left_margin() {
	let mut term = terminal(20, 3);
	// Margins columns 5–15; the next tab stop right of column 5 is 9.
	feed(&mut term, "\x1b[?41h\x1b[?69h\x1b[5;15s\x1b[1;5H");
	feed(&mut term, &"x".repeat(11));
	feed(&mut term, "\t");
	assert_eq!((term.cx, term.cy), (8, 1));
}

#[test]
fn decrqm_reports_the_fix() {
	let mut term = terminal(10, 2);
	feed(&mut term, "\x1b[?41$p\x1b[?41h\x1b[?41$p");
	assert_eq!(
		term.responses,
		[b"\x1b[?41;2$y".to_vec(), b"\x1b[?41;1$y".to_vec()]
	);
}
