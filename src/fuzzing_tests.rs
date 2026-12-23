//! Runs the fuzz roughly corpus through the same checks inside `cargo test`,
//! so a seed that panics or disagrees with its oracle fails pull-request CI
//! too, and the dev-only targets cannot rot unnoticed (see `fuzz/`).
use crate::fuzzing;
use std::{fs, path::Path};

/// A path from the repository root, whatever directory the test runs in
/// (Nix runs the suite from an unpacked copy).
fn repo(path: &str) -> std::path::PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// Every seed of a target's corpus, run through the target's own check.
fn seeds(target: &str, check: fn(&[u8])) {
	let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("fuzz/corpus")
		.join(target);
	let entries = fs::read_dir(&dir).expect("the fuzz corpus directory exists");
	let mut count = 0;
	for entry in entries {
		let path = entry.expect("the corpus entry is readable").path();
		let bytes = fs::read(&path).expect("the corpus seed is readable");
		check(&bytes);
		count += 1;
	}
	assert!(count > 0, "the corpus for {target} is non-empty");
}

#[test]
fn the_tokenizer_corpus_matches_vte() {
	seeds("tokenizer", fuzzing::tokenizer_matches_vte);
}

#[test]
fn the_terminal_corpus_keeps_the_invariants() {
	seeds("terminal", fuzzing::terminal_stream);
}

#[test]
fn the_string_corpus_keeps_the_invariants() {
	seeds("strings", fuzzing::string_streams);
}

#[test]
fn the_dispatch_corpus_agrees_with_the_baseline() {
	seeds("dispatch", fuzzing::dispatch_matches);
}

#[test]
fn the_inflate_corpus_matches_miniz_oxide() {
	seeds("inflate", fuzzing::inflate_matches);
}

#[test]
fn the_png_corpus_decodes_within_its_limits() {
	seeds("png", fuzzing::png_stream);
}

#[test]
fn the_gif_corpus_decodes_within_its_limits() {
	seeds("gif", fuzzing::gif_stream);
}

#[test]
fn the_sixel_corpus_decodes_within_its_limits() {
	seeds("sixel", fuzzing::sixel_stream);
}

/// Every target in the fuzz crate has a corpus, so a new target cannot land
/// without the seeds that make its first run meaningful.
#[test]
fn every_fuzz_target_has_a_corpus() {
	let manifest =
		fs::read_to_string(repo("fuzz/Cargo.toml")).expect("the fuzz crate has a manifest");
	let targets = manifest
		.lines()
		.filter_map(|line| line.strip_prefix("name = \""))
		.filter_map(|name| name.strip_suffix('"'))
		.filter(|name| *name != "poopterm-fuzz");
	let mut seen = 0;
	for target in targets {
		let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("fuzz/corpus")
			.join(target);
		assert!(dir.is_dir(), "the fuzz target {target} has a corpus");
		seen += 1;
	}
	assert!(seen >= 10, "all fuzz targets were found");
}

/// The terminal stream must survive every byte value, including the C1
/// controls, DEL and invalid UTF-8, in a screen of any size.
#[test]
fn every_byte_value_is_safe_in_the_terminal_stream() {
	let data: Vec<u8> = (0..=u8::MAX).collect();
	fuzzing::terminal_stream(&data);
}

/// The inflate oracle takes a stream whose checksum `miniz_oxide` ignored
/// and the real decoder refuses, and still compares the body both decode.
#[test]
fn a_damaged_checksum_is_refused_by_the_real_decoder() {
	let body = b"the quick brown fox\n".repeat(8);
	let stream = miniz_oxide::deflate::compress_to_vec_zlib(&body, 6);
	fuzzing::inflate_matches(&stream);
	let mut damaged = stream.clone();
	let last = damaged.len() - 1;
	damaged[last] ^= 0xff;
	assert!(
		crate::inflate::zlib(&damaged, 64, 1 << 22).is_none(),
		"a wrong checksum must be refused"
	);
	fuzzing::inflate_matches(&damaged);
}

/// Every dictionary token is a quoted libFuzzer token, so a typo cannot make
/// the fuzzer silently ignore the whole file.
#[test]
fn the_vt_dictionary_is_well_formed() {
	let dict = fs::read_to_string(repo("fuzz/vt.dict")).expect("the dictionary is readable");
	let mut tokens = 0;
	for (index, line) in dict.lines().enumerate() {
		let line = line.trim();
		if line.is_empty() || line.starts_with('#') {
			continue;
		}
		assert!(
			line.len() >= 2 && line.starts_with('"') && line.ends_with('"'),
			"line {}: {line:?} is not a quoted token",
			index + 1
		);
		tokens += 1;
	}
	assert!(tokens >= 50, "the dictionary holds the sequence families");
}

/// The weekly workflow fuzzes exactly the targets the crate defines, so a
/// new target cannot be added without its CI job (or the reverse).
#[test]
fn the_fuzz_workflow_runs_every_target() {
	let workflow =
		fs::read_to_string(repo(".github/workflows/fuzz.yml")).expect("the fuzz workflow is readable");
	let matrix = workflow
		.lines()
		.find_map(|line| line.trim().strip_prefix("target: ["))
		.and_then(|rest| rest.split(']').next())
		.expect("the workflow has a target matrix");
	let listed: Vec<&str> = matrix.split(',').map(str::trim).collect();
	let manifest =
		fs::read_to_string(repo("fuzz/Cargo.toml")).expect("the fuzz crate has a manifest");
	let defined: Vec<&str> = manifest
		.lines()
		.filter_map(|line| line.strip_prefix("name = \""))
		.filter_map(|name| name.strip_suffix('"'))
		.filter(|name| *name != "poopterm-fuzz")
		.collect();
	assert_eq!(
		listed, defined,
		"the workflow and the crate list the same targets"
	);
}

/// The fuzz crate builds the product with the facade feature on, never as a
/// plain dependency of the release binary.
#[test]
fn the_fuzz_crate_uses_the_product_facade() {
	let manifest =
		fs::read_to_string(repo("fuzz/Cargo.toml")).expect("the fuzz crate has a manifest");
	assert!(manifest.contains("features = [\"fuzzing\"]"));
	assert!(manifest.contains("path = \"..\""));
	let product = fs::read_to_string(repo("Cargo.toml")).expect("the product has a manifest");
	assert!(product.contains("fuzzing = [\"dep:vte\"]"));
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn the_dbus_corpus_decodes_without_panicking() {
	seeds("dbus", fuzzing::dbus_message);
}

#[test]
fn the_font_corpus_parses_and_rasterizes() {
	seeds("font", fuzzing::font);
}
