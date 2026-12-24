//! OSC 7 working directories, OSC 633 VS Code markers, properties and command
//! lines, and ConEmu's OSC 9 commands: what each accepts, refuses and leaves
//! alone.
use super::{split_file_uri, unquote};
use crate::{
	parser::Parser,
	shell_integration::Phase,
	term::{Term, iterm::hostname},
	theme::{Theme, ThemeKind},
};

/// The absolute directory `path` names on this platform (`term::test_paths`
/// is private to `term`).
#[cfg(unix)]
fn dir(path: &str) -> std::path::PathBuf {
	path.into()
}

#[cfg(windows)]
fn dir(path: &str) -> std::path::PathBuf {
	format!("C:{}", path.replace('/', "\\")).into()
}

/// `path` as a `file://` URI spells it after the host.
#[cfg(unix)]
fn uri_path(path: &str) -> String {
	path.to_owned()
}

#[cfg(windows)]
fn uri_path(path: &str) -> String {
	format!("/C:{path}")
}

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), dir("/start"))
}

fn send(term: &mut Term, bytes: &str) {
	send_bytes(term, bytes.as_bytes());
}

fn send_bytes(term: &mut Term, bytes: &[u8]) {
	Parser::new().advance(term, bytes);
}

/// A host name that is not this machine's.
fn other_host() -> &'static str {
	if hostname().eq_ignore_ascii_case("web1") {
		"web2"
	} else {
		"web1"
	}
}

#[test]
fn file_uri_rests_split_at_the_first_slash() {
	assert_eq!(split_file_uri("/tmp/x"), Some(("", "/tmp/x")));
	assert_eq!(split_file_uri("host/tmp/x"), Some(("host", "/tmp/x")));
	assert_eq!(
		split_file_uri("user@host:22/x"),
		Some(("user@host:22", "/x"))
	);
	assert_eq!(split_file_uri("host"), None);
	assert_eq!(split_file_uri(""), None);
	#[cfg(windows)]
	{
		// A drive starts the path, so it names no host.
		assert_eq!(split_file_uri("C:/dir"), Some(("", "C:/dir")));
		assert_eq!(split_file_uri(r"C:\dir"), Some(("", r"C:\dir")));
	}
	#[cfg(unix)]
	{
		// Without a drive to recognise, "C:" looks like a host.
		assert_eq!(split_file_uri("C:/dir"), Some(("C:", "/dir")));
		assert_eq!(split_file_uri(r"C:\dir"), None);
	}
}

#[test]
fn cwd_uris_need_a_file_scheme_and_an_absolute_decoded_path() {
	let mut t = terminal();
	for uri in [
		"file://",
		"file://localhost",
		"file:",
		"http://localhost/x",
		"/plain/path",
		"file://localhost/%zz",
		"file://localhost/a%00b",
		"file://localhost/a%1bb",
	] {
		send(&mut t, &format!("\x1b]7;{uri}\x07"));
		assert_eq!(t.cwd, dir("/start"), "{uri}");
		assert_eq!(t.iterm.remote_host, None, "{uri}");
	}
	// OSC 7 without a URI is ignored too.
	send(&mut t, "\x1b]7\x07");
	send(&mut t, "\x1b]7;\x07");
	assert_eq!(t.cwd, dir("/start"));
	// A path that is not absolute for this platform is not a directory.
	#[cfg(windows)]
	{
		send(&mut t, "\x1b]7;file://localhost/relative\x07");
		assert_eq!(t.cwd, dir("/start"));
	}
}

#[test]
fn local_file_uris_set_the_directory_once() {
	let mut t = terminal();
	let generation = t.cwd_generation;
	let uri = uri_path("/srv/a b").replace(' ', "%20");
	send(&mut t, &format!("\x1b]7;file://localhost{uri}\x07"));
	assert_eq!(t.cwd, dir("/srv/a b"));
	assert_eq!(t.cwd_generation, generation.wrapping_add(1));
	assert_eq!(t.iterm.remote_host, None);
	// The same directory again changes nothing.
	send(&mut t, &format!("\x1b]7;file://{uri}\x07"));
	assert_eq!(t.cwd_generation, generation.wrapping_add(1));
	// Escapes decode after the host is split off, so they may spell a slash.
	send(
		&mut t,
		&format!("\x1b]7;file://localhost{}%2Fsub\x07", uri_path("/srv")),
	);
	assert_eq!(t.cwd, dir("/srv/sub"));
	// A second `;` parameter is not part of the URI.
	send(
		&mut t,
		&format!(
			"\x1b]7;file://localhost{};ignored\x07",
			uri_path("/srv/next")
		),
	);
	assert_eq!(t.cwd, dir("/srv/next"));
}

#[test]
fn remote_cwd_uris_name_the_host_and_keep_its_user() {
	let mut t = terminal();
	let remote = other_host();
	send(&mut t, &format!("\x1b]7;file://me@{remote}/srv\x07"));
	assert_eq!(t.cwd, dir("/start"), "a remote path is not a local one");
	assert_eq!(
		t.iterm.remote_host.as_deref(),
		Some(&*format!("me@{remote}"))
	);
	// The same host without the user keeps the user given before.
	send(
		&mut t,
		&format!("\x1b]7;file://{}/srv\x07", remote.to_ascii_uppercase()),
	);
	assert_eq!(
		t.iterm.remote_host.as_deref(),
		Some(&*format!("me@{remote}"))
	);
}

#[test]
fn cwd_paths_must_be_absolute_clean_and_utf8() {
	let mut t = terminal();
	let generation = t.cwd_generation;
	for path in [&b"relative"[..], b"", b"//server/share", br"\\server\share"] {
		t.set_cwd_path(path);
	}
	t.set_cwd_path(b"/a\x7fb");
	t.set_cwd_path(b"/a\nb");
	t.set_cwd_path(b"/a\x00b");
	t.set_cwd_path(b"/a\xffb");
	assert_eq!(t.cwd, dir("/start"));
	assert_eq!(t.cwd_generation, generation);
	#[cfg(windows)]
	for path in [br"C:\dir\NUL", br"\\?\C:\dir", br"\\.\pipe\x"] {
		t.set_cwd_path(path);
		assert_eq!(t.cwd, dir("/start"), "{path:?}");
	}
	// A new absolute path counts one change; repeating it counts none.
	let next = dir("/next");
	let next = next.to_str().unwrap();
	t.set_cwd_path(next.as_bytes());
	assert_eq!(t.cwd, dir("/next"));
	assert_eq!(t.cwd_generation, generation.wrapping_add(1));
	t.set_cwd_path(next.as_bytes());
	assert_eq!(t.cwd_generation, generation.wrapping_add(1));
}

#[test]
fn vscode_properties_set_only_the_cwd() {
	let mut t = terminal();
	let generation = t.cwd_generation;
	send(
		&mut t,
		&format!("\x1b]633;P;Cwd={}\x07", dir("/prop").display()),
	);
	assert_eq!(t.cwd, dir("/prop"));
	assert_eq!(t.cwd_generation, generation.wrapping_add(1));
	// Later `=` belong to the value.
	send(
		&mut t,
		&format!("\x1b]633;P;Cwd={}=y\x07", dir("/eq").display()),
	);
	assert_eq!(t.cwd, dir("/eq=y"));
	for property in ["Other=/x", "Cwd", "=x", "Cwd=", "Cwd=relative"] {
		send(&mut t, &format!("\x1b]633;P;{property}\x07"));
		assert_eq!(t.cwd, dir("/eq=y"), "{property}");
	}
	// A Cwd that is a file URI goes through the URI rules.
	send(
		&mut t,
		&format!(
			"\x1b]633;P;Cwd=file://localhost{}\x07",
			uri_path("/from-uri")
		),
	);
	assert_eq!(t.cwd, dir("/from-uri"));
}

#[test]
fn vscode_command_lines_are_unescaped_and_bounded() {
	use crate::shell_integration::command_line::MAX_COMMAND_LINE;
	let mut t = terminal();
	for (line, expected) in [
		("echo a", "echo a"),
		(r"echo a\x3bb", "echo a;b"),
		(r"printf \\", "printf \\"),
		(r"echo \x4A", "echo J"),
	] {
		send(&mut t, &format!("\x1b]633;E;{line}\x07"));
		assert_eq!(t.shell.command_line.as_deref(), Some(expected), "{line}");
	}
	// A nonce after the line is ignored.
	send(&mut t, "\x1b]633;E;ls -l;nonce\x07");
	assert_eq!(t.shell.command_line.as_deref(), Some("ls -l"));
	for bad in ["bad\\n", "bad\\x", "bad\\x4", "bad\\xzz", "bad\\"] {
		send(&mut t, "\x1b]633;E;good\x07");
		send(&mut t, &format!("\x1b]633;E;{bad}\x07"));
		assert_eq!(t.shell.command_line, None, "{bad}");
	}
	// The payload itself, or the unescaped result, must be UTF-8.
	send(&mut t, "\x1b]633;E;good\x07");
	send_bytes(&mut t, b"\x1b]633;E;\xff\x07");
	assert_eq!(t.shell.command_line, None);
	send(&mut t, "\x1b]633;E;good\x07");
	send(&mut t, "\x1b]633;E;\\xff\x07");
	assert_eq!(t.shell.command_line, None);
	// Too long after unescaping is dropped; exactly the limit is kept.
	let longest = "a".repeat(MAX_COMMAND_LINE);
	send(&mut t, &format!("\x1b]633;E;{longest}\x07"));
	assert_eq!(t.shell.command_line.as_deref(), Some(longest.as_str()));
	let longer = "a".repeat(MAX_COMMAND_LINE + 1);
	send(&mut t, &format!("\x1b]633;E;{longer}\x07"));
	assert_eq!(t.shell.command_line, None);
}

#[test]
fn vscode_markers_share_osc_133_state() {
	let mut t = terminal();
	send(&mut t, "ab\x1b]633;A\x07");
	// Unlike OSC 133 A, OSC 633 A does not start a fresh line.
	assert_eq!((t.cx, t.cy), (2, 0));
	assert_eq!(t.shell.markers[0].phase, Phase::Prompt);
	send(
		&mut t,
		"$ \x1b]633;B\x07ls\x1b]633;C\x07out\x1b]633;D;2\x07",
	);
	assert_eq!(
		t.shell
			.markers
			.iter()
			.map(|marker| marker.phase)
			.collect::<Vec<_>>(),
		[
			Phase::Prompt,
			Phase::Command,
			Phase::Output,
			Phase::Finished
		]
	);
	assert_eq!(t.shell.last_exit_code, Some(2));
	// An unknown letter records nothing.
	let markers = t.shell.markers.len();
	send(&mut t, "\x1b]633;Q\x07");
	assert_eq!(t.shell.markers.len(), markers);
}

#[test]
fn vscode_prompt_markers_clear_running_status() {
	let mut t = terminal();
	send(&mut t, "\x1b]7501;state=working:id=build\x07");
	assert!(t.status.get("build").is_some());
	send(&mut t, "\x1b]633;B\x07");
	assert!(t.status.get("build").is_some(), "B is not a prompt");
	send(&mut t, "\x1b]633;A\x07");
	assert!(t.status.get("build").is_none(), "A starts the prompt");
}

#[test]
fn conemu_values_are_unquoted_only_when_fully_quoted() {
	assert_eq!(unquote(b"text").as_slice(), b"text");
	assert_eq!(unquote(b"\"text\"").as_slice(), b"text");
	assert_eq!(unquote(b"\"\"").as_slice(), b"");
	// A lone quote is not a quoted string.
	assert_eq!(unquote(b"\"").as_slice(), b"\"");
	assert_eq!(unquote(b"\"a").as_slice(), b"\"a");
	assert_eq!(unquote(b"a\"").as_slice(), b"a\"");
	assert_eq!(unquote(br#"C:\dir"#).as_slice(), br#"C:\dir"#);
}

#[test]
fn conemu_commands_without_values_change_nothing() {
	let mut t = terminal();
	let generation = t.cwd_generation;
	let title = t.title_generation;
	send(&mut t, "\x1b]9;9\x07");
	send(&mut t, "\x1b]9;3\x07");
	assert_eq!(t.cwd, dir("/start"));
	assert_eq!(t.cwd_generation, generation);
	assert_eq!(t.tab_title, None);
	assert_eq!(t.title_generation, title);
}
