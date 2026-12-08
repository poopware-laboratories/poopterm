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
	assert_eq!(
		c1::eight_bit(b"\x1b]10;rgb:0/0/0\x07"),
		b"\xc2\x9d10;rgb:0/0/0\x07"
	);
	assert_eq!(
		c1::eight_bit(b"\x1b_Gi=1;OK\x1b\\"),
		b"\xc2\x9fGi=1;OK\xc2\x9c"
	);
	assert_eq!(
		c1::eight_bit(b"\x1b@\x1b_"),
		b"\xc2\x80\xc2\x9f",
		"the ends of the C1 range"
	);
}

#[test]
fn other_bytes_pass_through() {
	assert_eq!(c1::eight_bit(b"abort\n"), b"abort\n");
	assert_eq!(
		c1::eight_bit(b"\x1b?\x1b`\x1bc"),
		b"\x1b?\x1b`\x1bc",
		"outside 0x40–0x5f"
	);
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
	assert_eq!(
		replies(&mut t, "\x1bP$qm\x1b\\"),
		[b"\xc2\x901$r0m\xc2\x9c".to_vec()]
	);
	assert_eq!(replies(&mut t, "\x1b F\x1b[5n"), [b"\x1b[0n".to_vec()]);
}

#[test]
fn a_reply_keeps_the_mode_it_was_made_in() {
	let mut t = terminal();
	let got = replies(&mut t, "\x1b[5n\x1b G\x1b[5n\x1b F\x1b[5n");
	assert_eq!(
		got,
		[
			b"\x1b[0n".to_vec(),
			b"\xc2\x9b0n".to_vec(),
			b"\x1b[0n".to_vec()
		]
	);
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
	assert_eq!(
		replies(&mut t, "\x1bP$q\"p\x1b\\"),
		[b"\x1bP1$r65;1\"p\x1b\\".to_vec()]
	);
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

/// Every kind of reply, as (query, 7-bit reply, 8-bit reply): each place
/// that answers goes through the same switch. `VERSION` stands for the
/// crate's version as secondary DA reports it, which each release moves.
const REPLIES: [(&str, &str, &str); 22] = [
	(
		"\x1b[c",
		"\x1b[?65;4;6;9;15;16;21;22;28c",
		"\u{9b}?65;4;6;9;15;16;21;22;28c",
	),
	("\x1b[>c", "\x1b[>64;VERSION;0c", "\u{9b}>64;VERSION;0c"),
	("\x1b[=c", "\x1bP!|00000000\x1b\\", "\u{90}!|00000000\u{9c}"),
	("\x1b[5n", "\x1b[0n", "\u{9b}0n"),
	("\x1b[6n", "\x1b[1;1R", "\u{9b}1;1R"),
	("\x1b[?6n", "\x1b[?1;1;1R", "\u{9b}?1;1;1R"),
	("\x1b[?15n", "\x1b[?13n", "\u{9b}?13n"),
	("\x1b[4$p", "\x1b[4;2$y", "\u{9b}4;2$y"),
	("\x1b[?7$p", "\x1b[?7;1$y", "\u{9b}?7;1$y"),
	(
		"\x1bP$qr\x1b\\",
		"\x1bP1$r1;4r\x1b\\",
		"\u{90}1$r1;4r\u{9c}",
	),
	(
		"\x1bP+q636f6c73\x1b\\",
		"\x1bP1+r636F6C73=3830\x1b\\",
		"\u{90}1+r636F6C73=3830\u{9c}",
	),
	(
		"\x1b]10;rgb:12/34/56\x1b\\\x1b]10;?\x1b\\",
		"\x1b]10;rgb:1212/3434/5656\x1b\\",
		"\u{9d}10;rgb:1212/3434/5656\u{9c}",
	),
	(
		"\x1b]4;1;rgb:ab/cd/ef\x07\x1b]4;1;?\x07",
		"\x1b]4;1;rgb:abab/cdcd/efef\x07",
		"\u{9d}4;1;rgb:abab/cdcd/efef\x07",
	),
	("\x1b[18t", "\x1b[8;4;10t", "\u{9b}8;4;10t"),
	("\x1b[14t", "\x1b[4;80;100t", "\u{9b}4;80;100t"),
	("\x1b[#|", "\x1b[0m", "\u{9b}0m"),
	("\x1b[?m", "\x1b[>0;0m", "\u{9b}>0;0m"),
	("\x1b[?4m", "\x1b[>4;0m", "\u{9b}>4;0m"),
	("\x1b[?u", "\x1b[?0u", "\u{9b}?0u"),
	(
		"\x1b[1$w",
		"\x1bP1$u1;1;1;@;@;@;0;2;@;BBBB\x1b\\",
		"\u{90}1$u1;1;1;@;@;@;0;2;@;BBBB\u{9c}",
	),
	("\x1b[2$w", "\x1bP2$u9\x1b\\", "\u{90}2$u9\u{9c}"),
	(
		"\x1b_Gi=1,a=q,s=1,v=1,f=24;AAAA\x1b\\",
		"\x1b_Gi=1;OK\x1b\\",
		"\u{9f}Gi=1;OK\u{9c}",
	),
];

/// `reply` with the version filled in.
fn expected(reply: &str) -> Vec<u8> {
	let version = crate::parser::version_number().to_string();
	reply.replace("VERSION", &version).into_bytes()
}

#[test]
fn the_version_secondary_da_reports_is_the_crates() {
	// major·10000 + minor·100 + patch: 26.12.1 is 261201.
	let mut parts = env!("CARGO_PKG_VERSION").split('.');
	let mut next = || parts.next().unwrap().parse::<u32>().unwrap();
	let (major, minor, patch) = (next(), next(), next());
	let number = crate::parser::version_number();
	assert_eq!(number, major * 10_000 + minor * 100 + patch);
	assert!(number > 260_000, "a YY.M.PATCH version from 2026 on");
}

#[test]
fn every_kind_of_reply_is_7_bit_by_default() {
	for (query, seven, _) in REPLIES {
		let mut t = terminal();
		assert_eq!(replies(&mut t, query), [expected(seven)], "{query:?}");
	}
}

#[test]
fn every_kind_of_reply_uses_c1_controls_after_s8c1t() {
	for (query, _, eight) in REPLIES {
		let mut t = terminal();
		feed(&mut t, "\x1b G");
		let got = replies(&mut t, query);
		assert_eq!(got, [expected(eight)], "{query:?}");
		assert!(
			!got[0].contains(&0x1b),
			"{query:?}: no 7-bit introducer left"
		);
	}
}

#[test]
fn notification_events_follow_the_mode_too() {
	use crate::term::notifications::{Event, Request};
	let mut t = terminal();
	feed(&mut t, "\x1b G\x1b]99;i=x:a=report:c=1;hi\x1b\\");
	let requests = std::mem::take(&mut t.notifications.requests);
	let [Request::Show(shown)] = &requests[..] else {
		panic!("expected one notification");
	};
	t.notification_event(shown.token, Event::Activated(None));
	t.notification_event(shown.token, Event::Closed);
	assert_eq!(
		t.responses,
		[
			"\u{9d}99;i=x;\u{9c}".as_bytes(),
			"\u{9d}99;i=x:p=close;\u{9c}".as_bytes()
		]
	);
}

#[test]
fn s8c1t_and_decscl_split_across_reads_still_apply() {
	let mut t = terminal();
	let mut parser = Parser::new();
	parser.advance(&mut t, b"\x1b");
	parser.advance(&mut t, b" ");
	parser.advance(&mut t, b"G");
	assert!(t.eight_bit_controls);
	parser.advance(&mut t, b"\x1b[65;");
	parser.advance(&mut t, b"1\"");
	parser.advance(&mut t, b"p");
	assert!(!t.eight_bit_controls);
}
