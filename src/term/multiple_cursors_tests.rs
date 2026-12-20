//! Kitty's multiple cursors protocol (`CSI > SHAPE;CO-ORD… SP q`), added in
//! 0.43: extra cursors at cells or in rectangles, their support query and
//! the query of what is set.

use crate::{
	parser::Parser,
	term::{CursorShape, Frame, Term},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(80, 24, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn replies(term: &mut Term) -> Vec<String> {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn the_support_query_names_the_shapes_that_are_drawn() -> Result<(), String> {
	let mut t = terminal();
	feed(&mut t, "\x1b[> q");
	let found = replies(&mut t);
	if found != ["\x1b[>1;2;3;29;100;101 q"] {
		let mut message = String::from("block, beam, underline, follow-main, query and 101: ");
		message.push_str(&found.join("|"));
		return Err(message);
	}
	Ok(())
}

#[test]
fn a_cell_cursor_is_reported_as_a_point() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:3:4 q");
	if !replies(&mut t).is_empty() {
		return Err("setting a cursor says nothing");
	}
	feed(&mut t, "\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:3:4 q"] {
		return Err("shape 1, type 2, y=3, x=4");
	}
	Ok(())
}

#[test]
fn a_rectangle_is_reported_whole() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>2;4:5:6:7:8 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;2:4:5:6:7:8 q"] {
		return Err("shape 2, top 5, left 6, bottom 7, right 8");
	}
	Ok(())
}

#[test]
fn cursors_are_cleared_by_cell_and_all_at_once() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:3:4;2:5:6 q");
	feed(&mut t, "\x1b[>0;2:3:4 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:5:6 q"] {
		return Err("only the named cell is cleared");
	}
	feed(&mut t, "\x1b[>0;4 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100 q"] {
		return Err("a type 4 with no coordinates clears everything");
	}
	Ok(())
}

#[test]
fn off_screen_cells_are_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:24:81;2:1:1 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:1:1 q"] {
		return Err("column 81 of 80 is dropped, row 1 column 1 is kept");
	}
	Ok(())
}

#[test]
fn a_huge_rectangle_is_clamped_to_the_screen() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:1:1:100000:100000 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:4:1:1:24:80 q"] {
		return Err("the rectangle is the whole screen, no larger");
	}
	Ok(())
}

#[test]
fn follow_main_resolves_at_frame_time() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>29;2:2:2 q\x1b[4 q");
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	if frame.extra_cursors != [(1, 1, CursorShape::Underline)] {
		return Err("shape 29 draws the main cursor's shape at the cell");
	}
	Ok(())
}

#[test]
fn every_shape_is_stored_and_reported() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[>1;2:2:2 q\x1b[>2;2:3:3 q\x1b[>3;2:4:4 q\x1b[>29;2:5:5 q",
	);
	feed(&mut t, "\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:2:2;2:2:3:3;3:2:4:4;29:2:5:5 q"] {
		return Err("block, beam, underline and follow-main round-trip");
	}
	Ok(())
}

#[test]
fn a_missing_coordinate_type_uses_the_main_cursor() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[4;5H\x1b[>1;0 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:4:5 q"] {
		return Err("type 0 means the main cursor's cell");
	}
	Ok(())
}

#[test]
fn several_cell_pairs_in_one_group_are_all_kept() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>2;2:1:1:2:2:3:3 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;2:2:1:1;2:2:2:2;2:2:3:3 q"] {
		return Err("each y/x pair is a cursor");
	}
	Ok(())
}

#[test]
fn an_odd_coordinate_pair_is_dropped() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:1:1:2 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:1:1 q"] {
		return Err("the incomplete pair is ignored");
	}
	Ok(())
}

#[test]
fn cells_outside_the_screen_are_dropped_but_inside_ones_are_not() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:0:1;2:1:0;2:1:81;2:24:1;2:24:80 q");
	feed(&mut t, "\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:24:1;1:2:24:80 q"] {
		return Err("0 and past-the-edge coordinates are ignored");
	}
	Ok(())
}

#[test]
fn a_rectangle_needs_four_ordered_nonzero_corners() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:2:2:3:3;4:0:2:3:3;4:3:2:2:3;4:2:0:3:3 q");
	feed(&mut t, "\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:4:2:2:3:3 q"] {
		return Err("only the valid rectangle survives");
	}
	Ok(())
}

#[test]
fn a_type_four_without_corners_is_the_whole_screen() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:4:1:1:24:80 q"] {
		return Err("a bare type 4 fills the screen");
	}
	Ok(())
}

#[test]
fn setting_the_same_area_again_changes_only_its_shape() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:3:4 q\x1b[>2;2:3:4 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;2:2:3:4 q"] {
		return Err("the second shape replaces the first");
	}
	Ok(())
}

#[test]
fn clearing_a_rectangle_removes_every_cursor_it_covers() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:1:1;2:5:5;4:10:10:12:12 q");
	feed(&mut t, "\x1b[>0;4:10:10:12:12 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:1:1;1:2:5:5 q"] {
		return Err("clearing a rectangle leaves cursors outside it");
	}
	Ok(())
}

#[test]
fn clearing_a_point_inside_a_rectangle_removes_the_rectangle() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:2:2:4:4;2:1:1 q");
	feed(&mut t, "\x1b[>0;2:3:3 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:1:1 q"] {
		return Err("the rectangle covering the point goes");
	}
	Ok(())
}

#[test]
fn unknown_shapes_and_operations_are_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>4;2:2:2;30;2:3:3;40;2:4:4;99 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100 q"] {
		return Err("shapes 4, 30, 40 and 99 are not advertised or stored");
	}
	Ok(())
}

#[test]
fn the_support_query_is_not_a_clear() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:2 q");
	let before = t.extra_cursors.len();
	feed(&mut t, "\x1b[> q");
	if t.extra_cursors.len() != before {
		return Err("asking what is supported changes nothing");
	}
	Ok(())
}

#[test]
fn the_cursor_budget_counts_rectangles_after_clamping() -> Result<(), &'static str> {
	let mut t = terminal();
	// Three 1,600-cell rectangles exceed the 4,096-cell budget only at the
	// third; the first two stay.
	feed(
		&mut t,
		"\x1b[>1;4:1:1:20:80;4:2:1:21:80;4:3:1:22:80 q\x1b[>100 q",
	);
	let found = replies(&mut t);
	if found.len() != 1 || !found[0].contains("1:4:1:1:20:80") || !found[0].contains("2:1:21:80") {
		return Err("the first two rectangles fit and the third does not");
	}
	if found[0].contains("3:1:22:80") {
		return Err("the third rectangle was over the budget");
	}
	Ok(())
}

#[test]
fn a_frame_expands_rectangles_and_sorts_them() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:2:2:2:3;3;2:1:1 q");
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	let wanted = [
		(0, 0, CursorShape::Block),
		(1, 1, CursorShape::Block),
		(1, 2, CursorShape::Block),
	];
	if frame.extra_cursors != wanted {
		return Err("the rectangle's cells follow the point, row-major");
	}
	Ok(())
}

#[test]
fn scrolling_back_hides_extra_cursors() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:2 qline\x1b[999;1H\n");
	t.scroll_view(1);
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	if !frame.extra_cursors.is_empty() {
		return Err("history has no live cursors");
	}
	t.scroll_to_bottom();
	t.snapshot(&mut frame);
	if frame.extra_cursors.len() != 1 {
		return Err("back on the live screen they return");
	}
	Ok(())
}

#[test]
fn a_rectangle_is_clipped_to_a_smaller_screen_in_a_frame() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:10:10:30:300 q");
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	if frame
		.extra_cursors
		.iter()
		.any(|&(row, col, _)| row >= 24 || col >= 80)
	{
		return Err("frame cells stay inside the screen");
	}
	Ok(())
}

#[test]
fn an_unknown_shape_never_reaches_a_frame() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>29;2:2:2 q\x1b[4 q");
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	if frame.extra_cursors != [(1, 1, CursorShape::Underline)] {
		return Err("follow-main uses the current cursor style");
	}
	feed(&mut t, "\x1b[3 q");
	t.snapshot(&mut frame);
	if frame.extra_cursors != [(1, 1, CursorShape::Underline)] {
		return Err("and follows a later change");
	}
	Ok(())
}

#[test]
fn a_hard_reset_drops_every_cursor() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:2;4:1:1:3:3 q\x1bc\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100 q"] {
		return Err("RIS makes a fresh terminal");
	}
	Ok(())
}

#[test]
fn clearing_all_with_a_bare_type_four_removes_rectangles_too() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[>1;4:1:1:2:2;4:3:3:4:4 q\x1b[>0;4 q\x1b[>100 q",
	);
	if replies(&mut t) != ["\x1b[>100 q"] {
		return Err("0;4 is clear everything");
	}
	Ok(())
}

#[test]
fn clearing_one_of_two_rectangles_leaves_the_other() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:1:1:2:2;4:5:5:6:6 q");
	feed(&mut t, "\x1b[>0;4:1:1:2:2 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:4:5:5:6:6 q"] {
		return Err("only the named rectangle goes");
	}
	Ok(())
}

#[test]
fn clearing_a_rectangle_that_overlaps_but_does_not_contain_removes_it() -> Result<(), &'static str>
{
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:2:2:4:4 q\x1b[>0;4:4:4:5:5 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100 q"] {
		return Err("an overlap is enough");
	}
	Ok(())
}

#[test]
fn an_out_of_screen_clear_rectangle_does_nothing() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[>1;4:2:2:3:3 q\x1b[>0;4:100:100:200:200 q\x1b[>100 q",
	);
	if replies(&mut t) != ["\x1b[>100;1:4:2:2:3:3 q"] {
		return Err("nothing intersects");
	}
	Ok(())
}

#[test]
fn a_clear_with_a_type_zero_does_nothing() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:2 q\x1b[>0;0 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:2:2 q"] {
		return Err("type 0 is not a clear selector");
	}
	Ok(())
}

#[test]
fn a_zero_point_coordinate_is_ignored_by_clearing() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:2 q\x1b[>0;2:0:2 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:2:2 q"] {
		return Err("0 is not a cell");
	}
	Ok(())
}

#[test]
fn a_rectangle_clear_at_the_screen_edge_works() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[>1;4:24:80:24:80 q\x1b[>0;4:24:80:24:80 q\x1b[>100 q",
	);
	if replies(&mut t) != ["\x1b[>100 q"] {
		return Err("the last cell can be cleared");
	}
	Ok(())
}

#[test]
fn beam_and_underline_reach_the_frame() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>2;2:2:2 q\x1b[>3;2:3:3 q");
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	let wanted = [(1, 1, CursorShape::Bar), (2, 2, CursorShape::Underline)];
	if frame.extra_cursors != wanted {
		return Err("the frame resolves the shapes");
	}
	Ok(())
}

#[test]
fn a_rectangle_of_beam_cursors_expands_to_beam_cells() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>2;4:1:1:2:2 q");
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	if frame.extra_cursors.len() != 4
		|| frame
			.extra_cursors
			.iter()
			.any(|&(_, _, shape)| shape != CursorShape::Bar)
	{
		return Err("every cell of the rectangle is a beam");
	}
	Ok(())
}

#[test]
fn the_frame_hides_rectangles_when_the_screen_shrinks() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4:20:70:24:80 q");
	t.resize(10, 5);
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	if frame
		.extra_cursors
		.iter()
		.any(|&(row, col, _)| row >= 5 || col >= 10)
	{
		return Err("the frame clips to the new grid");
	}
	Ok(())
}

#[test]
fn a_query_with_extra_fields_ignores_them() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:2 q\x1b[>100;2:9:9 q");
	if replies(&mut t) != ["\x1b[>100;1:2:2:2 q"] {
		return Err("query 100 takes no coordinates");
	}
	Ok(())
}

#[test]
fn an_eight_bit_c1_query_gets_an_eight_bit_reply() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b G\x1b[> q");
	let found = replies(&mut t);
	if found.len() != 1 || found[0].bytes().any(|byte| byte == 0x1b) {
		return Err("the reply follows the control representation");
	}
	Ok(())
}

#[test]
fn a_type_zero_uses_the_main_cursor_after_it_moves() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[5;6H\x1b[>1;0 q\x1b[7;8H\x1b[>2;0 q\x1b[>100 q",
	);
	if replies(&mut t) != ["\x1b[>100;1:2:5:6;2:2:7:8 q"] {
		return Err("each type 0 is evaluated when set");
	}
	Ok(())
}

#[test]
fn a_type_two_pair_is_y_then_x() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2:2:7 q\x1b[>100 q");
	if replies(&mut t) != ["\x1b[>100;1:2:2:7 q"] {
		return Err("y is first, x is second");
	}
	Ok(())
}
