//! The tokenizer against vte 0.15: the same events, however the stream is
//! cut into reads.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Both logs grow with the input, so refuse the rare huge input instead.
const MAX_INPUT: usize = 1 << 20;

fuzz_target!(|data: &[u8]| {
	if data.len() > MAX_INPUT {
		return;
	}
	poopterm::fuzzing::tokenizer_matches_vte(data);
});
