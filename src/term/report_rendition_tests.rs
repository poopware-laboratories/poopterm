//! XTREPORTSGR (`CSI Pt ; Pl ; Pb ; Pr # |`): the graphic rendition every
//! cell of a rectangle shares, answered as an SGR sequence.
use crate::{
	parser::Parser,
	term::Term,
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

/// What XTREPORTSGR says about `x` printed with `sgr`, without the CSI and
/// the final `m`.
fn report(sgr: &str) -> String {
	let mut t = terminal(5, 2);
	feed(&mut t, &format!("{sgr}x\x1b[m"));
	let reply = ask(&mut t, "\x1b[1;1;1;1#|");
	assert_eq!(reply.len(), 1, "{sgr:?}");
	reply[0]
		.strip_prefix("\x1b[")
		.and_then(|r| r.strip_suffix('m'))
		.unwrap()
		.to_owned()
}

#[test]
fn plain_text_reports_a_reset() {
	assert_eq!(report(""), "0");
}

#[test]
fn every_attribute_is_reported_by_its_sgr_code() {
	for (sgr, code) in [
		("1", "1"),
		("2", "2"),
		("3", "3"),
		("4", "4"),
		("5", "5"),
		("7", "7"),
		("8", "8"),
		("9", "9"),
		("21", "21"),
		("53", "53"),
	] {
		assert_eq!(
			report(&format!("\x1b[{sgr}m")),
			format!("0;{code}"),
			"{sgr}"
		);
	}
}

#[test]
fn several_attributes_come_in_sgr_order() {
	assert_eq!(report("\x1b[9;1;4;3m"), "0;1;3;4;9");
}

#[test]
fn base_and_bright_colors_report_their_short_codes() {
	assert_eq!(report("\x1b[31m"), "0;31");
	assert_eq!(report("\x1b[96m"), "0;96");
	assert_eq!(report("\x1b[42m"), "0;42");
	assert_eq!(report("\x1b[103m"), "0;103");
	assert_eq!(report("\x1b[38;5;1;48;5;12m"), "0;31;104");
}

#[test]
fn palette_colors_past_sixteen_report_their_index() {
	assert_eq!(report("\x1b[38;5;87m"), "0;38:5:87");
	assert_eq!(report("\x1b[48;5;196m"), "0;48:5:196");
}

#[test]
fn direct_colors_report_rgb_with_an_empty_color_space() {
	// esctest SGR_Direct*: `38:2::r:g:b`.
	assert_eq!(report("\x1b[38;2;127;0;255m"), "0;38:2::127:0:255");
	assert_eq!(report("\x1b[48:2::1:2:3m"), "0;48:2::1:2:3");
}

#[test]
fn bold_reports_the_color_before_brightening() {
	assert_eq!(report("\x1b[1;31m"), "0;1;31");
	assert_eq!(report("\x1b[1;91m"), "0;1;91");
	assert_eq!(report("\x1b[1;38;5;2m"), "0;1;32");
}

#[test]
fn inverse_reports_the_colors_before_swapping() {
	assert_eq!(report("\x1b[7;31;42m"), "0;7;31;42");
	assert_eq!(report("\x1b[1;7;33m"), "0;1;7;33");
}

#[test]
fn default_colors_are_left_out() {
	assert_eq!(report("\x1b[31m\x1b[39;49m"), "0");
}

#[test]
fn the_foreground_dim_blends_away_is_left_out() {
	assert_eq!(report("\x1b[2;31;42m"), "0;2;42");
	assert_eq!(
		report("\x1b[8;31;42m"),
		"0;8;31;42",
		"concealed text keeps its colors"
	);
}

#[test]
fn only_what_every_cell_shares_is_reported() {
	let mut t = terminal(5, 2);
	feed(&mut t, "\x1b[1;4;31ma\x1b[22;32mb\x1b[1;7;31mc\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;2#|"), ["\x1b[0;4m"]);
	assert_eq!(
		ask(&mut t, "\x1b[1;1;1;1#|\x1b[1;3;1;3#|"),
		["\x1b[0;1;4;31m", "\x1b[0;1;4;7;31m"]
	);
	assert_eq!(
		ask(&mut t, "\x1b[1;1;2;3#|"),
		["\x1b[0m"],
		"the blank row shares nothing"
	);
}

#[test]
fn colors_shared_by_every_cell_are_reported() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[33;44mab\x1b[1mc\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;3#|"), ["\x1b[0;33;44m"]);
}

#[test]
fn without_a_rectangle_the_whole_screen_is_read() {
	let mut t = terminal(2, 2);
	feed(&mut t, "\x1b[3;35;45m\x1b[2J\x1b[Hab\r\ncd\x1b[m");
	for request in ["\x1b[#|", "\x1b[0;0;0;0#|", "\x1b[;;;#|"] {
		assert_eq!(ask(&mut t, request), ["\x1b[0;3;35;45m"], "{request:?}");
	}
}

#[test]
fn origin_mode_counts_the_rectangle_from_the_margins() {
	let mut t = terminal(5, 3);
	feed(
		&mut t,
		"abcde\r\nf\x1b[4mg\x1b[mhij\x1b[?69h\x1b[2;3r\x1b[2;4s\x1b[?6h",
	);
	assert_eq!(ask(&mut t, "\x1b[1;1;1;1#|"), ["\x1b[0;4m"]);
	assert_eq!(ask(&mut t, "\x1b[1;2;1;2#|"), ["\x1b[0m"]);
}

#[test]
fn rectangles_ending_before_they_start_get_no_answer() {
	let mut t = terminal(5, 3);
	assert!(ask(&mut t, "\x1b[2;1;1;1#|\x1b[1;3;1;2#|").is_empty());
}

#[test]
fn corners_past_the_screen_read_its_last_cell() {
	let mut t = terminal(3, 2);
	feed(&mut t, "\x1b[2;3H\x1b[5mz\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[9;9;65535;65535#|"), ["\x1b[0;5m"]);
}

#[test]
fn both_halves_of_a_wide_character_share_its_rendition() {
	let mut t = terminal(4, 1);
	feed(&mut t, "\x1b[4;36m猫\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;2#|"), ["\x1b[0;4;36m"]);
}

#[test]
fn rectangle_attribute_changes_show_in_the_report() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[31mabc\x1b[m\x1b[1;1;1;3;1;4;7$r");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;3#|"), ["\x1b[0;1;4;7;31m"]);
	feed(&mut t, "\x1b[1;1;1;3;0$r");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;3#|"), ["\x1b[0;31m"]);
}

#[test]
fn the_report_changes_nothing() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[1mab");
	let (before, cursor) = (t.grid[0].to_vec(), (t.cx, t.cy));
	ask(&mut t, "\x1b[#|");
	assert_eq!((t.grid[0].to_vec(), (t.cx, t.cy)), (before, cursor));
	feed(&mut t, "c");
	assert_eq!(t.grid[0][2].ch, 'c');
}

#[test]
fn a_palette_color_equal_to_the_default_is_left_out() {
	// This theme's default foreground is its palette white: the report
	// cannot tell `37` from the default, and calls it the default.
	let t = terminal(1, 1);
	assert_eq!(t.default_fg, t.indexed_color(7));
	assert_eq!(report("\x1b[37m"), "0");
}

#[test]
fn colors_the_palette_no_longer_holds_are_reported_directly() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[38;5;200ma\x1b[m\x1b]4;200;#010203\x07");
	let [_, r, g, b] = t.grid[0][0].fg.to_be_bytes();
	let expected = format!("\x1b[0;38:2::{r}:{g}:{b}m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;1#|"), [expected]);
	feed(&mut t, "\x1b[38;5;200mb\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;2;1;2#|"), ["\x1b[0;38:5:200m"]);
}

#[test]
fn single_and_double_underlines_share_no_underline() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[4ma\x1b[21mb\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;2#|"), ["\x1b[0m"]);
	assert_eq!(ask(&mut t, "\x1b[1;2;1;2#|"), ["\x1b[0;21m"]);
}

#[test]
fn dim_text_shares_no_foreground_with_plain_text() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[31;44ma\x1b[2mb\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;2#|"), ["\x1b[0;44m"]);
}

#[test]
fn inverse_alone_reports_only_itself() {
	assert_eq!(report("\x1b[7m"), "0;7");
	assert_eq!(report("\x1b[1;7m"), "0;1;7");
}

#[test]
fn the_report_reads_the_screen_not_the_scrolled_back_view() {
	let mut t = terminal(3, 2);
	feed(&mut t, "\x1b[5mold\r\n\x1b[m\r\nnew\r\nnow");
	t.scroll_view(1);
	assert_ne!(t.scroll_offset, 0);
	assert_eq!(ask(&mut t, "\x1b[#|"), ["\x1b[0m"]);
}

#[test]
fn the_report_reads_the_alternate_screen_while_it_shows() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[3mabc\x1b[m\x1b[?1049h\x1b[9mxyz\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[#|"), ["\x1b[0;9m"]);
	feed(&mut t, "\x1b[?1049l");
	assert_eq!(ask(&mut t, "\x1b[#|"), ["\x1b[0;3m"]);
}

#[test]
fn reports_split_across_reads_or_asked_together_come_in_order() {
	let mut t = terminal(3, 1);
	feed(&mut t, "\x1b[1ma\x1b[3mb\x1b[m");
	let mut parser = Parser::new();
	t.responses.clear();
	for chunk in ["\x1b[1;1", ";1;1#", "|\x1b[1;2;1;2#|\x1b[1;1;1;2", "#|"] {
		parser.advance(&mut t, chunk.as_bytes());
	}
	let replies: Vec<String> = t
		.responses
		.drain(..)
		.map(|r| String::from_utf8(r).unwrap())
		.collect();
	assert_eq!(replies, ["\x1b[0;1m", "\x1b[0;1;3m", "\x1b[0;1m"]);
}

#[test]
fn a_private_marker_makes_it_another_sequence() {
	let mut t = terminal(3, 1);
	assert!(ask(&mut t, "\x1b[?1;1;1;1#|\x1b[>#|").is_empty());
}

#[test]
fn links_protection_and_marks_do_not_hide_the_style() {
	let mut t = terminal(4, 1);
	feed(
		&mut t,
		"\x1b[1;7;32m\x1b]8;;https://a.example\x1b\\a\x1b]8;;\x1b\\",
	);
	feed(&mut t, "\x1b[1\"qb\x1b[0\"qe\u{301}\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[1;1;1;3#|"), ["\x1b[0;1;7;32m"]);
}

#[test]
fn a_whole_large_screen_reduces_to_one_reply() {
	let mut t = terminal(300, 100);
	feed(&mut t, "\x1b[4;38;5;100;48;2;9;8;7m\x1b[2J");
	feed(&mut t, &"x".repeat(300 * 100));
	feed(&mut t, "\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[#|"), ["\x1b[0;4;38:5:100;48:2::9:8:7m"]);
	feed(&mut t, "\x1b[100;300H\x1b[38;5;100;48;2;9;8;7mz\x1b[m");
	assert_eq!(ask(&mut t, "\x1b[#|"), ["\x1b[0;38:5:100;48:2::9:8:7m"]);
}
