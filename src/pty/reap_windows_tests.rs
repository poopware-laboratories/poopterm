//! The Windows reaper: a child handed over is waited for on its own thread,
//! its process handle closed, whether it was running, already ended, or left
//! output unread.
use super::*;
use crate::pty::{
	device::{self, WindowSize},
	spawn::{self, Command},
};
use std::{
	io::Read,
	time::{Duration, Instant},
};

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

#[test]
fn a_reaped_child_lets_its_reader_finish() {
	// The reaper's wait is what marks the console's child as ended, so the
	// reader drains the last output and sees end of file on its own.
	let (child, mut pair) = start("echo reaped-ok & exit 0");
	let mut reader = pair.reader().unwrap();
	reap_later(child);
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	assert!(output.contains("reaped-ok"), "{output:?}");
}

#[test]
fn a_hung_up_child_is_reaped() {
	let (child, pair) = start("ping -n 30 127.0.0.1");
	let pid = child.id();
	child.hang_up().unwrap();
	reap_later(child);
	drop(pair);
	assert!(gone(pid), "process {pid} still exists");
}
