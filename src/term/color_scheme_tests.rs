//! Contour's dark/light reports (mode 2031 and `CSI ? 996 n`).

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn replies(term: &mut Term, bytes: &[u8]) -> Vec<String> {
	Parser::new().advance(term, bytes);
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn the_query_reports_dark_or_light_from_the_background() -> Result<(), &'static str> {
	let mut t = terminal();
	t.default_bg = 0x000000;
	if replies(&mut t, b"\x1b[?996n") != ["\x1b[?997;1n"] {
		return Err("black is dark");
	}
	t.default_bg = 0xff_ffff;
	if replies(&mut t, b"\x1b[?996n") != ["\x1b[?997;2n"] {
		return Err("white is light");
	}
	Ok(())
}

#[test]
fn mode_2031_is_reported_and_starts_reset() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, b"\x1b[?2031$p") != ["\x1b[?2031;2$y"] {
		return Err("the mode starts reset");
	}
	if replies(&mut t, b"\x1b[?2031h\x1b[?2031$p") != ["\x1b[?2031;1$y"] {
		return Err("the mode can be set");
	}
	Ok(())
}

#[test]
fn a_theme_change_reports_only_while_the_mode_is_set() -> Result<(), &'static str> {
	let mut t = terminal();
	let dark = t.color_scheme() == 1;
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = if dark { 0xff_ffff } else { 0x000000 };
	t.set_theme(theme);
	if !t.responses.is_empty() {
		return Err("without mode 2031 a theme change is silent");
	}
	// A second theme change, with the mode on, flips the category back.
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = if dark { 0x000000 } else { 0xff_ffff };
	Parser::new().advance(&mut t, b"\x1b[?2031h");
	let _ = replies(&mut t, b"");
	let before = t.color_scheme();
	t.set_theme(theme);
	if t.color_scheme() == before {
		return Err("the test theme did not change the category");
	}
	if replies(&mut t, b"") != [if dark { "\x1b[?997;1n" } else { "\x1b[?997;2n" }] {
		return Err("the report names the new category");
	}
	Ok(())
}

#[test]
fn the_boundary_is_luminance_128() -> Result<(), &'static str> {
	let cases = [
		(0x000000, 1),
		(0x7f7f7f, 1),
		(0x808080, 2),
		(0xff_ffff, 2),
		(0x00ff00, 2),
		(0x0000ff, 1),
	];
	for (background, want) in cases {
		let mut t = terminal();
		t.default_bg = background;
		if t.color_scheme() != want {
			return Err("the weighted luminance decides");
		}
	}
	Ok(())
}

#[test]
fn the_report_uses_c1_when_asked() -> Result<(), &'static str> {
	let mut t = terminal();
	t.default_bg = 0x000000;
	Parser::new().advance(&mut t, b"\x1b G\x1b[?996n");
	let found = replies(&mut t, b"");
	if found != ["\u{9b}?997;1n"] {
		return Err("S8C1T changes the report's introducer");
	}
	Ok(())
}

#[test]
fn a_theme_change_with_the_mode_off_is_silent_and_keeps_the_mode_off() -> Result<(), &'static str> {
	let mut t = terminal();
	let dark = t.color_scheme() == 1;
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = if dark { 0xff_ffff } else { 0x000000 };
	t.set_theme(theme);
	if !t.responses.is_empty() {
		return Err("mode 2031 is reset");
	}
	Parser::new().advance(&mut t, b"\x1b[?2031$p");
	if replies(&mut t, b"") != ["\x1b[?2031;2$y"] {
		return Err("the theme change did not set the mode");
	}
	Ok(())
}

#[test]
fn a_program_set_background_is_not_overridden_by_the_theme() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b]11;rgb:1111/1111/1111\x1b\\");
	let set = t.default_bg;
	let scheme = t.color_scheme();
	Parser::new().advance(&mut t, b"\x1b[?2031h");
	let _ = replies(&mut t, b"");
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = 0x000000;
	t.set_theme(theme);
	if t.default_bg != set || t.color_scheme() != scheme {
		return Err("OSC 11 wins over a later theme's default");
	}
	if !t.responses.is_empty() {
		return Err("nothing crossed the boundary");
	}
	Ok(())
}

#[test]
fn every_crossing_reports_once() -> Result<(), &'static str> {
	let mut t = terminal();
	t.default_bg = 0x000000;
	t.theme_bg = 0x000000;
	Parser::new().advance(&mut t, b"\x1b[?2031h");
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = 0xff_ffff;
	t.set_theme(theme);
	theme.bg = 0x000000;
	t.set_theme(theme);
	theme.bg = 0xff_ffff;
	t.set_theme(theme);
	let found = replies(&mut t, b"");
	if found != ["\x1b[?997;2n", "\x1b[?997;1n", "\x1b[?997;2n"] {
		return Err("dark, light, dark");
	}
	Ok(())
}

#[test]
fn resetting_the_mode_stops_the_reports() -> Result<(), &'static str> {
	let mut t = terminal();
	t.default_bg = 0x000000;
	Parser::new().advance(&mut t, b"\x1b[?2031h\x1b[?2031l");
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = 0xff_ffff;
	t.set_theme(theme);
	if !t.responses.is_empty() {
		return Err("the mode was reset");
	}
	Ok(())
}

#[test]
fn a_hard_reset_turns_the_reports_off() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b[?2031h\x1bc");
	let mut theme = Theme::from_kind(ThemeKind::Poop);
	theme.bg = 0x000000;
	t.set_theme(theme);
	if !t.responses.is_empty() {
		return Err("RIS reset the mode");
	}
	Parser::new().advance(&mut t, b"\x1b[?2031$p");
	if replies(&mut t, b"") != ["\x1b[?2031;2$y"] {
		return Err("and DECRQM says so");
	}
	Ok(())
}
