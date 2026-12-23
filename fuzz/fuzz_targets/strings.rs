//! OSC, DCS, APC and Sixel payloads: the string parsers behind the
//! terminal's escape sequences, on arbitrary contents.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
	poopterm::fuzzing::string_streams(data);
});
