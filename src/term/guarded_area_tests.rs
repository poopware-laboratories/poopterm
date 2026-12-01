//! ISO guarded areas: SPA (`ESC V`) and EPA (`ESC W`) protect the characters
//! printed between them, and ED, EL and ECH then spare them.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(5, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// The screen as text, one string per row.
fn screen(term: &Term) -> Vec<String> {
	(0..term.rows)
		.map(|y| {
			term.grid[y]
				.iter()
				.filter(|cell| cell.width != 0)
				.map(|cell| cell.ch)
				.collect()
		})
		.collect()
}

/// Rows `abcde`, `fghij` and `klmno`, with `c`, `h` and `m` in guarded
/// areas, and the cursor on the `h`.
fn guarded() -> Term {
	let mut t = terminal();
	for (before, middle, after) in [("ab", 'c', "de"), ("fg", 'h', "ij"), ("kl", 'm', "no")] {
		feed(&mut t, &format!("{before}\x1bV{middle}\x1bW{after}"));
	}
	feed(&mut t, "\x1b[2;3H");
	t
}

#[test]
fn ed_spares_guarded_characters() {
	for (mode, expected) in [
		("", ["abcde", "fgh  ", "  m  "]),
		("0", ["abcde", "fgh  ", "  m  "]),
		("1", ["  c  ", "  hij", "klmno"]),
		("2", ["  c  ", "  h  ", "  m  "]),
	] {
		let mut t = guarded();
		feed(&mut t, &format!("\x1b[{mode}J"));
		assert_eq!(screen(&t), expected, "ED {mode:?}");
	}
}

#[test]
fn el_spares_guarded_characters_on_the_cursor_line() {
	for (mode, expected) in [
		("0", ["abcde", "fgh  ", "klmno"]),
		("1", ["abcde", "  hij", "klmno"]),
		("2", ["abcde", "  h  ", "klmno"]),
	] {
		let mut t = guarded();
		feed(&mut t, &format!("\x1b[{mode}K"));
		assert_eq!(screen(&t), expected, "EL {mode}");
	}
}

#[test]
fn ech_spares_guarded_characters() {
	// esctest's ECH_respectsISOProtection.
	let mut t = terminal();
	feed(&mut t, "ab\x1bVc\x1bW\x1b[H\x1b[3X");
	assert_eq!(screen(&t)[0], "  c  ");
	// The count still covers the guarded cell: `d` stays.
	feed(&mut t, "\x1b[1;5Hd\x1b[1;2H\x1b[2X");
	assert_eq!(screen(&t)[0], "  c d");
}

#[test]
fn ed_from_the_start_of_the_line_spares_the_guarded_character() {
	// esctest's ED_respectsISOProtection.
	let mut t = terminal();
	feed(&mut t, "ab\x1bVc\x1bW\x1b[H\x1b[J");
	assert_eq!(screen(&t), ["  c  ", "     ", "     "]);
}

#[test]
fn epa_ends_the_guarded_area() {
	let mut t = terminal();
	feed(&mut t, "\x1bVa\x1bWb\x1bVc\x1bWd\x1b[2K");
	assert_eq!(screen(&t)[0], "a c  ");
}

#[test]
fn unguarded_erased_cells_take_the_current_background_as_ed_does() {
	let mut t = guarded();
	feed(&mut t, "\x1b[44m\x1b[2K");
	let row = &t.grid[1];
	assert_eq!(row[0].bg, t.bg, "erased cells take the background");
	assert_ne!(row[2].bg, t.bg, "the guarded cell keeps its own");
	assert_eq!(row[2].ch, 'h');
}

#[test]
fn without_guarded_characters_the_erase_matches_a_plain_one() {
	for erase in [
		"\x1b[J", "\x1b[1J", "\x1b[2J", "\x1b[K", "\x1b[1K", "\x1b[2K", "\x1b[3X",
	] {
		let setup = "\x1b[41mabcde\x1b[42mfg\x1b[43m界ij\x1b[44mklmno\x1b[2;3H\x1b[45m";
		let mut plain = terminal();
		feed(&mut plain, &format!("{setup}{erase}"));
		let mut iso = terminal();
		feed(&mut iso, &format!("\x1bV\x1bW{setup}{erase}"));
		for y in 0..3 {
			assert_eq!(iso.grid[y], plain.grid[y], "{erase:?} row {y}");
		}
	}
}

#[test]
fn dec_protection_does_not_guard_against_plain_erases() {
	// DECSCA switches back to DEC protection, which ED ignores, even for
	// characters an earlier SPA protected.
	let mut t = terminal();
	feed(&mut t, "\x1bVa\x1bW\x1b[1\"qb\x1b[0\"q\x1b[2K");
	assert_eq!(screen(&t)[0], "     ");
}

#[test]
fn decsed_and_decsel_spare_guarded_characters_as_xterm_does() {
	let mut t = guarded();
	feed(&mut t, "\x1b[?2J");
	assert_eq!(screen(&t), ["  c  ", "  h  ", "  m  "]);
	let mut t = guarded();
	feed(&mut t, "\x1b[?2K");
	assert_eq!(screen(&t)[1], "  h  ");
}

#[test]
fn resets_end_the_guarded_mode() {
	for reset in ["\x1b[!p", "\x1bc"] {
		let mut t = guarded();
		feed(&mut t, &format!("{reset}\x1b[2;1H\x1b[2K"));
		assert_eq!(screen(&t)[1], "     ", "{reset:?}");
	}
}

#[test]
fn overwriting_a_guarded_character_outside_the_area_unguards_it() {
	let mut t = guarded();
	feed(&mut t, "\x1b[2;3Hx\x1b[2K");
	assert_eq!(screen(&t)[1], "     ");
}

#[test]
fn guarded_wide_characters_stay_whole_and_unguarded_ones_go_whole() {
	let mut t = terminal();
	feed(&mut t, "\x1bV界\x1bW世\x1b[1;2H\x1b[2K");
	assert_eq!(screen(&t)[0], "界   ");
	assert_eq!((t.grid[0][0].width, t.grid[0][1].width), (2, 0));
	assert_eq!((t.grid[0][2].width, t.grid[0][3].width), (1, 1));
}

#[test]
fn an_erase_starting_inside_an_unguarded_wide_character_takes_all_of_it() {
	let mut t = terminal();
	feed(&mut t, "\x1bVa\x1bW世b\x1b[1;3H\x1b[K");
	assert_eq!(screen(&t)[0], "a    ");
	let mut t = terminal();
	feed(&mut t, "世\x1bVa\x1bW\x1b[1;1H\x1b[1K");
	assert_eq!(screen(&t)[0], "  a  ");
}

#[test]
fn ed_2_on_a_guarded_screen_keeps_the_scrollback() {
	let mut t = guarded();
	feed(&mut t, "\x1b[3;1H\n\n");
	assert!(!t.scrollback.is_empty());
	let history = t.scrollback.len();
	feed(&mut t, "\x1b[2J");
	assert_eq!(t.scrollback.len(), history);
}

#[test]
fn spa_and_epa_split_across_reads() {
	let mut t = terminal();
	let mut parser = Parser::new();
	for part in ["a\x1b", "Vb\x1b", "Wc\x1b[1", ";1H\x1b[2K"] {
		parser.advance(&mut t, part.as_bytes());
	}
	assert_eq!(screen(&t)[0], " b   ");
}

#[test]
fn the_guarded_mode_is_saved_with_the_cursor() {
	// DECSC saves the protection, DECRC brings back what it guards against.
	let mut t = terminal();
	feed(&mut t, "\x1bV\x1b7\x1b[1\"q\x1b8a\x1bW\x1b[2K");
	assert_eq!(screen(&t)[0], "a    ");
}
