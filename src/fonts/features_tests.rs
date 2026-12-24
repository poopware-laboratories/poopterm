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

#[test]
fn tags_keep_the_order_the_user_wrote() {
	assert_eq!(
		parse("zero,ss02,calt,ss01"),
		[*b"zero", *b"ss02", *b"calt", *b"ss01"]
	);
	assert_eq!(
		parse("[\"ss01\", \"calt\", \"zero\"]"),
		[*b"ss01", *b"calt", *b"zero"]
	);
}

#[test]
fn a_list_can_span_lines_and_use_tabs() {
	assert_eq!(parse("[\n\t\"calt\",\n\t\"zero\"\n]"), [*b"calt", *b"zero"]);
	assert_eq!(parse("calt\tzero\nss01"), [*b"calt", *b"zero", *b"ss01"]);
}

#[test]
fn only_four_ascii_alphanumeric_characters_are_tags() {
	for text in ["a", "ab", "abc", "abcde", "a-bc", "a_bc", "a bc", "aébc"] {
		assert!(parse(text).is_empty(), "{text:?}");
	}
	for tag in ["calt", "ss01", "cv99", "zero", "a1b2"] {
		assert_eq!(parse(tag).len(), 1, "{tag}");
	}
}

#[test]
fn surrounding_brackets_and_quotes_are_optional() {
	for text in [
		"calt,zero",
		"[calt,zero]",
		"[ \"calt\" , \"zero\" ]",
		"'calt', 'zero'",
		"[\n'calt',\n'zero',\n]",
	] {
		assert_eq!(parse(text), [*b"calt", *b"zero"], "{text:?}");
	}
}

#[test]
fn an_unclosed_array_still_reads_its_complete_tags() {
	assert_eq!(parse("[calt,zero"), [*b"calt", *b"zero"]);
	assert_eq!(parse("calt,zero]"), [*b"calt", *b"zero"]);
}

#[test]
fn duplicate_tags_are_removed_without_reordering() {
	assert_eq!(
		parse("zero,calt,zero,calt,ss01"),
		[*b"zero", *b"calt", *b"ss01"]
	);
}

#[test]
fn the_single_feature_rule_covers_common_single_substitutions() {
	for tag in [*b"zero", *b"ss01", *b"ss20", *b"cv01", *b"cv99", *b"case"] {
		assert!(single(&[tag]), "{}", String::from_utf8_lossy(&tag));
	}
	assert!(single(&[*b"ccmp", *b"zero"]));
	assert!(single(&[*b"calt", *b"ss01"]));
}

#[test]
fn run_features_alone_do_not_need_single_cell_shaping() {
	for tags in [
		vec![*b"ccmp"],
		vec![*b"rlig"],
		vec![*b"liga"],
		vec![*b"calt"],
		vec![*b"ccmp", *b"rlig", *b"liga"],
		vec![*b"calt", *b"liga"],
	] {
		assert!(!single(&tags), "{tags:?}");
	}
}

#[test]
fn an_empty_list_enables_no_features() {
	assert!(parse("").is_empty());
	assert!(parse("[]").is_empty());
	assert_eq!(config_value(&[]), "\"\"");
}

#[test]
fn config_values_never_gain_quotes_or_spaces() {
	for tags in [vec![*b"zero"], vec![*b"ss01", *b"cv01"], DEFAULT.to_vec()] {
		let value = config_value(&tags);
		assert!(value.starts_with('"') && value.ends_with('"'), "{value}");
		assert!(!value.contains(' '), "{value}");
		assert_eq!(parse(&value), tags);
	}
}

#[test]
fn the_default_set_is_in_the_order_the_renderer_expects() {
	assert_eq!(
		DEFAULT.map(|tag| String::from_utf8_lossy(&tag).into_owned()),
		["ccmp", "rlig", "liga", "calt"]
	);
}
