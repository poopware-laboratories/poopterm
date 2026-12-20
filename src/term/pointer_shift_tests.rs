//! XTSMPOINTER (`CSI > Ps p`) chooses when typing hides the pointer, and
//! XTSHIFTESCAPE (`CSI > Ps s`) whether Shift overrides mouse tracking so
//! the user can select. Both default to xterm's choices: 1 and 0.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn after(bytes: &str) -> Term {
	let mut t = terminal();
	Parser::new().advance(&mut t, bytes.as_bytes());
	t
}

#[test]
fn defaults_follow_xterm() {
	let t = terminal();
	assert_eq!(t.pointer_mode, 1);
	assert!(t.shift_selects);
}

#[test]
fn xtsmpointer_takes_each_mode() {
	for mode in 0..=3 {
		assert_eq!(
			after(&format!("\x1b[>{mode}p")).pointer_mode,
			mode,
			"{mode}"
		);
	}
}

#[test]
fn xtsmpointer_without_a_parameter_never_hides() {
	// xterm would restore its default, 1, but `CSI > p` and `CSI > 0 p`
	// reach the terminal alike; reading both as 0 never hides the pointer
	// from a user who did not want it hidden.
	assert_eq!(after("\x1b[>3p\x1b[>p").pointer_mode, 0);
}

#[test]
fn xtsmpointer_ignores_values_past_3() {
	assert_eq!(after("\x1b[>0p\x1b[>4p").pointer_mode, 0);
	assert_eq!(after("\x1b[>2p\x1b[>65535p").pointer_mode, 2);
}

#[test]
fn xtsmpointer_needs_its_intermediate() {
	// `CSI p` and `CSI ? p` are other sequences, or none.
	assert_eq!(after("\x1b[0p\x1b[?0p").pointer_mode, 1);
}

#[test]
fn xtshiftescape_1_hands_shift_to_the_program() {
	assert!(!after("\x1b[>1s").shift_selects);
}

#[test]
fn xtshiftescape_0_and_no_parameter_let_shift_select() {
	assert!(after("\x1b[>1s\x1b[>0s").shift_selects);
	assert!(after("\x1b[>1s\x1b[>s").shift_selects);
}

#[test]
fn xtshiftescape_refuses_the_values_reserved_for_the_resource() {
	// 2 and 3 are disallowed in the control sequence: neither changes
	// the choice, whichever it was.
	for value in [2, 3, 65535] {
		assert!(after(&format!("\x1b[>{value}s")).shift_selects, "{value}");
		let handed = after(&format!("\x1b[>1s\x1b[>{value}s"));
		assert!(!handed.shift_selects, "{value}");
	}
}

#[test]
fn ris_restores_both_defaults() {
	let t = after("\x1b[>3p\x1b[>1s\x1bc");
	assert_eq!(t.pointer_mode, 1);
	assert!(t.shift_selects);
}

#[test]
fn decstr_keeps_both_choices() {
	// They are settings of the terminal, like xterm's resources.
	let t = after("\x1b[>3p\x1b[>1s\x1b[!p");
	assert_eq!(t.pointer_mode, 3);
	assert!(!t.shift_selects);
}

#[test]
fn both_apply_while_writing_the_status_line() {
	let t = after("\x1b[2$~\x1b[1$}\x1b[>0p\x1b[>1s");
	assert_eq!(t.pointer_mode, 0);
	assert!(!t.shift_selects);
	assert_eq!(t.status_line.text().trim_end(), "");
}
