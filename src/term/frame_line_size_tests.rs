//! What a frame copies of double-size lines: each visible row's size, single
//! for history rows, and a difference in size alone counts as a change.
use crate::{
	parser::Parser,
	term::{Frame, LineSize, Term},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(8, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn frame(term: &Term) -> Frame {
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	frame
}

fn sizes(frame: &Frame) -> Vec<LineSize> {
	(0..frame.rows).map(|row| frame.line_size(row)).collect()
}

#[test]
fn frames_copy_each_visible_rows_size() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\r\n\x1b#3\r\n\x1b#4");
	assert_eq!(
		sizes(&frame(&t)),
		[
			LineSize::DoubleWidth,
			LineSize::DoubleTop,
			LineSize::DoubleBottom
		]
	);
}

#[test]
fn rows_past_the_frame_are_single() {
	let f = frame(&terminal());
	assert_eq!(f.line_size(3), LineSize::Single);
	assert_eq!(Frame::default().line_size(0), LineSize::Single);
}

#[test]
fn history_rows_are_single_and_screen_rows_keep_their_sizes_when_scrolled_back() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6old\r\nb\r\nc\r\n\x1b#6new");
	// "old" went to history; the double "new" is on the last row.
	t.scroll_view(1);
	let f = frame(&t);
	assert_eq!(f.scroll_offset, 1);
	assert_eq!(
		sizes(&f),
		[LineSize::Single, LineSize::Single, LineSize::Single],
		"history and the rows below it"
	);
	t.scroll_view(-1);
	assert_eq!(sizes(&frame(&t))[2], LineSize::DoubleWidth);
}

#[test]
fn a_row_that_only_changes_size_does_not_match_its_old_self() {
	let mut t = terminal();
	feed(&mut t, "abc");
	let before = frame(&t);
	feed(&mut t, "\x1b#6");
	let after = frame(&t);
	assert!(!after.row_matches(0, &before, 0));
	assert!(after.row_matches(1, &before, 1), "other rows still match");
	feed(&mut t, "\x1b#5");
	assert!(
		frame(&t).row_matches(0, &before, 0),
		"back to single matches again"
	);
}

#[test]
fn single_screens_skip_the_grid_lookups() {
	let mut t = terminal();
	feed(&mut t, "text");
	assert!(!t.has_double_lines);
	assert_eq!(sizes(&frame(&t)), [LineSize::Single; 3]);
}
