//! The screen generation: it moves when the text on screen is replaced as
//! a whole (alternate screen switches, full resets, erasing the display or
//! the history), so a selection of the old text can be let go.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

/// Whether feeding `bytes` to a terminal that already took `before` moves
/// its screen generation.
fn moves(before: &str, bytes: &str) -> bool {
	let mut term = terminal();
	let mut parser = Parser::new();
	parser.advance(&mut term, before.as_bytes());
	let start = term.screen_generation;
	parser.advance(&mut term, bytes.as_bytes());
	term.screen_generation != start
}

#[test]
fn entering_and_leaving_the_alternate_screen_move_it() {
	for mode in ["?1049", "?1047", "?47"] {
		assert!(moves("", &format!("\x1b[{mode}h")), "{mode} entering");
		assert!(
			moves(&format!("\x1b[{mode}h"), &format!("\x1b[{mode}l")),
			"{mode} leaving"
		);
	}
}

#[test]
fn asking_for_the_screen_already_shown_does_not_move_it() {
	// Programs often repeat the mode they are in; the text stays.
	assert!(!moves("", "\x1b[?1049l"));
	assert!(!moves("\x1b[?1049h", "\x1b[?1049h"));
}

#[test]
fn erasing_the_display_or_the_history_moves_it() {
	assert!(moves("text", "\x1b[2J"));
	assert!(moves("text", "\x1b[3J"));
	// What `clear` sends.
	assert!(moves("text", "\x1b[H\x1b[2J\x1b[3J"));
	// iTerm2's ClearScrollback, and the selective erase of the history.
	assert!(moves("text", "\x1b]1337;ClearScrollback\x07"));
	assert!(moves("text", "\x1b[?3J"));
}

#[test]
fn erasing_part_of_the_display_does_not_move_it() {
	// Prompts and editors redraw parts of the screen all the time.
	for erase in [
		"\x1b[J", "\x1b[0J", "\x1b[1J", "\x1b[K", "\x1b[2K", "\x1b[?0J",
	] {
		assert!(!moves("text", erase), "{erase:?}");
	}
}

#[test]
fn ordinary_output_does_not_move_it() {
	let scrolling = "line\r\n".repeat(20);
	for bytes in [
		"more text",
		"\x1b[31mred\x1b[0m",
		"\r\n\r\n",
		"\x1b[5;1H\x1b[2L",
		&scrolling,
	] {
		assert!(!moves("text", bytes), "{bytes:?}");
	}
}

#[test]
fn a_full_reset_moves_it_and_it_never_goes_back() {
	let mut term = terminal();
	let mut parser = Parser::new();
	parser.advance(&mut term, b"\x1b[?1049h\x1b[?1049l");
	let before = term.screen_generation;
	assert!(before > 0);
	// RIS makes the terminal anew: the generation must not start over, or
	// it could come back to a value the UI already saw.
	parser.advance(&mut term, b"\x1bc");
	assert!(term.screen_generation > before);
}
