//! XTSMGRAPHICS (`CSI ? Pi ; Pa ; Pv S`).

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	let mut term = Term::new(80, 24, Theme::from_kind(ThemeKind::Poop), "/".into());
	(term.cell_width, term.cell_height) = (10, 20);
	term
}

fn replies(term: &mut Term, bytes: &str) -> Vec<String> {
	Parser::new().advance(term, bytes.as_bytes());
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn the_color_register_count_is_reported() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?1;1S") != ["\x1b[?1;0;256S"] {
		return Err("256 color registers");
	}
	if replies(&mut t, "\x1b[?1;4S") != ["\x1b[?1;0;256S"] {
		return Err("the maximum is the same");
	}
	Ok(())
}

#[test]
fn the_sixel_geometry_is_the_screen_in_pixels() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?2;1S") != ["\x1b[?2;0;800;480S"] {
		return Err("the current geometry is 80x24 cells of 10x20 pixels");
	}
	if replies(&mut t, "\x1b[?2;2S") != ["\x1b[?2;0;800;480S"] {
		return Err("resetting keeps the screen's geometry");
	}
	if replies(&mut t, "\x1b[?2;4S") != ["\x1b[?2;0;4096;4096S"] {
		return Err("the largest accepted image is 4096 by 4096");
	}
	Ok(())
}

#[test]
fn changing_the_geometry_is_refused() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?2;3;100;100S") != ["\x1b[?2;3S"] {
		return Err("the geometry is the window's, not the program's");
	}
	if replies(&mut t, "\x1b[?1;3;128S") != ["\x1b[?1;3S"] {
		return Err("color registers cannot be changed either");
	}
	Ok(())
}

#[test]
fn unknown_items_and_actions_are_errors() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?3;1S") != ["\x1b[?3;1S"] {
		return Err("ReGIS is not supported, so the item is the error");
	}
	if replies(&mut t, "\x1b[?2;9S") != ["\x1b[?2;2S"] {
		return Err("the action is the error");
	}
	Ok(())
}

#[test]
fn every_action_of_the_two_items_is_answered() -> Result<(), &'static str> {
	let cases = [
		("\x1b[?1;1S", "\x1b[?1;0;256S"),
		("\x1b[?1;2S", "\x1b[?1;0;256S"),
		("\x1b[?1;3S", "\x1b[?1;3S"),
		("\x1b[?1;4S", "\x1b[?1;0;256S"),
		("\x1b[?1;9S", "\x1b[?1;2S"),
		("\x1b[?2;1S", "\x1b[?2;0;800;480S"),
		("\x1b[?2;2S", "\x1b[?2;0;800;480S"),
		("\x1b[?2;3S", "\x1b[?2;3S"),
		("\x1b[?2;4S", "\x1b[?2;0;4096;4096S"),
		("\x1b[?2;9S", "\x1b[?2;2S"),
	];
	for (request, want) in cases {
		let mut t = terminal();
		if replies(&mut t, request) != [want] {
			return Err("the action table is fixed");
		}
	}
	Ok(())
}

#[test]
fn a_missing_action_is_an_error_in_the_action() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?2S") != ["\x1b[?2;2S"] {
		return Err("no action means action 0, which is unknown");
	}
	Ok(())
}

#[test]
fn a_missing_item_is_an_error_in_the_item() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?S") != ["\x1b[?0;1S"] {
		return Err("no item means item 0, which is unknown");
	}
	Ok(())
}

#[test]
fn the_geometry_follows_the_cell_size_and_grid() -> Result<(), &'static str> {
	let mut t = terminal();
	t.resize(40, 12);
	(t.cell_width, t.cell_height) = (7, 11);
	if replies(&mut t, "\x1b[?2;1S") != ["\x1b[?2;0;280;132S"] {
		return Err("40x12 cells of 7x11 pixels");
	}
	Ok(())
}

#[test]
fn the_geometry_is_capped_at_the_u16_parameter_limit() -> Result<(), &'static str> {
	let mut t = terminal();
	t.resize(5000, 5000);
	(t.cell_width, t.cell_height) = (1000, 1000);
	if replies(&mut t, "\x1b[?2;1S") != ["\x1b[?2;0;65535;65535S"] {
		return Err("parameters saturate instead of wrapping");
	}
	Ok(())
}

#[test]
fn the_reply_uses_c1_when_asked() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b G\x1b[?1;1S");
	let replies = std::mem::take(&mut t.responses);
	if replies != ["\u{9b}?1;0;256S".as_bytes().to_vec()] {
		return Err("S8C1T makes the reply use C1 CSI");
	}
	Ok(())
}

#[test]
fn a_setting_with_values_does_not_change_the_geometry() -> Result<(), &'static str> {
	let mut t = terminal();
	replies(&mut t, "\x1b[?2;3;10;20S");
	if replies(&mut t, "\x1b[?2;1S") != ["\x1b[?2;0;800;480S"] {
		return Err("the refused setting left the screen alone");
	}
	Ok(())
}

#[test]
fn extra_parameters_are_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b[?1;1;9;9;9S") != ["\x1b[?1;0;256S"] {
		return Err("only the item and action matter");
	}
	Ok(())
}
