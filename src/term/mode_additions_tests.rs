//! Private modes 2027 (grapheme clusters, not supported) and 2048
//! (in-band resizes).

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 5, Theme::from_kind(ThemeKind::Poop), "/".into())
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
fn grapheme_clustering_is_permanently_reset() -> Result<(), &'static str> {
	let mut t = terminal();
	for sequence in ["", "\x1b[?2027h", "\x1b[?2027l"] {
		feed(&mut t, sequence);
		feed(&mut t, "\x1b[?2027$p");
		if replies(&mut t) != ["\x1b[?2027;4$y"] {
			return Err("widths follow wcwidth, so DECRQM says permanently reset");
		}
	}
	Ok(())
}

#[test]
fn setting_2027_leaves_widths_per_character() -> Result<(), &'static str> {
	// What a program that saw 2027 answered set would get wrong: a VS16
	// heart and a toned thumb are two cells as clusters.
	for (text, columns) in [("\u{2764}\u{fe0f}", 1), ("\u{1f44d}\u{1f3fd}", 4)] {
		let mut t = terminal();
		feed(&mut t, "\x1b[?2027h");
		feed(&mut t, text);
		if t.cx != columns {
			return Err("each character keeps its own width");
		}
	}
	Ok(())
}

#[test]
fn in_band_resize_is_reported_when_set_and_when_the_size_changes() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048h");
	if replies(&mut t) != ["\x1b[48;5;20;100;200t"] {
		return Err("setting the mode reports the size at once");
	}
	feed(&mut t, "\x1b[?2048$p");
	if replies(&mut t) != ["\x1b[?2048;1$y"] {
		return Err("the mode is on");
	}
	t.resize(30, 6);
	if replies(&mut t) != ["\x1b[48;6;30;120;300t"] {
		return Err("a resize reports rows, columns, pixel height and width");
	}
	feed(&mut t, "\x1b[?2048l");
	if !replies(&mut t).is_empty() {
		return Err("resetting the mode reports nothing (only the query does)");
	}
	t.resize(10, 3);
	if !replies(&mut t).is_empty() {
		return Err("a reset mode reports no resizes");
	}
	Ok(())
}

#[test]
fn in_band_resize_starts_off() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048$p");
	if replies(&mut t) != ["\x1b[?2048;2$y"] {
		return Err("the mode starts reset");
	}
	Ok(())
}

#[test]
fn the_resize_report_uses_the_current_cell_size() -> Result<(), &'static str> {
	let mut t = terminal();
	(t.cell_width, t.cell_height) = (7, 13);
	feed(&mut t, "\x1b[?2048h");
	if replies(&mut t) != ["\x1b[48;5;20;65;140t"] {
		return Err("pixels are rows times cell height and columns times width");
	}
	t.resize(10, 3);
	if replies(&mut t) != ["\x1b[48;3;10;39;70t"] {
		return Err("a smaller grid reports the new size");
	}
	Ok(())
}

#[test]
fn setting_2048_twice_reports_the_size_each_time() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048h\x1b[?2048h");
	if replies(&mut t) != ["\x1b[48;5;20;100;200t", "\x1b[48;5;20;100;200t"] {
		return Err("each set reports");
	}
	Ok(())
}

#[test]
fn resetting_2048_reports_nothing() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048h");
	let _ = replies(&mut t);
	feed(&mut t, "\x1b[?2048l\x1b[?2048l");
	if !replies(&mut t).is_empty() {
		return Err("only setting reports immediately");
	}
	Ok(())
}

#[test]
fn save_and_restore_keep_the_new_modes() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048h\x1b[?5522h\x1b[?2031h");
	let _ = replies(&mut t);
	feed(&mut t, "\x1b[?2048l\x1b[?5522l\x1b[?2031l");
	feed(&mut t, "\x1b[?2048s\x1b[?2031s\x1b[?5522s");
	// Saving reset values, then restoring them, must not turn them on.
	feed(&mut t, "\x1b[?2048r\x1b[?2031r\x1b[?5522r");
	if replies(&mut t) != [] as [&str; 0] {
		return Err("restoring reset values reports nothing");
	}
	feed(&mut t, "\x1b[?2048$p\x1b[?2031$p\x1b[?5522$p");
	if replies(&mut t) != ["\x1b[?2048;2$y", "\x1b[?2031;2$y", "\x1b[?5522;2$y"] {
		return Err("all three are still reset");
	}
	Ok(())
}

#[test]
fn restore_of_a_saved_set_mode_turns_it_back_on() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048h\x1b[?2048s\x1b[?2048l");
	let _ = replies(&mut t);
	feed(&mut t, "\x1b[?2048r");
	if replies(&mut t) != ["\x1b[48;5;20;100;200t"] {
		return Err("restoring a set mode sets it and reports");
	}
	Ok(())
}

#[test]
fn a_hard_reset_turns_the_new_modes_off() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?2048h\x1b[?2031h\x1b[?5522h\x1bc");
	let _ = replies(&mut t);
	feed(&mut t, "\x1b[?2048$p\x1b[?2031$p\x1b[?5522$p\x1b[?2027$p");
	if replies(&mut t)
		!= [
			"\x1b[?2048;2$y",
			"\x1b[?2031;2$y",
			"\x1b[?5522;2$y",
			"\x1b[?2027;4$y",
		] {
		return Err("RIS resets the settable modes and keeps 2027 permanently reset");
	}
	Ok(())
}

#[test]
fn unknown_mode_numbers_stay_unrecognized() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1999$p\x1b[?2030$p\x1b[?2047$p");
	if replies(&mut t) != ["\x1b[?1999;0$y", "\x1b[?2030;0$y", "\x1b[?2047;0$y"] {
		return Err("only implemented modes have states");
	}
	Ok(())
}
