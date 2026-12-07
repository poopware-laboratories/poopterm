//! VT52 mode: DECANM (`CSI ? 2 l`) enters it, `ESC <` leaves it. Inside,
//! only the VT52's escapes work: cursor moves, direct addressing
//! (`ESC Y row col`, each offset by 32), erasing, reverse line feed, the
//! graphics set, keypad modes and identify (`ESC Z`, answered `ESC / Z`).
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn text(term: &Term) -> Vec<String> {
	(0..term.rows)
		.map(|y| {
			term.grid[y]
				.iter()
				.map(|cell| cell.ch)
				.collect::<String>()
				.trim_end()
				.to_owned()
		})
		.collect()
}

/// A terminal in VT52 mode with the cursor at row `y`, column `x` (from 0).
fn vt52_at(x: usize, y: usize) -> Term {
	let mut t = terminal();
	feed(&mut t, &format!("\x1b[{};{}H\x1b[?2l", y + 1, x + 1));
	t
}

#[test]
fn decanm_reset_enters_vt52_mode_and_esc_less_than_leaves_it() {
	let mut t = terminal();
	assert!(!t.vt52.on);
	feed(&mut t, "\x1b[?2l");
	assert!(t.vt52.on);
	feed(&mut t, "\x1b<");
	assert!(!t.vt52.on);
}

#[test]
fn decrqm_reports_ansi_mode_as_set() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2$p");
	assert_eq!(t.responses.pop().unwrap(), b"\x1b[?2;1$y");
	feed(&mut t, "\x1b[?2h\x1b[?2$p");
	assert_eq!(
		t.responses.pop().unwrap(),
		b"\x1b[?2;1$y",
		"setting it changes nothing"
	);
}

#[test]
fn cursor_escapes_move_one_cell_and_stop_at_the_edges() {
	let mut t = vt52_at(4, 2);
	feed(&mut t, "\x1bA");
	assert_eq!((t.cx, t.cy), (4, 1));
	feed(&mut t, "\x1bB\x1bB");
	assert_eq!((t.cx, t.cy), (4, 3));
	feed(&mut t, "\x1bC");
	assert_eq!((t.cx, t.cy), (5, 3));
	feed(&mut t, "\x1bD\x1bD");
	assert_eq!((t.cx, t.cy), (3, 3));
	feed(&mut t, "\x1bB\x1bB\x1bD\x1bD\x1bD\x1bD\x1bD");
	assert_eq!((t.cx, t.cy), (0, 3), "bottom and left edges");
	feed(&mut t, "\x1bA\x1bA\x1bA\x1bA\x1bA");
	assert_eq!(t.cy, 0, "top edge, without scrolling");
	assert_eq!(text(&t), ["", "", "", ""]);
	feed(&mut t, "\x1bH");
	assert_eq!((t.cx, t.cy), (0, 0));
}

#[test]
fn direct_addressing_takes_row_and_column_offset_by_32() {
	let mut t = vt52_at(0, 0);
	feed(&mut t, "\x1bY\"%x");
	assert_eq!(text(&t)[2], "     x");
	feed(&mut t, "\x1bY  ");
	assert_eq!((t.cx, t.cy), (0, 0));
	feed(&mut t, "\x1bY#)");
	assert_eq!((t.cx, t.cy), (9, 3), "the last row and column");
}

#[test]
fn addresses_past_the_screen_keep_the_row_or_take_the_last_column() {
	let mut t = vt52_at(3, 1);
	feed(&mut t, "\x1bY$\"");
	assert_eq!(
		(t.cx, t.cy),
		(2, 1),
		"row 4 is past the bottom: the row stays"
	);
	feed(&mut t, "\x1bY!~");
	assert_eq!((t.cx, t.cy), (9, 1), "column 94: the last column");
}

#[test]
fn an_address_split_across_reads_still_applies() {
	let mut t = vt52_at(0, 0);
	let mut parser = Parser::new();
	for piece in ["\x1b", "Y", "\"", "%"] {
		parser.advance(&mut t, piece.as_bytes());
	}
	assert_eq!((t.cx, t.cy), (5, 2));
	parser.advance(&mut t, b"ab");
	assert_eq!(text(&t)[2], "     ab", "printing goes on after the address");
}

#[test]
fn controls_inside_an_address_still_work() {
	let mut t = vt52_at(4, 0);
	feed(&mut t, "\x1bY\r\"%");
	assert_eq!((t.cx, t.cy), (5, 2));
}

#[test]
fn erasing_to_the_end_of_the_line_and_of_the_screen() {
	let mut t = terminal();
	feed(
		&mut t,
		"abcdefghij\r\nklmnopqrst\r\nuvwxyz\x1b[?2l\x1bY!$\x1bK",
	);
	assert_eq!(text(&t), ["abcdefghij", "klmn", "uvwxyz", ""]);
	feed(&mut t, "\x1bY  \x1bC\x1bJ");
	assert_eq!(text(&t), ["a", "", "", ""]);
}

#[test]
fn reverse_line_feed_scrolls_down_at_the_top() {
	let mut t = terminal();
	feed(&mut t, "top\r\nnext\x1b[?2l\x1bI");
	assert_eq!(t.cy, 0);
	feed(&mut t, "\x1bI");
	assert_eq!(text(&t), ["", "top", "next", ""]);
}

#[test]
fn graphics_mode_draws_lines_and_ends_with_esc_g() {
	let mut t = vt52_at(0, 0);
	feed(&mut t, "\x1bFqx\x1bGqx");
	assert_eq!(text(&t)[0], "─│qx");
}

#[test]
fn identify_answers_esc_slash_z() {
	let mut t = vt52_at(0, 0);
	feed(&mut t, "\x1bZ");
	assert_eq!(t.responses, [b"\x1b/Z".to_vec()]);
}

#[test]
fn keypad_modes_switch_as_in_ansi_mode() {
	let mut t = vt52_at(0, 0);
	feed(&mut t, "\x1b=");
	assert!(t.application_keypad);
	feed(&mut t, "\x1b>");
	assert!(!t.application_keypad);
}

#[test]
fn ansi_sequences_do_nothing_in_vt52_mode() {
	let mut t = vt52_at(2, 1);
	// (`ESC D` is VT52 cursor left, so it is not among them.)
	feed(&mut t, "\x1b[4;4H\x1b[2J\x1b[5n\x1b7\x1bE\x1bM\x1bc\x1b(0");
	assert_eq!((t.cx, t.cy), (2, 1));
	assert!(t.responses.is_empty());
	assert!(t.vt52.on, "not even RIS leaves");
	feed(&mut t, "q");
	assert_eq!(text(&t)[1], "  q", "no line drawing was designated");
}

#[test]
fn text_and_controls_still_print_and_move() {
	let mut t = vt52_at(0, 0);
	feed(&mut t, "ab\r\ncd\x08e\té");
	assert_eq!(text(&t), ["ab", "ce      é", "", ""]);
}

#[test]
fn leaving_vt52_mode_restores_ansi_sequences_and_ascii() {
	let mut t = vt52_at(0, 0);
	feed(&mut t, "\x1bF\x1b<\x1b[2;3Hq");
	assert_eq!(text(&t)[1], "  q", "graphics end with VT52 mode");
	assert!(!t.vt52.on);
}

#[test]
fn ris_from_ansi_mode_and_decstr_leave_ansi_mode_alone() {
	let mut t = terminal();
	feed(&mut t, "\x1b[!p\x1bc");
	assert!(!t.vt52.on);
}

#[test]
fn a_character_beyond_ascii_ends_an_address_and_prints() {
	for split in [false, true] {
		let mut t = vt52_at(1, 1);
		if split {
			let mut parser = Parser::new();
			parser.advance(&mut t, b"\x1bY\"");
			parser.advance(&mut t, "é".as_bytes());
			parser.advance(&mut t, b"x");
		} else {
			feed(&mut t, "\x1bY\"éx");
		}
		assert_eq!(text(&t)[1], " éx", "split: {split}");
		assert_eq!(t.vt52.address, crate::term::vt52::Address::None);
	}
}

#[test]
fn another_escape_ends_an_address() {
	let mut t = vt52_at(3, 2);
	feed(&mut t, "\x1bY\x1bAab");
	assert_eq!(text(&t)[1], "   ab");
	let mut t = vt52_at(3, 2);
	feed(&mut t, "\x1bY\"\x1bBab");
	assert_eq!(text(&t)[3], "   ab", "after the row too");
}

#[test]
fn addresses_and_moves_end_a_pending_wrap() {
	for (moves, x, y) in [
		("\x1bY! ", 0, 1),
		("\x1bD", 8, 0),
		("\x1bB", 9, 1),
		("\x1bH", 0, 0),
	] {
		let mut t = terminal();
		feed(&mut t, "0123456789\x1b[?2l");
		assert!(t.wrap_pending);
		feed(&mut t, moves);
		assert!(!t.wrap_pending, "{moves:?}");
		assert_eq!((t.cx, t.cy), (x, y), "{moves:?}");
	}
}

#[test]
fn addresses_ignore_the_margins() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2;3r\x1b[?2l\x1bY#$");
	assert_eq!((t.cx, t.cy), (4, 3), "below the scrolling region");
}

#[test]
fn erases_fill_with_the_current_background_as_ed_and_el_do() {
	let mut ansi = terminal();
	feed(
		&mut ansi,
		"abcdefghij\r\nklmnopqrst\x1b[44m\x1b[1;5H\x1b[K\x1b[2;3H\x1b[J",
	);
	let mut vt52 = terminal();
	feed(
		&mut vt52,
		"abcdefghij\r\nklmnopqrst\x1b[44m\x1b[?2l\x1bY $\x1bK\x1bY!\"\x1bJ",
	);
	assert!(ansi.grid[0] == vt52.grid[0]);
	assert!(ansi.grid[1] == vt52.grid[1]);
	assert!(ansi.grid[3] == vt52.grid[3]);
}

#[test]
fn graphics_mode_works_while_g1_is_shifted_in() {
	let mut t = terminal();
	feed(&mut t, "\x1b)A\x0e\x1b[?2l\x1bFq");
	assert_eq!(text(&t)[0], "─");
	feed(&mut t, "\x1bG\x1b<q");
	assert_eq!(text(&t)[0], "─q");
}

#[test]
fn esc_g_without_esc_f_leaves_a_designated_g0_alone() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1b[?2l\x1bGq\x1b<q");
	assert_eq!(text(&t)[0], "──");
}

#[test]
fn xtrestore_of_a_reset_decanm_enters_vt52_mode() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2s\x1b[?2r");
	assert!(!t.vt52.on, "saved as set");
	feed(&mut t, "\x1b[?2l\x1b<\x1b[?2l");
	assert!(t.vt52.on);
}

#[test]
fn unknown_and_intermediate_escapes_change_nothing() {
	let mut t = vt52_at(4, 2);
	feed(&mut t, "\x1bV\x1bW\x1bX\x1b^\x1b1\x1b#8");
	assert_eq!((t.cx, t.cy), (4, 2));
	assert_eq!(text(&t), ["", "", "", ""], "no alignment pattern");
	// With an intermediate, `ESC SP Y` is no address: its bytes print.
	feed(&mut t, "\x1b Y\"\"");
	assert_eq!(text(&t)[2], "    \"\"");
}

#[test]
fn other_modes_in_the_same_sequence_still_apply() {
	for sequence in ["\x1b[?2;7l", "\x1b[?7;2l"] {
		let mut t = terminal();
		feed(&mut t, sequence);
		assert!(t.vt52.on, "{sequence:?}");
		assert!(!t.auto_wrap, "{sequence:?}");
	}
}

#[test]
fn an_address_in_the_middle_of_text_moves_between_its_halves() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2lab\x1bY\"%cd\x1bY  e");
	assert_eq!(text(&t), ["eb", "", "     cd", ""]);
	assert_eq!((t.cx, t.cy), (1, 0));
}

#[test]
fn reverse_line_feed_below_the_top_only_moves_up() {
	let mut t = terminal();
	feed(&mut t, "a\r\nb\r\nc\x1b[?2l\x1bI\x1bI");
	assert_eq!((t.cx, t.cy), (1, 0));
	assert_eq!(text(&t), ["a", "b", "c", ""]);
}

#[test]
fn line_feeds_at_the_bottom_still_scroll() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2l\x1bY# last\n\rnew");
	assert_eq!(text(&t), ["", "", "last", "new"]);
}

#[test]
fn identify_does_not_answer_in_ansi_mode_or_after_leaving() {
	let mut t = terminal();
	feed(&mut t, "\x1bZ\x1b[?2l\x1b<\x1bZ");
	assert!(t.responses.iter().all(|reply| reply != b"\x1b/Z"));
}
