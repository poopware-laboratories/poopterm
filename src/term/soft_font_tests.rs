//! DECDLD soft character sets: `DCS Pfn;Pcn;Pe;Pcmw;Pss;Pt;Pcmh;Pcss {
//! Dscs glyphs ST` loads sixel glyphs, and SCS with the same Dscs
//! designates them, so printing gives their private-use code points.
use super::soft_font::{MAX_HEIGHT, SoftFont, soft_char, soft_position};
use crate::{
	parser::Parser,
	term::{Charset, Term},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// A terminal after loading `data` (Dscs and glyphs) with `params`.
fn loaded(params: &str, data: &str) -> Term {
	let mut t = terminal();
	feed(&mut t, &format!("\x1bP{params}{{{data}\x1b\\"));
	t
}

fn font(t: &Term) -> &SoftFont {
	t.soft_font.as_deref().expect("a soft font is loaded")
}

/// The rows of the glyph at `c`'s position in the set.
fn glyph(t: &Term, c: char) -> Option<[u16; MAX_HEIGHT]> {
	font(t).glyph(usize::from(c as u8 - 0x20)).copied()
}

/// Rows `0..` set to `rows`, the rest clear.
fn rows(rows: &[u16]) -> [u16; MAX_HEIGHT] {
	let mut all = [0; MAX_HEIGHT];
	all[..rows.len()].copy_from_slice(rows);
	all
}

/// Width 5, a full-cell font 16 pixels high, a 94-character set from `!`.
const FONT: &str = "1;1;0;5;0;2;16;0";

#[test]
fn a_column_of_six_set_bits_fills_six_rows() {
	let t = loaded(FONT, " @~~~~~");
	assert_eq!(glyph(&t, '!'), Some(rows(&[0b11111; 6])));
}

#[test]
fn the_least_significant_bit_is_the_top_pixel() {
	let t = loaded(FONT, " @@AB");
	assert_eq!(glyph(&t, '!'), Some(rows(&[0b101, 0b110])));
}

#[test]
fn a_slash_moves_down_to_the_next_six_rows() {
	let t = loaded(FONT, " @@/A/~");
	let mut expected = rows(&[1, 0, 0, 0, 0, 0, 0, 1]);
	expected[12..16].fill(1);
	assert_eq!(glyph(&t, '!'), Some(expected));
}

#[test]
fn semicolons_separate_glyphs_from_the_starting_position() {
	let t = loaded(FONT, " @@;A;B");
	assert_eq!(glyph(&t, '!'), Some(rows(&[1])));
	assert_eq!(glyph(&t, '"'), Some(rows(&[0, 1])));
	assert_eq!(glyph(&t, '#'), Some(rows(&[1, 1])));
	assert_eq!(glyph(&t, '$'), None);
	let t = loaded("1;3;0;5;0;2;16;0", " @@");
	assert_eq!((glyph(&t, '"'), glyph(&t, '#')), (None, Some(rows(&[1]))));
}

#[test]
fn an_empty_glyph_between_semicolons_is_defined_and_blank() {
	let t = loaded(FONT, " @@;;A");
	assert_eq!(glyph(&t, '"'), Some(rows(&[])));
	assert_eq!(glyph(&t, '#'), Some(rows(&[0, 1])));
}

#[test]
fn a_final_semicolon_defines_nothing_more() {
	let t = loaded(FONT, " @@;");
	assert_eq!(glyph(&t, '"'), None);
}

#[test]
fn a_94_character_set_skips_space_and_delete() {
	let t = loaded("1;0;0;5;0;2;16;0", " @@;A");
	assert_eq!(font(&t).glyph(0), None);
	assert_eq!(glyph(&t, '!'), Some(rows(&[0, 1])));
	let t = loaded("1;94;0;5;0;2;16;0", " @@;A");
	assert_eq!(glyph(&t, '~'), Some(rows(&[1])));
	assert_eq!(font(&t).glyph(95), None);
}

#[test]
fn a_96_character_set_has_space_and_delete() {
	let t = loaded("1;0;0;5;0;2;16;1", " @@");
	assert_eq!(font(&t).glyph(0), Some(&rows(&[1])));
	let t = loaded("1;95;0;5;0;2;16;1", " @@;A");
	assert_eq!(font(&t).glyph(95), Some(&rows(&[1])));
	assert!(font(&t).named(b" ", b'@', true));
	assert!(!font(&t).named(b" ", b'@', false), "not a 94-character set");
}

#[test]
fn glyphs_past_the_end_of_the_set_are_dropped() {
	let t = loaded("1;65535;0;5;0;2;16;0", " @@");
	assert!((0..96).all(|position| font(&t).glyph(position).is_none()));
}

#[test]
fn columns_and_rows_outside_the_cell_are_dropped() {
	let t = loaded(FONT, " @~~~~~~~");
	assert_eq!(glyph(&t, '!'), Some(rows(&[0b11111; 6])));
	let t = loaded("1;1;0;5;0;2;3;0", " @~/~/~/~");
	assert_eq!(glyph(&t, '!'), Some(rows(&[1, 1, 1])));
}

#[test]
fn missing_and_zero_sizes_take_the_defaults() {
	assert_eq!(font(&loaded("1;1;0;0;0;2;0;0", " @@")).size(), (10, 16));
	assert_eq!(font(&loaded("1;1", " @@")).size(), (10, 16));
	// 132 columns have narrower cells.
	for pss in [2, 12, 22] {
		let params = format!("1;1;0;0;{pss};2;0;0");
		assert_eq!(font(&loaded(&params, " @@")).size(), (6, 16), "Pss {pss}");
	}
	assert_eq!(font(&loaded("1;1;0;7;0;2;12;0", " @@")).size(), (7, 12));
}

#[test]
fn vt200_widths_have_ten_rows_whatever_the_height() {
	for (pcmw, width) in [(2, 5), (3, 6), (4, 7)] {
		let params = format!("1;1;0;{pcmw};0;2;16;0");
		assert_eq!(font(&loaded(&params, " @@")).size(), (width, 10));
	}
}

#[test]
fn illegal_parameters_ignore_the_whole_load() {
	for params in [
		"3;1;0;5;0;2;16;0",
		"1;1;0;11;0;2;16;0",
		"1;1;0;5;3;2;16;0",
		"1;1;0;5;0;2;17;0",
		"1;1;0;5;0;2;16;2",
		"1;1;3;5;0;2;16;0",
		"1;1;0;65535;65535;2;65535;65535",
	] {
		let t = loaded(params, " @@");
		assert!(t.soft_font.is_none(), "{params}");
	}
}

#[test]
fn the_designator_takes_up_to_two_intermediates() {
	assert_eq!(font(&loaded(FONT, "@@")).designator(), b"@");
	assert_eq!(font(&loaded(FONT, "!\"@@")).designator(), b"!\"@");
	assert!(loaded(FONT, "!!!@@").soft_font.is_none());
	assert!(loaded(FONT, "").soft_font.is_none());
	assert!(loaded(FONT, "\x01@").soft_font.is_none());
}

#[test]
fn bytes_other_than_sixels_and_separators_are_ignored() {
	let t = loaded(FONT, " @@\r\n A");
	assert_eq!(glyph(&t, '!'), Some(rows(&[0b01, 0b10])));
}

#[test]
fn erasing_only_the_reloaded_glyphs_keeps_the_rest() {
	let mut t = loaded(FONT, " @@;A");
	feed(&mut t, "\x1bP1;2;1;5;0;2;16;0{ @B\x1b\\");
	assert_eq!(glyph(&t, '!'), Some(rows(&[1])));
	assert_eq!(glyph(&t, '"'), Some(rows(&[1, 1])));
}

#[test]
fn erasing_all_glyphs_drops_the_ones_not_reloaded() {
	for erase in [0, 2] {
		let mut t = loaded(FONT, " @@;A");
		feed(&mut t, &format!("\x1bP1;2;{erase};5;0;2;16;0{{ @B\x1b\\"));
		assert_eq!(glyph(&t, '!'), None, "Pe {erase}");
		assert_eq!(glyph(&t, '"'), Some(rows(&[1, 1])), "Pe {erase}");
	}
}

#[test]
fn another_designator_size_or_set_size_replaces_the_font() {
	for params in [
		"1;2;1;5;0;2;16;0{ A",
		"1;2;1;6;0;2;16;0{ @",
		"1;2;1;5;0;2;12;0{ @",
		"1;2;1;5;0;2;16;1{ @",
	] {
		let mut t = loaded(FONT, " @@");
		feed(&mut t, &format!("\x1bP{params}B\x1b\\"));
		assert_eq!(glyph(&t, '!'), None, "{params}");
		assert_eq!(glyph(&t, '"'), Some(rows(&[1, 1])), "{params}");
	}
}

#[test]
fn a_load_split_across_reads_matches_one_read() {
	let bytes = "\x1bP1;1;0;5;0;2;16;0{ @@AC/~;?A\x1b\\";
	let whole = loaded(FONT, " @@AC/~;?A");
	let mut split = terminal();
	let mut parser = Parser::new();
	for byte in bytes.as_bytes() {
		parser.advance(&mut split, std::slice::from_ref(byte));
	}
	assert_eq!(split.soft_font, whole.soft_font);
}

#[test]
fn a_huge_load_keeps_at_most_one_set() {
	let data = format!(" @{}", "~~~~~~~~~~~~/~~~~~~~~~~/~~~~~~~~~~;".repeat(1000));
	let t = loaded("1;0;0;10;0;2;16;1", &data);
	assert!((0..96).all(|position| font(&t).glyph(position).is_some()));
	assert_eq!(font(&t).glyph(0), Some(&[0b11_1111_1111; MAX_HEIGHT]));
}

#[test]
fn designating_the_loaded_set_prints_its_private_use_characters() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b( @!\"\x1b(B!");
	let printed: Vec<char> = t.grid[0][..3].iter().map(|cell| cell.ch).collect();
	assert_eq!(printed, [soft_char(1), soft_char(2), '!']);
	assert_eq!(soft_position(soft_char(1)), Some(1));
}

#[test]
fn space_stays_a_space_in_a_94_character_soft_set() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b( @ !");
	assert_eq!(t.grid[0][0].ch, ' ');
	assert_eq!(t.grid[0][1].ch, soft_char(1));
}

#[test]
fn a_96_character_soft_set_takes_the_96_character_designations() {
	let mut t = loaded("1;0;0;5;0;2;16;1", " @@");
	feed(&mut t, "\x1b( @\x1b- @\x0e !\x0f");
	assert_eq!(t.charsets.sets[0], Charset::Ascii, "not a 94-character set");
	assert_eq!(t.grid[0][0].ch, soft_char(0));
	assert_eq!(t.grid[0][1].ch, soft_char(1));
}

#[test]
fn the_soft_set_overrides_a_built_in_set_with_its_designator() {
	let mut t = loaded(FONT, "0@");
	feed(&mut t, "\x1b(0q");
	assert_eq!(t.grid[0][0].ch, soft_char(0x51));
}

#[test]
fn designating_a_soft_set_that_is_not_loaded_changes_nothing() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1b( @q");
	assert_eq!(t.charsets.sets[0], Charset::DecSpecial);
	let mut t = loaded(FONT, " A@");
	feed(&mut t, "\x1b( @q");
	assert_eq!(t.grid[0][0].ch, 'q');
}

#[test]
fn width_and_soft_characters_are_one_column() {
	assert_eq!(crate::width::width(soft_char(0)), 1);
	assert_eq!(crate::width::width(soft_char(95)), 1);
	assert_eq!(soft_position('A'), None);
	assert_eq!(
		soft_position(char::from_u32(soft_char(95) as u32 + 1).unwrap()),
		None
	);
}

#[test]
fn a_full_reset_removes_the_soft_set() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1bc");
	assert!(t.soft_font.is_none());
}

#[test]
fn a_soft_reset_keeps_the_set_but_designates_ascii() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b( @\x1b[!p!");
	assert!(t.soft_font.is_some());
	assert_eq!(t.grid[0][0].ch, '!');
}

#[test]
fn the_cursor_information_report_names_the_soft_set() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b) @\x1b[1$w");
	let reply = String::from_utf8(t.responses.pop().unwrap()).unwrap();
	assert!(reply.ends_with(";@;B @BB\x1b\\"), "{reply}");
}

#[test]
fn restoring_the_cursor_information_designates_the_soft_set_again() {
	let mut t = loaded("1;1;0;5;0;2;16;1", " @@");
	feed(&mut t, "\x1bP1$t1;1;1;@;@;@;0;2;B;B @BB\x1b\\!");
	assert_eq!(t.charsets.sets[1], Charset::Soft96);
	feed(&mut t, "\x1bP1$t1;1;1;@;@;@;0;2;@;B @BB\x1b\\");
	assert_eq!(t.charsets.sets[1], Charset::Ascii, "a 94-character set");
}

#[test]
fn other_device_control_strings_load_no_font() {
	for other in [
		"\x1bP1$q @@\x1b\\",
		"\x1bP1;1!{ @@\x1b\\",
		"\x1bPq @@\x1b\\",
	] {
		let mut t = terminal();
		feed(&mut t, other);
		assert!(t.soft_font.is_none(), "{other:?}");
	}
}

#[test]
fn a_rejected_load_keeps_the_set_loaded_before() {
	for rejected in [
		"\x1bP1;1;0;5;0;2;16;0{!!!@A\x1b\\",
		"\x1bP1;1;0;5;0;2;16;0{\x1b\\",
		"\x1bP1;1;0;11;0;2;16;0{ AA\x1b\\",
		"\x1bP1;1;1;5;0;2;17;0{ @A\x1b\\",
	] {
		let mut t = loaded(FONT, " @@");
		feed(&mut t, rejected);
		assert_eq!(font(&t).designator(), b" @", "{rejected:?}");
		assert_eq!(glyph(&t, '!'), Some(rows(&[1])), "{rejected:?}");
	}
}

#[test]
fn keeping_glyphs_with_no_set_loaded_before_loads_only_the_new_ones() {
	let t = loaded("1;2;1;5;0;2;16;0", " @@");
	assert_eq!(glyph(&t, '!'), None);
	assert_eq!(glyph(&t, '"'), Some(rows(&[1])));
}

#[test]
fn a_blank_reloaded_glyph_replaces_a_kept_one() {
	let mut t = loaded(FONT, " @~;~");
	feed(&mut t, "\x1bP1;1;1;5;0;2;16;0{ @;\x1b\\");
	assert_eq!(glyph(&t, '!'), Some(rows(&[])), "defined and blank");
	assert_eq!(glyph(&t, '"'), Some(rows(&[1; 6])), "kept");
}

#[test]
fn cancel_ends_a_load_as_the_string_terminator_does() {
	// The tokenizer reports both as the end of the string.
	let mut t = terminal();
	feed(&mut t, "\x1bP1;1;0;5;0;2;16;0{ @@\x18!");
	assert_eq!(glyph(&t, '!'), Some(rows(&[1])));
	assert_eq!(t.grid[0][0].ch, '!', "printing resumes");
}

#[test]
fn the_text_or_full_cell_parameter_changes_nothing() {
	let expected = loaded(FONT, " @@AC").soft_font;
	for pt in ["", "0", "1", "2", "65535"] {
		let t = loaded(&format!("1;1;0;5;0;{pt};16;0"), " @@AC");
		assert_eq!(t.soft_font, expected, "Pt {pt:?}");
	}
}

#[test]
fn only_the_first_value_of_each_of_eight_parameters_counts() {
	let expected = loaded(FONT, " @@").soft_font;
	let t = loaded("1:7;1;0;5:9;0;2;16;0;3;3", " @@");
	assert_eq!(t.soft_font, expected);
}

#[test]
fn rows_far_below_the_cell_saturate_and_define_a_blank_glyph() {
	let t = loaded(FONT, &format!(" @{}~", "/".repeat(100_000)));
	assert_eq!(glyph(&t, '!'), Some(rows(&[])));
}

#[test]
fn single_shifts_print_one_soft_character() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b* @\x1b+ @\x1bN!!\x1bO\"\"\u{8e}#");
	let printed: Vec<char> = t.grid[0][..5].iter().map(|cell| cell.ch).collect();
	assert_eq!(
		printed,
		[soft_char(1), '!', soft_char(2), '"', soft_char(3)]
	);
}

#[test]
fn locking_shifts_put_the_soft_set_in_gl() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b* @\x1bn!\x0f!\x1b+ @\x1bo\"");
	let printed: Vec<char> = t.grid[0][..3].iter().map(|cell| cell.ch).collect();
	assert_eq!(printed, [soft_char(1), '!', soft_char(2)]);
}

#[test]
fn saving_the_cursor_saves_the_soft_designation() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b( @\x1b7\x1b(B!\x1b8!");
	assert_eq!(t.grid[0][0].ch, soft_char(1));
	assert_eq!(t.charsets.sets[0], Charset::Soft94);
}

#[test]
fn text_outside_ascii_passes_through_a_soft_set() {
	let mut t = loaded("1;0;0;5;0;2;16;1", " @@");
	feed(&mut t, "\x1b- @\x0eé中\x0f\x1b( @ é");
	let printed: Vec<char> = t.grid[0][..5].iter().map(|cell| cell.ch).collect();
	// The wide character's second column holds a blank.
	assert_eq!(printed, ['é', '中', ' ', ' ', 'é']);
	assert_eq!(t.grid[0][1].width, 2);
}

#[test]
fn the_cursor_information_report_sizes_a_96_character_soft_set() {
	let mut t = loaded("1;0;0;5;0;2;16;1", " @@");
	feed(&mut t, "\x1b. @\x1b[1$w");
	let reply = String::from_utf8(t.responses.pop().unwrap()).unwrap();
	// Sizes: G2 holds 96 characters (bit 2), so `@` + 4.
	assert!(reply.ends_with(";D;BB @B\x1b\\"), "{reply}");
}

#[test]
fn a_load_inside_synchronized_output_shows_when_it_ends() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2026h\x1bP1;1;0;5;0;2;16;0{ @@\x1b\\");
	assert!(t.soft_font.is_some(), "loaded at once");
	let mut frame = crate::term::Frame::default();
	t.snapshot(&mut frame);
	assert!(frame.soft_font.is_none(), "drawn with the screen it froze");
	feed(&mut t, "\x1b[?2026l");
	t.snapshot(&mut frame);
	assert_eq!(frame.soft_font, t.soft_font);
}

#[test]
fn both_screens_share_the_soft_set() {
	let mut t = loaded(FONT, " @@");
	feed(&mut t, "\x1b[?1049h\x1b( @!");
	assert_eq!(t.grid[0][0].ch, soft_char(1));
	feed(&mut t, "\x1bP1;1;0;5;0;2;16;0{ @B\x1b\\\x1b[?1049l");
	assert_eq!(glyph(&t, '!'), Some(rows(&[1, 1])), "loaded on the other");
}

#[test]
fn every_font_number_loads_the_one_set() {
	let expected = loaded(FONT, " @@").soft_font;
	for pfn in ["", "0", "2"] {
		let t = loaded(&format!("{pfn};1;0;5;0;2;16;0"), " @@");
		assert_eq!(t.soft_font, expected, "Pfn {pfn:?}");
	}
}

#[test]
fn eighty_column_screen_sizes_default_to_ten_pixels_wide() {
	for pss in [0, 1, 11, 21] {
		let params = format!("1;1;0;0;{pss};2;0;0");
		assert_eq!(font(&loaded(&params, " @@")).size(), (10, 16), "Pss {pss}");
	}
}

#[test]
fn widths_run_from_five_to_ten_pixels_and_heights_from_one() {
	assert!(
		loaded("1;1;0;1;0;2;16;0", " @@").soft_font.is_none(),
		"Pcmw 1"
	);
	assert_eq!(font(&loaded("1;1;0;5;0;2;1;0", " @@")).size(), (5, 1));
	assert_eq!(font(&loaded("1;1;0;10;0;2;16;0", " @@")).size(), (10, 16));
	let t = loaded("1;1;0;5;0;2;1;0", " @~~~~~");
	assert_eq!(glyph(&t, '!'), Some(rows(&[0b11111])), "one row kept");
}

#[test]
fn restoring_a_soft_set_that_is_not_loaded_designates_ascii() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1bP1$t1;1;1;@;@;@;0;0;@; @BBB\x1b\\!");
	assert_eq!(t.charsets.sets[0], Charset::Ascii);
	assert_eq!(t.grid[0][0].ch, '!');
}
