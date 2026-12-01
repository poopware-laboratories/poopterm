//! Resizing to a new width reflows the shell's screen and history: lines
//! auto-wrap split are joined and wrapped again, so a narrower window loses
//! no text and a wider one gets it back.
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

/// The screen as trimmed text, one string per row.
fn screen(term: &Term) -> Vec<String> {
	(0..term.rows).map(|y| text(&term.grid[y])).collect()
}

/// The scrollback as trimmed text, oldest first.
fn history(term: &Term) -> Vec<String> {
	(0..term.scrollback.len())
		.map(|row| text(term.scrollback.get(row).unwrap()))
		.collect()
}

fn text(cells: &[crate::term::Cell]) -> String {
	let text: String = cells
		.iter()
		.filter(|cell| cell.width != 0)
		.map(|cell| cell.ch)
		.collect();
	text.trim_end().to_string()
}

#[test]
fn narrowing_wraps_lines_instead_of_cutting_them() {
	let mut t = terminal(10, 4);
	feed(&mut t, "abcdefghij\r\n$ ");
	t.resize(5, 4);
	assert_eq!(screen(&t), ["abcde", "fghij", "$", ""]);
	assert_eq!((t.cx, t.cy), (2, 2));
}

#[test]
fn widening_again_puts_the_lines_back() {
	let mut t = terminal(10, 4);
	feed(&mut t, "abcdefghij\r\nshort\r\n$ ");
	t.resize(4, 4);
	t.resize(10, 4);
	assert_eq!(screen(&t), ["abcdefghij", "short", "$", ""]);
	assert_eq!((t.cx, t.cy), (2, 2));
	assert!(t.scrollback.is_empty());
}

#[test]
fn lines_that_no_longer_fit_go_to_history_and_come_back() {
	let mut t = terminal(10, 3);
	feed(&mut t, "abcdefghij\r\nklmnopqrst\r\n$ ");
	t.resize(5, 3);
	assert_eq!(history(&t), ["abcde", "fghij"]);
	assert_eq!(screen(&t), ["klmno", "pqrst", "$"]);
	assert_eq!((t.cx, t.cy), (2, 2));
	t.resize(10, 3);
	assert!(t.scrollback.is_empty());
	assert_eq!(screen(&t), ["abcdefghij", "klmnopqrst", "$"]);
}

#[test]
fn history_lines_are_rewrapped_too() {
	let mut t = terminal(6, 2);
	feed(&mut t, "abcdefgh\r\n1\r\n2\r\n3");
	assert_eq!(history(&t), ["abcdef", "gh", "1"]);
	t.resize(4, 2);
	assert_eq!(history(&t), ["abcd", "efgh", "1"]);
	t.resize(8, 2);
	assert_eq!(history(&t), ["abcdefgh", "1"]);
}

#[test]
fn the_cursor_stays_on_its_character() {
	let mut t = terminal(10, 3);
	feed(&mut t, "abcdefghij\x1b[1;8H");
	t.resize(4, 3);
	assert_eq!(t.grid[t.cy][t.cx].ch, 'h');
	t.resize(7, 3);
	assert_eq!(t.grid[t.cy][t.cx].ch, 'h');
}

#[test]
fn text_below_the_cursor_is_kept() {
	let mut t = terminal(6, 4);
	feed(&mut t, "top\r\n\r\nbottom\x1b[1;1H");
	t.resize(3, 4);
	assert_eq!(screen(&t), ["top", "", "bot", "tom"]);
	assert_eq!((t.cx, t.cy), (0, 0));
}

#[test]
fn a_pending_wrap_survives_a_resize() {
	let mut t = terminal(4, 3);
	feed(&mut t, "abcd");
	assert!(t.wrap_pending);
	t.resize(2, 3);
	assert_eq!((t.cx, t.cy, t.wrap_pending), (1, 1, true));
	feed(&mut t, "e");
	assert_eq!(screen(&t), ["ab", "cd", "e"]);
	t.resize(8, 3);
	assert_eq!(screen(&t), ["abcde", "", ""]);
}

#[test]
fn wide_characters_wrap_whole_and_join_back() {
	let mut t = terminal(6, 3);
	feed(&mut t, "ab界cd");
	t.resize(3, 3);
	assert_eq!(screen(&t), ["ab", "界c", "d"]);
	t.resize(6, 3);
	assert_eq!(screen(&t), ["ab界cd", "", ""]);
}

#[test]
fn colors_move_with_their_characters() {
	let mut t = terminal(6, 2);
	feed(&mut t, "abcd\x1b[31mef\x1b[m");
	let red = t.grid[0][4].fg;
	t.resize(4, 2);
	assert_eq!((t.grid[1][0].ch, t.grid[1][0].fg), ('e', red));
}

#[test]
fn the_shell_screen_reflows_under_a_full_screen_program() {
	let mut t = terminal(10, 3);
	feed(&mut t, "abcdefghij\r\n$ \x1b[?1049hgame");
	t.resize(5, 3);
	assert_eq!(screen(&t)[0], "game");
	feed(&mut t, "\x1b[?1049l");
	assert_eq!(screen(&t), ["abcde", "fghij", "$"]);
	assert_eq!((t.cx, t.cy), (2, 2));
}

#[test]
fn a_full_screen_program_redraws_its_own_screen() {
	// The alternate screen is cut, not reflowed: the program draws it again
	// at the new size.
	let mut t = terminal(10, 3);
	feed(&mut t, "\x1b[?1049habcdefghij");
	t.resize(5, 3);
	assert_eq!(screen(&t), ["abcde", "", ""]);
	assert!(t.scrollback.is_empty());
}

#[test]
fn prompt_marks_follow_their_lines() {
	let mut t = terminal(10, 4);
	feed(&mut t, "abcdefghij\r\n\x1b]133;A\x07$ ");
	let before = t.shell.markers.back().unwrap().row;
	assert_eq!(before, t.history_base + 1);
	t.resize(5, 4);
	assert_eq!(t.shell.markers.back().unwrap().row, t.history_base + 2);
	t.resize(10, 4);
	assert_eq!(t.shell.markers.back().unwrap().row, t.history_base + 1);
}

#[test]
fn the_history_limit_still_holds_and_counts_what_it_dropped() {
	let mut t = terminal(10, 2);
	t.scrollback_limit = 2;
	feed(&mut t, "abcdefghij\r\nklmnopqrst\r\n$ ");
	assert_eq!(history(&t), ["abcdefghij"]);
	t.resize(5, 2);
	// `abcde` no longer fits the limit of two lines.
	assert_eq!(history(&t), ["fghij", "klmno"]);
	assert_eq!(t.history_base, 1);
	assert_eq!(screen(&t), ["pqrst", "$"]);
}

#[test]
fn a_view_scrolled_back_stays_within_the_history() {
	let mut t = terminal(5, 2);
	feed(&mut t, "abcdefghijklmno\r\n1\r\n2");
	t.scroll_view(3);
	assert_eq!(t.scroll_offset, 3);
	// The three rows of history become one.
	t.resize(20, 2);
	assert_eq!(history(&t), ["abcdefghijklmno"]);
	assert_eq!(t.scroll_offset, 1);
}

#[test]
fn a_single_column_cuts_lines_instead_of_reflowing() {
	let mut t = terminal(4, 2);
	feed(&mut t, "ab界");
	t.resize(1, 2);
	assert_eq!(screen(&t)[0], "a");
	t.resize(4, 2);
	assert!(screen(&t)[0].starts_with('a'));
}

#[test]
fn changing_only_the_height_keeps_the_rows_as_they_are() {
	let mut t = terminal(4, 3);
	feed(&mut t, "abcdef");
	t.resize(4, 5);
	assert_eq!(screen(&t), ["abcd", "ef", "", "", ""]);
	assert!(t.grid.wrapped(0));
}

#[test]
fn changing_only_the_height_keeps_a_pending_wrap() {
	let mut t = terminal(4, 3);
	feed(&mut t, "abcd");
	t.resize(4, 5);
	assert!(t.wrap_pending);
	feed(&mut t, "e");
	assert_eq!(screen(&t)[..2], ["abcd", "e"]);
}

#[test]
fn the_shell_keeps_its_pending_wrap_under_a_full_screen_program() {
	let mut t = terminal(4, 3);
	feed(&mut t, "abcd\x1b[?1049h");
	t.resize(4, 5);
	feed(&mut t, "\x1b[?1049le");
	assert_eq!(screen(&t)[..2], ["abcd", "e"]);
}

#[test]
fn without_history_the_lines_pushed_off_are_counted_and_dropped() {
	let mut t = terminal(10, 2);
	t.scrollback_limit = 0;
	feed(&mut t, "abcdefghij\r\n$ ");
	t.resize(5, 2);
	assert!(t.scrollback.is_empty());
	assert_eq!(t.history_base, 1);
	assert_eq!(screen(&t), ["fghij", "$"]);
	assert_eq!((t.cx, t.cy), (2, 1));
}

#[test]
fn marks_below_the_text_keep_their_distance() {
	let mut t = terminal(10, 5);
	feed(&mut t, "abcdefghij\r\n\x1b[3B\x1b]133;A\x07\x1b[2A");
	let mark = t.shell.markers.back().unwrap().row;
	assert_eq!(mark, t.history_base + 4);
	// The cursor's row is the last one reflowed; the mark is two below it.
	t.resize(5, 5);
	assert_eq!(t.shell.markers.back().unwrap().row, t.history_base + 5);
}

#[test]
fn images_move_down_with_the_rows_above_them() {
	let mut t = terminal(10, 6);
	(t.cell_width, t.cell_height) = (10, 6);
	feed(&mut t, "abcdefghij\r\n\x1bP7;1q!20~\x1b\\\r\n");
	assert_eq!(t.images[0].row, 1);
	t.resize(5, 6);
	assert_eq!(t.images[0].row, 2);
	t.resize(10, 6);
	assert_eq!(t.images[0].row, 1);
	// The text, the image's row and two below it: a row too many for four.
	t.resize(5, 4);
	assert_eq!(t.images[0].row, 1);
	assert_eq!(history(&t), ["abcde"]);
}

#[test]
fn a_mark_on_the_first_row_survives_widening() {
	// Fewer rows after the reflow than before: the fallback for rows past
	// the text must not be computed for rows that have a place.
	let mut t = terminal(4, 4);
	feed(&mut t, "\x1b]133;A\x07abcdefgh\r\nij");
	assert_eq!(t.shell.markers.back().unwrap().row, t.history_base);
	t.resize(8, 4);
	assert_eq!(screen(&t)[..2], ["abcdefgh", "ij"]);
	assert_eq!(t.shell.markers.back().unwrap().row, t.history_base);
}
