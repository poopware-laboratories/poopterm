//! Tests of the Fonts section's model: names, lists, cleaning, and the rows
//! the report lists.
use super::{Fonts, fonts, rows};
use crate::warnings::LONGEST;

fn names(values: &[&str]) -> Vec<String> {
	values.iter().map(|value| (*value).into()).collect()
}

#[test]
fn the_rows_name_the_primary_the_fallbacks_and_the_loaded_fonts() {
	let fonts = fonts(
		"Terminal Mono",
		&names(&["Bundled", "Noto Color Emoji"]),
		&names(&["Noto Sans CJK JP"]),
	);
	assert_eq!(
		rows(&fonts),
		[
			("Primary", "Terminal Mono".to_owned()),
			("Fallbacks", "Bundled, Noto Color Emoji".to_owned()),
			("System loaded", "Noto Sans CJK JP".to_owned()),
		]
	);
}

#[test]
fn no_fallbacks_or_loaded_fonts_read_as_none() {
	let fonts = fonts("Mono", &[], &[]);
	assert_eq!(
		rows(&fonts),
		[
			("Primary", "Mono".to_owned()),
			("Fallbacks", "None".to_owned()),
			("System loaded", "None".to_owned()),
		]
	);
}

#[test]
fn nothing_loaded_means_no_section() {
	assert!(rows(&Fonts::default()).is_empty());
	// A fallback alone is not a primary font.
	let fonts = Fonts {
		primary: String::new(),
		fallbacks: names(&["Bundled"]),
		system: Vec::new(),
	};
	assert!(rows(&fonts).is_empty());
}

#[test]
fn every_name_is_a_bounded_clean_line() {
	let hostile = format!("bad\u{1b}[2J\nname {}", "x".repeat(2000));
	let fonts = fonts(
		&hostile,
		std::slice::from_ref(&hostile),
		std::slice::from_ref(&hostile),
	);
	for name in [&fonts.primary, &fonts.fallbacks[0], &fonts.system[0]] {
		assert!(!name.contains('\u{1b}'), "{name:?}");
		assert!(!name.contains('\n'), "{name:?}");
		assert!(!name.is_empty(), "{name:?}");
	}
	assert_eq!(fonts.primary.len(), LONGEST);
	assert!(
		fonts.primary.starts_with("bad\u{fffd}[2J\u{fffd}name x"),
		"{:?}",
		fonts.primary
	);
}

#[test]
fn a_name_at_the_limit_is_kept_whole() {
	let name = "f".repeat(LONGEST);
	let fonts = fonts(&name, &[], &[]);
	assert_eq!(fonts.primary, name);
}

#[test]
fn an_empty_primary_is_no_section_even_with_fallbacks() {
	let fonts = fonts("", &names(&["Bundled"]), &[]);
	assert!(fonts.primary.is_empty());
	assert_eq!(fonts.fallbacks, ["Bundled"]);
	assert!(rows(&fonts).is_empty());
}

#[test]
fn commas_inside_names_are_not_separators() {
	let fonts = fonts("Mono, Bold", &names(&["A, B", "C"]), &[]);
	let rows = rows(&fonts);
	assert_eq!(rows[0].1, "Mono, Bold");
	assert_eq!(rows[1].1, "A, B, C");
}
