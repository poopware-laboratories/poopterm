//! Character sets through escape sequences: SCS into G0–G3, the locking
//! shifts SI, SO, LS2 and LS3 into GL, LS1R–LS3R into GR, and the single
//! shifts SS2 and SS3, in their 7-bit and 8-bit forms.
use crate::{
	parser::Parser,
	term::{Charset, Term},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(12, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// The top row after `bytes`, trailing blanks dropped.
fn shown(bytes: &str) -> String {
	let mut t = terminal();
	feed(&mut t, bytes);
	let row: String = t.grid[0]
		.iter()
		.filter(|cell| cell.width > 0)
		.map(|cell| cell.ch)
		.collect();
	row.trim_end().to_owned()
}

#[test]
fn g0_takes_every_set_this_terminal_has() {
	assert_eq!(shown("\x1b(0qx\x1b(B"), "─│");
	assert_eq!(shown("\x1b(A#1"), "£1");
	assert_eq!(shown("\x1b(%5!W"), "¡Œ");
	assert_eq!(shown("\x1b(<!W"), "¡Œ");
	assert_eq!(shown("\x1b(>D{"), "Δ←");
	assert_eq!(shown("\x1b(0q\x1b(Bq"), "─q");
}

#[test]
fn so_and_si_switch_between_g1_and_g0() {
	assert_eq!(shown("\x1b)>a\x0ea\x0fa"), "aαa");
}

#[test]
fn ls2_and_ls3_lock_g2_and_g3_into_gl() {
	assert_eq!(shown("\x1b*0\x1b+Aq#\x1bnq#\x1boq#\x0fq#"), "q#─#q£q#");
}

#[test]
fn ss2_and_ss3_map_one_character() {
	assert_eq!(shown("\x1b*0\x1b+>qq\x1bNqq\x1bOaa"), "qq─qαa");
}

#[test]
fn eight_bit_single_shifts_work_like_their_escapes() {
	assert_eq!(shown("\x1b*0\x1b+>\u{8e}qq\u{8f}aa"), "─qαa");
}

#[test]
fn a_single_shift_covers_wide_characters_and_marks_too() {
	// The shift belongs to the next graphic character, whatever it is.
	assert_eq!(shown("\x1b*0\x1bN猫q"), "猫q");
	// `e` is ␊ in DEC Special Graphic; its mark joins it, and the shift
	// is used up.
	assert_eq!(shown("\x1b*0\x1bNe\u{301}q"), "␊q");
}

#[test]
fn a_later_single_shift_replaces_an_earlier_one() {
	assert_eq!(shown("\x1b*0\x1b+>\x1bN\x1bOaa"), "αa");
}

#[test]
fn controls_between_a_single_shift_and_its_character_keep_it() {
	assert_eq!(shown("\x1b*0\x1bN\x08\x1b[Cq"), " ─");
}

#[test]
fn ninety_six_character_sets_go_into_g1_to_g3() {
	assert_eq!(shown("\x1b-A\x0e!A`\x0f!"), "¡Áà!");
	assert_eq!(shown("\x1b.A\x1bN!"), "¡");
	assert_eq!(shown("\x1b/A\x1bo~"), "þ");
}

#[test]
fn a_96_character_set_shows_space_as_no_break_space() {
	let mut t = terminal();
	feed(&mut t, "\x1b-A\x0e a");
	assert_eq!((t.grid[0][0].ch, t.grid[0][1].ch), ('\u{a0}', 'á'));
}

#[test]
fn gr_shifts_are_kept_and_change_no_text() {
	let mut t = terminal();
	feed(&mut t, "\x1b-A\x1b~é!");
	assert_eq!(t.charsets.gr, 1);
	assert_eq!((t.grid[0][0].ch, t.grid[0][1].ch), ('é', '!'));
	feed(&mut t, "\x1b}");
	assert_eq!(t.charsets.gr, 2);
	feed(&mut t, "\x1b|");
	assert_eq!(t.charsets.gr, 3);
}

#[test]
fn unknown_designations_keep_the_set_and_print_nothing() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1b(\"?\x1b(4\x1b.Bq");
	assert_eq!(t.charsets.sets[0], Charset::DecSpecial);
	assert_eq!(t.charsets.sets[2], Charset::Ascii);
	assert_eq!(t.grid[0][0].ch, '─');
	assert_eq!(t.cx, 1);
}

#[test]
fn shifts_keep_a_pending_wrap() {
	let mut t = terminal();
	feed(&mut t, &"x".repeat(12));
	assert!(t.wrap_pending);
	feed(&mut t, "\x1bn\x1bo\x1b~\x1b}\x1b|\x1bN\x1bO\x0e\x0f");
	assert!(t.wrap_pending);
	feed(&mut t, "y");
	assert_eq!((t.cy, t.grid[1][0].ch), (1, 'y'));
}

#[test]
fn decsc_and_decrc_keep_sets_shifts_and_a_waiting_single_shift() {
	let mut t = terminal();
	feed(&mut t, "\x1b*0\x1b+>\x1bo\x1b|\x1bN\x1b7");
	let saved = t.charsets;
	feed(&mut t, "\x1b*B\x1b+B\x0f\x1b}\x1bO");
	assert_ne!(t.charsets, saved);
	feed(&mut t, "\x1b8");
	assert_eq!(t.charsets, saved);
	feed(&mut t, "qa");
	assert_eq!((t.grid[0][0].ch, t.grid[0][1].ch), ('─', 'α'));
}

#[test]
fn a_full_reset_returns_to_the_defaults() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1b-A\x1bn\x1b~\x1bO\x1bc");
	assert_eq!(t.charsets, crate::term::Charsets::default());
}

#[test]
fn batched_ascii_runs_translate_like_single_characters() {
	// Long runs go through the fast printing paths; with a set in GL they
	// must translate every character, and a single shift only the first.
	let run = "lqqqqqqqqqqk";
	assert_eq!(shown(&format!("\x1b(0{run}")), "┌──────────┐");
	assert_eq!(shown(&format!("\x1b*0\x1bN{run}")), "┌qqqqqqqqqqk");
	assert_eq!(shown(&format!("\x1b(>{}", "abcdefgh")), "αβχδεφγη");
}

#[test]
fn decstr_forgets_saved_sets_with_the_saved_cursor() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1b7\x1b[!p\x1b8");
	assert_eq!(t.charsets, crate::term::Charsets::default());
}

#[test]
fn rep_repeats_the_character_as_shown() {
	assert_eq!(shown("\x1b(0q\x1b[3b"), "────");
	// A single shift covers the first; REP repeats what it showed.
	assert_eq!(shown("\x1b*0\x1bNq\x1b[2bq"), "───q");
}

#[test]
fn insert_mode_inserts_translated_characters() {
	assert_eq!(shown("abc\r\x1b[4h\x1b(0qx\x1b(B\x1b[4l"), "─│abc");
}

#[test]
fn margins_take_translated_characters_one_by_one() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[?69h\x1b[3;5s\x1b[1;3H\x1b(0qqqqq\x1b(B\x1b[?69l",
	);
	let row: String = (2..5).map(|x| t.grid[0][x].ch).collect();
	assert_eq!(row, "───");
	assert_eq!(t.grid[1][2].ch, '─', "the rest wrapped inside the margins");
}

#[test]
fn strings_and_queries_between_a_shift_and_its_character_keep_it() {
	assert_eq!(shown("\x1b*0\x1bN\x1b]2;title\x07q"), "─");
	assert_eq!(shown("\x1b*0\x1bN\x1b[6n\x1b[mq"), "─");
}

#[test]
fn text_past_ascii_is_never_translated() {
	assert_eq!(shown("\x1b(0é猫\u{2500}q"), "é猫──");
	assert_eq!(shown("\x1b(>éa"), "éα");
}

#[test]
fn the_8_bit_shifts_alone_are_not_text() {
	let mut t = terminal();
	feed(&mut t, "\u{8e}\u{8f}");
	assert_eq!((t.cx, t.charsets.single_shift), (0, Some(3)));
}

#[test]
fn line_drawing_through_g1_and_so_is_unchanged() {
	// What curses and dialog send with smacs and rmacs.
	assert_eq!(shown("\x1b)0\x0elqqk\x0f ok"), "┌──┐ ok");
}

#[test]
fn ls2_and_ls3_hold_across_lines_until_another_shift() {
	let mut t = terminal();
	feed(&mut t, "\x1b*0\x1bnq\r\nq\x1b[2;3Hq\x0fq");
	assert_eq!(t.grid[0][0].ch, '─');
	assert_eq!(
		(t.grid[1][0].ch, t.grid[1][2].ch, t.grid[1][3].ch),
		('─', '─', 'q')
	);
}

#[test]
fn a_single_shift_into_an_ascii_set_still_takes_one_character() {
	let mut t = terminal();
	feed(&mut t, "\x1b(0\x1bNqq");
	assert_eq!((t.grid[0][0].ch, t.grid[0][1].ch), ('q', '─'));
	assert_eq!(t.charsets.single_shift, None);
}

#[test]
fn an_escape_that_cuts_a_string_short_still_designates() {
	// ESC ends an OSC or DCS string and starts its own sequence.
	let mut t = terminal();
	feed(&mut t, "\x1b]2;title\x1b(0q");
	assert_eq!(t.charsets.sets[0], Charset::DecSpecial);
	feed(&mut t, "\x1bP$q\x1b*>\x1bNa");
	assert_eq!(t.charsets.sets[2], Charset::DecTechnical);
	assert_eq!((t.grid[0][0].ch, t.grid[0][1].ch), ('─', 'α'));
}

#[test]
fn national_sets_show_only_while_decnrcm_is_set() {
	assert_eq!(shown("\x1b(K{|}~"), "{|}~");
	assert_eq!(shown("\x1b[?42h\x1b(K{|}~"), "äöüß");
	assert_eq!(shown("\x1b(K\x1b[?42h[\\]\x1b[?42l["), "ÄÖÜ[");
}

#[test]
fn every_national_set_reaches_the_screen() {
	for (designate, shown_text) in [
		("\x1b(C", "Åå"),
		("\x1b(R", "§è"),
		("\x1b(Q", "êè"),
		("\x1b(Y", "éè"),
		("\x1b(E", "Åå"),
		("\x1b(Z", "¿ç"),
		("\x1b(H", "Åå"),
		("\x1b(=", "êü"),
	] {
		assert_eq!(
			shown(&format!("\x1b[?42h{designate}]}}")),
			shown_text,
			"{designate:?}"
		);
	}
}

#[test]
fn national_sets_work_from_g1_to_g3_too() {
	assert_eq!(
		shown("\x1b[?42h\x1b)K\x1b*Z\x1b+=\x0e{\x0f{\x1bN|\x1bO#"),
		"ä{ñù"
	);
}

#[test]
fn decnrcm_is_reported_and_reset_by_decstr_and_ris() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?42h\x1b[?42$p");
	assert_eq!(t.responses.pop(), Some(b"\x1b[?42;1$y".to_vec()));
	feed(&mut t, "\x1b[!p\x1b[?42$p");
	assert_eq!(t.responses.pop(), Some(b"\x1b[?42;2$y".to_vec()));
	feed(&mut t, "\x1b[?42h\x1bc");
	assert!(!t.national_mode);
}

#[test]
fn decnrcm_is_not_saved_with_the_cursor() {
	let mut t = terminal();
	feed(&mut t, "\x1b(K\x1b7\x1b[?42h\x1b8{");
	assert!(t.national_mode);
	assert_eq!(t.grid[0][0].ch, 'ä');
}

#[test]
fn xtsave_and_xtrestore_keep_decnrcm() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?42h\x1b[?42s\x1b[?42l\x1b[?42r");
	assert!(t.national_mode);
}

#[test]
fn primary_da_lists_national_replacement_sets() {
	let mut t = terminal();
	feed(&mut t, "\x1b[c");
	let reply = String::from_utf8(t.responses.pop().unwrap()).unwrap();
	let codes: Vec<&str> = reply
		.trim_start_matches("\x1b[?")
		.trim_end_matches('c')
		.split(';')
		.collect();
	assert!(codes.contains(&"9"), "{reply:?}");
	assert_eq!(codes, ["65", "4", "6", "9", "21", "22", "28"]);
}
