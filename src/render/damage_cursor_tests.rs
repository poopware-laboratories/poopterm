//! Row damage for kitty's extra cursors: a partial redraw must erase them
//! where they were and draw them where they are, even on unchanged text.
use super::damage::{GridDamage, grid_damage};
use crate::{
	parser::Parser,
	term::{Frame, Term},
	theme::{Theme, ThemeKind},
};

/// A terminal with its main cursor hidden, so only extra cursors damage.
fn screen(cols: usize, rows: usize) -> (Term, Parser) {
	let mut term = Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	parser.advance(&mut term, b"\x1b[?25l");
	(term, parser)
}

fn frame(term: &Term) -> Frame {
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	frame
}

/// The damaged rows after `input`, with scrolling allowed.
fn damage_after(term: &mut Term, parser: &mut Parser, input: &str) -> GridDamage {
	let before = frame(term);
	parser.advance(term, input.as_bytes());
	grid_damage(&before, &frame(term), true).unwrap()
}

fn rows(damage: &GridDamage) -> Vec<usize> {
	(0..damage.rows.len())
		.filter(|&row| damage.rows[row])
		.collect()
}

#[test]
fn adding_an_extra_cursor_damages_its_row() {
	let (mut term, mut parser) = screen(5, 4);
	let damage = damage_after(&mut term, &mut parser, "\x1b[>1;2:3:2 q");
	assert_eq!(rows(&damage), [2]);
}

#[test]
fn clearing_extra_cursors_damages_the_rows_they_were_on() {
	let (mut term, mut parser) = screen(5, 4);
	parser.advance(&mut term, b"\x1b[>1;2:1:1:4:5 q");
	let damage = damage_after(&mut term, &mut parser, "\x1b[>0;4 q");
	assert_eq!(rows(&damage), [0, 3]);
}

#[test]
fn a_new_shape_at_the_same_cell_damages_its_row() {
	let (mut term, mut parser) = screen(5, 4);
	parser.advance(&mut term, b"\x1b[>1;2:2:2 q");
	let damage = damage_after(&mut term, &mut parser, "\x1b[>2;2:2:2 q");
	assert_eq!(rows(&damage), [1]);
}

#[test]
fn a_rectangle_damages_every_row_it_covers() {
	let (mut term, mut parser) = screen(5, 5);
	let damage = damage_after(&mut term, &mut parser, "\x1b[>3;4:2:1:4:2 q");
	assert_eq!(rows(&damage), [1, 2, 3]);
}

#[test]
fn a_follow_main_cursor_damages_its_row_when_the_main_shape_changes() {
	let (mut term, mut parser) = screen(5, 4);
	parser.advance(&mut term, b"\x1b[>29;2:4:1 q");
	// DECSCUSR 6: a steady bar, which the extra cursor now follows.
	let damage = damage_after(&mut term, &mut parser, "\x1b[6 q");
	assert_eq!(rows(&damage), [3]);
}

#[test]
fn unchanged_extra_cursors_damage_nothing() {
	let (mut term, mut parser) = screen(5, 4);
	parser.advance(&mut term, b"\x1b[>1;2:2:2 q");
	let damage = damage_after(&mut term, &mut parser, "");
	assert!(damage.is_empty());
}

#[test]
fn text_scrolling_under_an_extra_cursor_damages_its_old_and_new_place() {
	// The cursor stays on screen row 3 while the text moves up one line:
	// the shifted pixels carry its old drawing to row 2.
	let (mut term, mut parser) = screen(3, 4);
	parser.advance(&mut term, b"1\r\n2\r\n3\r\n4\x1b[>1;2:3:3 q");
	let damage = damage_after(&mut term, &mut parser, "\r\n5");
	assert_eq!(damage.scroll, 1);
	assert_eq!(rows(&damage), [1, 2, 3]);
}
