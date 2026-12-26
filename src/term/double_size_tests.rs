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

#[test]
fn reverse_wrap_lands_on_the_last_column_of_a_double_line_above() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\r\n\x08x");
	assert_eq!(
		(t.cx, t.cy),
		(4, 0),
		"the line's last column, after printing x there"
	);
	assert_eq!(text(&t)[0], "    x");
}

#[test]
fn tabs_stop_at_the_half() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\t\t\tx");
	assert_eq!(text(&t)[0], "    x");
}

#[test]
fn a_wide_character_cut_by_the_half_is_erased_whole() {
	let mut t = terminal();
	feed(&mut t, "abcd猫xy\r\x1b#6");
	assert_eq!(text(&t)[0], "abcd");
	assert_eq!(t.grid[0][4].width, 1, "no lone left half");
}

#[test]
fn margins_and_the_half_both_limit_a_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[2;9s\x1b[1;2H\x1b#6abcdef");
	assert_eq!(
		text(&t)[..2],
		[" abcd", " ef"],
		"the half comes before the right margin"
	);
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[1;3s\x1b[1;1H\x1b#6abcd");
	assert_eq!(
		text(&t)[..2],
		["abc", "d"],
		"the right margin comes before the half"
	);
}

#[test]
fn origin_mode_reports_from_the_margins_within_the_half() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2;4r\x1b[?6h\x1b[2;1H\x1b#6\x1b[2;10H");
	assert_eq!(cpr(&mut t), "\x1b[2;5R");
}

#[test]
fn each_screen_keeps_its_own_line_sizes() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\x1b[?1049h");
	assert_eq!(
		sizes(&t),
		[LineSize::Single; 4],
		"the alternate screen starts single"
	);
	feed(&mut t, "\x1b[3;1H\x1b#3\x1b[?1049l");
	assert_eq!(sizes(&t)[0], LineSize::DoubleWidth);
	assert_eq!(sizes(&t)[2], LineSize::Single);
}

#[test]
fn scrolling_inside_a_region_moves_sizes_only_there() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b#6\x1b[2;1H\x1b#3\x1b[3;1H\x1b#4\x1b[2;3r\x1b[3;1H\n",
	);
	assert_eq!(
		sizes(&t),
		[
			LineSize::DoubleWidth,
			LineSize::DoubleBottom,
			LineSize::Single,
			LineSize::Single
		]
	);
	feed(&mut t, "\x1b[2;1H\x1bM");
	assert_eq!(sizes(&t)[1..3], [LineSize::Single, LineSize::DoubleBottom]);
}

#[test]
fn resizing_keeps_the_sizes_of_the_rows_kept() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\x1b[2;1H\x1b#3");
	t.resize(12, 3);
	assert_eq!(sizes(&t)[..2], [LineSize::DoubleWidth, LineSize::DoubleTop]);
	assert_eq!(sizes(&t)[2], LineSize::Single);
}

#[test]
fn the_escapes_split_across_reads_still_apply() {
	let mut t = terminal();
	let mut parser = Parser::new();
	parser.advance(&mut t, b"\x1b");
	parser.advance(&mut t, b"#");
	parser.advance(&mut t, b"6");
	assert_eq!(sizes(&t)[0], LineSize::DoubleWidth);
}

#[test]
fn narrowing_cuts_a_double_line_at_its_new_half() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6abcde\x1b[2;1Hsingle");
	t.resize(6, 4);
	assert_eq!(
		text(&t)[..2],
		["abc", "single"],
		"the single line is cut at the edge only"
	);
	assert_eq!(sizes(&t)[0], LineSize::DoubleWidth);
}

#[test]
fn single_rows_keep_the_full_width_once_another_row_is_double() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\r\n0123456789ab");
	assert_eq!(text(&t)[1..3], ["0123456789", "ab"]);
	feed(&mut t, "\x1b[2;1H\x1b[20C");
	assert_eq!(t.cx, 9, "CUF reaches the edge");
	feed(&mut t, "\x1b[1;1H\x1b[20C");
	assert_eq!(
		t.cx, 4,
		"while the double row above still stops at its half"
	);
}

#[test]
fn a_decdhl_pair_holds_the_same_text_on_both_halves() {
	let mut t = terminal();
	feed(&mut t, "\x1b#3Big\r\n\x1b#4Big");
	assert_eq!(text(&t)[..2], ["Big", "Big"]);
	assert_eq!(
		sizes(&t)[..2],
		[LineSize::DoubleTop, LineSize::DoubleBottom]
	);
}

#[test]
fn insert_mode_pushes_characters_out_at_the_half() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6abcde\r\x1b[4hXY");
	assert_eq!(text(&t)[0], "XYabc");
	assert_eq!(t.cx, 2);
}

#[test]
fn ed_1_at_the_last_column_of_a_double_line_erases_it_whole() {
	let mut t = terminal();
	feed(&mut t, "\x1b#6\x1b[2;1H\x1b#6\x1b[2;5H\x1b[1J");
	assert_eq!(sizes(&t)[..2], [LineSize::Single, LineSize::Single]);
}

#[test]
fn text_wraps_into_the_line_whose_half_ends_left_of_the_margin() {
	for insert in ["", "\x1b[4h"] {
		let mut t = Term::new(10, 1, Theme::from_kind(ThemeKind::Poop), "/".into());
		feed(&mut t, &format!("\x1b#6\x1b[?69h\x1b[7;9s{insert}abcdef"));
		assert_eq!(text(&t), ["abcdf"], "{insert:?}");
		assert_eq!((t.cx, t.wrap_pending), (4, true), "{insert:?}");
	}
}

#[test]
fn wide_text_wraps_into_the_line_whose_half_ends_left_of_the_margin() {
	for insert in ["", "\x1b[4h"] {
		let mut t = Term::new(10, 1, Theme::from_kind(ThemeKind::Poop), "/".into());
		feed(
			&mut t,
			&format!("\x1b#6\x1b[?69h\x1b[7;9s{insert}abcd\u{4f60}"),
		);
		let widths: Vec<u8> = t.grid[0].iter().map(|cell| cell.width).collect();
		assert_eq!(widths, [1, 1, 1, 2, 0, 1, 1, 1, 1, 1], "{insert:?}");
		assert_eq!((t.cx, t.wrap_pending), (4, true), "{insert:?}");
	}
}

#[test]
fn text_wraps_to_the_left_margin_of_a_single_line_below_a_double_one() {
	for insert in ["", "\x1b[4h"] {
		let mut t = terminal();
		feed(
			&mut t,
			&format!("\x1b#6\x1b[?69h\x1b[7;9s{insert}abcdefghi"),
		);
		// The cursor starts left of the margin, so f to i go to row 2.
		assert_eq!(
			text(&t),
			["abcde", "      fgh", "      i", ""],
			"{insert:?}"
		);
	}
}
