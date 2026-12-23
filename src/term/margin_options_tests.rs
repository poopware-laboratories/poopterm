//! XTMARGINS (`CSI > Ps e`) and its report (`CSI ? e`).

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

fn replies(term: &mut Term) -> Vec<String> {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn options_are_set_or_or_ed_and_reset() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1e");
	if t.margin_options != 1 {
		return Err("one option");
	}
	feed(&mut t, "\x1b[>1;4e");
	if t.margin_options != 5 {
		return Err("options are or-ed together");
	}
	feed(&mut t, "\x1b[>0;2e");
	if t.margin_options != 2 {
		return Err("an explicit zero disables all, then two is added");
	}
	feed(&mut t, "\x1b[>e");
	if t.margin_options != 0 {
		return Err("a missing parameter resets to the resource default");
	}
	feed(&mut t, "\x1b[>8e");
	if t.margin_options != 0 {
		return Err("bits without a meaning are ignored");
	}
	Ok(())
}

#[test]
fn the_state_is_reported_as_the_setting_sequence() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;4e\x1b[?e");
	if replies(&mut t) != ["\x1b[>5e"] {
		return Err("the report is an XTMARGINS control");
	}
	feed(&mut t, "\x1b[?e");
	if replies(&mut t) != ["\x1b[>5e"] {
		return Err("a report does not reset the options");
	}
	Ok(())
}

#[test]
fn option_one_makes_carriage_return_use_the_left_margin() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[5;10s\x1b[1;1H");
	feed(&mut t, "\r");
	if t.cx != 0 {
		return Err("from left of the margin, CR goes to column one");
	}
	feed(&mut t, "\x1b[>1e\x1b[1;1H\r");
	if t.cx != 4 {
		return Err("option 1 makes CR go to the left margin");
	}
	Ok(())
}

#[test]
fn option_two_makes_carriage_return_use_column_one_past_the_right_margin()
-> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[5;10s\x1b[1;13H\r");
	if t.cx != 4 {
		return Err("without option 2, CR goes to the left margin");
	}
	feed(&mut t, "\x1b[>2e\x1b[1;13H\r");
	if t.cx != 0 {
		return Err("past the right margin, option 2 sends CR to column one");
	}
	Ok(())
}

#[test]
fn option_four_lifts_the_vertical_margin_check() -> Result<(), String> {
	let row = |t: &Term| -> String { t.grid[0][2..8].iter().map(|cell| cell.ch).collect() };
	let mut t = terminal();
	feed(
		&mut t,
		"abcdefghij\r\nklmnopqrst\r\nuvwxyz0123\r\n456789abcd\r\nefghijklmn\r\nopqrstuvwx",
	);
	let before = row(&t);
	feed(&mut t, "\x1b[2;4r\x1b[?69h\x1b[3;8s\x1b[1;4H");
	feed(&mut t, "\x1b[1L");
	if row(&t) != before {
		return Err("without option 4, IL outside the vertical margins does nothing".to_string());
	}
	feed(&mut t, "\x1b[>4e\x1b[1;4H\x1b[1L");
	if row(&t) == before {
		let mut message = String::from("option 4 lets IL scroll from outside the vertical margins: ");
		message.push_str(&before);
		message.push_str(" -> ");
		message.push_str(&row(&t));
		return Err(message);
	}
	Ok(())
}

#[test]
fn every_bit_is_reported_on_its_own() -> Result<(), &'static str> {
	for (option, want) in [(1, "\x1b[>1e"), (2, "\x1b[>2e"), (4, "\x1b[>4e")] {
		let mut t = terminal();
		feed(&mut t, &format!("\x1b[>{option}e\x1b[?e"));
		if replies(&mut t) != [want] {
			return Err("each option reports as itself");
		}
	}
	Ok(())
}

#[test]
fn all_three_bits_combine() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;2;4e\x1b[?e");
	if replies(&mut t) != ["\x1b[>7e"] {
		return Err("the bits or together");
	}
	Ok(())
}

#[test]
fn unknown_bits_are_masked_out_but_known_ones_stay() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1;8;16e\x1b[?e");
	if replies(&mut t) != ["\x1b[>1e"] {
		return Err("only the defined low three bits are kept");
	}
	Ok(())
}

#[test]
fn an_explicit_zero_after_other_parameters_clears_then_sets() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>7;0;2e\x1b[?e");
	if replies(&mut t) != ["\x1b[>2e"] {
		return Err("zero clears, later parameters add");
	}
	Ok(())
}

#[test]
fn option_one_overrides_the_inside_the_margin_rule() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[5;10s");
	for (col, inside) in [(1, false), (5, true), (9, true), (12, true)] {
		feed(&mut t, &format!("\x1b[1;{col}H\r"));
		let want = if inside { 4 } else { 0 };
		if t.cx != want {
			return Err("without option 1, CR goes to the margin only from at/right of it");
		}
	}
	feed(&mut t, "\x1b[>1e\x1b[1;1H\r");
	if t.cx != 4 {
		return Err("with option 1 even a cursor left of the margin returns to it");
	}
	Ok(())
}

#[test]
fn option_two_only_matters_past_the_right_margin() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[5;10s\x1b[>2e");
	for (col, want) in [(1, 0), (5, 4), (9, 4), (12, 0)] {
		feed(&mut t, &format!("\x1b[1;{col}H\r"));
		if t.cx != want {
			return Err("past the right margin option 2 uses column one");
		}
	}
	Ok(())
}

#[test]
fn option_one_wins_over_option_two_at_the_edge() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[5;10s\x1b[>1;2e\x1b[1;12H\r");
	if t.cx != 0 {
		return Err("option 2's past-the-margin rule is checked first");
	}
	Ok(())
}

#[test]
fn origin_mode_always_returns_to_the_left_margin() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[?69h\x1b[5;10s\x1b[?6h\x1b[1;13H\r");
	if t.cx != 4 {
		return Err("origin mode ignores XTMARGINS");
	}
	Ok(())
}

#[test]
fn option_four_lets_decic_and_decdc_work_outside_the_vertical_margins() -> Result<(), String> {
	for action in ['}', '~'] {
		let mut t = terminal();
		feed(&mut t, "abcdefghij\r\nklmnopqrst\r\nuvwxyz0123");
		feed(&mut t, "\x1b[2;4r\x1b[?69h\x1b[3;8s\x1b[1;4H");
		let before: String = t.grid[1].iter().map(|cell| cell.ch).collect();
		feed(&mut t, &format!("\x1b[1'{action}"));
		if t.grid[1].iter().map(|cell| cell.ch).collect::<String>() != before {
			return Err("without option 4 the column edit does nothing".to_string());
		}
		feed(&mut t, "\x1b[>4e\x1b[1;4H");
		feed(&mut t, &format!("\x1b[1'{action}"));
		let after: String = t.grid[1].iter().map(|cell| cell.ch).collect();
		if after == before {
			let mut msg = String::from("option 4 lets the column edit run: ");
			msg.push_str(&before);
			msg.push_str(" / ");
			msg.push_str(&after);
			msg.push_str(" top/bottom ");
			msg.push_str(&t.scroll_top.to_string());
			msg.push('/');
			msg.push_str(&t.scroll_bottom.to_string());
			msg.push_str(" cursor ");
			msg.push_str(&t.cx.to_string());
			msg.push('/');
			msg.push_str(&t.cy.to_string());
			msg.push_str(" margins ");
			msg.push_str(&t.left_margin.to_string());
			msg.push('/');
			msg.push_str(&t.right_margin.to_string());
			msg.push_str(" opt ");
			msg.push_str(&t.margin_options.to_string());
			return Err(msg);
		}
	}
	Ok(())
}

#[test]
fn option_four_leaves_the_vertical_region_alone_inside_it() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "abcdefghij\r\nklmnopqrst\r\nuvwxyz0123");
	let before: String = t.grid[2].iter().map(|cell| cell.ch).collect();
	feed(
		&mut t,
		"\x1b[2;4r\x1b[?69h\x1b[3;8s\x1b[>4e\x1b[3;4H\x1b[1P",
	);
	let after: String = t.grid[2].iter().map(|cell| cell.ch).collect();
	if after == before {
		return Err("DCH inside the region still shifts columns");
	}
	Ok(())
}

#[test]
fn a_hard_reset_clears_the_options() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>7e\x1bc\x1b[?e");
	if replies(&mut t) != ["\x1b[>0e"] {
		return Err("RIS resets XTMARGINS");
	}
	Ok(())
}

#[test]
fn soft_reset_keeps_the_options() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>5e\x1b[!p\x1b[?e");
	if replies(&mut t) != ["\x1b[>5e"] {
		return Err("DECSTR keeps the resource");
	}
	Ok(())
}

#[test]
fn the_report_uses_the_configured_control_representation() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, "\x1b[>1e\x1b G\x1b[?e");
	let found = replies(&mut t);
	if found.len() != 1 || found[0].bytes().any(|byte| byte == 0x1b) {
		return Err("S8C1T makes the report use C1 CSI");
	}
	Ok(())
}
