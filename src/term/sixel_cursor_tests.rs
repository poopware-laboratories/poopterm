//! xterm's Sixel cursor mode (`?8452`).

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	let mut term = Term::new(20, 10, Theme::from_kind(ThemeKind::Poop), "/".into());
	term.cell_height = 6;
	term
}

fn sixel(term: &mut Term) {
	Parser::new().advance(term, b"\x1bP7;1q#1;2;100;0;0!12~\x1b\\");
}

#[test]
fn the_cursor_returns_to_column_one_by_default() -> Result<(), &'static str> {
	let mut t = terminal();
	sixel(&mut t);
	if t.cx != 0 {
		return Err("the image leaves the cursor at the margin");
	}
	Ok(())
}

#[test]
fn mode_8452_leaves_the_cursor_right_of_the_image() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?8452h");
	sixel(&mut t);
	if t.cx != 2 {
		return Err("12 pixels is two cells wide");
	}
	Parser::new().advance(&mut t, b"\x1b[?8452l");
	sixel(&mut t);
	if t.cx != 0 {
		return Err("resetting the mode returns to column one");
	}
	Ok(())
}

fn sixel_at(term: &mut Term, col: u16) {
	Parser::new().advance(term, format!("\x1b[1;{col}H").as_bytes());
	Parser::new().advance(term, b"\x1bP7;1q#1;2;100;0;0!12~\x1b\\");
}

#[test]
fn the_mode_is_reported_and_starts_off() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?8452$p");
	let found = std::mem::take(&mut t.responses);
	if found != [b"\x1b[?8452;2$y".to_vec()] {
		return Err("the mode starts reset");
	}
	Parser::new().advance(&mut t, b"\x1b[?8452h\x1b[?8452$p");
	let found = std::mem::take(&mut t.responses);
	if found != [b"\x1b[?8452;1$y".to_vec()] {
		return Err("the mode can be set");
	}
	Ok(())
}

#[test]
fn the_cursor_lands_after_the_image_at_its_start_column() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?8452h");
	sixel_at(&mut t, 5);
	if t.cx != 6 {
		return Err("column 5 is 0-based 4, plus two cells");
	}
	Ok(())
}

#[test]
fn an_image_wider_than_the_screen_stops_at_the_last_column() -> Result<(), &'static str> {
	let mut t = terminal();
	t.resize(10, 10);
	t.cell_width = 1;
	Parser::new().advance(&mut t, b"\x1b[?8452h");
	sixel(&mut t);
	if t.cx != 9 {
		return Err("12 pixels at one pixel per cell is 12 cells, clamped to 9");
	}
	Ok(())
}

#[test]
fn without_sixel_scrolling_the_cursor_does_not_move() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?8452h\x1b[?80l");
	sixel_at(&mut t, 5);
	if t.cx != 4 {
		return Err("mode 80 off keeps the cursor where it was");
	}
	Ok(())
}

#[test]
fn a_later_plain_sixel_uses_mode_8452_too() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?8452h");
	sixel(&mut t);
	if t.cx != 2 {
		return Err("the first image moves the cursor");
	}
	sixel(&mut t);
	if t.cx != 4 {
		return Err("the next starts at the current column and moves right again");
	}
	Ok(())
}

#[test]
fn a_hard_reset_clears_the_mode() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?8452h\x1bc\x1b[?8452$p");
	let found = std::mem::take(&mut t.responses);
	if found != [b"\x1b[?8452;2$y".to_vec()] {
		return Err("RIS resets it");
	}
	Ok(())
}
