//! Our font parser and rasterizer on arbitrary bytes: no panic, bounded
//! output.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Font files are read whole; a bigger input cannot be a font in practice.
const MAX_INPUT: usize = 1 << 22;

fuzz_target!(|data: &[u8]| {
	if data.len() > MAX_INPUT {
		return;
	}
	poopterm::fuzzing::font(data);
});
