//! Reaping every shell from one thread instead of one thread per tab: a
//! [`Reaper`] watches its children through [`Exits`], waits for each as it
//! ends and hands its [`Exit`] to the code given with it.
//!
//! Windows has no `kqueue`/pidfd to watch many processes from one call, so
//! each child gets a short-lived thread waiting on its process handle; a
//! terminal has tens of tabs, not thousands.

use super::spawn::Child;
#[cfg(unix)]
use super::spawn::Exit;
#[cfg(unix)]
use crate::sys::exits::Exits;
#[cfg(unix)]
use std::io;
use std::thread;
#[cfg(unix)]
use std::{
	sync::{Arc, Mutex, PoisonError},
	thread::JoinHandle,
};

/// What to call with a child's end, on the reaper's thread.
#[cfg(unix)]
type Then = Box<dyn FnOnce(io::Result<Exit>) + Send>;

#[cfg(unix)]
/// One thread that reaps every child given to it.
pub(crate) struct Reaper {
	shared: Arc<Shared>,
	thread: Option<JoinHandle<()>>,
}

#[cfg(unix)]
struct Shared {
	exits: Exits,
	/// The children being watched, by pid, with what to call when each ends.
	watched: Mutex<std::collections::HashMap<libc::pid_t, (Child, Then)>>,
}

#[cfg(unix)]
impl Reaper {
	/// Starts the reaper's thread.
	pub(crate) fn new() -> io::Result<Self> {
		let shared = Arc::new(Shared {
			exits: Exits::new()?,
			watched: Mutex::default(),
		});
		let reaping = shared.clone();
		let thread = thread::Builder::new()
			.name("pty-reaper".into())
			.spawn(move || reaping.run())?;
		Ok(Self {
			shared,
			thread: Some(thread),
		})
	}

	/// Reaps `child` when it ends and calls `then` with how, on the
	/// reaper's thread. A child that has already ended is reaped at once,
	/// on this one. Should the system refuse to watch it, a thread of its
	/// own waits instead, so no child is left unreaped.
	pub(crate) fn watch(&self, child: Child, then: impl FnOnce(io::Result<Exit>) + Send + 'static) {
		let pid = child.id() as libc::pid_t;
		// In the map before it is watched, so the reaper finds it however
		// soon it ends.
		self.shared.lock().insert(pid, (child, Box::new(then)));
		let added = self.shared.exits.add(pid);
		if matches!(added, Ok(true)) {
			return;
		}
		let Some(entry) = self.shared.lock().remove(&pid) else {
			return;
		};
		match added {
			Ok(_) => finish(entry),
			Err(_) => drop(thread::spawn(move || finish(entry))),
		}
	}
}

#[cfg(unix)]
impl Drop for Reaper {
	fn drop(&mut self) {
		// Children still running are left to the system once we exit. A
		// reaper dropped by one of its own callbacks cannot wait for itself;
		// its thread ends once that callback returns.
		if self.shared.exits.stop().is_ok()
			&& let Some(thread) = self.thread.take()
			&& thread.thread().id() != thread::current().id()
		{
			let _ = thread.join();
		}
	}
}

#[cfg(unix)]
impl Shared {
	fn lock(
		&self,
	) -> std::sync::MutexGuard<'_, std::collections::HashMap<libc::pid_t, (Child, Then)>> {
		self.watched.lock().unwrap_or_else(PoisonError::into_inner)
	}

	/// The reaper's thread: reaps each child as it ends, until stopped.
	fn run(&self) {
		while let Ok(Some(ended)) = self.exits.wait() {
			for pid in ended {
				let entry = self.lock().remove(&pid);
				if let Some(entry) = entry {
					finish(entry);
				}
			}
		}
	}
}

#[cfg(unix)]
/// Reaps `child` once it ends, on the process's one reaper, started on
/// first use; on a thread of its own should the reaper not start.
pub(crate) fn reap_later(child: Child) {
	static REAPER: std::sync::OnceLock<Option<Reaper>> = std::sync::OnceLock::new();
	match REAPER.get_or_init(|| Reaper::new().ok()) {
		Some(reaper) => reaper.watch(child, drop),
		None => drop(thread::spawn(move || finish((child, Box::new(drop))))),
	}
}

#[cfg(unix)]
/// Reaps a child that has ended and says how to its code.
fn finish((mut child, then): (Child, Then)) {
	then(child.wait());
}

#[cfg(windows)]
/// Reaps `child` on a thread of its own, so the UI thread never waits. A
/// thread that cannot start must not strand the child unwaited (its
/// console would never close): reap here instead.
pub(crate) fn reap_later(child: Child) {
	use std::sync::{Arc, Mutex};
	let shared = Arc::new(Mutex::new(Some(child)));
	let worker = Arc::clone(&shared);
	let spawned = thread::Builder::new()
		.name("pty-reaper".into())
		.spawn(move || {
			let mut guard = worker
				.lock()
				.unwrap_or_else(std::sync::PoisonError::into_inner);
			if let Some(mut child) = guard.take() {
				let _ = child.wait();
			}
		});
	if let Err(error) = spawned {
		crate::warnings::warning!("could not start the reaper thread ({error}); reaping here");
		let mut guard = shared
			.lock()
			.unwrap_or_else(std::sync::PoisonError::into_inner);
		if let Some(mut child) = guard.take() {
			let _ = child.wait();
		}
	}
}

#[cfg(all(test, unix))]
#[path = "reap_tests.rs"]
mod tests;

#[cfg(all(test, windows))]
mod windows_tests {
	use super::*;
	use crate::pty::{
		device::{self, WindowSize},
		spawn::{self, Command},
	};
	use std::time::{Duration, Instant};

	/// Waits up to ten seconds for `pid` to stop existing: the process is
	/// gone and every handle to it, ours included, is closed.
	fn gone(pid: u32) -> bool {
		let deadline = Instant::now() + Duration::from_secs(10);
		while Instant::now() < deadline {
			if crate::sys::process::name(pid as i32).is_none() {
				return true;
			}
			thread::sleep(Duration::from_millis(20));
		}
		false
	}

	fn start(script: &str) -> (Child, device::Pair) {
		let pair = device::open(WindowSize::of(80, 24, (0, 0))).unwrap();
		let command = Command::new("cmd.exe").arg("/C").arg(script);
		let child = spawn::spawn(&command, &pair).unwrap();
		(child, pair)
	}

	#[test]
	fn a_child_handed_to_the_reaper_is_waited_for_and_its_handle_closed() {
		let (child, pair) = start("exit 0");
		let pid = child.id();
		reap_later(child);
		// The pair's console keeps a duplicate of the process handle until
		// it is dropped, so drop it before asking whether the process is gone.
		drop(pair);
		assert!(gone(pid), "process {pid} still exists");
	}

	#[test]
	fn a_child_that_ended_before_it_was_handed_over_is_still_waited_for() {
		let (child, pair) = start("exit 3");
		let pid = child.id();
		thread::sleep(Duration::from_millis(300));
		reap_later(child);
		drop(pair);
		assert!(gone(pid), "process {pid} still exists");
	}

	#[test]
	fn reaping_a_running_child_returns_before_it_ends() {
		let (child, pair) = start("ping -n 3 127.0.0.1");
		let pid = child.id();
		let start = Instant::now();
		reap_later(child);
		assert!(
			start.elapsed() < Duration::from_millis(500),
			"the caller waited {:?}",
			start.elapsed()
		);
		assert!(
			crate::sys::process::name(pid as i32).is_some(),
			"the child was waited for on the caller's thread"
		);
		drop(pair);
		assert!(gone(pid), "process {pid} still exists");
	}

	#[test]
	fn many_children_are_each_reaped() {
		let children: Vec<_> = (0..8).map(|_| start("exit 0")).collect();
		let pids: Vec<u32> = children.iter().map(|(child, _)| child.id()).collect();
		for (child, pair) in children {
			reap_later(child);
			drop(pair);
		}
		for pid in pids {
			assert!(gone(pid), "process {pid} still exists");
		}
	}

	#[test]
	fn a_child_with_output_left_unread_is_still_reaped() {
		// The console's output pipe may still hold data when nobody reads
		// it; waiting for the process must not depend on draining it.
		let (child, pair) = start("echo leftover & exit 0");
		let pid = child.id();
		reap_later(child);
		drop(pair);
		assert!(gone(pid), "process {pid} still exists");
	}

	#[test]
	fn reaping_one_child_after_another_leaves_nothing_behind() {
		// Each round checks the process handle closed: a leaked one would
		// keep the process object alive and its id resolvable.
		for round in 0..12 {
			let (child, pair) = start("exit 0");
			let pid = child.id();
			reap_later(child);
			drop(pair);
			assert!(gone(pid), "round {round}: process {pid} still exists");
		}
	}
}
