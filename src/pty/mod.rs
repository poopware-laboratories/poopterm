//! PTY sessions: shell spawning plus each session's reader and parser threads.
#[cfg(any(target_os = "macos", test))]
mod burst;
pub(crate) mod login_shell;
pub(crate) mod pump;
mod queue;
pub(crate) mod reader;
pub(crate) mod reap;
pub(crate) mod running;
#[cfg(all(test, unix))]
mod running_tests;
mod size;
#[cfg(all(test, unix))]
mod size_tests;
mod title;
mod writer;
#[cfg(test)]
mod writer_tests;

use std::{
	error::Error,
	path::{Path, PathBuf},
	sync::{Arc, atomic::Ordering},
	thread,
};
#[cfg(unix)]
use std::{fs::File, os::fd::OwnedFd};

use winit::event_loop::EventLoopProxy;

use device::WindowSize;
use spawn::{Child, Command};

use crate::{
	config::Preferences,
	session_store::default_cwd,
	term::{SharedTerm, Term, TermGuard},
	terminfo::TermEnv,
	theme::Theme,
};

pub(crate) use crate::sys::{pty as device, spawn};
pub(crate) use queue::OutputQueue;
use writer::PtyWriter;

/// Bytes a session may buffer before its reader waits for the parser thread.
pub(crate) const OUTPUT_LIMIT: usize = 1 << 20;

#[derive(Debug)]
pub(crate) enum UserEvent {
	/// The parser thread applied new output to this session's terminal.
	Output(u64),
	/// The shell exited and all of its output has been parsed.
	Closed(u64),
	/// The desktop reported on the notification shown with this key.
	Notification(u64, crate::term::notifications::Event),
	/// The desktop said which window buttons it wants.
	#[cfg(any(target_os = "linux", target_os = "freebsd"))]
	ButtonLayout(crate::ui::window_controls::ButtonLayout),
	/// The app menu's About item was chosen.
	#[cfg(target_os = "macos")]
	About,
	/// The on-screen keyboard moved (`ios_keyboard`).
	#[cfg(target_os = "ios")]
	Keyboard,
	/// A hardware keyboard's key, with the modifiers held (`ios_keyboard`).
	#[cfg(target_os = "ios")]
	HardwareKey(winit::keyboard::Key, crate::input::keys::Modifiers),
	/// A photo copied from Photos into the app's private directory.
	#[cfg(target_os = "ios")]
	WallpaperImported(Result<std::path::PathBuf, String>),
	/// The user closed Photos without selecting an image.
	#[cfg(target_os = "ios")]
	WallpaperPickerCancelled,
}

pub(crate) struct Session {
	pub(crate) id: u64,
	term: Arc<SharedTerm>,
	flags: Arc<pump::Flags>,
	/// Tab-relevant state the UI last saw, to detect changes.
	pub(crate) seen: Seen,
	pub(crate) custom_title: Option<String>,
	/// The foreground job's name, while the shell has no title of its own.
	job_title: Option<String>,
	/// The program the tab runs, as it was started.
	command: String,
	#[cfg(unix)]
	master: OwnedFd,
	#[cfg(windows)]
	master: device::Master,
	/// The size `master` was last given.
	size: size::SentSize,
	/// The in-process device's size, which no `ioctl` reaches.
	#[cfg(unix)]
	device_size: Option<Arc<crate::inproc::Size>>,
	writer: PtyWriter,
	output: Arc<OutputQueue>,
	/// The shell, until the session ends and hands it to the reaper.
	child: Option<Child>,
	pub(crate) activity: bool,
	/// Whether the line discipline holds output back (`^S`).
	paused: Arc<std::sync::atomic::AtomicBool>,
}

/// Generations of terminal state shown outside the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
	pub bell: bool,
	pub title: u64,
	pub cwd: u64,
	pub status: u64,
	/// The screen generation: moves when the screen's text is replaced.
	pub screen: u64,
}

impl Seen {
	pub(crate) fn of(term: &Term) -> Self {
		Self {
			bell: term.bell,
			title: term.title_generation,
			cwd: term.cwd_generation,
			status: term.status.generation,
			screen: term.screen_generation,
		}
	}
}

impl Drop for Session {
	fn drop(&mut self) {
		// Stop the parser thread and unblock the reader if the queue is full.
		self.output.close();
		// Hang up as a closing terminal does, and reap the shell once it
		// is gone, without waiting for it here.
		if let Some(child) = self.child.take() {
			let _ = child.hang_up();
			reap::reap_later(child);
		}
	}
}

impl Session {
	/// The shell's process id.
	pub(crate) fn pid(&self) -> Option<u32> {
		self.child.as_ref().map(Child::id)
	}

	/// The program the tab runs, without its arguments.
	pub(crate) fn command(&self) -> &str {
		&self.command
	}

	/// Whether the tab runs the in-process shell, which has no PTY or PID.
	pub(crate) fn in_process(&self) -> bool {
		#[cfg(unix)]
		let in_process = self.device_size.is_some();
		#[cfg(not(unix))]
		let in_process = false;
		in_process
	}

	/// Tells the PTY, and so the shell, its size in cells of `cell` pixels
	/// (width, height), when that changed since it was last told.
	pub(crate) fn resize(&self, grid: (usize, usize), cell: (usize, usize)) {
		#[cfg(unix)]
		if let Some(size) = &self.device_size {
			size.set(grid.0, grid.1);
			return;
		}
		let _ = self.size.set(&self.master, grid, cell);
	}

	/// The name of the program that has the terminal, when it is not the
	/// shell: closing the session would end it.
	pub(crate) fn running_program(&self) -> Option<String> {
		running::running_program(self.pid(), self.job_group(), crate::sys::process::name)
	}

	/// The process group that has the terminal: the shell's own at a prompt,
	/// else the job's, whose directory a new tab should start in.
	pub(crate) fn job_group(&self) -> Option<i32> {
		device::foreground(&self.master).ok()
	}

	/// Whether the line discipline holds output back (`^S`).
	pub(crate) fn paused(&self) -> bool {
		self.paused.load(std::sync::atomic::Ordering::Relaxed)
	}

	/// Sends input bytes to the shell.
	pub(crate) fn write(&self, bytes: &[u8]) {
		self.writer.write(bytes);
	}

	/// Locks the terminal. Keep the guard short-lived: the parser thread
	/// waits while it is held, and locking again on this thread panics.
	pub(crate) fn term(&self) -> TermGuard<'_> {
		self.term.lock()
	}

	/// Re-arms the output wake-up. Call before reading the terminal after
	/// [`UserEvent::Output`], so output parsed meanwhile sends a new one.
	pub(crate) fn acknowledge_output(&self) {
		self.flags.notified.store(false, Ordering::Release);
	}

	/// Whether output is arriving faster than it can be parsed.
	pub(crate) fn flooding(&self) -> bool {
		self.flags.flooding.load(Ordering::Acquire)
	}

	/// The tab title: a user-chosen name, else one a program gave the tab
	/// (ConEmu's OSC 9;3), else the title set by the shell (OSC 0/2).
	pub(crate) fn title(&self) -> String {
		let term = self.term();
		title::title(
			self.custom_title.as_deref(),
			term.tab_title.as_deref(),
			&term.title,
			self.job_title.as_deref(),
		)
	}

	/// Updates the title the foreground job gives the tab, and whether the
	/// tab's title changed with it.
	pub(crate) fn refresh_job_title(&mut self) -> bool {
		let job = self.running_program();
		if job == self.job_title {
			return false;
		}
		let before = self.title();
		self.job_title = job;
		before != self.title()
	}
}

pub(crate) fn spawn_session(
	id: u64,
	cols: usize,
	rows: usize,
	theme: Theme,
	proxy: EventLoopProxy<UserEvent>,
	cwd: PathBuf,
	term_env: &TermEnv,
) -> Result<Session, Box<dyn Error>> {
	let cwd = if cwd.is_dir() { cwd } else { default_cwd() };
	// The cells' pixels come with the first resize.
	let window = WindowSize::of(cols, rows, (0, 0));
	#[cfg(unix)]
	let mut device_size = None;
	let (master, reader, input, child, packets, command) = {
		#[cfg(unix)]
		{
			if in_process() {
				// No program may run: a built-in shell in this process stands in.
				let support = crate::config::home_dir().unwrap_or_else(|| cwd.clone());
				let home = crate::config::shell_home().unwrap_or_else(|| support.clone());
				let device = crate::inproc::spawn(id, cwd.clone(), home, support, (cols, rows))?;
				device_size = Some(device.size.clone());
				let master = OwnedFd::from(device.output.try_clone()?);
				let reader: Box<dyn std::io::Read + Send> = Box::new(device.output);
				let input: Box<dyn std::io::Write + Send> = Box::new(device.input);
				(
					master,
					reader,
					input,
					None,
					false,
					"built-in shell".to_owned(),
				)
			} else {
				let pair = device::open(window)?;
				let shell = login_shell::login_shell();
				let command = shell.clone();
				// The leaf must exist before the shell does, so the kernel can
				// create the shell in it; without one the shell is moved in late.
				#[cfg(target_os = "linux")]
				let cgroup = crate::cgroup::leaf(id);
				#[cfg(not(target_os = "linux"))]
				let cgroup = None;
				let (child, joined) = spawn::spawn_with(
					&shell_command(&shell, term_env, &cwd),
					&pair.slave,
					cgroup.as_ref(),
				)?;
				// The shell holds the slave now; ours would keep the PTY open after
				// it exits, and the reader would never see the end.
				drop(pair.slave);
				#[cfg(target_os = "linux")]
				if !joined {
					crate::cgroup::place(id, child.id());
				}
				// The cgroup is Linux-only; other platforms always fork.
				#[cfg(not(target_os = "linux"))]
				let _ = joined;
				let packets = crate::sys::pty::packets(&pair.master);
				let reader: Box<dyn std::io::Read + Send> = Box::new(File::from(pair.master.try_clone()?));
				let input: Box<dyn std::io::Write + Send> = Box::new(File::from(pair.master.try_clone()?));
				(pair.master, reader, input, Some(child), packets, command)
			}
		}
		#[cfg(windows)]
		{
			let mut pair = device::open(window)?;
			let shell = login_shell::login_shell();
			let command = shell.clone();
			let child = spawn::spawn(&shell_command(&shell, term_env, &cwd), &pair)?;
			// ConPTY keeps both pipes itself, so there is nothing to release
			// there after the shell starts.
			let reader = pair.reader()?;
			let input = pair.writer()?;
			(pair.master, reader, input, Some(child), false, command)
		}
	};
	let writer = PtyWriter::spawn(input);
	let output = Arc::new(OutputQueue::new(OUTPUT_LIMIT));
	let mut term = Term::new(cols, rows, theme, cwd);
	let preferences = Preferences::load();
	term.scrollback_limit = preferences.scrollback_lines;
	term.screen_checksums = preferences.screen_checksums;
	let term = Arc::new(SharedTerm::new(term));
	let flags = Arc::new(pump::Flags::default());

	let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));
	let queue = output.clone();
	let paused_for_reader = paused.clone();
	let wake = proxy.clone();
	thread::Builder::new()
		.name(format!("pty-reader-{id}"))
		.spawn(move || {
			reader::forward(reader, &queue, packets, &paused_for_reader, || {
				let _ = wake.send_event(UserEvent::Output(id));
			});
		})?;

	let (queue, shared, flag, replies) =
		(output.clone(), term.clone(), flags.clone(), writer.clone());
	thread::Builder::new()
		.name(format!("pty-parser-{id}"))
		.spawn(move || {
			let mut wake = || {
				let _ = proxy.send_event(UserEvent::Output(id));
			};
			pump::pump(
				&queue,
				&shared,
				&flag,
				|bytes| replies.reply(bytes),
				&mut wake,
			);
			let _ = proxy.send_event(UserEvent::Closed(id));
		})?;

	Ok(Session {
		id,
		term,
		flags,
		seen: Seen::default(),
		custom_title: None,
		job_title: None,
		paused,
		command,
		master,
		size: size::SentSize::new(window),
		#[cfg(unix)]
		device_size,
		writer,
		output,
		child,
		activity: false,
	})
}

/// Whether tabs run the in-process shell: always on iOS, where no other
/// program may run, and on request (`POOPTERM_IN_PROCESS`) elsewhere.
#[cfg(unix)]
pub(crate) fn in_process() -> bool {
	cfg!(target_os = "ios") || std::env::var_os("POOPTERM_IN_PROCESS").is_some()
}

/// How a tab starts `shell` in `cwd`: with its integration arguments, and
/// the terminal's own variables over the environment we were given.
fn shell_command(shell: &str, term_env: &TermEnv, cwd: &Path) -> Command {
	let integration = crate::shell_integration::inject::Shell::from_path(shell);
	let args = crate::shell_integration::inject::shell_args(integration, &term_env.extra);
	let mut command = Command::new(shell).env("TERM", &term_env.term);
	for (name, value) in &term_env.extra {
		command = command.env(name, value);
	}
	for arg in args {
		command = command.arg(arg);
	}
	command
		.env("COLORTERM", "truecolor")
		.env("TERM_PROGRAM", "poopterm")
		.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"))
		.cwd(cwd)
}

#[cfg(all(test, unix))]
#[path = "session_tests.rs"]
mod tests;

#[cfg(all(test, windows))]
mod windows_tests {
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
}
