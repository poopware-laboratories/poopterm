//! Rewrapping logical lines to a new width, as a pure function of the old
//! rows, their soft-wrap marks and the cursor.
use super::{
	Cell,
	reflow::{Cursor, rewrap},
};

/// Cells for `text`: wide characters take a cell and a spacer.
fn cells(text: &str) -> Vec<Cell> {
	let mut row = Vec::new();
	for ch in text.chars() {
		let width = crate::width::width(ch).max(1) as u8;
		row.push(Cell {
			ch,
			width,
			..Cell::default()
		});
		if width == 2 {
			row.push(Cell {
				width: 0,
				..Cell::default()
			});
		}
	}
	row
}

/// Rows of a screen: `>` at the end of a row marks it as wrapped.
fn rows(spec: &[&str]) -> Vec<(Vec<Cell>, bool)> {
	spec
		.iter()
		.map(|row| match row.strip_suffix('>') {
			Some(text) => (cells(text), true),
			None => (cells(row), false),
		})
		.collect()
}

/// The text of rewrapped rows, `>` marking wrapped ones.
fn text(rows: &[(Vec<Cell>, bool)]) -> Vec<String> {
	rows
		.iter()
		.map(|(row, wrapped)| {
			let mut text: String = row
				.iter()
				.filter(|cell| cell.width != 0)
				.map(|cell| cell.ch)
				.collect();
			if *wrapped {
				text.push('>');
			}
			text
		})
		.collect()
}

fn run(
	spec: &[&str],
	old_cols: usize,
	cols: usize,
	cursor: Cursor,
) -> (Vec<String>, Cursor, Vec<usize>) {
	let old = rows(spec);
	let refs: Vec<(&[Cell], bool)> = old.iter().map(|(row, w)| (row.as_slice(), *w)).collect();
	let out = rewrap(&refs, old_cols, cols, cursor, Cell::default());
	(text(&out.rows), out.cursor, out.starts)
}

fn at(row: usize, col: usize) -> Cursor {
	Cursor {
		row,
		col,
		pending: false,
	}
}

#[test]
fn narrowing_wraps_long_lines() {
	let (rows, cursor, starts) = run(&["abcdef", "gh"], 6, 4, at(1, 2));
	assert_eq!(rows, ["abcd>", "ef", "gh"]);
	assert_eq!(cursor, at(2, 2));
	assert_eq!(starts, [0, 2]);
}

#[test]
fn widening_joins_wrapped_rows() {
	let (rows, cursor, starts) = run(&["abcd>", "ef", "gh"], 4, 8, at(2, 2));
	assert_eq!(rows, ["abcdef", "gh"]);
	assert_eq!(cursor, at(1, 2));
	assert_eq!(starts, [0, 0, 1]);
}

#[test]
fn a_round_trip_restores_the_rows() {
	let spec = ["the quick brown fox", "", "jumps"];
	let (narrow, ..) = run(&spec, 19, 7, at(2, 5));
	assert_eq!(narrow, ["the qui>", "ck brow>", "n fox", "", "jumps"]);
	let narrow: Vec<&str> = narrow.iter().map(String::as_str).collect();
	let (wide, cursor, _) = run(&narrow, 7, 19, at(4, 5));
	assert_eq!(wide, spec);
	assert_eq!(cursor, at(2, 5));
}

#[test]
fn rewrapping_to_the_same_width_changes_nothing() {
	let spec = ["abcd>", "ef", "", "gh"];
	let (rows, cursor, starts) = run(&spec, 4, 4, at(3, 1));
	assert_eq!(rows, spec);
	assert_eq!(cursor, at(3, 1));
	assert_eq!(starts, [0, 1, 2, 3]);
}

#[test]
fn spaces_inside_a_wrapped_row_survive_the_join() {
	// A wrapped history row was stored without its trailing blanks.
	let (rows, ..) = run(&["ab>", "cd"], 4, 8, at(1, 0));
	assert_eq!(rows, ["ab  cd"]);
}

#[test]
fn trailing_blanks_of_a_line_are_dropped() {
	let (rows, ..) = run(&["ab    ", "cd"], 6, 3, at(1, 0));
	assert_eq!(rows, ["ab", "cd"]);
}

#[test]
fn wide_characters_never_split() {
	let (rows, ..) = run(&["ab界cd"], 6, 3, at(0, 0));
	assert_eq!(rows, ["ab >", "界c>", "d"]);
}

#[test]
fn the_blank_a_wide_character_left_at_a_row_end_goes_on_joining() {
	// `abc` then a wide character that did not fit in four columns.
	let (rows, ..) = run(&["abc >", "界d"], 4, 8, at(1, 0));
	assert_eq!(rows, ["abc界d"]);
}

#[test]
fn the_cursor_follows_its_character() {
	let (_, cursor, _) = run(&["abcdefghij"], 10, 4, at(0, 9));
	assert_eq!(cursor, at(2, 1));
	let (_, cursor, _) = run(&["ab界界cd"], 8, 3, at(0, 6));
	assert_eq!(cursor, at(2, 2));
}

#[test]
fn a_cursor_past_the_text_keeps_its_column_in_the_line() {
	// A prompt and a space, the cursor two cells past the text.
	let (rows, cursor, _) = run(&["$"], 10, 4, at(0, 6));
	assert_eq!(rows, ["$   >", ""]);
	assert_eq!(cursor, at(1, 2));
	let (rows, cursor, _) = run(&["$"], 10, 20, at(0, 6));
	assert_eq!(rows, ["$"]);
	assert_eq!(cursor, at(0, 6));
}

#[test]
fn a_pending_wrap_stays_pending_at_a_row_end() {
	let pending = Cursor {
		row: 0,
		col: 3,
		pending: true,
	};
	let (rows, cursor, _) = run(&["abcd"], 4, 2, pending);
	assert_eq!(rows, ["ab>", "cd"]);
	assert_eq!(
		cursor,
		Cursor {
			row: 1,
			col: 1,
			pending: true
		}
	);
	// Widened, the next character goes right after the text.
	let (_, cursor, _) = run(&["abcd"], 4, 8, pending);
	assert_eq!(cursor, at(0, 4));
}

#[test]
fn empty_lines_stay_one_row_each() {
	let (rows, _, starts) = run(&["", "", "a"], 5, 2, at(2, 1));
	assert_eq!(rows, ["", "", "a"]);
	assert_eq!(starts, [0, 1, 2]);
}

#[test]
fn a_wrapped_last_row_ends_its_line() {
	// The row the screen ends on has nothing after it to continue on.
	let (rows, ..) = run(&["abcd>"], 4, 2, at(0, 0));
	assert_eq!(rows, ["ab>", "cd"]);
}

#[test]
fn colors_and_attributes_move_with_their_characters() {
	let mut old = rows(&["abcdef"]);
	old[0].0[4].fg = 0xff0000;
	old[0].0[4].attrs = 3;
	let refs: Vec<(&[Cell], bool)> = old.iter().map(|(row, w)| (row.as_slice(), *w)).collect();
	let out = rewrap(&refs, 6, 4, at(0, 0), Cell::default());
	let moved = out.rows[1].0[0];
	assert_eq!((moved.ch, moved.fg, moved.attrs), ('e', 0xff0000, 3));
}

#[test]
fn two_columns_hold_one_wide_character_per_row() {
	let (rows, cursor, _) = run(&["a界界b"], 6, 2, at(0, 3));
	assert_eq!(rows, ["a >", "界>", "界>", "b"]);
	assert_eq!(cursor, at(2, 0));
}

#[test]
fn starts_point_each_old_row_at_its_first_character() {
	let (_, _, starts) = run(&["abcdef>", "ghij", "k"], 6, 3, at(2, 0));
	assert_eq!(starts, [0, 2, 4]);
}

#[test]
fn colored_blanks_at_a_line_end_are_dropped() {
	// Spaces a scroll or an erase left in the foreground color then in force.
	let mut old = rows(&["ab  "]);
	old[0].0[2].fg = 0xff0000;
	old[0].0[3].fg = 0xff0000;
	let refs: Vec<(&[Cell], bool)> = old.iter().map(|(row, w)| (row.as_slice(), *w)).collect();
	let out = rewrap(&refs, 4, 2, at(0, 0), Cell::default());
	assert_eq!(text(&out.rows), ["ab"]);
}

#[test]
fn a_colored_blank_left_by_a_wide_character_goes_on_joining() {
	let mut old = rows(&["abc >", "界d"]);
	old[0].0[3].fg = 0x00ff00;
	let refs: Vec<(&[Cell], bool)> = old.iter().map(|(row, w)| (row.as_slice(), *w)).collect();
	let out = rewrap(&refs, 4, 8, at(1, 0), Cell::default());
	assert_eq!(text(&out.rows), ["abc界d"]);
}

#[test]
fn a_cursor_after_blanks_that_end_on_a_row_end_waits_to_wrap() {
	// `ab` and two spaces, printed at four columns, wait for the next
	// character; at two columns the spaces fill a row of their own.
	let pending = Cursor {
		row: 0,
		col: 3,
		pending: true,
	};
	let (rows, cursor, _) = run(&["ab"], 4, 2, pending);
	assert_eq!(rows, ["ab>", ""]);
	assert_eq!(
		cursor,
		Cursor {
			row: 1,
			col: 1,
			pending: true
		}
	);
	// A cursor moved there without printing lands the same way.
	let (_, cursor, _) = run(&["abc"], 8, 3, at(0, 6));
	assert_eq!(
		cursor,
		Cursor {
			row: 1,
			col: 2,
			pending: true
		}
	);
}
