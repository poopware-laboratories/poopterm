//! The DEC status line at its edges: wide characters and marks at the
//! line's ends, the largest parameters, a narrow terminal, and each
//! sequence that must still act, or still be ignored, while a program
//! writes to it.
use crate::{
	parser::Parser,
	term::{CursorShape, Term},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn writing_status() -> Term {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}");
	t
}

fn status_after(text: &str) -> String {
	let mut t = writing_status();
	feed(&mut t, text);
	t.status_line.text()
}

fn replies(term: &mut Term) -> Vec<String> {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8_lossy(&reply).into_owned())
		.collect()
}

/// `count` blank columns.
fn blanks(count: usize) -> String {
	" ".repeat(count)
}

#[test]
fn a_wide_character_fits_in_the_last_two_columns() {
	assert_eq!(status_after("\x1b[19G中"), format!("{}中", blanks(18)));
}

#[test]
fn writing_on_the_right_half_of_a_wide_character_blanks_its_left_half() {
	assert_eq!(status_after("\x1b[19G中x"), format!("{}x", blanks(19)));
}

#[test]
fn a_mark_after_the_last_column_joins_the_character_there() {
	assert_eq!(
		status_after("\x1b[20Ge\u{301}"),
		format!("{}e\u{301}", blanks(19))
	);
}

#[test]
fn a_mark_after_a_wide_character_joins_it() {
	assert_eq!(status_after("中\u{301}x"), "中\u{301}x");
}

#[test]
fn a_mark_after_the_cursor_moved_is_dropped() {
	assert_eq!(status_after("e\x1b[3G\u{301}x"), "e x");
	assert_eq!(status_after("e\x1b[D\u{301}"), "e");
}

#[test]
fn a_tab_at_the_last_column_stays_there() {
	assert_eq!(status_after("\x1b[20G\tx"), format!("{}x", blanks(19)));
}

#[test]
fn a_cursor_position_without_a_column_goes_to_the_first() {
	assert_eq!(status_after("abc\x1b[2Hx"), "xbc");
	assert_eq!(status_after("abc\x1b[3;0Hy"), "ybc");
}

#[test]
fn the_largest_parameters_stop_at_the_line_ends() {
	assert_eq!(
		status_after("\x1b[65535Gx\x1b[65535;65535Hy"),
		format!("{}y", blanks(19))
	);
	assert_eq!(
		status_after("abc\x1b[65535D\x1b[65535Cz"),
		format!("abc{}z", blanks(16))
	);
	assert_eq!(status_after("abcdef\x1b[3G\x1b[65535X"), "ab");
	assert_eq!(status_after("abcdef\x1b[3G\x1b[65535@"), "ab");
	assert_eq!(status_after("abcdef\x1b[3G\x1b[65535P"), "ab");
}

#[test]
fn inserting_and_deleting_at_the_last_column_drop_its_character() {
	let full = "abcdefghijklmnopqrst";
	assert_eq!(
		status_after(&format!("{full}\x1b[5@")),
		"abcdefghijklmnopqrs"
	);
	assert_eq!(
		status_after(&format!("{full}\x1b[5P")),
		"abcdefghijklmnopqrs"
	);
}

#[test]
fn inserting_on_the_right_half_of_a_wide_character_blanks_it() {
	assert_eq!(status_after("a中b\x1b[3G\x1b[@"), "a   b");
}

#[test]
fn inserting_pushes_a_wide_character_off_the_end_whole() {
	assert_eq!(status_after("\x1b[19G中\x1b[G\x1b[@"), "");
	assert_eq!(
		status_after("\x1b[18G中\x1b[G\x1b[@"),
		format!("{}中", blanks(18))
	);
}

#[test]
fn deleting_on_the_right_half_of_a_wide_character_blanks_it() {
	assert_eq!(status_after("a中b\x1b[3G\x1b[P"), "a b");
}

#[test]
fn deleting_up_to_the_middle_of_a_wide_character_blanks_its_right_half() {
	assert_eq!(status_after("a中b\x1b[G\x1b[2P"), " b");
}

#[test]
fn erasing_part_of_a_wide_character_blanks_all_of_it() {
	assert_eq!(status_after("a中b\x1b[3G\x1b[K"), "a");
	assert_eq!(status_after("a中b\x1b[2G\x1b[1K"), "   b");
	assert_eq!(status_after("a中b\x1b[3G\x1b[X"), "a  b");
}

#[test]
fn a_one_column_terminal_has_a_one_column_status_line() {
	let mut t = writing_status();
	feed(&mut t, "abc");
	t.resize(1, 4);
	assert_eq!(t.status_line.text(), "a");
	feed(&mut t, "中z");
	assert_eq!(t.status_line.text(), "z");
}

#[test]
fn a_new_host_writable_line_takes_the_current_width() {
	let mut t = terminal();
	t.resize(5, 4);
	feed(&mut t, "\x1b[2$~\x1b[1$}abcdefg");
	assert_eq!(t.status_line.text(), "abcdg");
}

#[test]
fn resizing_without_a_host_writable_line_keeps_none() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1$~");
	t.resize(8, 4);
	feed(&mut t, "\x1b[1$}abc");
	assert_eq!(t.status_line.text(), "");
	feed(&mut t, "\x1b[2$~\x1b[1$}abcdefghij");
	assert_eq!(t.status_line.text(), "abcdefgj");
}

#[test]
fn a_cursor_report_gives_the_main_display_cursor() {
	let mut t = terminal();
	feed(&mut t, "\x1b[3;5H\x1b[2$~\x1b[1$}abc\x1b[6n");
	assert_eq!(replies(&mut t), ["\x1b[3;5R"]);
}

#[test]
fn clearing_tab_stops_works_from_the_status_line() {
	assert_eq!(status_after("\x1b[3g\tx"), format!("{}x", blanks(19)));
}

#[test]
fn window_size_reports_work_from_the_status_line() {
	let mut t = writing_status();
	feed(&mut t, "\x1b[18t");
	assert_eq!(replies(&mut t), ["\x1b[8;4;20t"]);
}

#[test]
fn sequences_with_other_intermediates_act_as_usual() {
	let mut t = writing_status();
	feed(&mut t, "\x1b[5 q\x1b[>q");
	assert_eq!(t.cursor_shape, CursorShape::Bar);
	assert_eq!(replies(&mut t).len(), 1, "XTVERSION answers");
}

#[test]
fn rectangle_and_column_edits_leave_every_cell_of_the_main_display() {
	let mut t = terminal();
	feed(&mut t, "abcd\r\nefgh\x1b[2$~\x1b[1$}");
	let before: Vec<_> = (0..t.rows).map(|y| t.grid[y].to_vec()).collect();
	feed(&mut t, "\x1b[1;1;2;4;7$r\x1b[1;1;2;4;1$t\x1b[1;1;2;2${");
	feed(&mut t, "\x1b['~\x1b[ @\x1b[2 A\x1b['}");
	let after: Vec<_> = (0..t.rows).map(|y| t.grid[y].to_vec()).collect();
	assert_eq!(after, before);
}

#[test]
fn locking_and_single_shifts_work_on_the_status_line() {
	for (shift, expected) in [
		("\x1b*0\x1bnq\x0fq", "─q"),
		("\x1b+0\x1boq\x0fq", "─q"),
		("\x1b*0\x1bNqq", "─q"),
		("\x1b+0\x1bOqq", "─q"),
		("\x1b*0\u{8e}qq", "─q"),
		("\x1b+0\u{8f}qq", "─q"),
	] {
		assert_eq!(status_after(shift), expected, "{shift:?}");
	}
}

#[test]
fn right_locking_shifts_work_on_the_status_line() {
	for (shift, set) in [("\x1b~", 1), ("\x1b}", 2), ("\x1b|", 3)] {
		let mut t = writing_status();
		feed(&mut t, shift);
		assert_eq!(t.charsets.gr, set, "{shift:?}");
	}
}

#[test]
fn keypad_modes_work_on_the_status_line() {
	let mut t = writing_status();
	feed(&mut t, "\x1b=");
	assert!(t.application_keypad);
	feed(&mut t, "\x1b>");
	assert!(!t.application_keypad);
}

#[test]
fn control_representation_switches_work_on_the_status_line() {
	let mut t = writing_status();
	feed(&mut t, "\x1b G");
	assert!(t.eight_bit_controls);
	feed(&mut t, "\x1b F");
	assert!(!t.eight_bit_controls);
}

#[test]
fn the_string_terminator_alone_changes_nothing() {
	assert_eq!(status_after("a\x1b\\b"), "ab");
}

#[test]
fn line_size_and_alignment_escapes_are_ignored() {
	let mut t = terminal();
	feed(&mut t, "abc\x1b[2$~\x1b[1$}\x1b#6\x1b#3\x1b#8\x1b[0$}");
	let row: String = t.grid[0].iter().map(|cell| cell.ch).collect();
	assert_eq!(row.trim_end(), "abc");
	assert!(!t.has_double_lines);
}
