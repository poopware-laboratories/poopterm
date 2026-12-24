//! Starting a program on a PTY, from POSIX `fork` and `exec` (or `clone3`
//! with `CLONE_INTO_CGROUP`, which creates it in its tab's cgroup): in a
//! session of its own with the PTY as its controlling terminal and on its
//! standard streams, with default signal handling and no descriptor of
//! ours, and its `exec` failure reported to us instead of a silent exit.
//!
//! Everything the child needs is allocated before `fork`; after it, the
//! child makes only async-signal-safe calls, as POSIX requires of a child
//! of a threaded process. A close-on-exec pipe carries `errno` back if any
//! step fails, so reading nothing from it means `exec` succeeded.

use std::{
	ffi::{CString, OsStr, OsString},
	fs, io,
	os::{
		fd::{AsRawFd, OwnedFd, RawFd},
		unix::{ffi::OsStrExt, fs::PermissionsExt},
	},
	path::{Path, PathBuf},
	ptr,
};

use super::pty::check;

/// What to start: a program, its arguments, environment and directory.
pub(crate) struct Command {
	program: OsString,
	arg0: OsString,
	args: Vec<OsString>,
	pub(crate) env: Vec<(OsString, OsString)>,
	cwd: Option<PathBuf>,
}

impl Command {
	/// `program`, found in `PATH` unless it has a `/`, named `program` in
	/// its `argv[0]`, with our environment and directory.
	pub(crate) fn new(program: impl AsRef<OsStr>) -> Self {
		let program = program.as_ref().to_os_string();
		Self {
			arg0: program.clone(),
			program,
			args: Vec::new(),
			env: Vec::new(),
			cwd: None,
		}
	}

	/// The name the program gets as `argv[0]`, such as `-zsh` for a login
	/// shell.
	#[cfg_attr(
		not(test),
		expect(dead_code, reason = "login shells come with a setting")
	)]
	pub(crate) fn arg0(mut self, name: impl AsRef<OsStr>) -> Self {
		self.arg0 = name.as_ref().to_os_string();
		self
	}

	pub(crate) fn arg(mut self, arg: impl AsRef<OsStr>) -> Self {
		self.args.push(arg.as_ref().to_os_string());
		self
	}

	/// Sets `name` to `value` in the program's environment.
	pub(crate) fn env(mut self, name: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self {
		self
			.env
			.push((name.as_ref().to_os_string(), value.as_ref().to_os_string()));
		self
	}

	pub(crate) fn cwd(mut self, dir: impl AsRef<Path>) -> Self {
		self.cwd = Some(dir.as_ref().to_path_buf());
		self
	}

	/// Our environment with this command's changes, later ones winning.
	fn environment(&self) -> Vec<(OsString, OsString)> {
		let mut vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
		for (name, value) in &self.env {
			vars.retain(|(other, _)| other != name);
			vars.push((name.clone(), value.clone()));
		}
		vars
	}
}

pub(crate) use crate::sys::process::Exit;
use crate::sys::process::{self, wait as wait_for};

/// A started program, not yet waited for.
pub(crate) struct Child {
	pid: libc::pid_t,
}

impl Child {
	pub(crate) fn id(&self) -> u32 {
		self.pid as u32
	}

	/// Waits for the program to end.
	pub(crate) fn wait(&mut self) -> io::Result<Exit> {
		wait_for(self.pid)
	}

	/// How the program ended, or `None` while it runs; never blocks.
	#[cfg_attr(
		not(test),
		expect(dead_code, reason = "exit status in the app comes next")
	)]
	pub(crate) fn try_wait(&mut self) -> io::Result<Option<Exit>> {
		process::try_wait(self.pid)
	}

	/// Sends `SIGHUP`, as a terminal does when it closes.
	pub(crate) fn hang_up(&self) -> io::Result<()> {
		process::hang_up(self.pid)
	}
}

/// Where `program` is: itself when it has a `/`, else the first directory
/// of `path` (as in `PATH`) holding an executable of that name.
pub(crate) fn resolve(
	program: &OsStr,
	path: Option<&OsStr>,
	executable: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
	if program.is_empty() {
		return None;
	}
	if program.as_bytes().contains(&b'/') {
		return Some(PathBuf::from(program));
	}
	path?
		.as_bytes()
		.split(|&byte| byte == b':')
		.map(|dir| match dir {
			b"" => Path::new("."),
			dir => Path::new(OsStr::from_bytes(dir)),
		})
		.map(|dir| dir.join(program))
		.find(|candidate| executable(candidate))
}

/// `clone3`'s argument block: eleven `u64`s, zero but the ones used.
#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Debug, Default, PartialEq, Eq)]
struct CloneArgs {
	flags: u64,
	pidfd: u64,
	child_tid: u64,
	parent_tid: u64,
	exit_signal: u64,
	stack: u64,
	stack_size: u64,
	tls: u64,
	set_tid: u64,
	set_tid_size: u64,
	cgroup: u64,
}

/// Create the child in the cgroup `cgroup` refers to, atomically.
#[cfg(target_os = "linux")]
const CLONE_INTO_CGROUP: u64 = 1 << 33;

/// `clone3` on every Linux architecture this builds for (x86-64, arm64 and
/// arm); libc does not name it.
#[cfg(target_os = "linux")]
const SYS_CLONE3: libc::c_long = 435;

/// The arguments for creating a child with `SIGCHLD` in `cgroup`.
#[cfg(target_os = "linux")]
fn clone3_args(cgroup: RawFd) -> CloneArgs {
	CloneArgs {
		flags: CLONE_INTO_CGROUP,
		exit_signal: libc::SIGCHLD as u64,
		cgroup: cgroup as u64,
		..CloneArgs::default()
	}
}

/// `clone3(CLONE_INTO_CGROUP)`: the child's pid, or `None` when the kernel,
/// the sandbox or the cgroup refuses, and the caller forks instead.
#[cfg(target_os = "linux")]
fn clone3(cgroup: RawFd) -> Option<libc::pid_t> {
	let args = clone3_args(cgroup);
	// SAFETY: `args` is a `clone_args` the kernel reads for exactly the
	// size given, and it stays alive for the call. On success the child
	// takes the same `Prepared::start` path as a fork's child.
	let pid = unsafe {
		libc::syscall(
			SYS_CLONE3,
			&args as *const CloneArgs,
			std::mem::size_of::<CloneArgs>(),
		)
	};
	(pid >= 0).then_some(pid as libc::pid_t)
}

/// Starts `command` on the terminal whose slave is `terminal`.
pub(crate) fn spawn(command: &Command, terminal: &OwnedFd) -> io::Result<Child> {
	spawn_with(command, terminal, None).map(|(child, _)| child)
}

/// Starts `command`, created in `cgroup` with `clone3(CLONE_INTO_CGROUP)`
/// when a cgroup is given and the kernel allows it (`true`), or forked and
/// left for the caller to move afterwards (`false`). Without a cgroup the
/// child is simply forked.
pub(crate) fn spawn_with(
	command: &Command,
	terminal: &OwnedFd,
	cgroup: Option<&OwnedFd>,
) -> io::Result<(Child, bool)> {
	let prepared = Prepared::new(command)?;
	let (report_read, report_write) = report_pipe()?;
	#[cfg(target_os = "linux")]
	let cloned = cgroup.and_then(|cgroup| clone3(cgroup.as_raw_fd()));
	#[cfg(not(target_os = "linux"))]
	let cloned = {
		let _ = cgroup;
		None::<libc::pid_t>
	};
	let (pid, joined) = match cloned {
		Some(pid) => (pid, true),
		// SAFETY: the child runs only `Prepared::start`, which makes
		// async-signal-safe calls on memory allocated before the fork.
		None => (check(unsafe { libc::fork() })?, false),
	};
	if pid == 0 {
		// SAFETY: we are the child of the clone or fork above.
		unsafe { prepared.start(terminal.as_raw_fd(), report_write.as_raw_fd()) }
	}
	drop(report_write);
	if let Err(error) = read_report(&report_read) {
		// The child exits with 127 after reporting; reap it.
		let _ = wait_for(pid);
		return Err(error);
	}
	Ok((Child { pid }, joined))
}

/// Signals numbered up to this one get their default handling back.
#[cfg(target_os = "linux")]
const LAST_SIGNAL: libc::c_int = 64;
#[cfg(target_os = "freebsd")]
const LAST_SIGNAL: libc::c_int = 128;
#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
const LAST_SIGNAL: libc::c_int = 31;

/// `TIOCSCTTY` from macOS's `<sys/ttycom.h>`: `_IO('t', 97)`, which the libc
/// crate does not export there.
#[cfg(target_os = "macos")]
const TIOCSCTTY: libc::c_ulong = 0x2000_7461;
#[cfg(not(target_os = "macos"))]
const TIOCSCTTY: libc::c_ulong = libc::TIOCSCTTY as libc::c_ulong;

/// Above this many, descriptors are not marked one by one (where the kernel
/// cannot mark them all at once).
const MOST_DESCRIPTORS: libc::c_int = 1 << 16;

/// Everything the child uses, built before the fork.
struct Prepared {
	path: CString,
	cwd: Option<CString>,
	/// Owns the strings `argv` and `envp` point into.
	_strings: Vec<CString>,
	argv: Vec<*const libc::c_char>,
	envp: Vec<*const libc::c_char>,
	no_signals: libc::sigset_t,
	default_action: libc::sigaction,
	descriptors: libc::c_int,
}

impl Prepared {
	fn new(command: &Command) -> io::Result<Self> {
		let vars = command.environment();
		let search = vars
			.iter()
			.find(|(name, _)| name == "PATH")
			.map(|(_, value)| value.as_os_str());
		let path = resolve(&command.program, search, is_executable)
			.ok_or_else(|| io::Error::from_raw_os_error(libc::ENOENT))?;
		// Found from our directory, so made absolute before the child's
		// `chdir` can change what a relative path means.
		let path = std::path::absolute(path)?;
		let argv: Vec<CString> = std::iter::once(&command.arg0)
			.chain(&command.args)
			.map(|arg| c_string(arg.as_bytes()))
			.collect::<io::Result<_>>()?;
		let envp: Vec<CString> = vars
			.iter()
			.map(|(name, value)| {
				let mut entry = name.as_bytes().to_vec();
				entry.push(b'=');
				entry.extend_from_slice(value.as_bytes());
				c_string(&entry)
			})
			.collect::<io::Result<_>>()?;
		let pointers = |strings: &[CString]| {
			strings
				.iter()
				.map(|string| string.as_ptr())
				.chain(std::iter::once(ptr::null()))
				.collect()
		};
		// SAFETY: a plain C struct for which all zeroes is valid.
		let mut no_signals = unsafe { std::mem::zeroed::<libc::sigset_t>() };
		// SAFETY: as above, and all zeroes in `sa_sigaction` is `SIG_DFL`.
		let default_action = unsafe { std::mem::zeroed::<libc::sigaction>() };
		// SAFETY: initializes the set we own.
		unsafe { libc::sigemptyset(&mut no_signals) };
		// SAFETY: takes only a constant name.
		let open_max = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) };
		Ok(Self {
			path: c_string(path.as_os_str().as_bytes())?,
			cwd: command
				.cwd
				.as_ref()
				.map(|dir| c_string(dir.as_os_str().as_bytes()))
				.transpose()?,
			argv: pointers(&argv),
			envp: pointers(&envp),
			_strings: argv.into_iter().chain(envp).collect(),
			no_signals,
			default_action,
			descriptors: descriptor_limit(open_max),
		})
	}

	/// Becomes the program, or reports why not on `report` and exits.
	///
	/// # Safety
	///
	/// Only in the child of a fork, where it must be the only thing run.
	unsafe fn start(&self, terminal: RawFd, report: RawFd) -> ! {
		// SAFETY: we are the child of a fork, as this function requires.
		let errno = unsafe { self.become_program(terminal) };
		let bytes = errno.to_ne_bytes();
		// SAFETY: async-signal-safe; writes our local buffer to a
		// descriptor we hold. A failed report reads as a short one.
		unsafe { libc::write(report, bytes.as_ptr().cast(), bytes.len()) };
		// SAFETY: async-signal-safe; ends the child without running the
		// parent's exit handlers or destructors on its copied memory.
		unsafe { libc::_exit(127) }
	}

	/// Each step of the child's setup; returns `errno` if one fails.
	///
	/// # Safety
	///
	/// As [`Self::start`]. Every call below is async-signal-safe and uses
	/// only descriptors we hold and memory `self` owns.
	unsafe fn become_program(&self, terminal: RawFd) -> libc::c_int {
		let failed = || {
			io::Error::last_os_error()
				.raw_os_error()
				.unwrap_or(libc::EIO)
		};
		// SAFETY: takes no arguments; makes the child a session leader.
		if unsafe { libc::setsid() } < 0 {
			return failed();
		}
		// SAFETY: `terminal` is a descriptor we hold; the request takes an
		// integer argument.
		if unsafe { libc::ioctl(terminal, TIOCSCTTY as _, 0) } < 0 {
			return failed();
		}
		// The terminal is above 2: Rust's runtime opens 0, 1 and 2 at
		// startup if they are closed, so a new descriptor never takes
		// them, and `dup2` clears close-on-exec on each copy.
		for stream in 0..3 {
			// SAFETY: takes only descriptor numbers.
			if unsafe { libc::dup2(terminal, stream) } < 0 {
				return failed();
			}
		}
		// SAFETY: we are the forked child, as `close_ours_on_exec` requires.
		unsafe { self.close_ours_on_exec() };
		// SAFETY: reads the set `self` owns; no old mask is asked for.
		unsafe { libc::sigprocmask(libc::SIG_SETMASK, &self.no_signals, ptr::null_mut()) };
		for signal in 1..=LAST_SIGNAL {
			// SIGKILL, SIGSTOP and unused numbers fail; that is fine.
			// SAFETY: reads the action `self` owns; no old one is asked for.
			unsafe { libc::sigaction(signal, &self.default_action, ptr::null_mut()) };
		}
		if let Some(dir) = &self.cwd
			// SAFETY: `dir` is a C string `self` owns.
			&& unsafe { libc::chdir(dir.as_ptr()) } < 0
		{
			return failed();
		}
		// The terminal turned huge pages off for itself; programs run
		// in it keep the system's choice. A plain flag of this process.
		#[cfg(target_os = "linux")]
		// SAFETY: takes only integers.
		unsafe {
			libc::prctl(libc::PR_SET_THP_DISABLE, 0, 0, 0, 0)
		};
		// SAFETY: the path and both null-terminated arrays point into
		// strings `self` owns; returns only on failure.
		unsafe { libc::execve(self.path.as_ptr(), self.argv.as_ptr(), self.envp.as_ptr()) };
		failed()
	}

	/// Marks every descriptor above 2 close-on-exec, all at once where the
	/// kernel can.
	///
	/// # Safety
	///
	/// As [`Self::start`].
	unsafe fn close_ours_on_exec(&self) {
		#[cfg(target_os = "linux")]
		// SAFETY: see `start`; takes only numbers.
		let all_at_once = unsafe {
			libc::syscall(
				libc::SYS_close_range,
				3,
				libc::c_uint::MAX,
				libc::CLOSE_RANGE_CLOEXEC,
			)
		} == 0;
		#[cfg(target_os = "freebsd")]
		// SAFETY: as above.
		let all_at_once = unsafe {
			libc::close_range(
				3,
				libc::c_uint::MAX,
				libc::CLOSE_RANGE_CLOEXEC as libc::c_int,
			)
		} == 0;
		#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
		let all_at_once = false;
		if !all_at_once {
			mark_close_on_exec(3..self.descriptors);
		}
	}
}

/// Marks each descriptor in `fds` close-on-exec, one by one; numbers that
/// are not open are skipped. Async-signal-safe.
fn mark_close_on_exec(fds: std::ops::Range<RawFd>) {
	for fd in fds {
		// SAFETY: sets a descriptor flag and takes no memory; a number that
		// is not open fails with `EBADF`, which is fine.
		unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
	}
}

/// How many descriptors to mark one by one, from `sysconf(_SC_OPEN_MAX)`,
/// which is -1 when there is no limit.
fn descriptor_limit(open_max: libc::c_long) -> libc::c_int {
	if open_max < 0 {
		MOST_DESCRIPTORS
	} else {
		open_max.clamp(3, MOST_DESCRIPTORS.into()) as libc::c_int
	}
}

fn c_string(bytes: &[u8]) -> io::Result<CString> {
	CString::new(bytes).map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))
}

fn is_executable(path: &Path) -> bool {
	fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// A pipe whose ends both close on exec, as `std::io::pipe` makes them on
/// every Unix.
pub(super) fn report_pipe() -> io::Result<(io::PipeReader, io::PipeWriter)> {
	io::pipe()
}

/// Nothing once `exec` closed the pipe, else the error the child sent.
fn read_report(mut pipe: &io::PipeReader) -> io::Result<()> {
	use io::Read;
	let mut bytes = [0u8; 4];
	loop {
		match pipe.read(&mut bytes) {
			Ok(0) => return Ok(()),
			Ok(4) => return Err(io::Error::from_raw_os_error(i32::from_ne_bytes(bytes))),
			Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
			Err(error) => return Err(error),
			Ok(_) => return Err(io::Error::from(io::ErrorKind::InvalidData)),
		}
	}
}

#[cfg(test)]
#[path = "spawn_setup_tests.rs"]
mod setup_tests;
#[cfg(test)]
#[path = "spawn_tests.rs"]
mod tests;
