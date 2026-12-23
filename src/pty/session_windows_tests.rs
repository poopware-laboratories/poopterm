//! Starting a shell on Windows: the terminal's variables reach it, it
//! begins in the tab's directory, and the app notices each change the
//! terminal generation counters report.
use super::*;
use std::{
	ffi::OsString,
	io::{Read, Write},
};

fn term_env(term: &str, extra: &[(&str, &str)]) -> TermEnv {
	TermEnv {
		term: term.into(),
		extra: extra
			.iter()
			.map(|(name, value)| (name.to_string(), OsString::from(value)))
			.collect(),
	}
}

/// Runs what `shell_command` builds for `shell` on a fresh pseudoconsole,
/// types `typed` into it, and returns everything it printed.
fn run(shell: &str, env: &TermEnv, cwd: &Path, typed: &str) -> String {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = shell_command(shell, env, cwd);
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let mut reader = pair.reader().unwrap();
	let mut writer = pair.writer().unwrap();
	let reading = thread::spawn(move || {
		let mut output = String::new();
		reader.read_to_string(&mut output).unwrap();
		output
	});
	writer.write_all(typed.as_bytes()).unwrap();
	writer.flush().unwrap();
	child.wait().unwrap();
	drop(writer);
	reading.join().unwrap()
}

#[test]
fn the_shell_starts_with_the_terminals_variables() {
	let env = term_env(
		"xterm-poopterm",
		&[("POOPTERM_TEST_EXTRA", "integration on")],
	);
	let output = run(
		"cmd.exe",
		&env,
		&std::env::temp_dir(),
		concat!(
			"echo TERM=%TERM%\r\n",
			"echo COLORTERM=%COLORTERM%\r\n",
			"echo TERM_PROGRAM=%TERM_PROGRAM%\r\n",
			"echo TERM_PROGRAM_VERSION=%TERM_PROGRAM_VERSION%\r\n",
			"echo EXTRA=%POOPTERM_TEST_EXTRA%\r\n",
			"exit\r\n",
		),
	);
	assert!(output.contains("TERM=xterm-poopterm"), "{output:?}");
	assert!(output.contains("COLORTERM=truecolor"), "{output:?}");
	assert!(output.contains("TERM_PROGRAM=poopterm"), "{output:?}");
	assert!(
		output.contains(concat!("TERM_PROGRAM_VERSION=", env!("CARGO_PKG_VERSION"))),
		"{output:?}"
	);
	assert!(output.contains("EXTRA=integration on"), "{output:?}");
}

#[test]
fn the_shell_starts_in_the_given_directory() {
	let dir = std::env::temp_dir().join(format!("poopterm-pty-mod-{}", std::process::id()));
	std::fs::create_dir_all(&dir).unwrap();
	let output = run("cmd.exe", &term_env("xterm", &[]), &dir, "cd\r\nexit\r\n");
	assert!(output.contains(dir.to_str().unwrap()), "{output:?}");
	std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn seen_snapshots_every_generation_of_a_terminal() {
	use crate::theme::{Theme, ThemeKind};
	let mut term = Term::new(
		4,
		2,
		Theme::from_kind(ThemeKind::Poop),
		std::env::temp_dir(),
	);
	assert_eq!(Seen::of(&term), Seen::default());
	term.bell = true;
	term.title_generation = 1;
	term.cwd_generation = 2;
	term.status.generation = 3;
	term.screen_generation = 4;
	assert_eq!(
		Seen::of(&term),
		Seen {
			bell: true,
			title: 1,
			cwd: 2,
			status: 3,
			screen: 4,
		}
	);
}
