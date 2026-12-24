//! Feature-list parsing and the default OpenType set.
use super::*;

#[test]
fn the_default_set_is_composition_rlig_liga_and_calt() {
	assert_eq!(DEFAULT, [*b"ccmp", *b"rlig", *b"liga", *b"calt"]);
}

#[test]
fn an_empty_or_absent_list_has_no_tags() {
	assert!(parse("").is_empty());
	assert!(parse("   ").is_empty());
	assert!(parse("[]").is_empty());
	assert!(parse("[\"\"]").is_empty());
}

#[test]
fn a_comma_list_and_a_toml_array_parse_alike() {
	let expected = [*b"calt", *b"zero", *b"ss01"];
	assert_eq!(parse("calt,zero,ss01"), expected);
	assert_eq!(parse(" calt, zero , ss01 "), expected);
	assert_eq!(parse("[\"calt\", \"zero\", \"ss01\"]"), expected);
	assert_eq!(parse("['calt', 'zero', 'ss01']"), expected);
}

#[test]
fn tags_are_case_folded_and_deduplicated() {
	assert_eq!(parse("CALT,Zero,calt,ZERO"), [*b"calt", *b"zero"]);
}

#[test]
fn malformed_tags_are_ignored() {
	for text in ["cal", "caltx", "ca t", "calt,!!??", "[\"calt\",]", "a,b,c"] {
		let tags = parse(text);
		assert!(
			tags
				.iter()
				.all(|tag| tag.iter().all(|b| (0x20..=0x7e).contains(b))),
			"{text:?}"
		);
		assert!(tags.len() <= 1, "{text:?}: {tags:?}");
	}
}

#[test]
fn whitespace_and_quotes_are_not_part_of_a_tag() {
	assert_eq!(parse("  \"calt\"  "), [*b"calt"]);
	assert_eq!(parse("[\n  \"zero\",\n  \"calt\"\n]"), [*b"zero", *b"calt"]);
}

#[test]
fn only_features_outside_the_run_set_need_single_cell_shaping() {
	assert!(!single(&DEFAULT));
	assert!(!single(&[*b"ccmp", *b"liga"]));
	for tag in [*b"zero", *b"ss01", *b"cv99", *b"case", *b"smcp", *b"dlig"] {
		assert!(single(&[tag]), "{}", String::from_utf8_lossy(&tag));
	}
}

#[test]
fn config_values_are_quoted_comma_separated_tags() {
	assert_eq!(config_value(&[*b"calt", *b"zero"]), "\"calt,zero\"");
	assert_eq!(config_value(&[]), "\"\"");
	assert_eq!(
		parse(&config_value(&[*b"zero", *b"ss01"])),
		[*b"zero", *b"ss01"]
	);
}
