//! The D-Bus wire decoder on arbitrary bytes: no panic, bounded values.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// A frame is never larger than this (see `dbus::wire::MAX_MESSAGE`).
const MAX_INPUT: usize = 1 << 17;

fuzz_target!(|data: &[u8]| {
	if data.len() > MAX_INPUT {
		return;
	}
	poopterm::fuzzing::dbus_message(data);
});
