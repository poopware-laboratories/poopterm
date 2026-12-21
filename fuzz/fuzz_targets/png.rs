//! Our PNG decoder on arbitrary bytes: no panic, bounded output.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
	poopterm::fuzzing::png_stream(data);
});
