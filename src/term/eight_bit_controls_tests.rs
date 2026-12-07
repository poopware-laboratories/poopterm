//! S8C1T and S7C1T (`ESC SP G`, `ESC SP F`) and DECSCL's second parameter:
//! replies start with C1 controls instead of `ESC` sequences. The stream is
//! UTF-8, so each C1 control goes out as its code point (U+0080–U+009F).
use crate::{
	parser::Parser,
	term::{Term, c1},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn replies(term: &mut Term, query: &str) -> Vec<Vec<u8>> {
	feed(term, query);
	std::mem::take(&mut term.responses)
}

#[test]
fn introducers_become_c1_code_points() {
	assert_eq!(c1::eight_bit(b"\x1b[0n"), b"\xc2\x9b0n");
	assert_eq!(c1::eight_bit(b"\x1bP1$r0m\x1b\\"), b"\xc2\x901$r0m\xc2\x9c");
	assert_eq!(c1::eight_bit(b"\x1b]10;rgb:0/0/0\x07"), b"\xc2\x9d10;rgb:0/0/0\x07");
	assert_eq!(c1::eight_bit(b"\x1b_Gi=1;OK\x1b\\"), b"\xc2\x9fGi=1;OK\xc2\x9c");
	assert_eq!(c1::eight_bit(b"\x1b@\x1b_"), b"\xc2\x80\xc2\x9f", "the ends of the C1 range");
}

#[test]
fn other_bytes_pass_through() {
	assert_eq!(c1::eight_bit(b"abort\n"), b"abort\n");
	assert_eq!(c1::eight_bit(b"\x1b?\x1b`\x1bc"), b"\x1b?\x1b`\x1bc", "outside 0x40–0x5f");
	assert_eq!(c1::eight_bit(b"x\x1b"), b"x\x1b", "a final ESC");
	assert_eq!(c1::eight_bit("é\x1b[".as_bytes()), "é\u{9b}".as_bytes());
	assert_eq!(c1::eight_bit(b""), b"");
}

#[test]
fn replies_are_7_bit_by_default() {
	let mut t = terminal();
	assert_eq!(replies(&mut t, "\x1b[5n"), [b"\x1b[0n".to_vec()]);
}

#[test]
fn s8c1t_switches_replies_to_c1_and_s7c1t_back() {
	let mut t = terminal();
	assert_eq!(replies(&mut t, "\x1b G\x1b[5n"), [b"\xc2\x9b0n".to_vec()]);
	assert_eq!(replies(&mut t, "\x1bP$qm\x1b\\"), [b"\xc2\x901$r0m\xc2\x9c".to_vec()]);
	assert_eq!(replies(&mut t, "\x1b F\x1b[5n"), [b"\x1b[0n".to_vec()]);
}

#[test]
fn a_reply_keeps_the_mode_it_was_made_in() {
	let mut t = terminal();
	let got = replies(&mut t, "\x1b[5n\x1b G\x1b[5n\x1b F\x1b[5n");
	assert_eq!(got, [b"\x1b[0n".to_vec(), b"\xc2\x9b0n".to_vec(), b"\x1b[0n".to_vec()]);
}

#[test]
fn decscl_selects_the_controls_with_its_second_parameter() {
	for (pc, eight) in [("0", true), ("1", false), ("2", true), ("", true)] {
		let mut t = terminal();
		feed(&mut t, &format!("\x1b[65;{pc}\"p"));
		assert_eq!(t.eight_bit_controls, eight, "65;{pc}");
	}
	let mut t = terminal();
	feed(&mut t, "\x1b G\x1b[61;2\"p");
	assert!(!t.eight_bit_controls, "level 1 has only 7-bit controls");
}

#[test]
fn decscl_ignores_levels_it_does_not_know() {
	for level in ["60", "66", "0", "100"] {
		let mut t = terminal();
		feed(&mut t, &format!("abc\x1b[?7l\x1b[{level};2\"p"));
		assert!(!t.eight_bit_controls, "{level}");
		assert!(!t.auto_wrap, "{level}: no soft reset");
	}
}

#[test]
fn decscl_does_a_soft_reset_as_decstr_does() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?7l\x1b[2;3r\x1b[?6h\x1b[64;1\"p");
	assert!(t.auto_wrap);
	assert!(!t.origin_mode);
	assert_eq!((t.scroll_top, t.scroll_bottom), (0, 3));
}

#[test]
fn decrqss_reports_the_controls_with_the_level() {
	let mut t = terminal();
	assert_eq!(replies(&mut t, "\x1bP$q\"p\x1b\\"), [b"\x1bP1$r65;1\"p\x1b\\".to_vec()]);
	assert_eq!(
		replies(&mut t, "\x1b G\x1bP$q\"p\x1b\\"),
		[b"\xc2\x901$r65;2\"p\xc2\x9c".to_vec()]
	);
}

#[test]
fn ris_goes_back_to_7_bit_but_decstr_does_not() {
	let mut t = terminal();
	feed(&mut t, "\x1b G\x1b[!p");
	assert!(t.eight_bit_controls, "DECSTR keeps it, as in xterm");
	feed(&mut t, "\x1bc");
	assert!(!t.eight_bit_controls);
}

#[test]
fn other_intermediates_with_g_and_f_change_nothing() {
	let mut t = terminal();
	feed(&mut t, "\x1b#G\x1b!G\x1bG");
	assert!(!t.eight_bit_controls);
}
