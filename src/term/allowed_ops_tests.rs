//! XTQALLOWED, XTQDISALLOWED and XTQALLOWABLE (OSC 60, 61 and 62).

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn replies(term: &mut Term, bytes: &str) -> Vec<String> {
	Parser::new().advance(term, bytes.as_bytes());
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn allowed_features_name_the_categories_poopterm_supports() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = replies(&mut t, "\x1b]60\x07");
	let want = "\x1b]60;allowColorOps,allowMouseOps,allowPasteControls,allowTcapOps,allowTitleOps,allowWindowOps\x1b\\";
	if found != [want] {
		return Err("font operations are not implemented, so allowFontOps is absent");
	}
	Ok(())
}

#[test]
fn the_query_takes_no_parameters() -> Result<(), &'static str> {
	let mut t = terminal();
	if !replies(&mut t, "\x1b]60;allowColorOps\x07").is_empty() {
		return Err("a parameter makes the query invalid and silent");
	}
	Ok(())
}

#[test]
fn disallowed_and_allowable_lists_answer_for_allowed_categories() -> Result<(), &'static str> {
	let mut t = terminal();
	if replies(&mut t, "\x1b]61;allowColorOps\x07") != ["\x1b]61;\x1b\\"] {
		return Err("every color operation is allowed");
	}
	let color = replies(&mut t, "\x1b]62;allowColorOps\x07");
	if color != ["\x1b]62;SetColor,GetColor,GetAnsiColor\x1b\\"] {
		return Err("the color subcategories are named");
	}
	if !replies(&mut t, "\x1b]61;allowFontOps\x07").is_empty() {
		return Err("a category OSC 60 did not name is ignored");
	}
	Ok(())
}

/// Each category with the keywords of xterm's matching `disallowed*`
/// resource that Poopterm implements. xterm names no title subcategories.
const CATEGORIES: [(&str, &str); 6] = [
	("allowColorOps", "SetColor,GetColor,GetAnsiColor"),
	(
		"allowMouseOps",
		"X10,Locator,VT200Click,AnyButton,AnyEvent,FocusEvent,Extended,SGR,URXVT,AlternateScroll",
	),
	("allowPasteControls", "C0,DEL,STTY"),
	("allowTcapOps", "GetTcap"),
	("allowTitleOps", ""),
	(
		"allowWindowOps",
		"GetWinState,GetWinSizePixels,GetWinSizeChars,GetScreenSizeChars,PushTitle,PopTitle",
	),
];

#[test]
fn the_allowed_list_is_complete_and_stable() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = replies(&mut t, "\x1b]60\x07");
	if found.len() != 1 {
		return Err("one reply");
	}
	let list = found[0]
		.strip_prefix("\x1b]60;")
		.and_then(|rest| rest.strip_suffix("\x1b\\"))
		.ok_or("the reply has the OSC 60 form")?;
	let names: Vec<&str> = list.split(',').collect();
	let wanted: Vec<&str> = CATEGORIES.iter().map(|(name, _)| *name).collect();
	if names != wanted {
		return Err("every allowed category, in order");
	}
	if names.contains(&"allowFontOps") {
		return Err("font operations are not implemented");
	}
	Ok(())
}

#[test]
fn each_category_answers_both_sub_queries() -> Result<(), &'static str> {
	for (name, operations) in CATEGORIES {
		let mut t = terminal();
		let disallowed = replies(&mut t, &format!("\x1b]61;{name}\x07"));
		if disallowed != ["\x1b]61;\x1b\\"] {
			return Err("every named category is allowed in full");
		}
		let allowable = replies(&mut t, &format!("\x1b]62;{name}\x07"));
		let want = format!("\x1b]62;{operations}\x1b\\");
		if allowable != [want] {
			return Err("the sub-operations are listed");
		}
	}
	Ok(())
}

#[test]
fn an_unlisted_category_is_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	for category in ["allowFontOps", "allowNope", "", "ALLOWCOLOROPS"] {
		if !replies(&mut t, &format!("\x1b]61;{category}\x07")).is_empty() {
			return Err("only names OSC 60 returned are known");
		}
		if !replies(&mut t, &format!("\x1b]62;{category}\x07")).is_empty() {
			return Err("the allowable query is just as strict");
		}
	}
	Ok(())
}

#[test]
fn queries_with_the_wrong_number_of_fields_are_silent() -> Result<(), &'static str> {
	let mut t = terminal();
	for request in [
		"\x1b]60;xor\x07",
		"\x1b]60;allowColorOps;more\x07",
		"\x1b]61\x07",
		"\x1b]61;allowColorOps;more\x07",
		"\x1b]62\x07",
		"\x1b]62;allowColorOps;more\x07",
	] {
		if !replies(&mut t, request).is_empty() {
			return Err("malformed queries are ignored");
		}
	}
	Ok(())
}

#[test]
fn the_reply_follows_the_control_representation() -> Result<(), &'static str> {
	let mut t = terminal();
	Parser::new().advance(&mut t, b"\x1b G\x1b]60\x07");
	let found = replies(&mut t, "");
	if found.len() != 1 || found[0].bytes().any(|byte| byte == 0x1b) {
		return Err("S8C1T makes OSC replies use the C1 introducer");
	}
	Ok(())
}

#[test]
fn repeated_queries_answer_the_same_way() -> Result<(), &'static str> {
	let mut t = terminal();
	let first = replies(&mut t, "\x1b]60\x07");
	let second = replies(&mut t, "\x1b]60\x07");
	if first != second {
		return Err("the state does not change");
	}
	Ok(())
}
