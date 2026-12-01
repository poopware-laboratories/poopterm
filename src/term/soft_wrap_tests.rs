//! Soft wraps: a row that text ran off by auto-wrap is marked as continuing
//! on the next one, on screen and in the scrollback, so a resize can join
//! and rewrap the logical line.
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

/// Which screen rows are marked as wrapped.
fn wraps(term: &Term) -> Vec<bool> {
	(0..term.rows).map(|y| term.grid.wrapped(y)).collect()
}

/// Which scrollback rows are marked as wrapped, oldest first.
fn history_wraps(term: &Term) -> Vec<bool> {
	(0..term.scrollback.len())
		.map(|row| term.scrollback.wrapped(row))
		.collect()
}

#[test]
fn running_off_the_last_column_marks_the_row() {
	for text in ["abcdefgh", "äbcdéfgh", "ab界界ef"] {
		let mut t = terminal(5, 3);
		feed(&mut t, text);
		assert_eq!(wraps(&t), [true, false, false], "{text}");
	}
}

#[test]
fn filling_the_last_column_alone_does_not_mark_it() {
	// The wrap is only pending: the line may still end here.
	let mut t = terminal(5, 3);
	feed(&mut t, "abcde");
	assert_eq!(wraps(&t), [false; 3]);
	feed(&mut t, "\r\nx");
	assert_eq!(wraps(&t), [false; 3]);
}

#[test]
fn a_wide_character_that_does_not_fit_wraps_the_row() {
	let mut t = terminal(5, 3);
	feed(&mut t, "abcd界");
	assert_eq!(wraps(&t), [true, false, false]);
	assert_eq!(t.grid[1][0].ch, '界');
}

#[test]
fn each_row_of_a_long_line_is_marked_but_its_last() {
	let mut t = terminal(4, 4);
	feed(&mut t, &"x".repeat(13));
	assert_eq!(wraps(&t), [true, true, true, false]);
}

#[test]
fn explicit_line_breaks_do_not_mark() {
	let mut t = terminal(5, 3);
	feed(&mut t, "ab\r\ncd\nef\x1bEgh\x1bDij");
	assert_eq!(wraps(&t), [false; 3]);
}

#[test]
fn repeated_characters_wrap_like_printed_ones() {
	let mut t = terminal(5, 3);
	feed(&mut t, "a\x1b[7b");
	assert_eq!(wraps(&t), [true, false, false]);
}

#[test]
fn without_auto_wrap_nothing_is_marked() {
	let mut t = terminal(5, 3);
	feed(&mut t, "\x1b[?7labcdefgh");
	assert_eq!(wraps(&t), [false; 3]);
	feed(&mut t, "\x1b[?7l\x1b[2;1Häbcdéfgh");
	assert_eq!(wraps(&t), [false; 3]);
}

#[test]
fn wrapping_inside_left_and_right_margins_does_not_mark() {
	// Only a full-width row continues a line on the next.
	let mut t = terminal(6, 3);
	feed(&mut t, "\x1b[?69h\x1b[2;4s\x1b[1;2Habcdef");
	assert_eq!(wraps(&t), [false; 3]);
}

#[test]
fn the_mark_scrolls_into_the_history_with_its_row() {
	let mut t = terminal(4, 2);
	feed(&mut t, "abcdefgh\r\nij\r\nkl");
	assert_eq!(history_wraps(&t), [true, false]);
	assert_eq!(wraps(&t), [false, false]);
	let mut t = terminal(4, 2);
	feed(&mut t, &"x".repeat(14));
	assert_eq!(history_wraps(&t), [true, true]);
	assert_eq!(wraps(&t), [true, false]);
}

#[test]
fn the_mark_scrolls_within_a_region_with_its_row() {
	let mut t = terminal(4, 4);
	feed(&mut t, "\x1b[2;4r\x1b[3;1Habcdef\x1b[4;1H\n");
	assert_eq!(wraps(&t), [false, true, false, false]);
	assert!(t.scrollback.is_empty());
	feed(&mut t, "\x1b[2;1H\x1bM");
	assert_eq!(wraps(&t), [false, false, true, false]);
}

#[test]
fn inserted_and_deleted_lines_move_the_marks() {
	let mut t = terminal(4, 4);
	feed(&mut t, "abcdef\x1b[1;1H\x1b[L");
	assert_eq!(wraps(&t), [false, true, false, false], "IL");
	feed(&mut t, "\x1b[2M");
	assert_eq!(wraps(&t), [false; 4], "DL takes the marked row away");
	let mut t = terminal(4, 4);
	feed(&mut t, "\x1b[3;1Habcdef\x1b[1;1H\x1b[M");
	assert_eq!(wraps(&t), [false, true, false, false], "DL moves it up");
}

#[test]
fn erasing_to_the_end_of_a_row_ends_its_line_there() {
	for (erase, wrapped) in [
		("\x1b[K", false),
		("\x1b[0K", false),
		("\x1b[2K", false),
		("\x1b[1K", true),
		("\x1b[J", false),
		("\x1b[2J", false),
		("\x1b[1J", true),
		("\x1b[9X", false),
		("\x1b[1X", true),
	] {
		let mut t = terminal(4, 3);
		feed(&mut t, &format!("abcdef\x1b[1;2H{erase}"));
		assert_eq!(t.grid.wrapped(0), wrapped, "{erase:?}");
	}
}

#[test]
fn ed_1_clears_the_marks_of_the_rows_above() {
	let mut t = terminal(4, 4);
	feed(&mut t, "abcdefghij\x1b[3;2H\x1b[1J");
	assert_eq!(wraps(&t), [false, false, false, false]);
}

#[test]
fn growing_the_screen_brings_the_marks_back_from_history() {
	let mut t = terminal(4, 2);
	feed(&mut t, "abcdefgh\r\nij\r\nkl");
	assert_eq!(history_wraps(&t), [true, false]);
	t.resize(4, 4);
	assert!(t.scrollback.is_empty());
	assert_eq!(wraps(&t), [true, false, false, false]);
}

#[test]
fn shrinking_the_screen_keeps_the_cursor_line_and_moves_marks_to_history() {
	let mut t = terminal(4, 4);
	feed(&mut t, "abcdefgh\r\nij\r\nkl");
	t.resize(4, 2);
	assert_eq!(history_wraps(&t), [true, false]);
	assert_eq!(wraps(&t), [false, false]);
}

#[test]
fn the_alternate_screen_has_marks_of_its_own() {
	let mut t = terminal(4, 3);
	feed(&mut t, "abcdef\x1b[?1049h");
	assert_eq!(wraps(&t), [false; 3]);
	feed(&mut t, "\x1b[2;1Hghijkl");
	assert_eq!(wraps(&t), [false, true, false]);
	feed(&mut t, "\x1b[?1049l");
	assert_eq!(wraps(&t), [true, false, false]);
}

#[test]
fn resets_and_the_alignment_pattern_clear_the_marks() {
	for reset in ["\x1bc", "\x1b#8"] {
		let mut t = terminal(4, 3);
		feed(&mut t, &format!("abcdefghij{reset}"));
		assert_eq!(wraps(&t), [false; 3], "{reset:?}");
	}
}

#[test]
fn clearing_the_history_drops_its_marks() {
	let mut t = terminal(4, 2);
	feed(&mut t, &"x".repeat(14));
	feed(&mut t, "\x1b[3J");
	assert!(history_wraps(&t).is_empty());
	feed(&mut t, "\r\n\r\n");
	assert_eq!(history_wraps(&t), [true, false]);
}

#[test]
fn the_history_limit_keeps_marks_with_their_rows() {
	let mut t = terminal(4, 2);
	t.scrollback_limit = 3;
	feed(&mut t, "abcdef\r\nab\r\nabcdef\r\nab\r\nab");
	assert_eq!(history_wraps(&t), [false, true, false]);
}
