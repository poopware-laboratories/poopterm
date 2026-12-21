//! iTerm2 3.7's SetColors palette values (`i:N`).

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

#[test]
fn a_palette_index_sets_the_current_color() -> Result<(), &'static str> {
	let mut t = terminal();
	let red = t.indexed_color(1);
	t.clipboard_writes.clear();
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=red=i:1\x07");
	if t.color_overrides[1] != Some(red) {
		return Err("i:1 follows the active palette");
	}
	let green = t.indexed_color(2);
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=fg=i:2\x07");
	if t.default_fg != green {
		return Err("i:2 on the foreground follows the palette too");
	}
	Ok(())
}

#[test]
fn an_out_of_range_index_is_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	let before = t.default_fg;
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=fg=i:256\x07");
	if t.default_fg != before {
		return Err("u8 parsing drops 256");
	}
	Ok(())
}

#[test]
fn palette_indices_follow_the_palette_and_its_overrides() -> Result<(), &'static str> {
	let mut t = terminal();
	let old = t.indexed_color(3);
	Parser::new().advance(&mut t, b"\x1b]4;3;rgb:12/34/56\x07");
	let new = t.indexed_color(3);
	if new == old {
		return Err("OSC 4 changed the palette");
	}
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=red=i:3\x07");
	if t.color_overrides[3] != Some(new) {
		return Err("i:3 resolves after the override");
	}
	Ok(())
}

#[test]
fn every_ansi_index_can_be_named() -> Result<(), &'static str> {
	let mut t = terminal();
	for index in 0..16u8 {
		let request = format!("\x1b]1337;SetColors=red=i:{index}\x07");
		Parser::new().advance(&mut t, request.as_bytes());
		if t.color_overrides[1] != Some(t.indexed_color(index)) {
			return Err("all 16 ANSI slots work");
		}
	}
	Ok(())
}

#[test]
fn the_grayscale_and_cube_indices_work_as_values() -> Result<(), &'static str> {
	let mut t = terminal();
	for index in [16u8, 100, 231, 232, 255] {
		let request = format!("\x1b]1337;SetColors=fg=i:{index}\x07");
		Parser::new().advance(&mut t, request.as_bytes());
		if t.default_fg != t.indexed_color(index) {
			return Err("16-255 are palette values too");
		}
	}
	Ok(())
}

#[test]
fn an_alpha_suffix_is_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=fg=i:2@0.5\x07");
	if t.default_fg != t.indexed_color(2) {
		return Err("the color is opaque; only the alpha is dropped");
	}
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=fg=i:2@\x07");
	if t.default_fg != t.indexed_color(2) {
		return Err("an empty alpha is harmless");
	}
	Ok(())
}

#[test]
fn malformed_indices_are_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	let before = t.default_fg;
	for value in ["i:", "i:-1", "i:256", "i:0x10", "i: 3", "I:3", "i:3.0"] {
		let request = format!("\x1b]1337;SetColors=fg={value}\x07");
		Parser::new().advance(&mut t, request.as_bytes());
		if t.default_fg != before {
			return Err("only an integer 0-255 is an index");
		}
	}
	Ok(())
}

#[test]
fn a_hex_color_still_wins_over_the_index_parser() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b]1337;SetColors=fg=102030\x07");
	if t.default_fg != 0x102030 {
		return Err("plain hex is unchanged");
	}
	Ok(())
}
