//! The DEC locator, as xterm's ctlseqs describes it: DECELR
//! (`CSI Ps ; Pu ' z`) turns reports on, once or for good, in cells or
//! pixels; DECSLE (`CSI Pm ' {`) picks which button transitions report;
//! DECRQLP (`CSI Ps ' |`) asks where the locator is; DECEFR
//! (`CSI Pt ; Pl ; Pb ; Pr ' w`) reports once when it leaves a rectangle.
//! Every report is DECLRP, `CSI Pe ; Pb ; Pr ; Pc ; Pp & w`.
use crate::{
	parser::Parser,
	term::{
		Term,
		locator::{Button, LocatorEvent, LocatorPoint},
	},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 10, Theme::from_kind(ThemeKind::Poop), "/".into())
}

/// The replies to `bytes`, as text.
fn replies(term: &mut Term, bytes: &str) -> Vec<String> {
	Parser::new().advance(term, bytes.as_bytes());
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

/// Cell `(row, col)`, at pixel `(row * 10, col * 10)`.
fn at(row: usize, col: usize) -> Option<LocatorPoint> {
	Some(LocatorPoint {
		cell: (row, col),
		pixel: (row * 10, col * 10),
	})
}

/// What the terminal sends for `event` at `point`, as text.
fn event(term: &mut Term, point: Option<LocatorPoint>, event: LocatorEvent) -> Option<String> {
	term
		.locator_event(point, event)
		.map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn the_locator_starts_off_and_reports_nothing() {
	let mut term = terminal();
	assert!(!term.locator_on());
	assert_eq!(
		event(&mut term, at(2, 3), LocatorEvent::Press(Button::Left)),
		None
	);
	assert!(replies(&mut term, "\x1b['|").is_empty());
}

#[test]
fn a_request_reports_the_position_in_cells() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z");
	assert!(term.locator_on());
	event(&mut term, at(4, 7), LocatorEvent::Motion);
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[1;0;4;7;1&w"]);
	assert_eq!(replies(&mut term, "\x1b[1'|"), ["\x1b[1;0;4;7;1&w"]);
}

#[test]
fn pixel_units_report_pixels_and_cell_units_cells() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1;1'z");
	event(&mut term, at(4, 7), LocatorEvent::Motion);
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[1;0;40;70;1&w"]);
	replies(&mut term, "\x1b[1;2'z");
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[1;0;4;7;1&w"]);
}

#[test]
fn an_unknown_position_reports_the_locator_unavailable() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z");
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[0&w"]);
	event(&mut term, at(1, 1), LocatorEvent::Motion);
	event(&mut term, None, LocatorEvent::Motion);
	assert_eq!(
		replies(&mut term, "\x1b['|"),
		["\x1b[0&w"],
		"the pointer left the grid"
	);
}

#[test]
fn a_one_shot_locator_turns_off_after_its_report() {
	let mut term = terminal();
	replies(&mut term, "\x1b[2'z");
	event(&mut term, at(1, 1), LocatorEvent::Motion);
	assert_eq!(replies(&mut term, "\x1b['|").len(), 1);
	assert!(!term.locator_on());
	assert!(replies(&mut term, "\x1b['|").is_empty());
}

#[test]
fn button_transitions_report_only_when_selected() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z");
	let press = LocatorEvent::Press(Button::Left);
	let release = LocatorEvent::Release(Button::Left);
	assert_eq!(
		event(&mut term, at(2, 3), press),
		None,
		"DECSLE 0 is the default"
	);
	assert_eq!(event(&mut term, at(2, 3), release), None);
	replies(&mut term, "\x1b[1'{");
	assert_eq!(
		event(&mut term, at(2, 3), press).as_deref(),
		Some("\x1b[2;4;2;3;1&w")
	);
	assert_eq!(
		event(&mut term, at(2, 3), release),
		None,
		"ups are not selected"
	);
	replies(&mut term, "\x1b[2;3'{");
	assert_eq!(event(&mut term, at(2, 3), press), None);
	assert_eq!(
		event(&mut term, at(2, 3), release).as_deref(),
		Some("\x1b[3;0;2;3;1&w")
	);
}

#[test]
fn each_button_has_its_events_and_mask_bit() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1;3'{");
	let mut seen = Vec::new();
	for button in [Button::Left, Button::Middle, Button::Right] {
		seen.extend(event(&mut term, at(1, 1), LocatorEvent::Press(button)));
	}
	for button in [Button::Right, Button::Middle, Button::Left] {
		seen.extend(event(&mut term, at(1, 1), LocatorEvent::Release(button)));
	}
	// The mask holds the buttons down after each transition: right 1,
	// middle 2, left 4.
	let expected = [
		"\x1b[2;4;1;1;1&w",
		"\x1b[4;6;1;1;1&w",
		"\x1b[6;7;1;1;1&w",
		"\x1b[7;6;1;1;1&w",
		"\x1b[5;4;1;1;1&w",
		"\x1b[3;0;1;1;1&w",
	];
	assert_eq!(seen, expected);
}

#[test]
fn decsle_zero_drops_button_reports_and_the_filter() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1;3'{");
	event(&mut term, at(5, 5), LocatorEvent::Motion);
	replies(&mut term, "\x1b[4;4;6;6'w\x1b[0'{");
	assert_eq!(
		event(&mut term, at(5, 5), LocatorEvent::Press(Button::Left)),
		None
	);
	assert_eq!(event(&mut term, at(9, 9), LocatorEvent::Motion), None);
}

#[test]
fn leaving_the_filter_rectangle_reports_once() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[3;3;6;6'w");
	assert_eq!(
		event(&mut term, at(4, 4), LocatorEvent::Motion),
		None,
		"inside"
	);
	assert_eq!(
		event(&mut term, at(6, 6), LocatorEvent::Motion),
		None,
		"edges are inside"
	);
	assert_eq!(
		event(&mut term, at(7, 6), LocatorEvent::Motion).as_deref(),
		Some("\x1b[10;0;7;6;1&w")
	);
	assert_eq!(
		event(&mut term, at(9, 9), LocatorEvent::Motion),
		None,
		"the filter is spent"
	);
}

#[test]
fn omitted_filter_edges_are_the_locator_position() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z");
	event(&mut term, at(5, 5), LocatorEvent::Motion);
	// Only the bottom and right given: the rectangle is 5,5 to 8,8.
	replies(&mut term, "\x1b[;;8;8'w");
	assert_eq!(event(&mut term, at(8, 8), LocatorEvent::Motion), None);
	assert!(event(&mut term, at(4, 5), LocatorEvent::Motion).is_some());
}

#[test]
fn a_filter_in_pixels_compares_pixels() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1;1'z\x1b[30;30;60;60'w");
	assert_eq!(
		event(&mut term, at(5, 5), LocatorEvent::Motion),
		None,
		"pixel 50,50"
	);
	assert_eq!(
		event(&mut term, at(7, 5), LocatorEvent::Motion).as_deref(),
		Some("\x1b[10;0;70;50;1&w")
	);
}

#[test]
fn turning_the_locator_off_stops_everything() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1'{\x1b[0'z");
	assert!(!term.locator_on());
	assert_eq!(
		event(&mut term, at(1, 1), LocatorEvent::Press(Button::Left)),
		None
	);
	assert!(replies(&mut term, "\x1b['|").is_empty());
}

#[test]
fn reports_follow_eight_bit_controls() {
	let mut term = terminal();
	replies(&mut term, "\x1b G\x1b[1'z\x1b[1'{");
	assert_eq!(replies(&mut term, "\x1b['|"), ["\u{9b}0&w"]);
	assert_eq!(
		event(&mut term, at(1, 2), LocatorEvent::Press(Button::Right)).as_deref(),
		Some("\u{9b}6;1;1;2;1&w")
	);
}

#[test]
fn a_full_reset_turns_the_locator_off() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1bc");
	assert!(!term.locator_on());
}

#[test]
fn unknown_parameters_change_nothing() {
	let mut term = terminal();
	replies(&mut term, "\x1b[3'z\x1b[1;5'z");
	assert!(!term.locator_on(), "Ps 3 and Pu 5 are not defined");
	replies(&mut term, "\x1b[1'z\x1b[9'{\x1b[2'|");
	assert!(term.locator_on());
	assert!(term.responses.is_empty(), "DECRQLP 2 is not a request");
}

#[test]
fn decsle_without_parameters_means_zero() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1;3'{\x1b['{");
	assert_eq!(
		event(&mut term, at(1, 1), LocatorEvent::Press(Button::Left)),
		None
	);
	assert_eq!(
		event(&mut term, at(1, 1), LocatorEvent::Release(Button::Left)),
		None
	);
}

#[test]
fn a_filter_given_bottom_up_is_the_same_rectangle() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[6;6;3;3'w");
	assert_eq!(event(&mut term, at(4, 4), LocatorEvent::Motion), None);
	assert!(event(&mut term, at(2, 4), LocatorEvent::Motion).is_some());
}

#[test]
fn a_one_shot_locator_ends_after_a_button_report() {
	let mut term = terminal();
	replies(&mut term, "\x1b[2'z\x1b[1'{");
	assert!(event(&mut term, at(1, 1), LocatorEvent::Press(Button::Left)).is_some());
	assert!(!term.locator_on());
	assert_eq!(
		event(&mut term, at(1, 1), LocatorEvent::Press(Button::Right)),
		None
	);
}

#[test]
fn a_one_shot_locator_ends_after_a_filter_report() {
	let mut term = terminal();
	replies(&mut term, "\x1b[2'z\x1b[1;1;2;2'w");
	assert!(event(&mut term, at(5, 5), LocatorEvent::Motion).is_some());
	assert!(!term.locator_on());
}

#[test]
fn a_one_shot_locator_ends_after_reporting_it_is_unavailable() {
	let mut term = terminal();
	replies(&mut term, "\x1b[2'z");
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[0&w"]);
	assert!(!term.locator_on());
}

#[test]
fn a_request_carries_the_buttons_held() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z");
	event(&mut term, at(3, 2), LocatorEvent::Press(Button::Left));
	event(&mut term, at(3, 2), LocatorEvent::Press(Button::Right));
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[1;5;3;2;1&w"]);
}

#[test]
fn releasing_a_button_not_held_changes_no_bit() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[3'{");
	event(&mut term, at(1, 1), LocatorEvent::Press(Button::Middle));
	let up = event(&mut term, at(1, 1), LocatorEvent::Release(Button::Left));
	assert_eq!(up.as_deref(), Some("\x1b[3;2;1;1;1&w"), "middle stays held");
}

#[test]
fn a_press_outside_the_grid_reports_nothing_but_counts_the_button() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1'{");
	assert_eq!(
		event(&mut term, None, LocatorEvent::Press(Button::Left)),
		None
	);
	event(&mut term, at(2, 2), LocatorEvent::Motion);
	assert_eq!(replies(&mut term, "\x1b['|"), ["\x1b[1;4;2;2;1&w"]);
}

#[test]
fn motion_with_a_button_held_is_not_a_transition() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1;3'{");
	event(&mut term, at(1, 1), LocatorEvent::Press(Button::Left));
	assert_eq!(event(&mut term, at(4, 4), LocatorEvent::Motion), None);
}

#[test]
fn later_decsle_values_override_earlier_ones() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1;2;3'{");
	assert_eq!(
		event(&mut term, at(1, 1), LocatorEvent::Press(Button::Left)),
		None,
		"2 after 1"
	);
	assert!(event(&mut term, at(1, 1), LocatorEvent::Release(Button::Left)).is_some());
	// An undefined value among others is skipped.
	replies(&mut term, "\x1b[9;1'{");
	assert!(event(&mut term, at(1, 1), LocatorEvent::Press(Button::Left)).is_some());
}

#[test]
fn a_filter_with_all_edges_needs_no_position() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[2;2;4;4'w");
	assert_eq!(event(&mut term, at(3, 3), LocatorEvent::Motion), None);
	assert!(event(&mut term, at(3, 5), LocatorEvent::Motion).is_some());
}

#[test]
fn a_filter_missing_edges_without_a_position_is_ignored() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[2;2'w");
	assert_eq!(event(&mut term, at(9, 9), LocatorEvent::Motion), None);
}

#[test]
fn leaving_the_grid_keeps_the_filter_for_later() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[2;2;4;4'w");
	assert_eq!(event(&mut term, None, LocatorEvent::Motion), None);
	assert!(event(&mut term, at(8, 8), LocatorEvent::Motion).is_some());
}

#[test]
fn a_filter_report_carries_the_buttons_held() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z\x1b[1;1;2;2'w");
	event(&mut term, at(1, 1), LocatorEvent::Press(Button::Middle));
	let left = event(&mut term, at(3, 1), LocatorEvent::Motion);
	assert_eq!(left.as_deref(), Some("\x1b[10;2;3;1;1&w"));
}

#[test]
fn a_filter_report_in_eight_bit_form() {
	let mut term = terminal();
	replies(&mut term, "\x1b G\x1b[1'z\x1b[1;1;1;1'w");
	let left = event(&mut term, at(2, 1), LocatorEvent::Motion);
	assert_eq!(left.as_deref(), Some("\u{9b}10;0;2;1;1&w"));
}

#[test]
fn requests_zero_and_one_both_answer() {
	let mut term = terminal();
	replies(&mut term, "\x1b[1'z");
	assert_eq!(
		replies(&mut term, "\x1b[0'|\x1b[1'|"),
		["\x1b[0&w", "\x1b[0&w"]
	);
}

#[test]
fn switching_from_one_shot_to_on_keeps_it_on_after_a_report() {
	let mut term = terminal();
	replies(&mut term, "\x1b[2'z\x1b[1'z");
	event(&mut term, at(1, 1), LocatorEvent::Motion);
	assert_eq!(replies(&mut term, "\x1b['|").len(), 1);
	assert!(term.locator_on(), "the second DECELR replaced the one-shot");
	assert_eq!(replies(&mut term, "\x1b['|").len(), 1);
}
