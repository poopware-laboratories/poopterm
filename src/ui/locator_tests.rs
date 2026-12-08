//! Pointer events reach the DEC locator with their cell and pixel, and
//! only while it is on; the wheel is never the locator's.
use super::hover::GridPlace;
use super::locator::locator_input;
use crate::{
	input::mouse::{MouseAction, MouseButtonCode},
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal(bytes: &[u8]) -> Term {
	let mut term = Term::new(5, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
	crate::parser::Parser::new().advance(&mut term, bytes);
	term
}

/// A grid at (10, 20) with 8×16 cells.
const PLACE: GridPlace = GridPlace {
	left: 10,
	top: 20,
	bottom: 20 + 3 * 16,
	cell: (8, 16),
};

/// Window pixel 3 right of and 5 below cell (`row`, `col`)'s corner.
fn at(row: usize, col: usize) -> (f64, f64) {
	((10 + col * 8 + 3) as f64, (20 + row * 16 + 5) as f64)
}

fn input(
	term: &mut Term,
	button: MouseButtonCode,
	kind: MouseAction,
	xy: (f64, f64),
) -> Option<Option<String>> {
	locator_input(term, PLACE, button, kind, xy)
		.map(|sent| sent.map(|bytes| String::from_utf8(bytes).unwrap()))
}

#[test]
fn events_pass_by_while_the_locator_is_off() {
	let mut term = terminal(b"");
	assert_eq!(
		input(
			&mut term,
			MouseButtonCode::Left,
			MouseAction::Press,
			at(0, 0)
		),
		None
	);
	assert_eq!(
		input(
			&mut term,
			MouseButtonCode::None,
			MouseAction::Motion,
			at(0, 0)
		),
		None
	);
}

#[test]
fn a_press_reports_its_cell_from_one() {
	let mut term = terminal(b"\x1b[1'z\x1b[1'{");
	let sent = input(
		&mut term,
		MouseButtonCode::Left,
		MouseAction::Press,
		at(2, 4),
	);
	assert_eq!(sent, Some(Some("\x1b[2;4;3;5;1&w".into())));
}

#[test]
fn pixels_are_counted_from_the_grids_corner() {
	let mut term = terminal(b"\x1b[1;1'z\x1b[1'{");
	// Cell (1, 2) starts at pixel (16, 16); this point is 5 down, 3 right.
	let sent = input(
		&mut term,
		MouseButtonCode::Right,
		MouseAction::Press,
		at(1, 2),
	);
	assert_eq!(sent, Some(Some("\x1b[6;1;22;20;1&w".into())));
}

#[test]
fn every_button_maps_to_its_own_events() {
	let mut term = terminal(b"\x1b[1'z\x1b[1;3'{");
	let middle_down = input(
		&mut term,
		MouseButtonCode::Middle,
		MouseAction::Press,
		at(0, 0),
	);
	assert_eq!(middle_down, Some(Some("\x1b[4;2;1;1;1&w".into())));
	let middle_up = input(
		&mut term,
		MouseButtonCode::Middle,
		MouseAction::Release,
		at(0, 0),
	);
	assert_eq!(middle_up, Some(Some("\x1b[5;0;1;1;1&w".into())));
}

#[test]
fn the_wheel_is_never_the_locators() {
	let mut term = terminal(b"\x1b[1'z\x1b[1;3'{");
	for wheel in [MouseButtonCode::WheelUp, MouseButtonCode::WheelDown] {
		assert_eq!(input(&mut term, wheel, MouseAction::Press, at(0, 0)), None);
	}
}

#[test]
fn motion_is_taken_and_remembered_for_requests() {
	let mut term = terminal(b"\x1b[1'z");
	let moved = input(
		&mut term,
		MouseButtonCode::None,
		MouseAction::Motion,
		at(1, 3),
	);
	assert_eq!(moved, Some(None), "taken, but nothing to report");
	crate::parser::Parser::new().advance(&mut term, b"\x1b['|");
	assert_eq!(term.responses, [b"\x1b[1;0;2;4;1&w".to_vec()]);
}

#[test]
fn outside_the_grid_the_locator_is_unavailable() {
	let mut term = terminal(b"\x1b[1'z");
	input(
		&mut term,
		MouseButtonCode::None,
		MouseAction::Motion,
		(2.0, 2.0),
	);
	crate::parser::Parser::new().advance(&mut term, b"\x1b['|");
	assert_eq!(term.responses, [b"\x1b[0&w".to_vec()]);
}

#[test]
fn rows_count_from_the_top_of_what_is_shown() {
	// Scrolled back one line, rows still count from the top of the view,
	// as mouse reports do: the second row shown is row 2.
	let mut term = terminal(b"a\r\nb\r\nc\r\nd\x1b[1'z\x1b[1'{");
	term.scroll_offset = 1;
	let sent = input(
		&mut term,
		MouseButtonCode::Left,
		MouseAction::Press,
		at(1, 0),
	);
	assert_eq!(sent, Some(Some("\x1b[2;4;2;1;1&w".into())));
}

#[test]
fn releases_report_for_left_and_right() {
	let mut term = terminal(b"\x1b[1'z\x1b[1;3'{");
	input(
		&mut term,
		MouseButtonCode::Left,
		MouseAction::Press,
		at(0, 1),
	);
	let left_up = input(
		&mut term,
		MouseButtonCode::Left,
		MouseAction::Release,
		at(0, 1),
	);
	assert_eq!(left_up, Some(Some("\x1b[3;0;1;2;1&w".into())));
	input(
		&mut term,
		MouseButtonCode::Right,
		MouseAction::Press,
		at(2, 4),
	);
	let right_up = input(
		&mut term,
		MouseButtonCode::Right,
		MouseAction::Release,
		at(2, 4),
	);
	assert_eq!(right_up, Some(Some("\x1b[7;0;3;5;1&w".into())));
}

#[test]
fn motion_while_dragging_is_motion_whatever_the_button() {
	let mut term = terminal(b"\x1b[1'z\x1b[1;3'{");
	let dragged = input(
		&mut term,
		MouseButtonCode::Left,
		MouseAction::Motion,
		at(1, 1),
	);
	assert_eq!(dragged, Some(None));
}

#[test]
fn a_press_with_no_button_is_not_the_locators() {
	let mut term = terminal(b"\x1b[1'z\x1b[1'{");
	assert_eq!(
		input(
			&mut term,
			MouseButtonCode::None,
			MouseAction::Press,
			at(0, 0)
		),
		None
	);
}

#[test]
fn a_press_outside_the_grid_is_still_taken() {
	// Off the grid the click is the locator's, so it starts no selection,
	// but there is no position to report.
	let mut term = terminal(b"\x1b[1'z\x1b[1'{");
	assert_eq!(
		input(
			&mut term,
			MouseButtonCode::Left,
			MouseAction::Press,
			(2.0, 2.0)
		),
		Some(None)
	);
}

#[test]
fn the_last_pixel_of_a_cell_is_still_that_cell() {
	let mut term = terminal(b"\x1b[1'z\x1b[1'{");
	// Cell (0, 1) spans x 18..26 and y 20..36 on screen.
	let edge = (25.9, 35.9);
	let sent = input(&mut term, MouseButtonCode::Left, MouseAction::Press, edge);
	assert_eq!(sent, Some(Some("\x1b[2;4;1;2;1&w".into())));
}
