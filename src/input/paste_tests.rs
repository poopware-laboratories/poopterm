//! Paste markers inside pasted text: every one is removed, however they
//! nest, in time that grows with the text and not with its square, and the
//! rest of the text is kept.
use super::paste::paste_bytes;
use crate::bench::corpus::Rng;
use std::time::{Duration, Instant};

const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";

/// The text between the markers `paste_bytes` adds.
fn inner(text: &str) -> String {
	let bytes = paste_bytes(text, true);
	let text = String::from_utf8(bytes).unwrap();
	text
		.strip_prefix(START)
		.and_then(|t| t.strip_suffix(END))
		.unwrap()
		.to_owned()
}

/// `depth` end markers, each split by the one inside it: removing the
/// innermost forms the next.
fn nested(depth: usize) -> String {
	format!("{}{END}{}", "\x1b[20".repeat(depth), "1~".repeat(depth))
}

#[test]
fn markers_nested_deep_are_all_removed_quickly() {
	for depth in [1, 2, 10] {
		assert_eq!(inner(&nested(depth)), "", "depth {depth}");
	}
	// Over a megabyte of nesting: repeated passes would take hours.
	let start = Instant::now();
	assert_eq!(inner(&format!("a{}b", nested(150_000))), "ab");
	assert!(
		start.elapsed() < Duration::from_secs(5),
		"took {:?}",
		start.elapsed()
	);
}

#[test]
fn start_markers_nest_too_and_both_kinds_mix() {
	let start_nested = format!("{}{START}{}", "\x1b[20".repeat(3), "0~".repeat(3));
	assert_eq!(inner(&start_nested), "");
	assert_eq!(
		inner(&format!("x\x1b[2{START}00~{END}y")),
		"xy",
		"a start marker split by both"
	);
	assert_eq!(inner(&format!("{END}{END}ls{START}")), "ls");
}

#[test]
fn text_that_only_looks_like_a_marker_is_kept() {
	for text in [
		"\x1b[200",
		"\x1b[20~",
		"[201~",
		"\x1b[2001~",
		"\x1b[201 ~",
		"~~~ \x1b [",
	] {
		assert_eq!(inner(text), text, "{text:?}");
	}
}

#[test]
fn whatever_is_pasted_no_marker_survives_and_other_text_stays() {
	let pieces = [
		"\x1b",
		"[",
		"20",
		"0",
		"1",
		"~",
		"a",
		"é",
		"\n",
		"\x1b[200~",
		"\x1b[201~",
	];
	let mut rng = Rng::new(52);
	for _ in 0..3000 {
		let text: String = (0..rng.below(30)).map(|_| *rng.pick(&pieces)).collect();
		let out = inner(&text);
		assert!(
			!out.contains(START) && !out.contains(END),
			"{text:?} gave {out:?}"
		);
		// Only markers go: the letters a and é stay, in order.
		let kept = |s: &str| {
			s.chars()
				.filter(|c| matches!(c, 'a' | 'é'))
				.collect::<String>()
		};
		assert_eq!(kept(&out), kept(&text), "{text:?}");
		// Line endings become carriage returns either way.
		assert!(!out.contains('\n'));
	}
}

#[test]
fn without_bracketed_paste_the_text_is_sent_as_it_is() {
	let text = format!("a{END}b\r\nc\n");
	assert_eq!(
		paste_bytes(&text, false),
		format!("a{END}b\rc\r").into_bytes()
	);
}

#[cfg(unix)]
#[test]
fn desktop_input_drop_preserves_the_whole_path_and_quotes_shell_syntax() {
	use super::paste::dropped_file;
	for (path, expected) in [
		(
			"/Users/me/Desktop/report.pdf",
			"'/Users/me/Desktop/report.pdf' ",
		),
		("/tmp/夏 2026/a'b", r"'/tmp/夏 2026/a'\''b' "),
		("/tmp/$(echo hello); & *", "'/tmp/$(echo hello); & *' "),
		("/home/me/link/../file", "'/home/me/link/../file' "),
		("/", "'/' "),
		(r"/tmp/a\b", r"'/tmp/a'\\'b' "),
		(r"/tmp/a\'b", r"'/tmp/a'\\''\''b' "),
	] {
		let path = std::path::Path::new(path);
		assert_eq!(dropped_file(path, false).unwrap(), expected.as_bytes());
		assert_eq!(
			dropped_file(path, true).unwrap(),
			format!("{START}{expected}{END}").as_bytes()
		);
	}
}

#[cfg(unix)]
#[test]
fn desktop_input_multiple_drops_are_separate_shell_arguments() {
	let args = ["/tmp/one file", "/tmp/two"]
		.into_iter()
		.flat_map(|path| super::paste::dropped_file(path.as_ref(), false).unwrap())
		.collect::<Vec<_>>();
	assert_eq!(args, b"'/tmp/one file' '/tmp/two' ");
}

#[test]
fn desktop_input_drop_rejects_keystrokes_and_ambiguous_paths() {
	for path in [
		"",
		"name",
		"../a",
		"/tmp/\nrun",
		"/tmp/a\rb",
		"/tmp/\t",
		"/tmp/\x1b[201~",
		"/tmp/\x03",
		"/tmp/\x7f",
	] {
		for bracketed in [true, false] {
			assert_eq!(
				super::paste::dropped_file(path.as_ref(), bracketed),
				None,
				"{path:?}"
			);
		}
	}
}

#[cfg(unix)]
#[test]
fn desktop_input_drop_never_substitutes_a_different_filename() {
	use std::os::unix::ffi::OsStrExt;
	let name = std::ffi::OsStr::from_bytes(b"/tmp/\xff");
	assert!(super::paste::dropped_file(name.as_ref(), false).is_none());
}

/// Paths a shell could expand, split or end a quote in.
#[cfg(all(unix, not(target_os = "ios")))]
const HOSTILE_PATHS: [&str; 12] = [
	"/tmp/a b",
	"/tmp/'a''b'",
	"/home/me/$(printf expanded)",
	r#"/tmp/"quoted""#,
	"/tmp/*?[0-9]",
	"/tmp/$USER",
	"/tmp/; echo unwanted",
	r"/tmp/ends in a backslash\",
	r"/tmp/two\\backslashes",
	r"/tmp/x\'; echo unwanted; #",
	r"/tmp/\\'\'(echo unwanted)",
	"/tmp/{a,b}~`echo unwanted`!!",
];

/// The arguments `shell` hands `printf` when every hostile path is dropped
/// on one command line, or nothing when the shell is not installed.
#[cfg(all(unix, not(target_os = "ios")))]
fn arguments_in(shell: &str) -> Option<Vec<String>> {
	let mut line = String::from("printf '%s\\0' ");
	for path in HOSTILE_PATHS {
		let bytes = super::paste::dropped_file(path.as_ref(), false).unwrap();
		line.push_str(std::str::from_utf8(&bytes).unwrap());
	}
	let output = match std::process::Command::new(shell)
		.arg("-c")
		.arg(line)
		.output()
	{
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
		output => output.unwrap(),
	};
	assert!(output.status.success(), "{shell}: {output:?}");
	assert!(output.stderr.is_empty(), "{shell}: {output:?}");
	let text = String::from_utf8(output.stdout).unwrap();
	Some(text.split_terminator('\0').map(str::to_owned).collect())
}

#[cfg(not(target_os = "ios"))]
#[cfg(unix)]
#[test]
fn dropped_paths_round_trip_through_the_shell_as_literal_arguments() {
	assert_eq!(arguments_in("/bin/sh").unwrap(), HOSTILE_PATHS);
	for shell in ["bash", "zsh", "dash"] {
		if let Some(arguments) = arguments_in(shell) {
			assert_eq!(arguments, HOSTILE_PATHS, "{shell}");
		}
	}
}

/// Unlike the POSIX shells, fish reads `\\` and `\'` as escapes between
/// single quotes, so a backslash left there can end the quote early.
#[cfg(not(target_os = "ios"))]
#[cfg(unix)]
#[test]
fn dropped_paths_stay_literal_in_fish_too() {
	if let Some(arguments) = arguments_in("fish") {
		assert_eq!(arguments, HOSTILE_PATHS);
	}
}
