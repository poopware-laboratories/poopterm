//! Differential fuzz target for the escape-sequence tokenizer.
//!
//! Feeds arbitrary bytes to `vt::Parser` and to vte 0.15 and asserts that
//! both report the same events, like the differential tests do, but with
//! coverage-guided input instead of streams someone thought of. Short
//! inputs are also split at every byte, so a sequence broken across reads
//! is covered. APC strings are excluded because vte drops them.
//!
//! It includes the modules it needs with `#[path]` instead of linking the
//! product, so the shipped binary, its dependencies and pull-request CI are
//! untouched. The event comparison is shared with the unit tests
//! (`src/vt/oracle_tests.rs`). Run it from this directory:
//!
//! ```sh
//! cargo fuzz run tokenizer
//! ```
#![no_main]
#![feature(portable_simd)]
#![feature(stmt_expr_attributes)]

use libfuzzer_sys::fuzz_target;

#[path = "../../src/cpu.rs"]
mod cpu;
#[path = "../../src/vt/mod.rs"]
mod vt;
#[path = "../../src/vt/oracle_tests.rs"]
mod oracle_tests;

/// The event log and the parser's string buffers grow with the input, so
/// ignore the rare huge input rather than letting either grow without bound.
const MAX_INPUT: usize = 1 << 20;

fuzz_target!(|data: &[u8]| {
	if data.len() > MAX_INPUT {
		return;
	}
	oracle_tests::check(data, &[]);
	if data.len() <= 64 {
		// Every way of cutting a short read, so split sequences are covered.
		let splits: Vec<usize> = (1..data.len()).collect();
		oracle_tests::check(data, &splits);
	}
});
