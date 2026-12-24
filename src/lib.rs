#![feature(portable_simd)]
#![feature(stmt_expr_attributes)]
//! Poopterm: a small software-rendered terminal emulator.
//!
//! Module map (see `docs/architecture.md` for the full picture):
//! - `term`, `parser`: terminal emulation core (grid state and escape sequences).
//! - `pty`: shell processes and the background output reader.
//! - `app`: winit event loop, input handling and frame composition.
//! - `render`, `ui`, `input`: pure helpers for pixels, layout and key encoding.

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(target_os = "macos")]
mod about_menu;
mod allocator;
mod app;
mod bench;
mod blur;
#[cfg(all(test, unix))]
mod busy_tests;
#[cfg(target_os = "linux")]
mod cgroup;
#[cfg(target_os = "linux")]
mod cgroup_tree;
mod cli;
mod clipboard;
#[cfg(test)]
#[path = "../build/codename.rs"]
mod codename;
mod config;
mod cpu;
mod cpu_baseline;
#[cfg(all(unix, not(target_os = "macos")))]
mod dbus;
mod fonts;
mod gif;
#[cfg_attr(
	not(test),
	expect(dead_code, reason = "the GPU renderers read it next (#30)")
)]
mod gpu;
mod graphics;
mod inflate;
#[cfg(unix)]
mod inproc;
mod input;
#[cfg(target_os = "ios")]
mod ios_jit;
#[cfg(target_os = "ios")]
mod ios_keyboard;
#[cfg(target_os = "ios")]
mod ios_paths;
#[cfg(target_os = "ios")]
mod ios_photos;
#[cfg(target_os = "ios")]
mod ios_scene;
#[cfg(target_os = "ios")]
mod ios_window;
// Our own loader: copying code into executable memory and calling it.
#[cfg(target_vendor = "apple")]
#[allow(unsafe_code)]
mod jit;
#[cfg(target_os = "macos")]
mod mac_window;
mod mapped;
mod notifier;
#[cfg(any(target_os = "macos", target_os = "ios"))]
#[cfg_attr(
	all(not(test), target_os = "macos"),
	expect(
		dead_code,
		reason = "the Metal renderer draws windows with it next (#26)"
	)
)]
mod objc;
mod parser;
#[cfg(unix)]
mod pkg;
mod platform;
mod png;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod portal;
#[cfg(all(test, any(target_os = "linux", target_os = "freebsd")))]
mod portal_tests;
#[cfg_attr(
	not(test),
	expect(dead_code, reason = "the Wayland present path uses it next")
)]
mod present;
mod pty;
mod render;
mod scene_pairing;
#[cfg(test)]
mod scene_pairing_tests;
#[cfg(test)]
mod scratch_tests;
mod session_store;
mod shell_integration;
mod sixel;
// Safe wrappers over the kernel calls std lacks.
#[allow(unsafe_code)]
mod sys;
mod term;
mod terminfo;
mod terminfo_caps;
mod theme;
mod theme_community;
#[cfg(test)]
mod theme_community_tests;
mod theme_credits;
mod theme_follow;
#[cfg(test)]
mod theme_follow_tests;
mod theme_more;
#[cfg(test)]
mod theme_palette_tests;
#[cfg(test)]
mod theme_upstream_tests;
mod ui;
mod vt;
mod wallpaper;
mod warnings;
#[cfg(test)]
mod warnings_property_tests;
#[cfg(test)]
mod warnings_tests;
mod width;

#[cfg(any(test, feature = "fuzzing"))]
#[doc(hidden)]
pub mod fuzzing;
#[cfg(test)]
mod fuzzing_tests;

use cli::{Command, Paint};
use std::{
	env,
	error::Error,
	io::{stderr, stdout},
	process::ExitCode,
};

/// Runs the command line and returns the process's exit code. The binary
/// (`src/main.rs`) only forwards to it, so the emulation core can also be
/// built as a library for the fuzz targets in `fuzz/`.
pub fn cli_main() -> ExitCode {
	// First, before code built for x86-64-v2 can run on an older CPU.
	cpu_baseline::check();
	allocator::purge_eagerly();
	let command = cli::parse(env::args().skip(1));
	if cli::prints(&command) {
		show_output();
	}
	match command.map_err(Into::into).and_then(run) {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			show_output();
			eprint!("{}", cli::error(&error.to_string(), Paint::of(&stderr())));
			ExitCode::FAILURE
		}
	}
}

/// Makes what is printed next visible at the prompt this was started from.
/// Only Windows needs to be told: its releases are windowed programs.
fn show_output() {
	#[cfg(windows)]
	sys::console::attach_to_parent();
}

fn run(command: Command) -> Result<(), Box<dyn Error>> {
	let paint = Paint::of(&stdout());
	match command {
		Command::Run { app_id } => {
			if let Some(id) = app_id {
				platform::set_app_id(id);
			}
			app::run()?;
		}
		Command::Help => print!("{}", cli::help(paint)),
		Command::Version => println!("{}", cli::version(paint)),
		Command::PrintTerminfo(cli::Terminfo::Full) => print!("{}", terminfo::SOURCE),
		Command::PrintTerminfo(cli::Terminfo::Small) => print!("{}", terminfo::SMALL),
		Command::ShellIntegration(shell) => print!("{}", shell_integration::script(&shell)?),
		Command::Benchmark(args) => bench::run(args.into_iter())?,
		Command::BenchCorpus(args) => bench::print_corpus(args.into_iter())?,
	}
	Ok(())
}
