//! Each grid row's wrap mark, kept with its used end: the two move
//! together through every scroll, and neither changes the other.
use super::{Cell, Grid};

const PAD: Cell = Cell {
	ch: ' ',
	fg: 7,
	bg: 0,
	attrs: 0,
	width: 1,
	extra: super::NO_EXTRA,
};
/// A blank in another background: not padding.
const COLORED: Cell = Cell { bg: 4, ..PAD };

/// A 4-column grid whose rows hold `a`, `b`, … up to column `y + 1`, with
/// the rows in `marked` wrapped.
fn grid(rows: usize, marked: &[usize]) -> Grid {
	let mut g = Grid::new(4, rows, PAD);
	for y in 0..rows {
		let ch = char::from(b'a' + y as u8);
		g.row_upto(y, y + 1)[..=y.min(3)].fill(Cell { ch, ..PAD });
		g.set_wrapped(y, marked.contains(&y));
	}
	g
}

fn marks(g: &Grid, rows: usize) -> Vec<bool> {
	(0..rows).map(|y| g.wrapped(y)).collect()
}

fn firsts(g: &Grid, rows: usize) -> String {
	(0..rows).map(|y| g[y][0].ch).collect()
}

#[test]
fn a_full_screen_scroll_hands_each_mark_to_the_history() {
	let mut g = grid(4, &[0, 2]);
	let mut left = Vec::new();
	g.scroll_up(0, 3, 2, PAD, |row, used, wrapped| {
		left.push((row[0].ch, used, wrapped));
		row.len()
	});
	assert_eq!(left, [('a', 1, true), ('b', 2, false)]);
	assert_eq!(firsts(&g, 4), "cd  ");
	assert_eq!(marks(&g, 4), [true, false, false, false]);
	assert_eq!((g.used(0), g.used(2)), (3, 0));
}

#[test]
fn a_region_scroll_hands_its_marks_over_and_blanks_what_enters() {
	let mut g = grid(4, &[1, 3]);
	let mut left = Vec::new();
	g.scroll_up(1, 3, 1, COLORED, |row, used, wrapped| {
		left.push((row[0].ch, used, wrapped));
		row.len()
	});
	assert_eq!(left, [('b', 2, true)]);
	assert_eq!(firsts(&g, 4), "acd ");
	assert_eq!(marks(&g, 4), [false, false, true, false]);
	// A colored blank row is used to its end; its line still ends there.
	assert_eq!(g.used(3), 4);
}

#[test]
fn scrolling_down_moves_marks_with_their_rows() {
	let mut g = grid(4, &[0, 1]);
	g.scroll_down(1, 3, 1, PAD);
	assert_eq!(firsts(&g, 4), "a bc");
	assert_eq!(marks(&g, 4), [true, false, true, false]);
	assert_eq!(g.used(1), 0);
}

#[test]
fn a_region_scroll_after_the_ring_turned_keeps_marks_on_their_rows() {
	let mut g = grid(4, &[1, 2]);
	g.scroll_up(0, 3, 1, PAD, |row, _, _| row.len());
	// Rows `b`, `c`, `d` and a blank, the ring started one row in.
	g.scroll_down(0, 2, 1, PAD);
	assert_eq!(firsts(&g, 4), " bc ");
	assert_eq!(marks(&g, 4), [false, true, true, false]);
	assert_eq!((g.used(1), g.used(2)), (2, 3));
}

#[test]
fn a_new_padding_counts_rows_used_but_keeps_their_marks() {
	let mut g = grid(3, &[1]);
	g.sync_pad(COLORED);
	assert_eq!((g.used(0), g.used(1)), (4, 4));
	assert_eq!(marks(&g, 3), [false, true, false]);
}

#[test]
fn writing_rows_directly_keeps_their_marks() {
	let mut g = grid(3, &[0, 2]);
	g[2][3].ch = 'z';
	assert_eq!(g.used(2), 4);
	for row in g.iter_mut() {
		row[0].ch = 'q';
	}
	assert_eq!(marks(&g, 3), [true, false, true]);
}

#[test]
fn a_fill_ends_the_line_only_through_the_last_column() {
	let mut g = grid(2, &[0, 1]);
	g.fill(0, 1, 3, COLORED);
	assert!(g.wrapped(0), "the last column is left as it was");
	g.fill(0, 3, 4, PAD);
	assert!(!g.wrapped(0));
	assert_eq!(g.used(0), 3, "padding through the end shortens the row");
	g.fill(1, 0, 4, COLORED);
	assert!(!g.wrapped(1));
	assert_eq!(g.used(1), 4);
}

#[test]
fn clearing_marks_leaves_used_ends_alone() {
	let mut g = grid(3, &[0, 1, 2]);
	g.clear_wrapped();
	assert_eq!(marks(&g, 3), [false; 3]);
	assert_eq!((g.used(0), g.used(1), g.used(2)), (1, 2, 3));
}

#[test]
fn resizing_keeps_marks_only_at_the_same_width() {
	let mut g = grid(3, &[0, 2]);
	g.resize(4, 5, PAD);
	assert_eq!(marks(&g, 5), [true, false, true, false, false]);
	g.resize(4, 2, PAD);
	assert_eq!(marks(&g, 2), [true, false]);
	g.resize(6, 2, PAD);
	assert_eq!(
		marks(&g, 2),
		[false, false],
		"cut or padded rows end their lines"
	);
	assert_eq!(g.used(1), 6);
}

fn line_sizes(g: &Grid, rows: usize) -> Vec<super::LineSize> {
	(0..rows).map(|y| g.line_size(y)).collect()
}

#[test]
fn line_sizes_follow_their_rows_around_the_ring() {
	use super::LineSize::{DoubleTop, DoubleWidth, Single};
	let mut g = grid(4, &[]);
	g.set_line_size(1, DoubleWidth);
	g.set_line_size(3, DoubleTop);
	g.scroll_up(0, 3, 1, PAD, |_, used, _| used);
	assert_eq!(line_sizes(&g, 4), [DoubleWidth, Single, DoubleTop, Single]);
	assert_eq!(firsts(&g, 4), "bcd ");
	// After the ring turned, the logical row is what changes.
	g.set_line_size(3, DoubleWidth);
	g.clear_line_sizes(0, 1);
	assert_eq!(line_sizes(&g, 4), [Single, Single, DoubleTop, DoubleWidth]);
	g.scroll_down(1, 3, 1, COLORED);
	assert_eq!(line_sizes(&g, 4), [Single, Single, Single, DoubleTop]);
	assert!(!g.wrapped(3), "sizes and marks stay apart");
	// A region scroll moves sizes inside it and blanks the row that enters.
	g.scroll_up(2, 3, 1, PAD, |_, used, _| used);
	assert_eq!(line_sizes(&g, 4), [Single, Single, DoubleTop, Single]);
}
