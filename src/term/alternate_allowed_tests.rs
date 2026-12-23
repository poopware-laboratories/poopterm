//! xterm's private mode 1046: whether alternate-screen switching is allowed.

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn replies(term: &mut Term) -> Vec<String> {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn switching_is_allowed_at_start_and_1046_reports_set() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1046$p");
	if replies(&mut t) != ["\x1b[?1046;1$y"] {
		return Err("patch #412: 1046 reports its own sense, not titeInhibit's");
	}
	Ok(())
}

#[test]
fn resetting_1046_leaves_the_alternate_screen_and_forbids_it() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "shell\x1b[?1049h\x1b[?1046l");
	if t.primary_screen.is_some() || !t.grid[0].iter().any(|cell| cell.ch == 's') {
		return Err("disabling 1046 returns to the normal screen");
	}
	feed(&mut t, "\x1b[?1049h");
	if t.primary_screen.is_some() {
		return Err("while disabled, 1049 does not switch");
	}
	feed(&mut t, "\x1b[?1046$p");
	if replies(&mut t) != ["\x1b[?1046;2$y"] {
		return Err("1046 is now reset");
	}
	Ok(())
}

#[test]
fn setting_1046_allows_switching_again() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1046l\x1b[?1046h\x1b[?1049h");
	if t.primary_screen.is_none() {
		return Err("setting 1046 allows 1049 again");
	}
	Ok(())
}

#[test]
fn all_three_switching_modes_are_gated() -> Result<(), &'static str> {
	for mode in [47, 1047, 1049] {
		let mut t = terminal();
		feed(&mut t, "\x1b[?1046l");
		feed(&mut t, &format!("\x1b[?{mode}h"));
		if t.primary_screen.is_some() {
			return Err("a disabled terminal does not switch");
		}
		feed(&mut t, &format!("\x1b[?{mode}l"));
		if t.primary_screen.is_some() {
			return Err("leaving the alternate screen is harmless");
		}
	}
	Ok(())
}

#[test]
fn each_mode_still_switches_when_allowed() -> Result<(), &'static str> {
	for mode in [47, 1047, 1049] {
		let mut t = terminal();
		feed(&mut t, &format!("\x1b[?{mode}h"));
		if t.primary_screen.is_none() {
			return Err("allowed switching works");
		}
		feed(&mut t, &format!("\x1b[?{mode}l"));
		if t.primary_screen.is_some() {
			return Err("and leaving works too");
		}
	}
	Ok(())
}

#[test]
fn the_normal_screen_survives_a_disabled_visit() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "normal\x1b[?1049halt\x1b[?1046l");
	if !t.grid[0]
		.iter()
		.map(|cell| cell.ch)
		.collect::<String>()
		.starts_with("normal")
	{
		return Err("1046 reset restores the normal screen");
	}
	feed(&mut t, "\x1b[?1046h\x1b[?1049h");
	if !t.grid[0]
		.iter()
		.map(|cell| cell.ch)
		.collect::<String>()
		.starts_with("     ")
	{
		return Err("the alternate screen is blank after clearing");
	}
	Ok(())
}

#[test]
fn mode_1046_reports_its_own_state_through_save_and_restore() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1046l\x1b[?1046s\x1b[?1046h\x1b[?1046$p");
	if replies(&mut t) != ["\x1b[?1046;1$y"] {
		return Err("setting after a reset reports set");
	}
	feed(&mut t, "\x1b[?1046r\x1b[?1046$p");
	if replies(&mut t) != ["\x1b[?1046;2$y"] {
		return Err("restoring the saved reset reports reset");
	}
	Ok(())
}

#[test]
fn mode_1048_still_saves_the_cursor_when_switching_is_disabled() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[?1046l\x1b[3;4H\x1b[?1048h\x1b[1;1H\x1b[?1048l",
	);
	if (t.cx, t.cy) != (3, 2) {
		return Err("1048 is cursor saving, not screen switching");
	}
	Ok(())
}

#[test]
fn a_hard_reset_allows_switching_again() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1046l\x1bc\x1b[?1046$p");
	if replies(&mut t) != ["\x1b[?1046;1$y"] {
		return Err("RIS restores the initial permission");
	}
	Ok(())
}

#[test]
fn disabling_1046_never_leaves_the_alternate_screen_visible() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1049h");
	feed(&mut t, "\x1b[?1046l\x1b[?1046l");
	if t.primary_screen.is_some() {
		return Err("the second reset is harmless");
	}
	Ok(())
}
