//! Which process's directory a tab remembers: the job in the foreground
//! when one has the terminal, the shell's own while it is at a prompt.
use super::remembered;
use std::{
	cell::{Cell, RefCell},
	path::PathBuf,
};

fn dir(pid: u32) -> Option<PathBuf> {
	Some(PathBuf::from(format!("/tmp/{pid}")))
}

#[test]
fn at_a_prompt_the_shells_directory_is_remembered() {
	assert_eq!(remembered(42, None, dir), Some(PathBuf::from("/tmp/42")));
	assert_eq!(
		remembered(42, Some(42), dir),
		Some(PathBuf::from("/tmp/42"))
	);
}

#[test]
fn a_jobs_directory_wins_while_it_has_the_terminal() {
	assert_eq!(
		remembered(42, Some(77), dir),
		Some(PathBuf::from("/tmp/77"))
	);
}

#[test]
fn an_unreadable_job_falls_back_to_the_shell() {
	let cwd = |pid| (pid == 42).then(|| PathBuf::from("/shell"));
	assert_eq!(remembered(42, Some(77), cwd), Some(PathBuf::from("/shell")));
}

#[test]
fn an_unreadable_group_falls_back_to_the_shell() {
	let cwd = |pid| (pid == 42).then(|| PathBuf::from("/shell"));
	assert_eq!(remembered(42, Some(0), cwd), Some(PathBuf::from("/shell")));
}

#[test]
fn a_shell_without_a_directory_remembers_nothing() {
	assert_eq!(remembered(42, Some(77), |_| None), None);
	assert_eq!(remembered(42, None, |_| None), None);
}

#[test]
fn a_job_group_that_is_the_shell_is_asked_once() {
	let asked = Cell::new(0);
	let cwd = |_| {
		asked.set(asked.get() + 1);
		Some(PathBuf::from("/x"))
	};
	assert_eq!(remembered(42, Some(42), cwd), Some(PathBuf::from("/x")));
	assert_eq!(asked.get(), 1);
}

#[test]
fn the_job_is_asked_before_the_shell() {
	let asked = RefCell::new(Vec::new());
	let cwd = |pid| {
		asked.borrow_mut().push(pid);
		dir(pid)
	};
	assert_eq!(
		remembered(42, Some(77), cwd),
		Some(PathBuf::from("/tmp/77"))
	);
	assert_eq!(*asked.borrow(), [77]);
}

#[test]
fn the_shell_is_asked_when_no_job_has_the_terminal() {
	let asked = RefCell::new(Vec::new());
	let cwd = |pid| {
		asked.borrow_mut().push(pid);
		dir(pid)
	};
	assert_eq!(remembered(42, None, cwd), Some(PathBuf::from("/tmp/42")));
	assert_eq!(*asked.borrow(), [42]);
}

#[test]
fn a_negative_group_is_no_group() {
	let asked = Cell::new(0);
	let cwd = |pid| {
		asked.set(asked.get() + 1);
		dir(pid)
	};
	assert_eq!(
		remembered(42, Some(-1), cwd),
		Some(PathBuf::from("/tmp/42"))
	);
	assert_eq!(asked.get(), 1, "only the shell is asked");
}

#[test]
fn the_largest_positive_group_is_asked_as_a_u32() {
	let asked = RefCell::new(Vec::new());
	let cwd = |pid| {
		asked.borrow_mut().push(pid);
		(dir(pid))
	};
	assert_eq!(
		remembered(42, Some(i32::MAX), cwd),
		Some(PathBuf::from(format!("/tmp/{}", i32::MAX)))
	);
	assert_eq!(*asked.borrow(), [i32::MAX as u32]);
}

#[test]
fn the_shell_is_asked_once_at_a_prompt() {
	let asked = Cell::new(0);
	let cwd = |pid| {
		asked.set(asked.get() + 1);
		dir(pid)
	};
	assert_eq!(remembered(42, None, cwd), Some(PathBuf::from("/tmp/42")));
	assert_eq!(asked.get(), 1);
}

#[test]
fn an_unreadable_prompt_remembers_nothing() {
	let cwd = |pid| (pid != 42).then(|| PathBuf::from("/elsewhere"));
	assert_eq!(remembered(42, Some(42), cwd), None);
}

#[test]
fn every_readable_source_is_taken_in_order() {
	// The job's directory, else the shell's, else nothing, for each shape
	// of group the terminal can report.
	let cases: &[(Option<i32>, &[u32], Option<&str>)] = &[
		(None, &[42], Some("/shell")),
		(Some(42), &[42], Some("/shell")),
		(Some(77), &[77], Some("/job")),
		(Some(77), &[77, 42], Some("/job")),
		(Some(77), &[42], Some("/shell")),
		(Some(-1), &[42], Some("/shell")),
		(Some(0), &[42], Some("/shell")),
		(None, &[], None),
		(Some(42), &[], None),
	];
	for &(job, readable, expected) in cases {
		let cwd = |pid: u32| {
			readable
				.contains(&pid)
				.then(|| PathBuf::from(if pid == 42 { "/shell" } else { "/job" }))
		};
		assert_eq!(
			remembered(42, job, cwd),
			expected.map(PathBuf::from),
			"job {job:?}, readable {readable:?}"
		);
	}
}

#[test]
fn a_shell_with_the_largest_pid_is_remembered() {
	assert_eq!(
		remembered(u32::MAX, None, dir),
		Some(PathBuf::from(format!("/tmp/{}", u32::MAX)))
	);
}
