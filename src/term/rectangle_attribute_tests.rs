//! DECCARA (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ r`) changes and DECRARA
//! (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ t`) reverses the bold, underline, blink
//! and inverse attributes of a rectangle, or of the stream of characters
//! between its corners (DECSACE).
use crate::{
	parser::Parser,
	term::{Term, attr::*, extras::style},
	theme::{Theme, ThemeKind},
};

fn terminal(cols: usize, rows: usize) -> Term {
	Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// What a cell looks like: character, colors, attributes and style bits.
type Look = (char, u32, u32, u8, u8);

fn look(term: &Term, x: usize, y: usize) -> Look {
	let cell = term.grid[y][x];
	(
		cell.ch,
		cell.fg,
		cell.bg,
		cell.attrs,
		term.extras.style(cell.extra),
	)
}

/// How `sgr` prints `ch`.
fn printed(sgr: &str, ch: char) -> Look {
	let mut t = terminal(5, 4);
	feed(&mut t, &format!("{sgr}{ch}"));
	look(&t, 0, 0)
}

/// `before` printed `a` at the top left, then `op` applied to it.
fn changed(before: &str, op: &str) -> Look {
	let mut t = terminal(5, 4);
	feed(&mut t, &format!("{before}a\x1b[m{op}"));
	look(&t, 0, 0)
}

/// Which cells of a 5×4 screen of letters `op` underlined, as `#` and `.`.
fn underlined(op: &str) -> Vec<String> {
	let mut t = terminal(5, 4);
	feed(&mut t, &format!("abcde\r\nfghij\r\nklm\r\npqrst\x1b[H{op}"));
	(0..4)
		.map(|y| {
			(0..5)
				.map(|x| {
					if t.grid[y][x].attrs & UNDERLINE != 0 {
						'#'
					} else {
						'.'
					}
				})
				.collect()
		})
		.collect()
}

#[test]
fn bold_and_inverse_text_carries_its_style() {
	assert_eq!(printed("", 'a').4, 0);
	assert_eq!(
		printed("\x1b[1;31m", 'a').4,
		style::BOLD | style::BRIGHTENED
	);
	assert_eq!(printed("\x1b[1;91m", 'a').4, style::BOLD, "already bright");
	assert_eq!(printed("\x1b[1;38;2;1;2;3m", 'a').4, style::BOLD);
	assert_eq!(printed("\x1b[7m", 'a').4, style::INVERSE);
	assert_eq!(printed("\x1b[1;7m\x1b[22;27m", 'a').4, 0);
}

#[test]
fn style_follows_restored_renditions() {
	for restore in ["\x1b7\x1b[1;7m\x1b8", "\x1b[#{\x1b[1;7m\x1b[#}"] {
		let mut t = terminal(5, 1);
		feed(&mut t, &format!("\x1b[1;31m{restore}a\x1b[ma"));
		assert_eq!(
			t.extras.style(t.grid[0][0].extra),
			style::BOLD | style::BRIGHTENED
		);
		assert_eq!(t.extras.style(t.grid[0][1].extra), 0, "{restore:?}");
	}
}

#[test]
fn deccara_bold_looks_like_printing_bold() {
	for color in ["", "31", "91", "38;5;4", "38;2;9;9;9", "7;32", "7;42"] {
		let op = "\x1b[1;1;1;1;1$r";
		assert_eq!(
			changed(&format!("\x1b[{color}m"), op),
			printed(&format!("\x1b[{color};1m"), 'a'),
			"{color}"
		);
	}
}

#[test]
fn deccara_without_bold_undoes_only_its_own_brightening() {
	for color in ["", "31", "91", "38;5;1", "38;5;9", "7;33"] {
		let op = "\x1b[1;1;1;1;22$r";
		assert_eq!(
			changed(&format!("\x1b[1;{color}m"), op),
			printed(&format!("\x1b[{color}m"), 'a'),
			"{color}"
		);
	}
}

#[test]
fn deccara_inverse_swaps_the_colors_once() {
	let set = "\x1b[1;1;1;1;7$r";
	assert_eq!(changed("\x1b[31;42m", set), printed("\x1b[31;42;7m", 'a'));
	assert_eq!(changed("\x1b[31;42;7m", set), printed("\x1b[31;42;7m", 'a'));
	let reset = "\x1b[1;1;1;1;27$r";
	assert_eq!(changed("\x1b[31;42;7m", reset), printed("\x1b[31;42m", 'a'));
	assert_eq!(changed("\x1b[31;42m", reset), printed("\x1b[31;42m", 'a'));
}

#[test]
fn deccara_sets_and_resets_underline_and_blink() {
	for (op, before, after) in [
		("4", "", "\x1b[4m"),
		("5", "", "\x1b[5m"),
		("24", "\x1b[4m", ""),
		("24", "\x1b[21m", ""),
		("25", "\x1b[5m", ""),
		("4;5", "\x1b[3m", "\x1b[3;4;5m"),
	] {
		let op = format!("\x1b[1;1;1;1;{op}$r");
		assert_eq!(changed(before, &op), printed(after, 'a'), "{op:?}");
	}
}

#[test]
fn deccara_zero_and_no_attribute_reset_all_four() {
	for op in ["\x1b[1;1;1;1;0$r", "\x1b[1;1;1;1$r", "\x1b[$r"] {
		let before = "\x1b[1;3;4;5;7;31;42m";
		assert_eq!(changed(before, op), printed("\x1b[3;31;42m", 'a'), "{op:?}");
	}
}

#[test]
fn deccara_applies_its_attributes_in_order() {
	assert_eq!(changed("", "\x1b[1;1;1;1;1;22$r"), printed("", 'a'));
	assert_eq!(changed("", "\x1b[1;1;1;1;22;1$r"), printed("\x1b[1m", 'a'));
	assert_eq!(
		changed("\x1b[4m", "\x1b[1;1;1;1;1;0;5$r"),
		printed("\x1b[5m", 'a')
	);
}

#[test]
fn deccara_ignores_other_attributes() {
	for code in ["2", "3", "9", "21", "31", "42", "53", "65535"] {
		let op = format!("\x1b[1;1;1;1;{code}$r");
		assert_eq!(changed("\x1b[1m", &op), printed("\x1b[1m", 'a'), "{code}");
	}
}

#[test]
fn decrara_reverses_each_attribute() {
	for (op, before, after) in [
		("1", "\x1b[31m", "\x1b[1;31m"),
		("1", "\x1b[1;31m", "\x1b[31m"),
		("4", "\x1b[4m", ""),
		("5", "", "\x1b[5m"),
		("7", "\x1b[7;31m", "\x1b[31m"),
		("1;1", "\x1b[32m", "\x1b[32m"),
		("0", "\x1b[1;5;32m", "\x1b[4;7;8;32m"),
		("", "\x1b[4;7m", "\x1b[1;5;8m"),
	] {
		let op = format!("\x1b[1;1;1;1;{op}$t");
		assert_eq!(
			changed(before, &op),
			printed(after, 'a'),
			"{op:?} on {before:?}"
		);
	}
}

#[test]
fn decrara_ignores_resets_and_other_attributes() {
	for code in ["22", "24", "25", "27", "28", "3", "31"] {
		let op = format!("\x1b[1;1;1;1;{code}$t");
		assert_eq!(
			changed("\x1b[1;4m", &op),
			printed("\x1b[1;4m", 'a'),
			"{code}"
		);
	}
}

#[test]
fn the_stream_extent_runs_from_corner_to_corner_through_whole_rows() {
	assert_eq!(
		underlined("\x1b[1;2;3;3;4$r"),
		[".####", "#####", "###..", "....."]
	);
	assert_eq!(
		underlined("\x1b[2;2;2;3;4$r"),
		[".....", ".##..", ".....", "....."]
	);
}

#[test]
fn the_rectangle_extent_changes_only_the_rectangle() {
	assert_eq!(
		underlined("\x1b[2*x\x1b[1;2;3;3;4$r"),
		[".##..", ".##..", ".##..", "....."]
	);
}

#[test]
fn the_stream_extent_skips_cells_never_written() {
	// esctest DECCARA_unoccupiedCells: the third row holds only `klm`.
	assert_eq!(
		underlined("\x1b[3;1;3;5;4$r"),
		[".....", ".....", "###..", "....."]
	);
	assert_eq!(
		underlined("\x1b[2*x\x1b[3;1;3;5;4$r"),
		[".....", ".....", "#####", "....."]
	);
}

#[test]
fn attribute_rectangles_follow_origin_mode_and_clamping() {
	let op = "\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[2*x\x1b[1;1;9;9;4$r\x1b[?6l\x1b[?69l\x1b[r";
	assert_eq!(underlined(op), [".....", ".###.", ".###.", "....."]);
	assert_eq!(
		underlined("\x1b[2*x\x1b[4;5;65535;65535;4$t"),
		[".....", ".....", ".....", "....#"]
	);
}

#[test]
fn attribute_rectangles_ending_before_they_start_change_nothing() {
	assert_eq!(underlined("\x1b[3;1;2;5;4$r\x1b[2;4;2;3;4$t"), ["....."; 4]);
	assert_eq!(underlined("\x1b[2*x\x1b[1;4;4;3;4$r"), ["....."; 4]);
}

#[test]
fn a_stream_may_start_right_of_where_it_ends_on_a_later_row() {
	assert_eq!(
		underlined("\x1b[1;4;2;2;4$r"),
		["...##", "##...", ".....", "....."]
	);
}

#[test]
fn attribute_rectangles_leave_characters_and_cursor_alone() {
	let mut t = terminal(5, 2);
	feed(&mut t, "abcde\r\nfg\x1b[1;1;2;5;1;4;5;7$r\x1b[1;1;2;5;0$t");
	let text: String = (0..5).map(|x| t.grid[0][x].ch).collect();
	assert_eq!(text, "abcde");
	assert_eq!((t.cx, t.cy), (2, 1));
	assert!(t.responses.is_empty());
}

#[test]
fn selective_erase_keeps_the_style_of_what_it_erases() {
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[1;7;31mabc\x1b[m\x1b[1;1;1;2${\x1b[?1K");
	let style = t.extras.style(t.grid[0][0].extra);
	assert_eq!(style, style::BOLD | style::BRIGHTENED | style::INVERSE);
	assert_eq!(t.grid[0][0].ch, ' ');
}

#[test]
fn deccara_changes_both_halves_of_a_wide_character() {
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[31m猫\x1b[m\x1b[1;1;1;2;1;7$r");
	let (left, right) = (look(&t, 0, 0), look(&t, 1, 0));
	assert_eq!((left.1, left.2, left.4), (right.1, right.2, right.4));
	let expected = printed("\x1b[1;7;31m", 'x');
	assert_eq!(
		(left.1, left.2, left.4),
		(expected.1, expected.2, expected.4)
	);
	assert_eq!(left.0, '猫');
}

#[test]
fn deccara_keeps_marks_links_protection_and_underline_colors() {
	let mut t = terminal(5, 1);
	feed(
		&mut t,
		"\x1b]8;;https://a.example\x1b\\\x1b[1\"q\x1b[58;5;3me\u{301}",
	);
	feed(
		&mut t,
		"\x1b]8;;\x1b\\\x1b[0\"q\x1b[m\x1b[1;1;1;1;1;7$r\x1b[1;1;1;1;1$t",
	);
	let extra = t.grid[0][0].extra;
	assert_eq!(t.extras.marks(extra), ['\u{301}']);
	assert!(t.extras.hyperlink(extra) != 0 && t.extras.protected(extra));
	assert!(t.extras.underline_color(extra).is_some());
	assert_eq!(t.extras.style(extra), style::INVERSE);
}

#[test]
fn underline_set_keeps_a_double_underline_and_reset_clears_it() {
	let set = "\x1b[1;1;1;1;4$r";
	assert_eq!(changed("\x1b[21m", set), printed("\x1b[21m", 'a'));
	assert_eq!(changed("\x1b[21m", "\x1b[1;1;1;1;4$t"), printed("", 'a'));
	assert_eq!(changed("\x1b[4:3m", "\x1b[1;1;1;1;24$r"), printed("", 'a'));
}

#[test]
fn deccara_leaves_dim_italic_strike_and_overline_alone() {
	for sgr in ["\x1b[3m", "\x1b[9m", "\x1b[53m", "\x1b[3;9;53m"] {
		let mut expected_sgr = sgr.trim_end_matches('m').to_owned();
		expected_sgr.push_str(";4;7m");
		let op = "\x1b[1;1;1;1;4;7$r";
		assert_eq!(changed(sgr, op), printed(&expected_sgr, 'a'), "{sgr:?}");
	}
}

#[test]
fn decrara_twice_puts_every_attribute_back() {
	for before in [
		"",
		"\x1b[1;31m",
		"\x1b[1;91m",
		"\x1b[4;7;42m",
		"\x1b[5;7;1;35m",
	] {
		let op = "\x1b[1;1;1;1;0$t\x1b[1;1;1;1;0$t";
		assert_eq!(changed(before, op), printed(before, 'a'), "{before:?}");
	}
}

#[test]
fn deccara_set_then_reset_puts_colors_back() {
	for before in ["\x1b[32m", "\x1b[38;5;5m", "\x1b[42;33m", "\x1b[92m"] {
		let op = "\x1b[1;1;1;1;1;7$r\x1b[1;1;1;1;22;27$r";
		assert_eq!(changed(before, op), printed(before, 'a'), "{before:?}");
	}
}

#[test]
fn the_stream_extent_runs_through_whole_rows_in_origin_mode() {
	// esctest DECCARA_StreamTests respectsOriginMode: origin mode moves the
	// corners, not the rows the stream runs through.
	let op = "\x1b[?69h\x1b[1;4r\x1b[2;4s\x1b[?6h\x1b[1;2;2;1;4$r\x1b[?6l\x1b[?69l\x1b[r";
	assert_eq!(underlined(op), ["..###", "##...", ".....", "....."]);
}

#[test]
fn the_stream_extent_on_one_row_runs_between_the_corners() {
	assert_eq!(
		underlined("\x1b[2;2;2;4;4$r"),
		[".....", ".###.", ".....", "....."]
	);
	assert_eq!(
		underlined("\x1b[4;5;4;5;4$r"),
		[".....", ".....", ".....", "....#"]
	);
}

#[test]
fn attribute_changes_reach_rows_scrolled_into_view() {
	let mut t = terminal(3, 2);
	feed(&mut t, "abc\r\ndef\r\nghi\x1b[1;1;2;3;4$r");
	assert!(
		(0..3).all(|x| t.grid[0][x].attrs & UNDERLINE != 0 && t.grid[1][x].attrs & UNDERLINE != 0)
	);
	assert!(t.scrollback.len() == 1);
}

#[test]
fn attribute_changes_apply_on_the_alternate_screen_only() {
	let mut t = terminal(3, 1);
	feed(&mut t, "abc\x1b[?1049hxyz\x1b[1;1;1;3;4$r\x1b[?1049l");
	assert!((0..3).all(|x| t.grid[0][x].attrs & UNDERLINE == 0));
}

#[test]
fn attribute_changes_split_across_reads_still_apply() {
	let mut t = terminal(5, 1);
	let mut parser = Parser::new();
	feed(&mut t, "abc");
	for chunk in ["\x1b[1;1;", "1;2;", "4$", "r\x1b[1;2;1;3;4", "$t"] {
		parser.advance(&mut t, chunk.as_bytes());
	}
	let marks: Vec<bool> = (0..3)
		.map(|x| t.grid[0][x].attrs & UNDERLINE != 0)
		.collect();
	assert_eq!(marks, [true, false, true]);
}

#[test]
fn printing_over_changed_cells_uses_the_current_rendition() {
	let mut t = terminal(5, 1);
	feed(&mut t, "abc\x1b[1;1;1;3;1;4;7$r\x1b[Hx");
	assert_eq!(look(&t, 0, 0), printed("", 'x'));
	let bits = style::BOLD | style::BRIGHTENED | style::INVERSE;
	assert_eq!(t.extras.style(t.grid[0][1].extra), bits);
}

#[test]
fn kitty_placeholders_keep_the_image_id_in_their_colors() {
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[38;5;5;48;5;2m\u{10EEEE}\x1b[m");
	let (fg, bg) = (t.grid[0][0].fg, t.grid[0][0].bg);
	assert_eq!(fg, 5, "the id, not a color");
	feed(&mut t, "\x1b[1;1;1;1;1;4;7$r");
	assert_eq!((t.grid[0][0].fg, t.grid[0][0].bg), (fg, bg));
	assert_eq!(
		t.grid[0][0].attrs & UNDERLINE,
		UNDERLINE,
		"attributes still change"
	);
	let bits = t.extras.style(t.grid[0][0].extra);
	assert_eq!(bits, style::BOLD | style::INVERSE, "never brightened");
}

#[test]
fn a_full_extras_table_leaves_cells_unchanged() {
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[31mab\x1b[m\x1b[1;1;1;1;7$r");
	let before = (look(&t, 0, 0), look(&t, 1, 0));
	let extras = std::sync::Arc::make_mut(&mut t.extras);
	let fill = (0x1_0000..0x3_0000).filter_map(char::from_u32);
	assert!(
		fill
			.map(|mark| extras.with_mark(0, mark))
			.any(|id| id.is_none())
	);
	feed(&mut t, "\x1b[1;1;1;2;1;27$r\x1b[1;1;1;2;1$t");
	assert_eq!((look(&t, 0, 0), look(&t, 1, 0)), before);
}

#[test]
fn unbold_keeps_a_color_the_palette_no_longer_holds() {
	// OSC 4 leaves drawn cells alone, so their bright red is no longer the
	// palette's: nothing says which base color it came from.
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[1;31ma\x1b[m");
	let bright = t.grid[0][0].fg;
	feed(&mut t, "\x1b]4;9;#102030\x07\x1b[1;1;1;1;22$r");
	assert_eq!(
		(t.grid[0][0].fg, t.extras.style(t.grid[0][0].extra)),
		(bright, 0)
	);
}

#[test]
fn attribute_changes_keep_a_pending_wrap_and_the_cursor() {
	let mut t = terminal(5, 2);
	feed(&mut t, "abcde\x1b[1;1;1;5;4$r\x1b[1;1;1;5;7$tf");
	assert_eq!((t.grid[1][0].ch, t.cx, t.cy), ('f', 1, 1));
}

#[test]
fn attribute_changes_leave_images_and_scaled_text() {
	let mut t = terminal(6, 3);
	feed(&mut t, "\x1bPq#0;2;0;0;0~-\x1b\\\x1b[1;1;3;6;4$r");
	assert_eq!(t.images.len(), 1);
	let mut t = terminal(6, 3);
	feed(&mut t, "\x1b]66;s=2;W\x07\x1b[2*x\x1b[1;1;2;2;4;7$r");
	assert!(t.extras.multicell(t.grid[0][0].extra).is_some());
	assert_eq!(t.grid[0][0].attrs & UNDERLINE, UNDERLINE);
}

#[test]
fn attribute_changes_never_reach_the_scrollback() {
	let mut t = terminal(3, 1);
	feed(&mut t, "abc\r\ndef\x1b[$t");
	let history = t.scrollback.len();
	assert_eq!(history, 1);
	let row = t.row_cells(0).unwrap();
	assert!(row.iter().all(|cell| cell.attrs & UNDERLINE == 0));
	assert!((0..3).all(|x| t.grid[0][x].attrs & UNDERLINE != 0));
}

#[test]
fn reflowed_lines_keep_their_changed_style() {
	let mut t = terminal(6, 2);
	feed(&mut t, "abcdef\x1b[1;1;1;6;7$r");
	t.resize(3, 4);
	let bits = (0..2).flat_map(|y| (0..3).map(move |x| (x, y)));
	let styles: Vec<u8> = bits
		.map(|(x, y)| t.extras.style(t.grid[y][x].extra))
		.collect();
	assert!(
		styles.iter().all(|&bits| bits == style::INVERSE),
		"{styles:?}"
	);
}

#[test]
fn attribute_changes_copy_the_extras_a_clone_shares() {
	let mut t = terminal(5, 1);
	feed(&mut t, "\x1b[4mab");
	let before = t.clone();
	feed(&mut t, "\x1b[1;1;1;2;7$r");
	assert_eq!(before.extras.style(before.grid[0][0].extra), 0);
	assert_eq!(before.grid[0][0], printed_cell("\x1b[4m"));
	assert_eq!(t.extras.style(t.grid[0][0].extra), style::INVERSE);
}

/// The whole cell `sgr` prints `a` as.
fn printed_cell(sgr: &str) -> crate::term::Cell {
	let mut t = terminal(5, 4);
	feed(&mut t, &format!("{sgr}a"));
	t.grid[0][0]
}

#[test]
fn attribute_codes_with_subparameters_count_by_their_first_value() {
	assert_eq!(changed("", "\x1b[1;1;1;1;4:3$r"), printed("\x1b[4m", 'a'));
	assert_eq!(changed("\x1b[4m", "\x1b[1;1;1;1;4:0$t"), printed("", 'a'));
}

#[test]
fn empty_corners_with_attributes_change_the_whole_screen() {
	// The stream skips the end of the third row, where nothing was written.
	assert_eq!(
		underlined("\x1b[;;;;4$r"),
		["#####", "#####", "###..", "#####"]
	);
	assert_eq!(underlined("\x1b[2*x\x1b[0;0;0;0;4$r"), ["#####"; 4]);
}

#[test]
fn decrara_streams_reverse_through_whole_rows() {
	let op = "\x1b[1;1;4;5;4$r\x1b[1;3;2;2;4$t";
	assert_eq!(underlined(op), ["##...", "..###", "###..", "#####"]);
}

#[test]
fn attribute_changes_on_empty_rows_count_only_in_the_rectangle_extent() {
	let mut t = terminal(5, 2);
	feed(&mut t, "\x1b[1;2;1;3;4$r");
	assert_eq!(
		(t.grid.used(0), t.grid[0][1].attrs & UNDERLINE),
		(0, 0),
		"a stream skips it"
	);
	feed(&mut t, "\x1b[2*x\x1b[1;2;1;3;4$r");
	assert_eq!(t.grid.used(0), 3, "the changed blanks now count as written");
	assert!((1..3).all(|x| t.grid[0][x].attrs & UNDERLINE != 0));
	assert_eq!(t.grid.used(1), 0);
}

#[test]
fn decrara_streams_also_run_through_whole_rows_in_origin_mode() {
	// esctest DECRARA_StreamTests respectsOriginMode.
	let op = "\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h\x1b[1;3;2;1;4$t\x1b[?6l\x1b[?69l\x1b[r";
	assert_eq!(underlined(op), [".....", "...##", "##...", "....."]);
}

#[test]
fn deccara_conceals_and_reveals_as_xterm_does() {
	assert_eq!(
		changed("\x1b[31m", "\x1b[1;1;1;1;8$r"),
		printed("\x1b[8;31m", 'a')
	);
	assert_eq!(
		changed("\x1b[8;31m", "\x1b[1;1;1;1;28$r"),
		printed("\x1b[31m", 'a')
	);
	assert_eq!(
		changed("\x1b[8;4m", "\x1b[1;1;1;1;0$r"),
		printed("", 'a'),
		"0 reveals too"
	);
	assert_eq!(changed("", "\x1b[1;1;1;1;8;28$r"), printed("", 'a'));
}

#[test]
fn decrara_reverses_concealment() {
	assert_eq!(
		changed("\x1b[32m", "\x1b[1;1;1;1;8$t"),
		printed("\x1b[8;32m", 'a')
	);
	assert_eq!(
		changed("\x1b[8;32m", "\x1b[1;1;1;1;8$t"),
		printed("\x1b[32m", 'a')
	);
	assert_eq!(
		changed("\x1b[8m", "\x1b[1;1;1;1;0$t"),
		printed("\x1b[1;4;5;7m", 'a'),
		"0 reverses all five"
	);
}

#[test]
fn decsace_0_and_1_read_the_same_stream_but_report_what_was_set() {
	let op = "\x1b[1;4;2;2;4$r";
	let zero = underlined(&format!("\x1b[0*x{op}"));
	let one = underlined(&format!("\x1b[1*x{op}"));
	assert_eq!(zero, one);
	assert_eq!(zero, ["...##", "##...", ".....", "....."]);
	for set in ["0", "1", "2"] {
		let mut t = terminal(5, 4);
		feed(&mut t, &format!("\x1b[{set}*x\x1bP$q*x\x1b\\"));
		let reply = String::from_utf8(t.responses.pop().unwrap()).unwrap();
		assert_eq!(reply, format!("\x1bP1$r{set}*x\x1b\\"));
	}
}

#[test]
fn values_past_2_change_neither_the_extent_nor_the_report() {
	let mut t = terminal(5, 4);
	feed(&mut t, "\x1b[2*x\x1b[3*x\x1b[256*x\x1b[65535*x");
	assert!(t.rectangular_extent);
	assert_eq!(t.attribute_extent, 2);
}
