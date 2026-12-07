//! DECSCL (`CSI 6x ; Pc " p`) picks the conformance level: the terminal
//! then acts as that generation of VT did. Level 1 (VT100) has no 8-bit
//! controls, level 2 (VT200) no DECRQM, level 3 (VT300) no left and right
//! margins, level 4 (VT400) no DECNCSM; level 5 (VT500) has everything.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

/// The replies to `bytes`, as text.
fn replies(term: &mut Term, bytes: &str) -> Vec<String> {
	Parser::new().advance(term, bytes.as_bytes());
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn level_two_does_not_answer_decrqm() {
	// esctest's DECSCL_Level2DoesntSupportDECRQM.
	let mut term = terminal();
	assert!(replies(&mut term, "\x1b[62;1\"p\x1b[4$p\x1b[?7$p").is_empty());
}

#[test]
fn level_three_answers_decrqm_but_ignores_left_and_right_margins() {
	// esctest's DSCSCL_Level3_SupportsDECRQMDoesntSupportDECSLRM.
	let mut term = terminal();
	assert_eq!(replies(&mut term, "\x1b[63;1\"p\x1b[4$p"), ["\x1b[4;2$y"]);
	replies(&mut term, "\x1b[?69h\x1b[5;6s\x1b[1;5Habc");
	assert_eq!(term.cx, 7, "text runs past column 6");
	assert_eq!((term.left_margin, term.right_margin), (0, 19));
}

#[test]
fn at_level_three_csi_s_saves_the_cursor() {
	// Without DECSLRM, `CSI s` is SCOSC whatever DECLRMM says.
	let mut term = terminal();
	replies(
		&mut term,
		"\x1b[63;1\"p\x1b[?69h\x1b[2;3H\x1b[5;6s\x1b[4;9H\x1b[u",
	);
	assert_eq!((term.cx, term.cy), (2, 1));
}

#[test]
fn level_four_has_margins_but_not_decncsm() {
	// esctest's DECSCL_Level4_SupportsDECSLRMDoesntSupportDECNCSM.
	let mut term = terminal();
	replies(
		&mut term,
		"\x1b[64;1\"p\x1b[?40h\x1b[?3l\x1b[?95h\x1b[1;1H1\x1b[?3h",
	);
	assert_eq!(term.grid[0][0].ch, ' ', "DECCOLM clears despite DECNCSM");
	replies(&mut term, "\x1b[?69h\x1b[5;6s\x1b[1;5Habc");
	assert_eq!(term.cx, 5, "text wraps at column 6");
}

#[test]
fn level_five_keeps_the_text_with_decncsm() {
	let mut term = terminal();
	replies(
		&mut term,
		"\x1b[65;1\"p\x1b[?40h\x1b[?95h\x1b[1;1H1\x1b[?3h",
	);
	assert_eq!(term.grid[0][0].ch, '1');
}

#[test]
fn level_one_refuses_eight_bit_controls() {
	let mut term = terminal();
	assert_eq!(replies(&mut term, "\x1b[61\"p\x1b G\x1b[c").len(), 1);
	assert!(!term.eight_bit_controls);
	// Level 2 takes S8C1T again.
	replies(&mut term, "\x1b[62;1\"p\x1b G");
	assert!(term.eight_bit_controls);
}

#[test]
fn decrqss_reports_the_level_and_its_controls() {
	let mut term = terminal();
	for (set, report) in [
		("\x1b[61\"p", "61;1"),
		("\x1b[63;1\"p", "63;1"),
		("\x1b[64;1\"p", "64;1"),
		("\x1b[65;1\"p", "65;1"),
	] {
		assert_eq!(
			replies(&mut term, &format!("{set}\x1bP$q\"p\x1b\\")),
			[format!("\x1bP1$r{report}\"p\x1b\\")],
			"{set:?}"
		);
	}
	// Level 2 cannot answer DECRQM but can answer DECRQSS, in 8-bit form.
	assert_eq!(
		replies(&mut term, "\x1b[62;2\"p\x1bP$q\"p\x1b\\"),
		["\u{90}1$r62;2\"p\u{9c}"]
	);
}

#[test]
fn an_unknown_level_changes_nothing() {
	let mut term = terminal();
	replies(&mut term, "\x1b[63;1\"p\x1b[60\"p\x1b[66\"p\x1b[\"p");
	assert!(replies(&mut term, "\x1b[?69h\x1b[5;6s\x1b[1;5Habc").is_empty());
	assert_eq!(term.cx, 7, "still level 3");
}

#[test]
fn a_full_reset_returns_to_level_five() {
	let mut term = terminal();
	replies(&mut term, "\x1b[62;1\"p\x1bc");
	assert_eq!(replies(&mut term, "\x1b[4$p"), ["\x1b[4;2$y"]);
}

#[test]
fn a_soft_reset_keeps_the_level() {
	let mut term = terminal();
	replies(&mut term, "\x1b[62;1\"p\x1b[!p");
	assert!(replies(&mut term, "\x1b[4$p").is_empty());
}
