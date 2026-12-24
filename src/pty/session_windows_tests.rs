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

/// Waits up to ninety seconds for the terminal to satisfy `ready`.
fn wait_until(session: &Session, what: &str, mut ready: impl FnMut(&Term) -> bool) {
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
	loop {
		if ready(&session.term()) {
			return;
		}
		assert!(
			std::time::Instant::now() < deadline,
			"never saw {what}: {:?}",
			term_text(&session.term())
		);
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

/// Whether the terminal satisfies `ready` before `limit` runs out.
fn wait_within(
	session: &Session,
	limit: std::time::Duration,
	mut ready: impl FnMut(&Term) -> bool,
) -> bool {
	let deadline = std::time::Instant::now() + limit;
	loop {
		if ready(&session.term()) {
			return true;
		}
		if std::time::Instant::now() >= deadline {
			return false;
		}
		thread::sleep(std::time::Duration::from_millis(20));
	}
}

/// Waits up to ninety seconds for the session's screen to contain `needle`.
pub(super) fn wait_for(session: &Session, needle: &str) -> String {
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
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
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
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
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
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
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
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
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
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
	// Wide enough that the hooks' prompt and the typed command never wrap.
	// PowerShell on a busy runner occasionally opens before the hook is in
	// place; a fresh session gets the marked prompt.
	let session = (0..5)
		.map(|_| session_with(&env, &*dir, 160, 24))
		.find(|session| {
			wait_within(session, std::time::Duration::from_secs(20), |term| {
				matches!(term.shell.phase, Phase::Prompt | Phase::Command)
			})
		})
		.expect("the hooked prompt never appeared");
	// Let PowerShell finish drawing the prompt before typing into its line
	// editor; a busy runner can still be answering the console's queries.
	thread::sleep(std::time::Duration::from_millis(250));
	let marks = session.term().shell.markers.len();
	// A command is marked as it starts and finishes, with its exit code.
	session.write(b"cmd /d /c exit 3\r");
	wait_until(&session, "the exit code", |term| {
		term.shell.last_exit_code == Some(3)
	});
	// The next prompt is marked too, after the finished command.
	wait_until(&session, "the next prompt", |term| {
		matches!(term.shell.phase, Phase::Prompt | Phase::Command) && term.shell.markers.len() > marks
	});
	// Changing directory is reported back: OSC 7 names the new one.
	thread::sleep(std::time::Duration::from_millis(250));
	session.write(b"cd C:\\Windows\r");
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

/// Runs `line` in a fresh cmd.exe on a real console of 80 by 24 cells, and
/// returns the terminal its output was parsed into once the shell exited.
fn console_term(line: &str) -> Arc<SharedTerm> {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/d").arg("/c").arg(line);
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 16));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	term
}

/// The text of `row` without its trailing blanks.
fn trimmed(term: &Term, row: usize) -> String {
	row_text(term, row).trim_end().to_owned()
}

#[test]
fn erase_in_line_variants_edit_the_cursor_row() {
	// EL 2 erases the whole row and keeps the cursor's column: the erased
	// text is gone and what follows starts at the row's left edge.
	let term = console_term("echo erase-me & echo \x1b[1A\x1b[2K erased");
	let term = term.lock();
	// The cursor stayed at column 0, so the printed leading space shows.
	assert_eq!(trimmed(&term, 0), " erased");
	assert_eq!(trimmed(&term, 1), "");
	drop(term);
	// EL 0 erases from the cursor to the end, so the text left of it stays.
	let term = console_term("echo abcdefgh & echo \x1b[1A\x1b[5G\x1b[0K tail");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "abcd tail");
	drop(term);
	// EL 1 erases up to and including the cursor, so the tail after it stays.
	let term = console_term("echo abcdef & echo \x1b[1A\x1b[4G\x1b[1K");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "    ef");
}

#[test]
fn erase_in_display_variants_edit_the_screen() {
	// ED 2 erases everything and leaves the cursor where it was, so the
	// text printed afterwards lands on the cursor's row.
	let term = console_term("echo before-marker & echo \x1b[2J after-marker");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "");
	assert_eq!(trimmed(&term, 1), " after-marker");
	drop(term);
	// ED 0 erases from the cursor down: the row above loses its tail, and
	// the rows below are emptied.
	let term = console_term("echo abcdef & echo second-line & echo \x1b[2A\x1b[4G\x1b[0J");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "abc");
	assert_eq!(trimmed(&term, 1), "");
	drop(term);
	// ED 1 erases up to the cursor: only the text after it survives.
	let term = console_term("echo abcdefghij & echo \x1b[1A\x1b[4G\x1b[1J");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "    efghij");
}

#[test]
fn saving_and_restoring_the_cursor_returns_later_text_to_it() {
	let term = console_term("echo home\x1b7\x1b[4;10Haway\x1b8back");
	let term = term.lock();
	// The text after DECRC continues right after "home", on the first row.
	assert_eq!(trimmed(&term, 0), "homeback");
	// The text printed while the cursor was moved is still where it was.
	assert_eq!(&row_text(&term, 3)[9..13], "away");
}

#[test]
fn inserting_a_line_pushes_the_lines_below_it_down() {
	let term = console_term("echo A & echo B & echo C & echo \x1b[2A\x1b[L & echo X");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "A");
	assert_eq!(trimmed(&term, 1), "");
	// C moved from row 2 to row 3, which only the inserted line explains;
	// X was printed over the line pushed from row 1 to row 2.
	assert_eq!(trimmed(&term, 2), "X");
	assert_eq!(trimmed(&term, 3), "C");
}

#[test]
fn deleting_a_line_empties_it_without_moving_the_lines_above() {
	let term = console_term("echo A & echo B & echo \x1b[1A\x1b[M");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "A");
	assert_eq!(trimmed(&term, 1), "");
}

#[test]
fn inserting_and_deleting_characters_shift_the_line() {
	// ConPTY repaints an edited row as a diff and loses the cell right after
	// the edit, so only the shifted tail is pinned, not the exact middle.
	let term = console_term("echo ABCDEF & echo \x1b[1A\x1b[3G\x1b[2@xy");
	let term = term.lock();
	let row = trimmed(&term, 0);
	assert!(row.starts_with("ABxy"), "{row:?}");
	assert!(row.ends_with("DEF"), "{row:?}");
	drop(term);
	let term = console_term("echo ABCDEF & echo \x1b[1A\x1b[3G\x1b[2P");
	let term = term.lock();
	let row = trimmed(&term, 0);
	assert!(row.starts_with("AB"), "{row:?}");
	assert!(row.ends_with('F'), "{row:?}");
	assert!(
		!row.contains("CD"),
		"the deleted characters are gone: {row:?}"
	);
}

#[test]
fn erasing_characters_blanks_only_their_cells() {
	let term = console_term("echo ABCDEF & echo \x1b[1A\x1b[3G\x1b[2X");
	let term = term.lock();
	assert_eq!(trimmed(&term, 0), "AB  EF");
}

#[test]
fn reverse_video_and_underline_reach_the_cells() {
	let term = console_term("echo \x1b[7mreverse\x1b[0m plain \x1b[4munder\x1b[0m plain");
	let term = term.lock();
	let (row, reverse) = find_cell(&term, |cell| cell.ch == 'r').expect("the reverse text");
	let (plain_row, plain) = find_cell(&term, |cell| cell.ch == 'p').expect("the plain text");
	let reverse = term.grid[row][reverse];
	let plain = term.grid[plain_row][plain];
	// SGR 7 swapped the colors and marked the cell inverse, so DECCARA and
	// DECRARA can swap them back.
	assert_eq!((reverse.fg, reverse.bg), (plain.bg, plain.fg));
	assert_eq!(
		term.extras.style(reverse.extra),
		crate::term::style::INVERSE
	);
	assert_eq!(term.extras.style(plain.extra), 0);
	// SGR 4 set the underline bit the renderer reads.
	let (row, under) = find_cell(&term, |cell| cell.ch == 'u').expect("the underlined text");
	assert_ne!(
		term.grid[row][under].attrs & crate::term::attr::UNDERLINE,
		0
	);
	assert_eq!(plain.attrs, 0);
}

#[test]
fn a_hyperlink_reaches_the_cells_it_covers() {
	let term = console_term("echo \x1b]8;;https://example.com\x07link\x1b]8;;\x07 plain");
	let term = term.lock();
	let (row, col) = find_cell(&term, |cell| cell.ch == 'k').expect("the linked text");
	assert_eq!(
		term.hyperlink_uri(&term.grid[row][col]),
		Some("https://example.com")
	);
	// The closing OSC 8 ends the link: the text after it is plain.
	let (row, col) = find_cell(&term, |cell| cell.ch == 'p').expect("the plain text");
	assert_eq!(term.hyperlink_uri(&term.grid[row][col]), None);
}

#[test]
fn turning_autowrap_off_keeps_a_long_line_on_one_row() {
	let long = format!("{}{}", "0123456789".repeat(9), "TAIL");
	let term = console_term(&format!("echo \x1b[?7l{long}\x1b[?7h after-marker"));
	let term = term.lock();
	// With autowrap on the line would continue on the next row, as
	// a_long_line_wraps_across_rows shows; off, the overflow is cut.
	assert!(row_text(&term, 0).starts_with(&"0123456789".repeat(7)));
	assert!(!term_text(&term).contains("TAIL"));
	// The line feed after it still starts a new row.
	assert_eq!(trimmed(&term, 1), "after-marker");
}

#[test]
fn a_scroll_region_confines_scrolling_to_its_rows() {
	// The marker starts with a space: ConPTY's repaint of a region puts a
	// space in the screen's first cell, which must not eat a real one.
	let term = console_term(
		"echo  AAA & echo BBB & echo CCC & echo DDD & echo \x1b[2;4r & echo \x1b[4;1HXXX & echo YYY",
	);
	let term = term.lock();
	// Two line feeds at the region's bottom row scrolled its three rows up,
	// and nothing above it moved.
	assert_eq!(trimmed(&term, 0), " AAA");
	assert_eq!(trimmed(&term, 1), "XXX");
	assert_eq!(trimmed(&term, 2), "YYY");
	assert_eq!(trimmed(&term, 3), "");
	assert!(!term_text(&term).contains("BBB"));
	assert!(!term_text(&term).contains("CCC"));
}

/// Runs `line` in a fresh cmd.exe like `console_term`, and also returns the
/// bytes the pump sent back for the terminal's replies.
fn console_term_and_replies(line: &str) -> (Arc<SharedTerm>, Vec<u8>) {
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/d").arg("/c").arg(line);
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 16));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	let mut replies = Vec::new();
	pump::pump(
		&queue,
		&term,
		&flags,
		|reply| replies.extend_from_slice(reply),
		|| {},
	);
	forwarding.join().unwrap();
	child.wait().unwrap();
	(term, replies)
}

#[test]
fn a_keyboard_flag_query_is_answered_through_the_pumps_reply() {
	// Setting flags and asking for them again round-trips through the
	// parser into the reply closure, which a session writes to the shell.
	let (_, replies) = console_term_and_replies("echo \x1b[=1u\x1b[?u");
	assert_eq!(replies, b"\x1b[?1u");
	// The alternate screen has its own flags: it answers while it is shown,
	// and the main screen answers with its own again once it is back.
	let (_, replies) = console_term_and_replies("echo \x1b[?1049h\x1b[=5u\x1b[?u\x1b[?1049l\x1b[?u");
	assert_eq!(replies, b"\x1b[?5u\x1b[?0u");
}

#[test]
fn text_after_an_oversized_osc_string_still_arrives() {
	// Past the tokenizer's 4 MiB OSC bound the string is dropped, and the
	// parser must still be back in the ground state when it ends.
	let script = format!(
		"[Console]::Out.Write([string][char]27 + ']0;' + ('x' * {}) + [string][char]7 + 'after-long-osc')",
		(4 << 20) + 10
	);
	let mut pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg(script);
	let mut child = spawn::spawn(&command, &pair).unwrap();
	let queue = Arc::new(OutputQueue::new(1 << 16));
	let forwarding = forward(pair.reader().unwrap(), queue.clone());
	let term = terminal(80, 24);
	let flags = pump::Flags::default();
	pump::pump(&queue, &term, &flags, |_| {}, || {});
	forwarding.join().unwrap();
	child.wait().unwrap();
	let screen = screen(&term);
	assert!(screen.contains("after-long-osc"), "{screen:?}");
}

#[test]
fn a_program_hides_and_shows_the_cursor() {
	let term = console_term("echo \x1b[?25l");
	assert!(!term.lock().cursor_visible);
	let term = console_term("echo \x1b[?25l & echo \x1b[?25h");
	assert!(term.lock().cursor_visible);
}

#[test]
fn a_program_chooses_the_cursor_shape() {
	use crate::term::CursorShape;
	let term = console_term("echo \x1b[4 q");
	let term = term.lock();
	assert_eq!(term.cursor_shape, CursorShape::Underline);
	assert!(!term.cursor_blink);
	drop(term);
	// Style 5 is a blinking bar, so both fields change.
	let term = console_term("echo \x1b[5 q");
	let term = term.lock();
	assert_eq!(term.cursor_shape, CursorShape::Bar);
	assert!(term.cursor_blink);
}

#[test]
fn an_osc_4_override_reaches_the_palette() {
	let term = console_term("echo \x1b]4;1;rgb:ff/00/00\x07");
	assert_eq!(term.lock().color_overrides[1], Some(0xff0000));
	// OSC 104 drops the override and the theme's color is back.
	let term = console_term("echo \x1b]4;1;rgb:ff/00/00\x07 & echo \x1b]104;1\x07");
	assert_eq!(term.lock().color_overrides[1], None);
}

#[test]
fn a_program_sets_and_clears_bracketed_paste() {
	let term = console_term("echo \x1b[?2004h");
	assert!(term.lock().bracketed_paste);
	let term = console_term("echo \x1b[?2004h & echo \x1b[?2004l");
	assert!(!term.lock().bracketed_paste);
}

#[test]
fn an_osc_52_write_is_queued_for_the_clipboard() {
	let term = console_term("echo \x1b]52;c;SGVsbG8=\x07");
	let term = term.lock();
	// The write waits for the UI thread: the test never touches the real
	// clipboard, only the queue a session's app would drain.
	assert_eq!(term.clipboard_writes.len(), 1);
	let write = &term.clipboard_writes[0];
	assert_eq!(
		write.selection,
		crate::term::clipboard::Selection::Clipboard
	);
	assert_eq!(write.items[0].0, "text/plain");
	assert_eq!(&*write.items[0].1, b"Hello");
}
