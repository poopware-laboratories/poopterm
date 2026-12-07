//! DECRQCRA (`CSI Pid ; Pp ; Pt ; Pl ; Pb ; Pr * y`) asks for a checksum of
//! a screen rectangle; DECCKSR (`DCS Pid ! ~ xxxx ST`) answers with the
//! negated 16-bit sum of its characters. `screen_checksums` decides whether
//! it is answered: always, only on the alternate screen, or never.
use crate::{
	parser::Parser,
	term::{Term, checksums::ScreenChecksums},
	theme::{Theme, ThemeKind},
};

fn terminal(cols: usize, rows: usize, checksums: ScreenChecksums) -> Term {
	let mut term = Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into());
	term.screen_checksums = checksums;
	term
}

/// What the terminal answers after `bytes`, as text.
fn replies(term: &mut Term, bytes: &str) -> Vec<String> {
	Parser::new().advance(term, bytes.as_bytes());
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

/// The DECCKSR reply for `id` and characters summing to `sum`.
fn deccksr(id: u32, sum: u32) -> String {
	format!(
		"\x1bP{id}!~{:04X}\x1b\\",
		0x1_0000u32.wrapping_sub(sum) & 0xffff
	)
}

#[test]
fn one_cell_answers_its_character() {
	let mut term = terminal(4, 2, ScreenChecksums::On);
	// 'B' alone: 0x10000 - 0x42.
	assert_eq!(
		replies(&mut term, "AB\x1b[7;1;1;2;1;2*y"),
		["\x1bP7!~FFBE\x1b\\"]
	);
}

#[test]
fn missing_corners_mean_the_whole_page_blanks_included() {
	let mut term = terminal(4, 2, ScreenChecksums::On);
	let page = deccksr(3, 0x41 + 0x42 + 6 * 0x20);
	assert_eq!(
		replies(&mut term, "AB\x1b[3*y"),
		std::slice::from_ref(&page)
	);
	assert_eq!(replies(&mut term, "\x1b[3;1;0;0;0;0*y"), [page]);
}

#[test]
fn no_parameters_answer_id_zero_for_the_page() {
	let mut term = terminal(2, 1, ScreenChecksums::On);
	assert_eq!(replies(&mut term, "\x1b[*y"), [deccksr(0, 2 * 0x20)]);
}

#[test]
fn a_rectangle_spans_rows_and_columns() {
	let mut term = terminal(4, 3, ScreenChecksums::On);
	// Rows 2–3, columns 2–3: F, G, J and K.
	let text = "ABCD\r\nEFGH\r\nIJKL";
	let sum = u32::from(b'F' + b'G') + u32::from(b'J' + b'K');
	assert_eq!(
		replies(&mut term, &format!("{text}\x1b[1;1;2;2;3;3*y")),
		[deccksr(1, sum)]
	);
}

#[test]
fn corners_past_the_screen_mean_its_last_row_and_column() {
	let mut term = terminal(3, 2, ScreenChecksums::On);
	assert_eq!(
		replies(&mut term, "\x1b[2;3HZ\x1b[9;1;2;3;65535;65535*y"),
		[deccksr(9, u32::from(b'Z'))]
	);
}

#[test]
fn a_rectangle_that_ends_before_it_starts_sums_nothing() {
	let mut term = terminal(4, 4, ScreenChecksums::On);
	assert_eq!(
		replies(&mut term, "AAAA\x1b[5;1;3;1;2;4*y"),
		["\x1bP5!~0000\x1b\\"]
	);
	assert_eq!(
		replies(&mut term, "\x1b[6;1;1;4;4;2*y"),
		["\x1bP6!~0000\x1b\\"]
	);
}

#[test]
fn the_largest_id_comes_back_unchanged() {
	let mut term = terminal(1, 1, ScreenChecksums::On);
	assert_eq!(replies(&mut term, "\x1b[65535*y"), [deccksr(65535, 0x20)]);
}

#[test]
fn origin_mode_counts_from_the_margins() {
	// esctest's DECSET_DECOM_DECRQCRA: the cell at the top-left margin
	// corner is row 1, column 1 in origin mode.
	let mut term = terminal(10, 10, ScreenChecksums::On);
	let setup = "\x1b[5;5HX\x1b[5;7r\x1b[?69h\x1b[5;7s\x1b[?6h";
	assert_eq!(
		replies(&mut term, &format!("{setup}\x1b[1;1;1;1;1;1*y")),
		[deccksr(1, u32::from(b'X'))]
	);
}

#[test]
fn off_answers_nothing() {
	let mut term = terminal(4, 2, ScreenChecksums::Off);
	assert!(replies(&mut term, "AB\x1b[1*y\x1b[2;1;1;1;1;1*y").is_empty());
}

#[test]
fn alternate_answers_only_on_the_alternate_screen() {
	let mut term = terminal(2, 1, ScreenChecksums::Alternate);
	assert!(
		replies(&mut term, "pw\x1b[1*y").is_empty(),
		"the main screen stays private"
	);
	assert_eq!(
		replies(&mut term, "\x1b[?1049hok\x1b[2*y"),
		[deccksr(2, u32::from(b'o' + b'k'))]
	);
	assert!(
		replies(&mut term, "\x1b[?1049l\x1b[3*y").is_empty(),
		"nor after leaving it"
	);
}

#[test]
fn an_answer_follows_eight_bit_controls() {
	let mut term = terminal(1, 1, ScreenChecksums::On);
	assert_eq!(
		replies(&mut term, "\x1b G\x1b[4*y"),
		["\u{90}4!~FFE0\u{9c}"]
	);
}

#[test]
fn a_request_split_across_reads_is_answered_once() {
	let mut term = terminal(1, 1, ScreenChecksums::On);
	let mut parser = Parser::new();
	for piece in ["\x1b[", "8;1;1", ";1;1;1*", "y"] {
		parser.advance(&mut term, piece.as_bytes());
	}
	assert_eq!(term.responses, [deccksr(8, 0x20).into_bytes()]);
}

#[cfg(debug_assertions)]
#[test]
fn development_builds_answer_by_default() {
	let mut term = Term::new(1, 1, Theme::from_kind(ThemeKind::Poop), "/".into());
	assert_eq!(replies(&mut term, "\x1b[1*y"), [deccksr(1, 0x20)]);
}

#[cfg(not(debug_assertions))]
#[test]
fn release_builds_answer_nothing_by_default() {
	let mut term = Term::new(1, 1, Theme::from_kind(ThemeKind::Poop), "/".into());
	assert!(replies(&mut term, "\x1b[1*y").is_empty());
}

#[test]
fn settings_are_read_by_name_and_unknown_names_are_none() {
	for value in [
		ScreenChecksums::Off,
		ScreenChecksums::Alternate,
		ScreenChecksums::On,
	] {
		assert_eq!(ScreenChecksums::named(value.name()), Some(value));
	}
	assert_eq!(
		ScreenChecksums::named("alternate"),
		Some(ScreenChecksums::Alternate)
	);
	assert_eq!(ScreenChecksums::named("yes"), None);
	assert_eq!(ScreenChecksums::named("ON"), None);
}

#[test]
fn a_wide_character_counts_once_in_its_first_cell() {
	let mut term = terminal(4, 1, ScreenChecksums::On);
	let wide = u32::from('中');
	assert_eq!(
		replies(&mut term, "中\x1b[1;1;1;1;1;1*y"),
		[deccksr(1, wide)]
	);
	// Its second cell holds a blank, as an erased cell does.
	let both = replies(&mut term, "\x1b[2;1;1;1;1;2*y");
	assert_eq!(both, [deccksr(2, wide + 0x20)]);
}

#[test]
fn combining_marks_add_nothing_to_their_base() {
	let mut term = terminal(2, 1, ScreenChecksums::On);
	assert_eq!(
		replies(&mut term, "e\u{301}\x1b[1;1;1;1;1;1*y"),
		[deccksr(1, u32::from(b'e'))]
	);
}

#[test]
fn origin_mode_stops_corners_at_the_margins() {
	let mut term = terminal(6, 6, ScreenChecksums::On);
	// Margins rows 2–3, columns 2–3; a cell outside them must not count.
	let setup = "\x1b[2;2HA\x1b[3;3HB\x1b[4;4HZ\x1b[2;3r\x1b[?69h\x1b[2;3s\x1b[?6h";
	let sum = u32::from(b'A' + b'B') + 2 * 0x20;
	assert_eq!(
		replies(&mut term, &format!("{setup}\x1b[1;1;1;1;99;99*y")),
		[deccksr(1, sum)]
	);
}

#[test]
fn alternate_counts_every_kind_of_alternate_screen() {
	for (enter, leave) in [("\x1b[?47h", "\x1b[?47l"), ("\x1b[?1047h", "\x1b[?1047l")] {
		let mut term = terminal(1, 1, ScreenChecksums::Alternate);
		assert_eq!(
			replies(&mut term, &format!("{enter}\x1b[1*y")).len(),
			1,
			"{enter:?}"
		);
		assert!(
			replies(&mut term, &format!("{leave}\x1b[1*y")).is_empty(),
			"{leave:?}"
		);
	}
}

#[test]
fn history_scrolled_off_the_page_is_not_read() {
	let mut term = terminal(1, 1, ScreenChecksums::On);
	assert_eq!(
		replies(&mut term, "S\r\nT\x1b[1*y"),
		[deccksr(1, u32::from(b'T'))]
	);
}

#[test]
fn a_full_reset_keeps_the_setting() {
	// The setting comes from the config, not from the program: RIS must
	// not bring back the build's default.
	for setting in [
		ScreenChecksums::Off,
		ScreenChecksums::Alternate,
		ScreenChecksums::On,
	] {
		let mut term = terminal(1, 1, setting);
		replies(&mut term, "\x1bc");
		assert_eq!(term.screen_checksums, setting);
	}
}
