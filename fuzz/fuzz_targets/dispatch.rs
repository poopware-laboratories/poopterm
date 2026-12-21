//! The x86-64-v3 copies of the tokenizer and printer against the baseline
//! ones: both must leave identical terminals.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Long streams only cost time in the differential comparison.
const MAX_INPUT: usize = 1 << 16;

fuzz_target!(|data: &[u8]| {
	if data.len() > MAX_INPUT {
		return;
	}
	poopterm::fuzzing::dispatch_matches(data);
});
