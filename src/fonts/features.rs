//! OpenType features the terminal enables for text shaping.
//!
//! The default set keeps composition and the ligature features terminal
//! fonts expect. Users can replace it from `font_features`, which accepts a
//! comma-separated string or a TOML-style array; tags are four ASCII
//! characters and are normalized to lower case.

/// The features enabled when `font_features` is absent.
pub(crate) const DEFAULT: [[u8; 4]; 4] = [*b"ccmp", *b"rlig", *b"liga", *b"calt"];

/// A feature that changes a run. Every other enabled feature may substitute
/// a single character, so those cells are shaped too.
const RUN: [[u8; 4]; 4] = DEFAULT;

/// The configured tags, or `None` when the key is absent.
pub(crate) fn configured() -> Option<Vec<[u8; 4]>> {
	super::read_font_config_value("font_features").map(|text| parse(&text))
}

/// Tags in `text`: a quoted comma list (`"calt,zero"`), a TOML-style array
/// (`["calt", "zero"]`) or whitespace-separated names.
pub(crate) fn parse(text: &str) -> Vec<[u8; 4]> {
	let text = text.trim();
	let text = text.strip_prefix('[').unwrap_or(text);
	let text = text.strip_suffix(']').unwrap_or(text);
	let mut tags = Vec::new();
	for word in text.split(|c: char| c == ',' || c.is_whitespace()) {
		let word = word.trim_matches(['"', '\'']);
		let bytes = word.as_bytes();
		if bytes.len() != 4 || !bytes.iter().all(u8::is_ascii_alphanumeric) {
			continue;
		}
		let tag = [
			bytes[0].to_ascii_lowercase(),
			bytes[1].to_ascii_lowercase(),
			bytes[2].to_ascii_lowercase(),
			bytes[3].to_ascii_lowercase(),
		];
		if !tags.contains(&tag) {
			tags.push(tag);
		}
	}
	tags
}

/// Whether `features` enables a feature that can change one character.
pub(crate) fn single(features: &[[u8; 4]]) -> bool {
	features.iter().any(|tag| !RUN.contains(tag))
}

/// `features` as `font_features` stores them.
#[cfg_attr(
	not(test),
	expect(dead_code, reason = "the Fonts settings page saves this next")
)]
pub(crate) fn config_value(features: &[[u8; 4]]) -> String {
	let joined = features
		.iter()
		.map(|tag| String::from_utf8_lossy(tag).into_owned())
		.collect::<Vec<_>>()
		.join(",");
	crate::config::quote_config_string(&joined)
}

#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;
