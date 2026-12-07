//! VT400 rectangle operations: DECFRA (`CSI Pc ; Pt ; Pl ; Pb ; Pr $ x`)
//! fills, DECERA (`$ z`) and DECSERA (`$ {`) erase, and DECCRA (`$ v`)
//! copies a rectangle of the screen; DECSACE (`CSI Ps * x`) chooses how
//! DECCARA and DECRARA read theirs.
use crate::{
	parser::Parser,
	term::{Cell, Term},
	theme::{Theme, ThemeKind},
};

fn terminal(cols: usize, rows: usize) -> Term {
	Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn ask(term: &mut Term, bytes: &str) -> Vec<String> {
	term.responses.clear();
	feed(term, bytes);
	let replies = term
		.responses
		.drain(..)
		.map(|r| String::from_utf8(r).unwrap());
	replies.collect()
}

/// The screen as text, one string per row, wide characters once.
fn screen(term: &Term) -> Vec<String> {
	(0..term.rows)
		.map(|y| {
			let row = term.grid[y].iter().filter(|cell| cell.width != 0);
			row.map(|cell| cell.ch).collect()
		})
		.collect()
}

/// Five columns and four rows of letters, `abcde` to `pqrst`, with the
/// cursor home.
fn letters() -> Term {
	let mut t = terminal(5, 4);
	feed(&mut t, "abcde\r\nfghij\r\nklmno\r\npqrst\x1b[H");
	t
}

/// The cell `sgr` prints `ch` as, to compare colors and attributes.
fn printed(sgr: &str, ch: char) -> Cell {
	let mut t = terminal(5, 4);
	feed(&mut t, &format!("{sgr}{ch}"));
	t.grid[0][0]
}

#[test]
fn decfra_fills_the_rectangle_with_the_character() {
	let mut t = letters();
	feed(&mut t, "\x1b[88;2;2;3;4$x");
	assert_eq!(screen(&t), ["abcde", "fXXXj", "kXXXo", "pqrst"]);
	assert_eq!((t.cx, t.cy), (0, 0), "the cursor does not move");
}

#[test]
fn decfra_fills_with_the_current_colors_and_attributes() {
	let mut t = letters();
	feed(&mut t, "\x1b[1;4;31;42m\x1b[88;1;1;1;1$x");
	assert_eq!(t.grid[0][0], printed("\x1b[1;4;31;42m", 'X'));
	assert_eq!(t.grid[0][1].ch, 'b');
}

#[test]
fn decfra_without_a_rectangle_fills_the_screen() {
	for rect in ["", ";0;0;0;0", ";;;;"] {
		let mut t = letters();
		feed(&mut t, &format!("\x1b[43{rect}$x"));
		assert_eq!(screen(&t), ["+++++"; 4], "{rect:?}");
	}
}

#[test]
fn decfra_takes_printable_latin1_and_fills_blanks_for_none() {
	for (fill, ch) in [
		("32", ' '),
		("126", '~'),
		("160", '\u{a0}'),
		("255", 'ÿ'),
		("0", ' '),
	] {
		let mut t = letters();
		feed(&mut t, &format!("\x1b[{fill};1;1;1;2$x"));
		assert_eq!(screen(&t)[0], format!("{ch}{ch}cde"), "{fill}");
	}
	let mut t = letters();
	feed(&mut t, "\x1b[;1;1;1;2$x");
	assert_eq!(screen(&t)[0], "  cde");
}

#[test]
fn decfra_ignores_control_and_out_of_range_characters() {
	for fill in ["1", "31", "127", "128", "159", "256", "65535"] {
		let mut t = letters();
		feed(&mut t, &format!("\x1b[{fill};1;1;4;5$x"));
		assert_eq!(screen(&t), screen(&letters()), "{fill}");
	}
}

#[test]
fn rectangles_past_the_screen_are_clipped_to_it() {
	let mut t = letters();
	feed(&mut t, "\x1b[88;3;4;65535;65535$x");
	assert_eq!(screen(&t), ["abcde", "fghij", "klmXX", "pqrXX"]);
}

#[test]
fn corners_past_the_screen_mean_its_last_row_or_column() {
	// VT510: a value past the page is taken as the page's size.
	for (rect, expected) in [
		("5;1;9;5", ["abcde", "fghij", "klmno", "XXXXX"]),
		("1;6;4;9", ["abcdX", "fghiX", "klmnX", "pqrsX"]),
	] {
		let mut t = letters();
		feed(&mut t, &format!("\x1b[88;{rect}$x"));
		assert_eq!(screen(&t), expected, "{rect}");
	}
}

#[test]
fn rectangles_ending_before_they_start_change_nothing() {
	for rect in ["3;1;2;5", "1;4;4;3"] {
		let mut t = letters();
		feed(
			&mut t,
			&format!("\x1b[88;{rect}$x\x1b[{rect}$z\x1b[{rect}${{"),
		);
		assert_eq!(screen(&t), screen(&letters()), "{rect}");
	}
}

#[test]
fn rectangles_ignore_the_margins_outside_origin_mode() {
	// esctest DECFRA_ignoresMargins: only origin mode moves rectangles.
	let mut t = letters();
	feed(&mut t, "\x1b[?69h\x1b[2;3r\x1b[2;3s\x1b[88;1;1;4;5$x");
	assert_eq!(screen(&t), ["XXXXX"; 4]);
}

#[test]
fn origin_mode_counts_rectangles_from_the_margins_and_clips_to_them() {
	// esctest DECFRA_respectsOriginMode.
	let mut t = letters();
	feed(
		&mut t,
		"\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[88;1;2;9;9$x",
	);
	assert_eq!(screen(&t), ["abcde", "fgXXj", "klXXo", "pqrst"]);
	let mut t = letters();
	feed(&mut t, "\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[88$x");
	assert_eq!(screen(&t), ["abcde", "fXXXj", "kXXXo", "pqrst"]);
}

#[test]
fn decfra_cuts_wide_characters_at_its_edges() {
	let mut t = terminal(6, 1);
	feed(&mut t, "猫猫猫\x1b[88;1;2;1;3$x");
	assert_eq!(screen(&t), [" XX 猫"]);
	assert!(t.grid[0][..4].iter().all(|cell| cell.width == 1));
}

#[test]
fn decera_erases_every_character_with_the_current_background() {
	let mut t = terminal(5, 4);
	feed(
		&mut t,
		"ab\x1b[1\"qcd\x1b[0\"qe\r\nfghij\x1b[44m\x1b[1;2;2;4$z",
	);
	assert_eq!(screen(&t), ["a   e", "f   j", "     ", "     "]);
	let blank = printed("\x1b[44m", ' ');
	assert_eq!(t.grid[0][2].bg, blank.bg);
	assert!(
		!t.extras.protected(t.grid[0][2].extra),
		"erased cells lose protection"
	);
}

#[test]
fn decera_without_a_rectangle_erases_the_screen() {
	let mut t = letters();
	feed(&mut t, "\x1b[$z");
	assert_eq!(screen(&t), ["     "; 4]);
}

#[test]
fn decsera_spares_protected_characters() {
	let mut t = terminal(5, 2);
	feed(&mut t, "ab\x1b[1\"qc\x1b[0\"qde\r\nfghij\x1b[1;1;2;4${");
	assert_eq!(screen(&t), ["  c e", "    j"]);
}

#[test]
fn decsera_spares_nothing_after_spa_until_decsca() {
	// esctest DECSERA_doesNotRespectISOProtect: xterm's DECSERA looks at
	// the protection in force, not at how each character was protected.
	let mut t = terminal(5, 1);
	feed(&mut t, "a\x1bVb\x1bWc\x1b[1;1;1;3${");
	assert_eq!(screen(&t), ["     "]);
	feed(&mut t, "\x1b[Ha\x1bVb\x1bWc\x1b[0\"q\x1b[1;1;1;3${");
	assert_eq!(screen(&t), [" b   "]);
}

#[test]
fn origin_mode_clamps_a_rectangle_past_the_margins_onto_their_corner() {
	// esctest DECFRA_outsideMarginsInOriginMode.
	let mut t = letters();
	feed(
		&mut t,
		"\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[88;5;5;8;8$x",
	);
	assert_eq!(screen(&t), ["abcde", "fghij", "klmXo", "pqrst"]);
}

#[test]
fn decsera_keeps_the_colors_of_what_it_erases() {
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[31;42mabc\x1b[m\x1b[1;1;1;2${");
	assert_eq!(screen(&t), ["  c  "]);
	assert_eq!(t.grid[0][0].bg, printed("\x1b[31;42m", 'a').bg);
}

#[test]
fn deccra_copies_a_rectangle_with_its_attributes() {
	let mut t = terminal(5, 4);
	feed(&mut t, "\x1b[31mab\x1b[mcde\r\nfghij\x1b[1;1;2;2;1;3;4;1$v");
	assert_eq!(screen(&t), ["abcde", "fghij", "   ab", "   fg"]);
	assert_eq!(t.grid[2][3], t.grid[0][0]);
	assert_eq!((t.cx, t.cy), (4, 1), "the cursor does not move");
}

#[test]
fn deccra_copies_overlapping_rectangles_as_they_were() {
	let mut t = letters();
	feed(&mut t, "\x1b[1;1;3;3;1;2;2;1$v");
	assert_eq!(screen(&t), ["abcde", "fabcj", "kfgho", "pklmt"]);
	let mut t = letters();
	feed(&mut t, "\x1b[2;2;4;4;1;1;1;1$v");
	assert_eq!(screen(&t), ["ghide", "lmnij", "qrsno", "pqrst"]);
}

#[test]
fn deccra_clips_the_copy_to_the_screen() {
	let mut t = letters();
	feed(&mut t, "\x1b[1;1;4;5;1;3;4;1$v");
	assert_eq!(screen(&t), ["abcde", "fghij", "klmab", "pqrfg"]);
}

#[test]
fn deccra_defaults_to_the_screen_and_its_top_left_corner() {
	let mut t = letters();
	feed(&mut t, "\x1b[3;3$v");
	assert_eq!(screen(&t), ["mnode", "rstij", "klmno", "pqrst"]);
}

#[test]
fn deccra_counts_both_corners_from_the_margins_in_origin_mode() {
	let mut t = letters();
	feed(
		&mut t,
		"\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[1;1;1;1;1;2;3;1$v",
	);
	assert_eq!(screen(&t), ["abcde", "fghij", "klmgo", "pqrst"]);
}

#[test]
fn deccra_ignores_a_source_ending_before_it_starts() {
	let mut t = letters();
	feed(&mut t, "\x1b[3;1;2;5;1;1;1;1$v");
	assert_eq!(screen(&t), screen(&letters()));
}

#[test]
fn deccra_repairs_wide_characters_cut_by_the_copy() {
	let mut t = terminal(6, 2);
	feed(&mut t, "猫猫猫\r\nabcdef\x1b[2;1;2;1;1;1;2;1$v");
	assert_eq!(screen(&t), [" a猫猫", "abcdef"]);
}

#[test]
fn decsace_is_reported_by_decrqss() {
	let mut t = letters();
	assert_eq!(ask(&mut t, "\x1bP$q*x\x1b\\"), ["\x1bP1$r0*x\x1b\\"]);
	// 0 and 1 read a stream of characters, 2 a rectangle, and the report
	// gives back the value set (esctest DECRQSS DECSACE); others change
	// nothing.
	for (set, report) in [
		("2", "2"),
		("0", "0"),
		("1", "1"),
		("", "0"),
		("3", "2"),
		("65535", "2"),
	] {
		feed(&mut t, &format!("\x1b[2*x\x1b[{set}*x"));
		let reply = format!("\x1bP1$r{report}*x\x1b\\");
		assert_eq!(ask(&mut t, "\x1bP$q*x\x1b\\"), [reply], "{set:?}");
	}
	feed(&mut t, "\x1b[2*x\x1bc");
	assert_eq!(
		ask(&mut t, "\x1bP$q*x\x1b\\"),
		["\x1bP1$r0*x\x1b\\"],
		"RIS resets it"
	);
}

#[test]
fn rectangle_operations_send_no_replies() {
	let mut t = letters();
	assert!(ask(&mut t, "\x1b[88;1;1;2;2$x\x1b[$z\x1b[${\x1b[$v\x1b[2*x").is_empty());
}

#[test]
fn deccra_to_a_corner_past_the_screen_copies_onto_its_last_cell() {
	for dest in ["5;5", "65535;65535"] {
		let mut t = letters();
		feed(&mut t, &format!("\x1b[1;1;4;5;1;{dest}$v"));
		assert_eq!(screen(&t), ["abcde", "fghij", "klmno", "pqrsa"], "{dest}");
	}
}

#[test]
fn deccra_copies_scaled_text_as_plain_characters() {
	let mut t = terminal(6, 3);
	feed(&mut t, "\x1b]66;s=2;X\x07\x1b[1;1;1;1;1;3;5;1$v");
	let copy = t.grid[2][4];
	assert_eq!((copy.ch, copy.width), ('X', 1));
	assert!(t.extras.multicell(copy.extra).is_none());
	assert!(
		t.extras.multicell(t.grid[0][0].extra).is_some(),
		"the source stays scaled"
	);
}

#[test]
fn decfra_protects_what_it_fills_while_decsca_is_on() {
	let mut t = letters();
	feed(&mut t, "\x1b[1\"q\x1b[88;1;1;1;2$x\x1b[0\"q\x1b[1;1;1;5${");
	assert_eq!(screen(&t)[0], "XX   ");
}

#[test]
fn rectangles_keep_a_pending_wrap() {
	for op in [
		"\x1b[88;3;1;3;5$x",
		"\x1b[3;1;3;5$z",
		"\x1b[3;1;3;5${",
		"\x1b[1;1;1;5;1;3;1;1$v",
	] {
		let mut t = terminal(5, 3);
		feed(&mut t, &format!("abcde{op}f"));
		assert_eq!(screen(&t)[1], "f    ", "{op:?}");
	}
}

#[test]
fn rectangles_remove_sixel_images_they_cover() {
	for op in [
		"\x1b[88;1;1;1;1$x",
		"\x1b[1;1;1;1$z",
		"\x1b[2;1;2;1;1;1;1;1$v",
	] {
		let mut t = terminal(5, 3);
		feed(&mut t, "\x1bPq#0;2;0;0;0~-\x1b\\");
		assert_eq!(t.images.len(), 1);
		feed(&mut t, op);
		assert!(t.images.is_empty(), "{op:?}");
	}
}

#[test]
fn rectangles_away_from_an_image_leave_it() {
	let mut t = terminal(5, 3);
	feed(
		&mut t,
		"\x1bPq#0;2;0;0;0~-\x1b\\\x1b[88;3;3;3;5$x\x1b[3;3;3;5$z",
	);
	assert_eq!(t.images.len(), 1);
}

#[test]
fn decfra_over_part_of_scaled_text_removes_all_of_it() {
	let mut t = terminal(6, 3);
	feed(&mut t, "\x1b]66;s=2;W\x07\x1b[88;2;2;2;2$x");
	assert_eq!(t.grid[1][1].ch, 'X');
	assert!((0..2).all(|y| (0..6).all(|x| t.extras.multicell(t.grid[y][x].extra).is_none())));
	assert_eq!(screen(&t)[0], "      ");
}

#[test]
fn deccra_carries_hyperlinks_and_underline_colors() {
	let mut t = terminal(5, 2);
	feed(
		&mut t,
		"\x1b]8;;https://example.com\x1b\\\x1b[58;5;1ma\x1b]8;;\x1b\\\x1b[59m",
	);
	feed(&mut t, "\x1b[1;1;1;1;1;2;5;1$v");
	let (source, copy) = (t.grid[0][0].extra, t.grid[1][4].extra);
	assert_eq!(copy, source);
	assert_ne!(t.extras.hyperlink(copy), 0);
	assert!(t.extras.underline_color(copy).is_some());
}

#[test]
fn deccra_keeps_the_copy_inside_the_margins_in_origin_mode() {
	let mut t = letters();
	feed(
		&mut t,
		"\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[1;1;2;3;1;2;2;1$v",
	);
	assert_eq!(screen(&t), ["abcde", "fghij", "klgho", "pqrst"]);
}

#[test]
fn rectangles_split_across_reads_still_apply() {
	let mut t = letters();
	let mut parser = Parser::new();
	for chunk in ["\x1b[88;1", ";1;1;", "2$", "x\x1b[2;1", ";2;2$", "z"] {
		parser.advance(&mut t, chunk.as_bytes());
	}
	assert_eq!(screen(&t), ["XXcde", "  hij", "klmno", "pqrst"]);
}
