//! The terminal model on arbitrary streams: no panic, and the cursor, rows
//! and frame stay in bounds after every read, whole or one byte at a time.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
	poopterm::fuzzing::terminal_stream(data);
});
