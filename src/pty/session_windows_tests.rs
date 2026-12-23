//! Starting a shell on Windows: the terminal's variables reach it, it
//! begins in the tab's directory, a real console's output runs through the
//! session's queue and parser into the terminal, and the app notices each
//! change the terminal generation counters report.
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

/// Forwards a console reader's bytes into a queue, as the session's reader
/// thread does, and closes the queue at end of file.
fn forward(mut reader: Box<dyn Read + Send>, queue: Arc<OutputQueue>) -> thread::JoinHandle<()> {
	thread::spawn(move || {
		let mut buffer = [0u8; 512];
		loop {
			match reader.read(&mut buffer) {
				Ok(0) | Err(_) => break,
				Ok(read) => queue.push(&buffer[..read]),
			}
		}
		queue.close();
	})
}

/// A terminal of `cols` by `rows` in the temp directory.
fn terminal(cols: usize, rows: usize) -> Arc<SharedTerm> {
	use crate::theme::{Theme, ThemeKind};
	Arc::new(SharedTerm::new(Term::new(
		cols,
		rows,
		Theme::from_kind(ThemeKind::Poop),
		std::env::temp_dir(),
	)))
}

/// The terminal's visible text, one line per row.
fn screen(term: &SharedTerm) -> String {
	term_text(&term.lock())
}

fn term_text(term: &Term) -> String {
	term
		.grid
		.iter()
		.map(|row| row.iter().map(|cell| cell.ch).collect::<String>())
		.collect::<Vec<_>>()
		.join("\n")
}

#[test]
fn a_spawned_session_parses_what_its_shell_prints() {
	let session = session(80, 24);
	session.write(b"cmd /d /c set /a 6*7\r\n");
	let text = wait_for(&session, "42");
	// The shell echoed the typed line before it ran it.
	assert!(text.contains("cmd /d /c set /a 6*7"), "{text:?}");
	// Dropping hangs up the shell, closes the queue and stops both threads.
	drop(session);
}

/// A proxy for the process's one event loop, made on first use: winit
/// refuses a second loop even after the first is dropped, so the loop is
/// kept for its queue and never dispatched.
fn session_proxy() -> winit::event_loop::EventLoopProxy<UserEvent> {
	use winit::platform::windows::EventLoopBuilderExtWindows;
	static PROXY: std::sync::Mutex<Option<winit::event_loop::EventLoopProxy<UserEvent>>> =
		std::sync::Mutex::new(None);
	let mut guard = PROXY
		.lock()
		.unwrap_or_else(|poisoned| poisoned.into_inner());
	if let Some(proxy) = guard.as_ref() {
		return proxy.clone();
	}
	let event_loop = winit::event_loop::EventLoop::<UserEvent>::with_user_event()
		.with_any_thread(true)
		.build()
		.unwrap();
	let proxy = event_loop.create_proxy();
	std::mem::forget(event_loop);
	*guard = Some(proxy.clone());
	proxy
}

/// A session on the process's event loop, with nothing running the loop:
/// events queue while the test reads the terminal itself.
fn session(cols: usize, rows: usize) -> Session {
	session_in(std::env::temp_dir(), cols, rows)
}

/// A session whose shell starts in `cwd`.
pub(super) fn session_in(cwd: impl Into<std::path::PathBuf>, cols: usize, rows: usize) -> Session {
	let env = term_env("xterm", &[]);
	session_with(&env, cwd, cols, rows)
}

/// A session whose shell gets `env` and starts in `cwd`.
fn session_with(
	env: &TermEnv,
	cwd: impl Into<std::path::PathBuf>,
	cols: usize,
	rows: usize,
) -> Session {
	use crate::theme::{Theme, ThemeKind};
	spawn_session(
		1,
		cols,
		rows,
		Theme::from_kind(ThemeKind::Poop),
		session_proxy(),
		cwd.into(),
		env,
	)
	.unwrap()
}

/// Waits up to thirty seconds for the terminal to satisfy `ready`.
fn wait_until(session: &Session, what: &str, mut ready: impl FnMut(&Term) -> bool) {
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
	loop {
		if ready(&session.term()) {
			return;
		}
		assert!(std::time::Instant::now() < deadline, "never saw {what}");
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

/// Waits up to thirty seconds for the session's screen to contain `needle`.
pub(super) fn wait_for(session: &Session, needle: &str) -> String {
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
	loop {
		let text = term_text(&session.term());
		if text.contains(needle) {
			return text;
		}
		assert!(
			std::time::Instant::now() < deadline,
			"never saw {needle:?}: {text:?}"
		);
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

/// The number `mode con` printed after `label`, the last one when it was
/// printed more than once.
fn mode_value(output: &str, label: &str) -> usize {
	let at = output.rfind(label).expect("the label was printed") + label.len();
	output[at..]
		.trim_start()
		.chars()
		.take_while(char::is_ascii_digit)
		.collect::<String>()
		.parse()
		.unwrap()
}

#[test]
fn a_session_resizes_the_console_under_its_shell() {
	let session = session(80, 24);
	// The size is sent before this returns, so the next command sees it.
	session.resize((100, 30), (9, 18));
	session.write(b"cmd /d /c mode con\r\n");
	let text = wait_for(&session, "Columns:");
	assert_eq!(mode_value(&text, "Columns:"), 100, "{text:?}");
	assert_eq!(mode_value(&text, "Lines:"), 30, "{text:?}");
	// A second resize replaces the first: the newest report is the console's.
	session.resize((90, 20), (9, 18));
	session.write(b"cmd /d /c mode con\r\n");
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
	loop {
		let text = term_text(&session.term());
		if text.matches("Columns:").count() >= 2 && mode_value(&text, "Columns:") == 90 {
			assert_eq!(mode_value(&text, "Lines:"), 20, "{text:?}");
			break;
		}
		assert!(
			std::time::Instant::now() < deadline,
			"the second size never arrived: {text:?}"
		);
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

#[test]
fn a_bell_from_the_shell_reaches_the_terminal() {
	let session = session(80, 24);
	session.write(b"cmd /d /c echo \x07\r\n");
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
	loop {
		if Seen::of(&session.term()).bell {
			break;
		}
		assert!(
			std::time::Instant::now() < deadline,
			"the bell never arrived"
		);
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

#[test]
fn clearing_the_screen_removes_what_was_shown() {
	let session = session(80, 24);
	session.write(b"echo before-cls-marker\r\n");
	wait_for(&session, "before-cls-marker");
	session.write(b"cls\r\n");
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
	loop {
		let text = term_text(&session.term());
		if !text.contains("before-cls-marker") {
			break;
		}
		assert!(
			std::time::Instant::now() < deadline,
			"the screen was never cleared: {text:?}"
		);
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

#[test]
fn a_session_names_the_program_in_the_foreground() {
	let session = session(80, 24);
	let shell = session.job_group().expect("the shell is in the foreground");
	assert!(shell > 0);
	session.write(b"ping -n 3 127.0.0.1\r\n");
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
	loop {
		if let Some(name) = session.running_program()
			&& name.to_lowercase().contains("ping")
		{
			break;
		}
		assert!(
			std::time::Instant::now() < deadline,
			"never saw ping: {:?}",
			session.running_program()
		);
		thread::sleep(std::time::Duration::from_millis(20));
	}
	// Once ping is gone it is no longer named, even if a helper process of
	// the shell comes and goes meanwhile.
	loop {
		let named = session
			.running_program()
			.is_some_and(|name| name.to_lowercase().contains("ping"));
		if !named {
			break;
		}
		assert!(std::time::Instant::now() < deadline, "ping never ended");
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

#[test]
fn a_session_write_returns_while_the_shell_is_busy() {
	let session = session(80, 24);
	// A program that reads nothing keeps the console's input full, so the
	// writer thread is the one that waits - never the caller.
	session.write(b"ping -n 30 127.0.0.1\r\n");
	let started = std::time::Instant::now();
	for _ in 0..256 {
		session.write(&[b'a'; 4096]);
	}
	assert!(
		started.elapsed() < std::time::Duration::from_secs(5),
		"writing waited for the shell"
	);
}

#[test]
fn dropping_a_session_ends_its_shell() {
	let session = session(80, 24);
	let pid = session.pid().expect("the shell has a pid");
	drop(session);
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
	while crate::sys::process::name(pid as i32).is_some() {
		assert!(
			std::time::Instant::now() < deadline,
			"the shell {pid} is still running"
		);
		thread::sleep(std::time::Duration::from_millis(50));
	}
}

#[test]
fn a_session_names_its_shell_and_reports_its_process() {
	let session = session(80, 24);
	assert_eq!(session.command(), login_shell::login_shell());
	assert!(session.pid().is_some());
	assert!(!session.in_process());
	assert!(!session.paused(), "Windows has no packet mode to pause");
	assert!(!session.flooding());
}

#[test]
fn a_session_starts_in_the_directory_it_was_given() {
	let dir = crate::scratch_tests::Scratch::new("session", "cwd");
	// Its own name is unique in the temp directory, so finding it on
	// screen means the shell really started there.
	let name = dir.file_name().unwrap().to_string_lossy().into_owned();
	let session = session_in(&*dir, 80, 24);
	session.write(b"cmd /d /c cd\r\n");
	let text = wait_for(&session, &name);
	assert!(text.contains(&name), "{text:?}");
}

#[test]
fn a_session_in_a_missing_directory_starts_at_the_default_one() {
	let missing = std::env::temp_dir().join("poopterm-session-no-such-directory");
	assert!(!missing.is_dir());
	let session = session_in(missing, 80, 24);
	session.write(b"cmd /d /c cd\r\n");
	let expected = crate::session_store::default_cwd();
	let text = wait_for(&session, &expected.display().to_string());
	assert!(text.contains(&expected.display().to_string()), "{text:?}");
}

#[test]
fn a_session_with_the_shell_hooks_reports_prompts_commands_and_cwd() {
	use crate::shell_integration::{Phase, inject};
	let scripts = crate::scratch_tests::Scratch::new("session", "hooks");
	inject::install_scripts(&scripts).unwrap();
	let env = TermEnv {
		term: "xterm".into(),
		extra: vec![(
			"POOPTERM_POWERSHELL_SCRIPT".to_owned(),
			scripts.join("powershell/poopterm.ps1").into_os_string(),
		)],
	};
	let dir = crate::scratch_tests::Scratch::new("session", "hooks-cwd");
	let session = session_with(&env, &*dir, 80, 24);
	// The hooked prompt marks itself, so the phase is a prompt.
	wait_until(&session, "the hooked prompt", |term| {
		term.shell.phase == Phase::Prompt
	});
	let marks = session.term().shell.markers.len();
	// A command is marked as it starts and finishes, with its exit code.
	session.write(b"cmd /d /c exit 3\r\n");
	wait_until(&session, "the exit code", |term| {
		term.shell.last_exit_code == Some(3)
	});
	// The next prompt is marked too, after the finished command.
	wait_until(&session, "the next prompt", |term| {
		term.shell.phase == Phase::Prompt && term.shell.markers.len() > marks
	});
	// Changing directory is reported back: OSC 7 names the new one.
	session.write(b"cd C:\\Windows\r\n");
	wait_until(&session, "the new cwd", |term| {
		term.cwd_generation > 0
			&& term
				.cwd
				.to_string_lossy()
				.to_lowercase()
				.ends_with("windows")
	});
}

#[test]
fn queued_console_output_reaches_the_terminal() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo queued-ok");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(256));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	assert_eq!(child.wait().unwrap(), spawn::Exit::Code(0));
	let screen = screen(&term);
	assert!(screen.contains("queued-ok"), "{screen:?}");
}

#[test]
fn a_programs_colors_reach_the_terminals_cells() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo \x1b[31mred\x1b[0m plain");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 10));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let term = term.lock();
	let row: String = term.grid[0].iter().map(|cell| cell.ch).collect();
	let red = row.find('r').expect("the red text is on the first row");
	let plain = row.find('p').expect("the plain text follows it");
	// The SGR 31 span really changed the cell's color, and SGR 0 reset it.
	assert_ne!(term.grid[0][red].fg, term.grid[0][plain].fg, "{row:?}");
}

/// The visible text of `row`.
fn row_text(term: &Term, row: usize) -> String {
	term.grid[row].iter().map(|cell| cell.ch).collect()
}

#[test]
fn a_programs_title_sequence_reaches_the_terminal() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo \x1b]0;agent-title\x07");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 10));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let term = term.lock();
	assert!(term.title.contains("agent-title"), "{:?}", term.title);
	assert!(term.title_generation > 0);
}

#[test]
fn a_long_line_wraps_across_rows() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let long = "0123456789".repeat(15);
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg(format!("echo {long}"));
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 16));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let term = term.lock();
	// The console wrapped the 150 characters at its 80 columns.
	assert_eq!(row_text(&term, 0), "0123456789".repeat(8));
	assert_eq!(row_text(&term, 1).trim_end(), "0123456789".repeat(7));
}

#[test]
fn an_alternate_screen_program_leaves_the_main_screen() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo \x1b[?1049h alt-marker & echo \x1b[?1049l main-marker");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 10));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let screen = screen(&term);
	assert!(screen.contains("main-marker"), "{screen:?}");
	assert!(
		!screen.contains("alt-marker"),
		"the alternate screen is gone: {screen:?}"
	);
}

#[test]
fn wide_and_combining_characters_reach_their_cells() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("'wide: 猫'; 'mark: e' + [char]0x301");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 10));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let term = term.lock();
	// The wide character takes two cells: itself and its spacer.
	let (row, col) = find_cell(&term, |cell| cell.ch == '猫').expect("the wide character arrived");
	assert_eq!(term.grid[row][col].width, 2);
	assert_eq!(term.grid[row][col + 1].width, 0, "its spacer follows");
	// The combining mark is extra data of the base it followed.
	let (row, col) = find_cell(&term, |cell| term.marks(cell).contains(&'\u{301}'))
		.expect("the combining mark arrived");
	assert_eq!(term.grid[row][col].ch, 'e');
}

/// The first cell of `term`, by row then column, that `matches` accepts.
fn find_cell(
	term: &Term,
	mut matches: impl FnMut(&crate::term::Cell) -> bool,
) -> Option<(usize, usize)> {
	for (row, line) in term.grid.iter().enumerate() {
		for (col, cell) in line.iter().enumerate() {
			if matches(cell) {
				return Some((row, col));
			}
		}
	}
	None
}

#[test]
fn synchronized_output_is_shown_after_its_reset() {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo \x1b[?2026h sync-marker \x1b[?2026l");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 10));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let screen = screen(&term);
	assert!(screen.contains("sync-marker"), "{screen:?}");
}

#[test]
fn a_small_queue_keeps_a_floods_tail_without_deadlock() {
	let mut pair = device::open(WindowSize::of(120, 40, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("for /L %i in (1,1,2000) do @echo line-%i");
	let mut child = spawn::spawn(&command, &pair).unwrap();
	// Far smaller than the flood: the reader blocks on push until the
	// parser takes the next batch, and the tail must still arrive.
	let queue = Arc::new(OutputQueue::new(64));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(120, 40);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	assert_eq!(child.wait().unwrap(), spawn::Exit::Code(0));
	let screen = screen(&term);
	assert!(screen.contains("line-2000"), "the flood's tail is lost");
	assert!(screen.contains("line-1980"), "{screen:?}");
}
