//! The binary: the program itself lives in the library (`src/lib.rs`), so
//! the fuzz targets in `fuzz/` can drive the same emulation core.
//!
//! `cli_main` checks the CPU baseline and purges the allocator before any
//! code built for a newer CPU can run, then parses the command line.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
	poopterm::cli_main()
}
