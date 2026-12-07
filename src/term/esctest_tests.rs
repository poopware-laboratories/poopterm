//! Runs esctest2, the xterm conformance suite, against the parser and
//! terminal through a real PTY, one test per esctest process so a failure
//! that leaves replies unread cannot spoil the tests after it:
//!
//! ```sh
//! ESCTEST=/path/to/esctest2/esctest ESCTEST_NAMES=names.txt \
//!     cargo test --release -- --ignored --nocapture esctest
//! ```
//!
//! `ESCTEST_NAMES` is a file naming the tests (`Class.test_name`, or the
//! `Run test: …` lines of an earlier esctest log); without it, one process
//! runs `ESCTEST_INCLUDE` (a regex, everything by default). Logs go to
//! `ESCTEST_LOG` (a directory, `/tmp/poopterm-esctest` by default), and the
//! failing tests are listed at the end.
//!
//! esctest reads cells back with DECRQCRA checksums, so the harness turns
//! `screen_checksums` on for the terminal it drives.
use super::pty_harness_tests::{drive, screen};
use crate::{parser::Parser, sys::spawn::Command, term::checksums::ScreenChecksums};

/// Runs esctest on `include` (a regex of test names), logging to `log`:
/// the names of the tests that passed and failed, and what was on screen
/// when esctest stopped.
fn run(dir: &str, include: &str, log: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
	let command = Command::new("python3")
		.arg("-E")
		.arg("-s")
		.arg(format!("{dir}/esctest.py"))
		.arg("--expected-terminal=xterm")
		// CR, NEL and LNM go to the left margin from at or right of it, in
		// any row, as the VT510 manual has it; without this esctest expects
		// xterm 413's default resource, column 1 (margin options 1 and 4).
		.arg("--xterm-margin-opts=5")
		.arg("--no-print-logs")
		.arg(format!("--include={include}"))
		.arg(format!("--logfile={log}"))
		.arg("--timeout=0.5")
		.env("TERM", "xterm-256color")
		.cwd(dir);
	let mut parser = Parser::new();
	let term = drive(
		&command,
		(80, 24),
		|term, bytes| {
			term.screen_checksums = ScreenChecksums::On;
			parser.advance(term, bytes);
			std::mem::take(&mut term.responses)
		},
		// esctest types nothing itself; a long pause is it waiting on a
		// report it never got, which its own timeout ends.
		|_| Some(Vec::new()),
	);
	let report = std::fs::read_to_string(log).unwrap_or_default();
	let (mut passed, mut failed, mut current) = (Vec::new(), Vec::new(), None);
	for line in report.lines() {
		if let Some(name) = line.strip_prefix("Run test: ") {
			current = Some(name.trim().to_owned());
		} else if line.starts_with("Passed.") || line.starts_with("Fails as expected") {
			// A known xterm limitation esctest expects to fail counts as passed.
			passed.extend(current.take());
		} else if line.starts_with("*** TEST ") && line.contains("FAILED") {
			failed.extend(current.take());
		}
	}
	(passed, failed, screen(&term))
}

/// The test names in `text`: one per line, bare or as `Run test: Name`.
fn names(text: &str) -> Vec<String> {
	let mut names: Vec<String> = text
		.lines()
		.map(|line| line.trim().trim_start_matches("Run test: ").trim())
		.filter(|name| {
			!name.contains(' ')
				&& name
					.split_once('.')
					.is_some_and(|(class, test)| !class.is_empty() && test.starts_with("test_"))
		})
		.map(str::to_owned)
		.collect();
	names.dedup();
	names
}

#[test]
fn test_names_come_from_lists_and_logs() {
	let text =
		"Run test: CUPTests.test_CUP_Basic\nPassed.\n\nBSTests.test_BS_Basic\n*** 5 tests passed ***\n";
	assert_eq!(
		names(text),
		["CUPTests.test_CUP_Basic", "BSTests.test_BS_Basic"]
	);
}

#[test]
#[ignore = "needs an esctest2 checkout in ESCTEST"]
fn esctest() {
	let Ok(dir) = std::env::var("ESCTEST") else {
		eprintln!("set ESCTEST to esctest2's esctest directory");
		return;
	};
	let logs = std::env::var("ESCTEST_LOG").unwrap_or_else(|_| "/tmp/poopterm-esctest".into());
	std::fs::create_dir_all(&logs).expect("the log directory");
	let listed = std::env::var("ESCTEST_NAMES")
		.ok()
		.map(|file| names(&std::fs::read_to_string(file).expect("the names file")));
	let (mut passed, mut failed) = (Vec::new(), Vec::new());
	match listed {
		Some(names) => {
			for name in names {
				let log = format!("{logs}/{name}.log");
				let (ok, bad, shown) = run(&dir, &format!("^{}$", name.replace('.', "\\.")), &log);
				if ok.is_empty() && bad.is_empty() {
					// It never ran: what esctest said instead.
					eprintln!("{name} did not run:\n{}", shown.join("\n").trim());
					failed.push(name);
				} else {
					passed.extend(ok);
					failed.extend(bad);
				}
			}
		}
		None => {
			let include = std::env::var("ESCTEST_INCLUDE").unwrap_or_else(|_| ".*".into());
			let (ok, bad, _) = run(&dir, &include, &format!("{logs}/all.log"));
			(passed, failed) = (ok, bad);
		}
	}
	println!("{} passed, {} failed", passed.len(), failed.len());
	for name in &failed {
		println!("FAILED {name}");
	}
	println!("logs: {logs}");
}
