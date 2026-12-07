//! Finding cells on double-size rows (DECDWL, DECDHL), which draw each cell
//! two columns wide: the pointer names the cell drawn under it.
use super::hover::{GridPlace, hover};
use crate::{
	term::Term,
	theme::{Theme, ThemeKind},
	ui::selection::CellPoint,
};

/// A terminal of `cols` by `rows` that has been sent `bytes`.
fn terminal(cols: usize, rows: usize, bytes: &[u8]) -> Term {
	let mut term = Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into());
	crate::parser::Parser::new().advance(&mut term, bytes);
	term
}

/// A grid at (10, 20) with 8×16 cells and an area ending at its last row.
const PLACE: GridPlace = GridPlace {
	left: 10,
	top: 20,
	bottom: 20 + 3 * 16,
	cell: (8, 16),
};

/// The centre of screen column `col` on window row `row`.
fn at(row: usize, col: usize) -> (f64, f64) {
	((10 + col * 8 + 4) as f64, (20 + row * 16 + 8) as f64)
}

fn point(row: usize, col: usize) -> CellPoint {
	CellPoint { row, col }
}

#[test]
fn a_double_width_row_names_the_cell_drawn_over_two_columns() {
	// Row 1 is DECDWL; rows 0 and 2 stay single.
	let term = terminal(10, 3, b"\r\n\x1b#6abcde");
	for col in 0..10 {
		let (x, y) = at(1, col);
		assert_eq!(
			PLACE.cell_at(&term, x, y),
			Some(point(1, col / 2)),
			"col {col}"
		);
		let (x, y) = at(0, col);
		assert_eq!(
			PLACE.cell_at(&term, x, y),
			Some(point(0, col)),
			"single col {col}"
		);
	}
	// Both pixels either side of the boundary between two doubled cells.
	assert_eq!(
		PLACE.cell_at(&term, 10.0 + 16.0 - 0.5, 44.0),
		Some(point(1, 0))
	);
	assert_eq!(PLACE.cell_at(&term, 10.0 + 16.0, 44.0), Some(point(1, 1)));
}

#[test]
fn both_halves_of_a_double_height_line_name_the_same_cells() {
	let term = terminal(8, 3, b"\x1b#3abcd\r\n\x1b#4abcd");
	for row in [0, 1] {
		for col in 0..8 {
			let (x, y) = at(row, col);
			assert_eq!(
				PLACE.cell_at(&term, x, y),
				Some(point(row, col / 2)),
				"row {row} col {col}"
			);
		}
	}
}

#[test]
fn the_odd_column_past_the_last_doubled_cell_names_that_cell() {
	// Five columns hold two doubled cells; the fifth column shows none.
	let term = terminal(5, 3, b"\x1b#6ab");
	let (x, y) = at(0, 4);
	assert_eq!(PLACE.cell_at(&term, x, y), Some(point(0, 1)));
	assert_eq!(PLACE.nearest_cell(&term, 500.0, y), point(0, 1));
}

#[test]
fn a_drag_past_the_right_edge_reaches_the_last_doubled_cell() {
	let term = terminal(10, 3, b"\x1b#6abcde\r\nsingle");
	let (_, y) = at(0, 0);
	assert_eq!(PLACE.nearest_cell(&term, 500.0, y), point(0, 4));
	assert_eq!(PLACE.nearest_cell(&term, -5.0, y), point(0, 0));
	let (_, y) = at(1, 0);
	assert_eq!(
		PLACE.nearest_cell(&term, 500.0, y),
		point(1, 9),
		"single row"
	);
	// Below the grid: the last row, single here.
	assert_eq!(PLACE.nearest_cell(&term, 500.0, 900.0), point(2, 9));
}

#[test]
fn nothing_is_found_outside_the_grid_on_a_double_row() {
	let term = terminal(10, 3, b"\x1b#6abcde");
	assert_eq!(PLACE.cell_at(&term, 9.5, 28.0), None);
	assert_eq!(PLACE.cell_at(&term, 10.0 + 80.0, 28.0), None);
}

#[test]
fn a_double_row_is_found_where_scrolling_shows_it() {
	// Line 0 goes to history; the screen's first row is DECDWL.
	let mut term = terminal(10, 3, b"old\r\n\x1b#6abcde\r\n2\r\n3");
	assert_eq!(term.scrollback.len(), 1);
	let (x, y) = at(0, 6);
	assert_eq!(PLACE.cell_at(&term, x, y), Some(point(1, 3)));
	term.scroll_offset = 1;
	// Window row 0 shows the history line, single; row 1 the double one.
	assert_eq!(PLACE.cell_at(&term, x, y), Some(point(0, 6)));
	let (x, y) = at(1, 6);
	assert_eq!(PLACE.cell_at(&term, x, y), Some(point(1, 3)));
}

#[test]
fn a_double_row_scrolled_into_history_is_single_again() {
	// History keeps no line sizes, so the row is drawn single there.
	let mut term = terminal(10, 2, b"\x1b#6abcde\r\n1\r\n2");
	assert_eq!(term.scrollback.len(), 1);
	term.scroll_offset = 1;
	let (x, y) = at(0, 6);
	assert_eq!(PLACE.cell_at(&term, x, y), Some(point(0, 6)));
}

#[test]
fn a_link_on_a_double_row_is_found_under_its_doubled_cells() {
	let term = terminal(
		10,
		3,
		b"\x1b#6a\x1b]8;;https://double\x1b\\bc\x1b]8;;\x1b\\d",
	);
	for col in 0..10 {
		let found = hover(&term, PLACE, at(0, col)).link;
		let linked = (2..6).contains(&col);
		assert_eq!(found.is_some(), linked, "col {col}");
	}
	assert_eq!(
		hover(&term, PLACE, at(0, 5)).link.as_deref(),
		Some("https://double")
	);
}
