//! Double-size lines (VT100): DECDHL top and bottom halves (`ESC # 3`,
//! `ESC # 4`), DECDWL (`ESC # 6`) and DECSWL (`ESC # 5`). A double line
//! holds half as many characters; the rest of the row is lost when it
//! becomes double.
use crate::{
	parser::Parser,
	term::{LineSize, Term},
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

fn sizes(term: &Term) -> Vec<LineSize> {
	(0..term.rows).map(|y| term.grid.line_size(y)).collect()
}

fn cpr(term: &mut Term) -> String {
	feed(term, "\x1b[6n");
	String::from_utf8(term.responses.pop().unwrap()).unwrap()
}

#[test]
fn rows_start_single_and_each_escape_sets_its_size() {
	let mut t = terminal();
	assert_eq!(sizes(&t), [LineSize::Single; 4]);
	feed(&mut t, "\x1b#3\n\x1b#4\n\x1b#6\n\x1b#6\x1b#5");
	assert_eq!(
		sizes(&t),
		[
			LineSize::DoubleTop,
			LineSize::DoubleBottom,
			LineSize::DoubleWidth,
			LineSize::Single
		]
	);
}

#[test]
fn a_double_line_wraps_at_half_the_width() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6abcdefg");
	assert_eq!(text(&t), ["abcde", "fg", "", ""]);
	assert!(t.grid.wrapped(0));
}

#[test]
fn without_auto_wrap_a_double_line_overwrites_its_last_column() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?7l\x1b#6abcdefg");
	assert_eq!(text(&t), ["abcdg", "", "", ""]);
	assert_eq!(t.cx, 4);
}

#[test]
fn the_second_half_is_lost_when_a_row_becomes_double() {
	let mut t = terminal();
	feed(&mut t, "0123456789\r\x1b#3");
	assert_eq!(text(&t)[0], "01234");
	feed(&mut t, "\x1b#5");
	assert_eq!(text(&t)[0], "01234", "nothing comes back");
}

#[test]
fn the_cursor_past_the_half_moves_to_its_last_column() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;9H\x1b#6");
	assert_eq!(t.cx, 4);
	feed(&mut t, "\x1b[1;8Hx");
	assert_eq!(
		text(&t)[0],
		"    x",
		"addressed past the half, printed at its end"
	);
	feed(&mut t, "\x1b[1;10H");
	assert_eq!(cpr(&mut t), "\x1b[1;5R");
	feed(&mut t, "\x1b[2;10H");
	assert_eq!(cpr(&mut t), "\x1b[2;10R", "single lines are unaffected");
}

#[test]
fn cursor_forward_stops_at_the_half() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\x1b[20C");
	assert_eq!(t.cx, 4);
}

#[test]
fn sizes_scroll_with_their_rows() {
	let mut t = terminal();
	feed(&mut t, "\n\x1b#6\x1b[4;1H\n");
	assert_eq!(sizes(&t)[0], LineSize::DoubleWidth);
	assert_eq!(sizes(&t)[3], LineSize::Single, "the new row is single");
	feed(&mut t, "\x1b[1;1H\x1bM");
	assert_eq!(sizes(&t)[1], LineSize::DoubleWidth);
	assert_eq!(sizes(&t)[0], LineSize::Single);
	feed(&mut t, "\x1b[2;1H\x1b[L");
	assert_eq!(sizes(&t)[2], LineSize::DoubleWidth, "IL pushes it down");
	feed(&mut t, "\x1b[2;1H\x1b[M");
	assert_eq!(sizes(&t)[1], LineSize::DoubleWidth, "DL pulls it up");
}

#[test]
fn erasing_whole_rows_makes_them_single() {
	let mut t = terminal();
	for y in 1..=4 {
		feed(&mut t, &format!("\x1b[{y};1H\x1b#6"));
	}
	feed(&mut t, "\x1b[2;3H\x1b[J");
	assert_eq!(
		sizes(&t),
		[
			LineSize::DoubleWidth,
			LineSize::DoubleWidth,
			LineSize::Single,
			LineSize::Single
		],
		"ED 0 from inside row 2 keeps row 2"
	);
	feed(&mut t, "\x1b[2;1H\x1b[J");
	assert_eq!(
		sizes(&t)[1],
		LineSize::Single,
		"ED 0 from the row's start erases it whole"
	);
	feed(&mut t, "\x1b[1;1H\x1b#6\x1b[2;1H\x1b#6\x1b[2;2H\x1b[1J");
	assert_eq!(
		sizes(&t)[..2],
		[LineSize::Single, LineSize::DoubleWidth],
		"ED 1 keeps the cursor's row"
	);
	feed(&mut t, "\x1b[2J");
	assert_eq!(sizes(&t), [LineSize::Single; 4]);
}

#[test]
fn erasing_part_of_a_row_keeps_its_size() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6ab\x1b[K\x1b[1K\x1b[2K");
	assert_eq!(sizes(&t)[0], LineSize::DoubleWidth);
}

#[test]
fn decaln_and_ris_make_every_row_single() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\n\x1b#3\x1b#8");
	assert_eq!(sizes(&t), [LineSize::Single; 4]);
	assert_eq!(text(&t)[0], "EEEEEEEEEE");
	feed(&mut t, "\x1b#6\x1bc");
	assert_eq!(sizes(&t), [LineSize::Single; 4]);
}

#[test]
fn other_hash_finals_change_no_size() {
	let mut t = terminal();
	feed(&mut t, "\x1b#0\x1b#1\x1b#2\x1b#7\x1b#9");
	assert_eq!(sizes(&t), [LineSize::Single; 4]);
}

#[test]
fn wide_characters_wrap_at_the_half_too() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6abcd猫");
	assert_eq!(text(&t), ["abcd", "猫", "", ""]);
}

#[test]
fn an_odd_width_keeps_the_lower_half() {
	let mut t = Term::new(7, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	feed(&mut t, "\x1b#6abcdef");
	assert_eq!(text(&t), ["abc", "def"]);
}

#[test]
fn a_one_column_screen_still_prints() {
	let mut t = Term::new(1, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	feed(&mut t, "\x1b#6ab");
	assert_eq!(text(&t), ["a", "b"]);
}
