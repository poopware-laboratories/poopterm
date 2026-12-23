//! ConPTY on Windows: a program runs on the pseudoconsole, its output
//! arrives, it exits with the status it chose, and its size is set.
use super::*;
use crate::sys::spawn::{Command, Exit, spawn};

#[test]
fn a_program_runs_on_the_pseudoconsole_and_its_output_arrives() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/C").arg("echo conpty-ok");
	let mut child = spawn(&command, &pair).unwrap();
	// The reader drains while the program runs and to end of file after it
	// ends: waiting for the program must not cost the output it wrote last.
	let reader = pair.reader().unwrap();
	let reading = std::thread::spawn(move || {
		let mut output = String::new();
		let mut reader = reader;
		reader.read_to_string(&mut output).unwrap();
		output
	});
	assert_eq!(child.wait().unwrap(), Exit::Code(0));
	let output = reading.join().unwrap();
	assert!(output.contains("conpty-ok"), "{output:?}");
}

#[test]
fn the_programs_exit_status_comes_back() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/C").arg("exit 3");
	let mut child = spawn(&command, &pair).unwrap();
	assert_eq!(child.wait().unwrap(), Exit::Code(3));
}

#[test]
fn resizing_a_pseudoconsole_is_taken() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	set_size(&pair.master, WindowSize::of(132, 43, (9, 18))).unwrap();
	// ConPTY has no foreground process group to ask.
	assert_eq!(
		foreground(&pair.master).unwrap_err().kind(),
		io::ErrorKind::NotFound
	);
}

#[test]
fn pipe_ends_are_not_inherited_by_other_children() {
	let (read, write) = pipe().unwrap();
	for handle in [read.as_raw_handle(), write.as_raw_handle()] {
		let mut flags = 0u32;
		// SAFETY: asks the flags of a handle this test owns.
		assert_eq!(unsafe { GetHandleInformation(handle, &mut flags) }, 1);
		assert_eq!(flags & INHERIT, 0, "pipe end must not be inheritable");
	}
}

#[test]
fn window_sizes_saturate_to_what_a_coord_carries() {
	assert_eq!(
		WindowSize::of(1000, 1000, (70, 70)),
		WindowSize {
			cols: 1000,
			rows: 1000,
			pixel_width: u16::MAX,
			pixel_height: u16::MAX,
		}
	);
}

#[test]
fn descendants_follow_the_tree_through_generations() {
	let tree = [(10, 1), (11, 1), (12, 10), (13, 12), (14, 99)];
	let mut found = descendants(&tree, 1);
	found.sort_unstable();
	assert_eq!(found, [10, 11, 12, 13]);
	assert!(descendants(&tree, 14).is_empty());
	assert!(descendants(&[], 1).is_empty());
}

#[test]
fn a_parent_cycle_is_visited_once() {
	// A reused process id can leave a child pointing at its own descendant.
	let mut found = descendants(&[(2, 1), (1, 2)], 1);
	found.sort_unstable();
	assert_eq!(found, [2]);
}

#[test]
fn the_newest_descendant_wins_and_ties_keep_the_first() {
	let times = |pid: u32| match pid {
		5 => Some(10),
		6 => Some(20),
		7 => Some(20),
		_ => None,
	};
	assert_eq!(newest(&[5, 6, 7], times), Some(6));
	assert_eq!(newest(&[5], times), Some(5));
	// A process that ended between the snapshot and the query is skipped.
	assert_eq!(newest(&[8, 5], times), Some(5));
	assert_eq!(newest(&[], times), None);
}

#[test]
fn the_process_table_sees_this_process() {
	let table = process_table().unwrap();
	let me = table
		.iter()
		.find(|(pid, _)| *pid == std::process::id())
		.expect("this process is listed");
	assert!(creation_time(me.0).is_some(), "a live process has a time");
	assert!(
		table.iter().any(|(pid, _)| *pid == me.1),
		"its parent is listed"
	);
}

/// Waits up to two seconds for `master`'s foreground to be other than
/// `shell`, returning the last answer either way.
fn foreground_other_than(master: &Master, shell: i32) -> i32 {
	let mut found = shell;
	for _ in 0..100 {
		if found != shell {
			break;
		}
		std::thread::sleep(std::time::Duration::from_millis(20));
		found = foreground(master).unwrap();
	}
	found
}

#[test]
fn an_idle_shell_is_its_own_foreground() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let child = spawn(&Command::new("cmd.exe"), &pair).unwrap();
	let shell = foreground(&pair.master).unwrap();
	assert!(shell > 0);
	assert_eq!(foreground(&pair.master).unwrap(), shell);
	child.hang_up().unwrap();
}

#[test]
fn a_program_running_in_the_shell_becomes_the_foreground() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/C")
		.arg("ping")
		.arg("-n")
		.arg("10")
		.arg("127.0.0.1");
	let child = spawn(&command, &pair).unwrap();
	let shell = foreground(&pair.master).unwrap();
	let running = foreground_other_than(&pair.master, shell);
	assert_ne!(running, shell, "ping should descend from the shell");
	child.hang_up().unwrap();
}
