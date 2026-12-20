//! The last of xterm's reports and aliases: DECID (`ESC Z`), XTTITLEPOS
//! (`CSI # S`), DECRQDE (`CSI " v`), DECRQUPSS (`CSI & u`), DECREQTPARM
//! (`CSI x`), the XTPUSHSGR and XTPOPSGR aliases (`CSI # p`, `CSI # q`),
//! SD's alias `CSI ^` and DECST8C (`CSI ? 5 W`).
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 6, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// The replies to `bytes`, in order, as bytes.
fn ask(term: &mut Term, bytes: &str) -> Vec<Vec<u8>> {
	feed(term, bytes);
	std::mem::take(&mut term.responses)
}

fn row(term: &Term, y: usize) -> String {
	let text: String = term.grid[y].iter().map(|cell| cell.ch).collect();
	text.trim_end().to_owned()
}

fn stops(term: &Term) -> Vec<usize> {
	(0..term.cols).filter(|&col| term.tab_stops[col]).collect()
}

const PRIMARY_DA: &[u8] = b"\x1b[?65;4;6;7;9;15;16;21;22;28c";

#[test]
fn decid_answers_as_primary_device_attributes() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1bZ"), [PRIMARY_DA]);
	assert_eq!(ask(&mut t, "\x1bZ"), ask(&mut t, "\x1b[c"));
}

#[test]
fn decid_answers_with_eight_bit_controls_after_s8c1t() {
	let mut t = terminal();
	assert_eq!(
		ask(&mut t, "\x1b GZ\x1bZ"),
		[ask(&mut t, "\x1b[c")[0].clone()]
	);
	assert!(ask(&mut t, "\x1bZ")[0].starts_with(b"\xc2\x9b?65;"));
}

#[test]
fn decid_in_vt52_mode_still_identifies_as_a_vt52() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[?2l\x1bZ"), [b"\x1b/Z"]);
}

#[test]
fn decid_with_an_intermediate_is_not_decid() {
	let mut t = terminal();
	assert!(ask(&mut t, "\x1b#Z\x1b Z\x1b(Z").is_empty());
}

#[test]
fn decid_keeps_a_pending_wrap() {
	// A report changes nothing on screen: the next character still wraps.
	let mut t = terminal();
	feed(&mut t, &format!("{}\x1bZx", "a".repeat(20)));
	assert_eq!(row(&t, 0), "a".repeat(20));
	assert_eq!(row(&t, 1), "x");
}

#[test]
fn decid_is_answered_while_writing_the_status_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}");
	assert_eq!(ask(&mut t, "\x1bZ"), [PRIMARY_DA]);
	assert_eq!(t.status_line.text().trim_end(), "");
}

#[test]
fn xttitlepos_reports_an_empty_stack_and_its_size() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[#S"), [b"\x1b[0;10#S"]);
}

#[test]
fn xttitlepos_counts_pushes_and_pops() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[22t\x1b[22t\x1b[#S"), [b"\x1b[2;10#S"]);
	assert_eq!(ask(&mut t, "\x1b[23t\x1b[#S"), [b"\x1b[1;10#S"]);
	assert_eq!(ask(&mut t, "\x1b[23t\x1b[23t\x1b[#S"), [b"\x1b[0;10#S"]);
}

#[test]
fn xttitlepos_counts_the_deeper_of_the_title_and_icon_stacks() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[22;1t\x1b[#S"), [b"\x1b[1;10#S"]);
	assert_eq!(ask(&mut t, "\x1b[22;2t\x1b[22;2t\x1b[#S"), [b"\x1b[2;10#S"]);
}

#[test]
fn xttitlepos_stops_at_the_stack_limit() {
	let mut t = terminal();
	let pushes = "\x1b[22t".repeat(11);
	assert_eq!(ask(&mut t, &format!("{pushes}\x1b[#S")), [b"\x1b[10;10#S"]);
}

#[test]
fn xttitlepos_answers_with_eight_bit_controls() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b G\x1b[#S"), [b"\xc2\x9b0;10#S"]);
}

#[test]
fn decrqde_reports_the_whole_screen_as_one_page() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[\"v"), [b"\x1b[6;20;1;1;1\"w"]);
	t.resize(33, 9);
	assert_eq!(ask(&mut t, "\x1b[\"v"), [b"\x1b[9;33;1;1;1\"w"]);
}

#[test]
fn decrqde_ignores_parameters() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[5\"v"), [b"\x1b[6;20;1;1;1\"w"]);
}

#[test]
fn decrqde_is_a_level_3_request() {
	// The VT340 brought it; a VT220 does not answer.
	let mut t = terminal();
	assert!(ask(&mut t, "\x1b[62;1\"p\x1b[\"v").is_empty());
	assert_eq!(ask(&mut t, "\x1b[63;1\"p\x1b[\"v"), [b"\x1b[6;20;1;1;1\"w"]);
}

#[test]
fn decrqde_answers_with_eight_bit_controls() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b G\x1b[\"v"), [b"\xc2\x9b6;20;1;1;1\"w"]);
}

#[test]
fn decrqupss_names_dec_supplemental_graphic() {
	// `ESC ( <` designates the preferred set, which is always DEC
	// Supplemental Graphic (`% 5`), a 94-character set (0).
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[&u"), [b"\x1bP0!u%5\x1b\\"]);
}

#[test]
fn decrqupss_is_a_level_3_request() {
	let mut t = terminal();
	assert!(ask(&mut t, "\x1b[62;1\"p\x1b[&u").is_empty());
	assert_eq!(ask(&mut t, "\x1b[63;1\"p\x1b[&u"), [b"\x1bP0!u%5\x1b\\"]);
}

#[test]
fn decrqupss_answers_with_eight_bit_controls() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b G\x1b[&u"), [b"\xc2\x900!u%5\xc2\x9c"]);
}

#[test]
fn decreqtparm_reports_unsolicited_permission_for_0() {
	// Ps + 2 says whether reports may come unasked; then no parity,
	// eight bits, 38400 baud both ways, clock multiplier 1, no flags.
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[x"), [b"\x1b[2;1;1;128;128;1;0x"]);
	assert_eq!(ask(&mut t, "\x1b[0x"), [b"\x1b[2;1;1;128;128;1;0x"]);
}

#[test]
fn decreqtparm_reports_solicited_only_for_1() {
	let mut t = terminal();
	assert_eq!(ask(&mut t, "\x1b[1x"), [b"\x1b[3;1;1;128;128;1;0x"]);
}

#[test]
fn decreqtparm_ignores_other_values() {
	let mut t = terminal();
	assert!(ask(&mut t, "\x1b[2x\x1b[3x\x1b[65535x").is_empty());
}

#[test]
fn decreqtparm_answers_with_eight_bit_controls() {
	let mut t = terminal();
	assert_eq!(
		ask(&mut t, "\x1b G\x1b[1x"),
		[b"\xc2\x9b3;1;1;128;128;1;0x"]
	);
}

#[test]
fn decreqtparm_keeps_a_pending_wrap() {
	let mut t = terminal();
	feed(&mut t, &format!("{}\x1b[xx", "a".repeat(20)));
	assert_eq!(row(&t, 0), "a".repeat(20));
	assert_eq!(row(&t, 1), "x");
}

#[test]
fn push_and_pop_sgr_aliases_restore_everything() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;7m\x1b[#p\x1b[0m");
	assert!(!t.bold && !t.reverse);
	feed(&mut t, "\x1b[#q");
	assert!(t.bold && t.reverse);
}

#[test]
fn push_sgr_alias_takes_the_same_selectors() {
	// Only bold (1) is saved, so popping leaves reverse as it is.
	let mut t = terminal();
	feed(&mut t, "\x1b[1;7m\x1b[1#p\x1b[0m\x1b[#q");
	assert!(t.bold && !t.reverse);
}

#[test]
fn sgr_aliases_mix_with_the_brace_forms() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1m\x1b[#{\x1b[0m\x1b[#q");
	assert!(t.bold);
	feed(&mut t, "\x1b[0m\x1b[7m\x1b[#p\x1b[0m\x1b[#}");
	assert!(t.reverse);
}

#[test]
fn pop_sgr_alias_on_an_empty_stack_changes_nothing() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1m\x1b[#q");
	assert!(t.bold);
}

/// Six numbered rows after `scroll`.
fn scrolled(scroll: &str) -> Vec<String> {
	let mut t = terminal();
	feed(&mut t, &format!("1\r\n2\r\n3\r\n4\r\n5\r\n6{scroll}"));
	(0..6).map(|y| row(&t, y)).collect()
}

#[test]
fn caret_scrolls_down_like_sd() {
	assert_eq!(scrolled("\x1b[2^"), scrolled("\x1b[2T"));
	assert_eq!(scrolled("\x1b[2^"), ["", "", "1", "2", "3", "4"]);
}

#[test]
fn caret_scrolls_one_line_by_default() {
	assert_eq!(scrolled("\x1b[^"), ["", "1", "2", "3", "4", "5"]);
	assert_eq!(scrolled("\x1b[0^"), scrolled("\x1b[^"));
}

#[test]
fn caret_scrolls_inside_the_margins() {
	assert_eq!(scrolled("\x1b[2;4r\x1b[^"), ["1", "", "2", "3", "5", "6"]);
}

#[test]
fn decst8c_restores_a_stop_every_eight_columns() {
	let mut t = terminal();
	feed(&mut t, "\x1b[3g\x1b[?5W");
	assert_eq!(stops(&t), [8, 16]);
}

#[test]
fn decst8c_clears_other_stops() {
	let mut t = terminal();
	feed(&mut t, "\x1b[4G\x1bH\x1b[?5W");
	assert_eq!(stops(&t), [8, 16]);
	feed(&mut t, "\r\tx");
	assert_eq!(t.grid[0][8].ch, 'x');
}

#[test]
fn decst8c_needs_parameter_5() {
	let mut t = terminal();
	for request in ["\x1b[?W", "\x1b[?0W", "\x1b[?4W", "\x1b[?6W", "\x1b[5W"] {
		feed(&mut t, "\x1b[3g");
		feed(&mut t, request);
		assert_eq!(stops(&t), Vec::<usize>::new(), "{request:?}");
	}
}

#[test]
fn decst8c_is_a_level_5_control() {
	// The VT510 brought it; a VT420 leaves the stops alone.
	let mut t = terminal();
	feed(&mut t, "\x1b[64;1\"p\x1b[3g\x1b[?5W");
	assert_eq!(stops(&t), Vec::<usize>::new());
	feed(&mut t, "\x1b[65;1\"p\x1b[3g\x1b[?5W");
	assert_eq!(stops(&t), [8, 16]);
}

#[test]
fn decst8c_covers_columns_added_later() {
	let mut t = terminal();
	feed(&mut t, "\x1b[3g\x1b[?5W");
	t.resize(30, 6);
	assert_eq!(stops(&t), [8, 16, 24]);
}

#[test]
fn reports_are_answered_while_writing_the_status_line() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}");
	let asked = "\x1b[x\x1b[#S\x1b[\"v\x1b[&u";
	let replies: [&[u8]; 4] = [
		b"\x1b[2;1;1;128;128;1;0x",
		b"\x1b[0;10#S",
		b"\x1b[6;20;1;1;1\"w",
		b"\x1bP0!u%5\x1b\\",
	];
	assert_eq!(ask(&mut t, asked), replies);
}

#[test]
fn decst8c_sets_the_main_display_stops_from_the_status_line() {
	// Tab stops belong to the terminal, as TBC's do.
	let mut t = terminal();
	feed(&mut t, "\x1b[3g\x1b[2$~\x1b[1$}\x1b[?5W\x1b[0$}");
	assert_eq!(stops(&t), [8, 16]);
}
