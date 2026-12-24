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
fn window_sizes_hold_exact_cells_and_pixels_until_they_overflow() {
	assert_eq!(
		WindowSize::of(80, 24, (9, 18)),
		WindowSize {
			cols: 80,
			rows: 24,
			pixel_width: 720,
			pixel_height: 432,
		}
	);
	assert_eq!(WindowSize::of(0, 0, (9, 18)), WindowSize::default());
	// The cell count saturates on its own, without wrapping the pixels.
	let huge = WindowSize::of(usize::MAX, 1, (2, 0));
	assert_eq!(huge.cols, u16::MAX);
	assert_eq!(huge.pixel_width, u16::MAX);
	assert_eq!(huge.pixel_height, 0);
}

#[test]
fn coords_carry_cells_and_saturate_to_a_short() {
	let exact = coord(WindowSize::of(80, 24, (9, 18)));
	assert_eq!((exact.x, exact.y), (80, 24));
	let saturated = coord(WindowSize {
		cols: 1000,
		rows: 40_000,
		pixel_width: 0,
		pixel_height: 0,
	});
	assert_eq!((saturated.x, saturated.y), (1000, i16::MAX));
}

#[test]
fn a_pair_hands_out_its_reader_and_writer_once() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	assert!(pair.reader().is_ok());
	assert!(pair.writer().is_ok());
	match pair.reader() {
		Ok(_) => panic!("a pair has only one output end"),
		Err(error) => assert_eq!(error.kind(), io::ErrorKind::BrokenPipe),
	}
	match pair.writer() {
		Ok(_) => panic!("a pair has only one input end"),
		Err(error) => assert_eq!(error.kind(), io::ErrorKind::BrokenPipe),
	}
}

#[test]
fn closing_a_console_twice_is_harmless() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let console = pair.master.console();
	assert_eq!(console.handle(), pair.master.handle());
	console.close();
	console.close();
	// Dropping the pair closes it once more; the guard makes that a no-op.
	drop(console);
	drop(pair);
}

#[test]
fn closing_the_console_lets_the_reader_reach_the_end() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut reader = pair.reader().unwrap();
	pair.master.console().close();
	let mut buffer = [0u8; 16];
	assert_eq!(reader.read(&mut buffer).unwrap(), 0);
}

#[test]
fn a_marked_end_drains_an_empty_reader_after_the_polls() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut reader = pair.reader().unwrap();
	pair.master.console().mark_exited();
	let started = std::time::Instant::now();
	let mut buffer = [0u8; 8];
	assert_eq!(reader.read(&mut buffer).unwrap(), 0);
	// The reader waits out the polls before believing an empty pipe drained
	// (half of them at least, with timer granularity).
	assert!(started.elapsed() >= DRAIN_PAUSE * 5);
}

#[test]
fn the_reader_drains_a_fast_programs_last_output_without_waiting_first() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/C")
		.arg("for /L %i in (1,1,2000) do @echo line-%i");
	let mut child = spawn(&command, &pair).unwrap();
	let mut reader = pair.reader().unwrap();
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	assert!(output.contains("line-1\r\n"), "first line missing");
	assert!(output.contains("line-2000"), "last line lost: {output:?}");
	assert_eq!(child.wait().unwrap(), Exit::Code(0));
}

#[test]
fn input_written_to_the_pair_reaches_the_program() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("$line = [Console]::In.ReadLine(); Write-Output ('got-' + $line)");
	let mut child = spawn(&command, &pair).unwrap();
	let mut writer = pair.writer().unwrap();
	writer.write_all(b"input-ok\r\n").unwrap();
	let mut reader = pair.reader().unwrap();
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	// The writer stays open until the program ends: closing the console's
	// input early makes it see end of input before it reads the line.
	drop(writer);
	assert!(output.contains("got-input-ok"), "{output:?}");
	child.wait().unwrap();
}

#[test]
fn hanging_up_ends_a_long_running_child() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/C")
		.arg("ping")
		.arg("-n")
		.arg("30")
		.arg("127.0.0.1");
	let mut child = spawn(&command, &pair).unwrap();
	let console = pair.master.console();
	assert!(!console.child_ended(), "the child is still running");
	let started = std::time::Instant::now();
	child.hang_up().unwrap();
	assert_eq!(child.wait().unwrap(), Exit::Code(1));
	assert!(started.elapsed() < std::time::Duration::from_secs(5));
	assert!(console.child_ended(), "the ended child is seen as ended");
}

#[test]
fn a_started_child_is_registered_with_the_console() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let console = pair.master.console();
	assert_eq!(console.process_id(), None);
	let mut child = spawn(&Command::new("cmd.exe"), &pair).unwrap();
	assert_eq!(console.process_id(), Some(child.id()));
	assert!(!console.child_ended());
	child.hang_up().unwrap();
	child.wait().unwrap();
	assert!(console.child_ended());
}

#[test]
fn descendants_follow_the_tree_through_generations() {
	let tree = [(10, 1), (11, 1), (12, 10), (13, 12), (14, 99)];
	let born = |pid: u32| Some(u64::from(pid));
	let mut found = descendants(&tree, 1, born);
	found.sort_unstable();
	assert_eq!(found, [10, 11, 12, 13]);
	assert!(descendants(&tree, 14, born).is_empty());
	assert!(descendants(&[], 1, born).is_empty());
}

#[test]
fn an_older_process_is_no_child_of_a_shell_that_got_its_parents_id() {
	// 20 and 21 outlived a parent whose id the new shell, 1, was given.
	// 22 was started since, but by 20 and not by the shell.
	let tree = [(20, 1), (21, 1), (22, 20), (30, 1), (31, 30)];
	let born = |pid: u32| match pid {
		1 => Some(100),
		20 => Some(40),
		21 => Some(99),
		22 => Some(300),
		30 => Some(100),
		_ => Some(200),
	};
	let mut found = descendants(&tree, 1, born);
	found.sort_unstable();
	// 30 started within the same tick as the shell, which is allowed.
	assert_eq!(found, [30, 31]);
	assert_eq!(newest(&found, born), Some(31));
	// An idle shell with only leftovers has nothing running in it.
	assert!(descendants(&tree[..3], 1, born).is_empty());
}

#[test]
fn a_reused_id_further_down_the_tree_is_noticed_too() {
	// 10 runs in the shell; 11 is older than 10, so not started by it.
	let born = |pid: u32| match pid {
		1 => Some(100),
		10 => Some(200),
		11 => Some(150),
		_ => None,
	};
	assert_eq!(descendants(&[(10, 1), (11, 10)], 1, born), [10]);
}

#[test]
fn processes_without_a_known_time_are_still_followed() {
	// 10 cannot be asked, but what it started can; 12 is older than the
	// shell, so it is a leftover all the same.
	let born = |pid: u32| match pid {
		1 => Some(100),
		11 => Some(200),
		12 => Some(50),
		_ => None,
	};
	let mut found = descendants(&[(10, 1), (11, 10), (12, 10)], 1, born);
	found.sort_unstable();
	assert_eq!(found, [10, 11]);
	// Without the shell's own time, every child counts, as before.
	assert_eq!(
		descendants(&[(12, 1)], 1, |pid| (pid == 12).then_some(50)),
		[12]
	);
}

#[test]
fn a_parent_cycle_is_visited_once() {
	// A reused process id can leave a child pointing at its own descendant.
	let mut found = descendants(&[(2, 1), (1, 2)], 1, |_| Some(1));
	found.sort_unstable();
	assert_eq!(found, [2]);
	// The root itself is never reported, even when it claims itself as parent.
	assert!(descendants(&[(7, 7)], 7, |_| Some(1)).is_empty());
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
	assert_eq!(shell, child.id() as i32);
	assert_eq!(foreground(&pair.master).unwrap(), shell);
	child.hang_up().unwrap();
}

/// Runs `command` on `pair` to the end, returning its exit and everything it
/// wrote. The reader is taken before reading, so backpressure reaches the
/// program as it would through the app's queue.
fn run(pair: &mut Pair, command: &Command) -> (Exit, String) {
	let mut child = spawn(command, pair).unwrap();
	let mut reader = pair.reader().unwrap();
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	(child.wait().unwrap(), output)
}

#[test]
fn the_child_sees_the_size_the_console_was_resized_to() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	set_size(&pair.master, WindowSize::of(132, 43, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("'W=' + [Console]::WindowWidth; 'H=' + [Console]::WindowHeight");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("W=132"), "{output:?}");
	assert!(output.contains("H=43"), "{output:?}");
}

#[test]
fn a_resize_while_the_program_runs_reaches_it() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg(concat!(
			"'W=' + [Console]::WindowWidth; ",
			"Start-Sleep -Milliseconds 1500; ",
			"'W2=' + [Console]::WindowWidth"
		));
	let mut child = spawn(&command, &pair).unwrap();
	let mut reader = pair.reader().unwrap();
	let mut buffer = [0u8; 4096];
	let mut seen = Vec::new();
	while !String::from_utf8_lossy(&seen).contains("W=80") {
		let read = reader.read(&mut buffer).unwrap();
		assert!(read > 0, "the program ended before it printed its size");
		seen.extend_from_slice(&buffer[..read]);
	}
	set_size(&pair.master, WindowSize::of(132, 43, (0, 0))).unwrap();
	let mut rest = String::new();
	reader.read_to_string(&mut rest).unwrap();
	child.wait().unwrap();
	assert!(rest.contains("W2=132"), "{rest:?}");
}

#[test]
fn the_child_has_console_modes_to_read_and_set() {
	// A real console for the child means the standard handles answer
	// GetConsoleMode: input with the console's own flags, output with the
	// processed-output bit that lets programs write VT text.
	let script = concat!(
		"$src = @'\n",
		"using System;\n",
		"using System.Runtime.InteropServices;\n",
		"public static class PooptermConsole {\n",
		"  [DllImport(\"kernel32.dll\")] static extern IntPtr GetStdHandle(int n);\n",
		"  [DllImport(\"kernel32.dll\")] static extern bool GetConsoleMode(IntPtr h, out uint m);\n",
		"  public static string Out() { uint m; bool ok = GetConsoleMode(GetStdHandle(-11), out m); return ok + \":\" + m; }\n",
		"  public static string In() { uint m; bool ok = GetConsoleMode(GetStdHandle(-10), out m); return ok + \":\" + m; }\n",
		"}\n",
		"'@\n",
		"Add-Type -TypeDefinition $src\n",
		"'OUT=' + [PooptermConsole]::Out(); 'IN=' + [PooptermConsole]::In()\n",
	);
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg(script);
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("OUT=True:"), "{output:?}");
	assert!(output.contains("IN=True:"), "{output:?}");
	let processed = |prefix: &str| -> u32 {
		let at = output.find(prefix).unwrap() + prefix.len();
		let digits: String = output[at..]
			.chars()
			.take_while(char::is_ascii_digit)
			.collect();
		digits
			.parse()
			.unwrap_or_else(|_| panic!("no mode after {prefix:?}: {:?}", &output[at..]))
	};
	assert_eq!(processed("OUT=True:") & 1, 1, "processed output is on");
	assert_eq!(processed("IN=True:") & 1, 1, "processed input is on");
}

#[test]
fn a_program_that_does_not_exist_fails_to_start() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("poopterm-no-such-program.exe");
	let error = match spawn(&command, &pair) {
		Ok(_) => panic!("started a program that does not exist"),
		Err(error) => error,
	};
	assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

#[test]
fn a_working_directory_that_does_not_exist_fails_to_start() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let missing = std::env::temp_dir().join("poopterm-conpty-no-such-directory");
	let command = Command::new("cmd.exe").cwd(missing);
	let error = match spawn(&command, &pair) {
		Ok(_) => panic!("started in a directory that does not exist"),
		Err(error) => error,
	};
	assert_eq!(error.kind(), io::ErrorKind::NotADirectory, "{error:?}");
}

#[test]
fn a_program_path_with_spaces_is_quoted_on_the_command_line() {
	use crate::scratch_tests::Scratch;
	let dir = Scratch::new("conpty", "spaced path");
	let spaced = dir.join("cmd copy.exe");
	std::fs::copy(r"C:\Windows\System32\cmd.exe", &spaced).unwrap();
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new(&spaced).arg("/c").arg("echo spaced-ok");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("spaced-ok"), "{output:?}");
}

#[test]
fn a_flood_through_the_console_arrives_complete() {
	use crate::scratch_tests::Scratch;
	let dir = Scratch::new("conpty", "flood");
	let path = dir.join("lines.txt");
	let mut text = String::new();
	for line in 1..=20_000 {
		text.push_str(&format!("line-{line}\r\n"));
	}
	std::fs::write(&path, text).unwrap();
	let mut pair = open(WindowSize::of(120, 40, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("type")
		.arg(&path);
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert_eq!(output.matches("line-").count(), 20_000, "output lost lines");
	assert!(output.contains("line-1\r\n"), "first line missing");
	assert!(output.contains("line-20000"), "last line lost");
}

#[test]
fn an_unregistered_console_has_no_child_yet() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let console = pair.master.console();
	assert_eq!(console.process_id(), None);
	assert!(!console.child_ended());
}

#[test]
fn the_program_runs_in_the_given_directory() {
	use crate::scratch_tests::Scratch;
	let dir = Scratch::new("conpty", "cwd");
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("cd")
		.cwd(&dir);
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(
		output.contains(dir.to_str().unwrap()),
		"{output:?} does not name {:?}",
		&*dir
	);
}

#[test]
fn waiting_twice_reports_the_same_exit() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/C").arg("exit 7");
	let mut child = spawn(&command, &pair).unwrap();
	assert_eq!(child.wait().unwrap(), Exit::Code(7));
	assert_eq!(child.wait().unwrap(), Exit::Code(7));
}

#[test]
fn a_program_ended_before_its_reader_is_taken_still_delivers_its_output() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo late-reader");
	let mut child = spawn(&command, &pair).unwrap();
	// The child is waited for before anyone reads: its output sits in the
	// pipe, and the reader still drains it instead of seeing an empty end.
	assert_eq!(child.wait().unwrap(), Exit::Code(0));
	let mut reader = pair.reader().unwrap();
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	assert!(output.contains("late-reader"), "{output:?}");
}

#[test]
fn hanging_up_lets_the_reader_finish() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/C")
		.arg("ping")
		.arg("-n")
		.arg("30")
		.arg("127.0.0.1");
	let mut child = spawn(&command, &pair).unwrap();
	let mut reader = pair.reader().unwrap();
	child.hang_up().unwrap();
	// The console is closed under the reader: it reports end of file
	// instead of waiting forever for a program that is gone.
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	child.wait().unwrap();
}

#[test]
fn the_console_notices_the_child_ending_without_a_wait() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/C").arg("exit 0");
	let mut child = spawn(&command, &pair).unwrap();
	let console = pair.master.console();
	let started = std::time::Instant::now();
	while !console.child_ended() {
		assert!(
			started.elapsed() < std::time::Duration::from_secs(30),
			"the child never ended"
		);
		std::thread::sleep(std::time::Duration::from_millis(5));
	}
	// Waiting afterwards still reports the exit the child chose.
	assert_eq!(child.wait().unwrap(), Exit::Code(0));
}

#[test]
fn both_output_streams_share_the_console_pipe() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo to-stdout & echo to-stderr 1>&2");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("to-stdout"), "{output:?}");
	assert!(output.contains("to-stderr"), "{output:?}");
}

#[test]
fn non_ascii_output_arrives_whole() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("'unicode: h\u{e9}llo \u{2713} \u{1F4A9}'");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("unicode: héllo ✓ 💩"), "{output:?}");
}

#[test]
fn two_consoles_keep_their_outputs_apart() {
	let mut first = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut second = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut one = spawn(
		&Command::new("cmd.exe").arg("/C").arg("echo console-one"),
		&first,
	)
	.unwrap();
	let mut two = spawn(
		&Command::new("cmd.exe").arg("/C").arg("echo console-two"),
		&second,
	)
	.unwrap();
	let mut one_out = String::new();
	let mut two_out = String::new();
	first
		.reader()
		.unwrap()
		.read_to_string(&mut one_out)
		.unwrap();
	second
		.reader()
		.unwrap()
		.read_to_string(&mut two_out)
		.unwrap();
	one.wait().unwrap();
	two.wait().unwrap();
	assert!(
		one_out.contains("console-one") && !one_out.contains("console-two"),
		"{one_out:?}"
	);
	assert!(
		two_out.contains("console-two") && !two_out.contains("console-one"),
		"{two_out:?}"
	);
}

#[test]
fn an_interactive_shell_answers_each_command_as_it_is_typed() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut child = spawn(&Command::new("cmd.exe"), &pair).unwrap();
	let mut writer = pair.writer().unwrap();
	let mut reader = pair.reader().unwrap();
	let mut seen = String::new();
	read_until(&mut reader, &mut seen, ">");
	// The answers differ from the typed lines, so an echoed prompt alone
	// does not satisfy them: each command must really have run.
	writer.write_all(b"set /a 6*7\r\n").unwrap();
	read_until(&mut reader, &mut seen, "42");
	writer.write_all(b"set /a 7*7\r\n").unwrap();
	read_until(&mut reader, &mut seen, "49");
	writer.write_all(b"exit\r\n").unwrap();
	child.wait().unwrap();
}

/// Reads `reader` into `seen` until it contains `needle`.
fn read_until(reader: &mut dyn Read, seen: &mut String, needle: &str) {
	let mut buffer = [0u8; 1024];
	while !seen.contains(needle) {
		let read = reader.read(&mut buffer).unwrap();
		assert!(read > 0, "the program ended before printing {needle:?}");
		seen.push_str(&String::from_utf8_lossy(&buffer[..read]));
	}
}

#[test]
fn control_c_is_delivered_as_a_key_when_the_program_asks_for_it() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg(concat!(
			"[Console]::TreatControlCAsInput = $true; 'ready'; ",
			"$a = [Console]::ReadKey($true); $b = [Console]::ReadKey($true); ",
			"'keys=' + [int][char]$a.KeyChar + ',' + [int][char]$b.KeyChar"
		));
	let mut child = spawn(&command, &pair).unwrap();
	let mut writer = pair.writer().unwrap();
	let mut reader = pair.reader().unwrap();
	let mut seen = String::new();
	// The flag must be set before the control byte arrives.
	read_until(&mut reader, &mut seen, "ready");
	writer.write_all(b"x\x03").unwrap();
	let mut rest = String::new();
	reader.read_to_string(&mut rest).unwrap();
	seen.push_str(&rest);
	drop(writer);
	child.wait().unwrap();
	// Ctrl-C reaches a program that takes it as input as the byte it is,
	// not as a console control event.
	assert!(seen.contains("keys=120,3"), "{seen:?}");
}

#[test]
fn an_empty_console_pipe_has_nothing_available_and_a_closed_one_is_gone() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let output = pair.master.output.take().unwrap();
	let console = pair.master.console();
	let reader = DrainReader {
		inner: File::from(output),
		console: console.clone(),
	};
	assert_eq!(reader.available(), Some(0));
	console.close();
	// ClosePseudoConsole releases the other end asynchronously: the pipe
	// stays peekable for a moment, then it is gone.
	let started = std::time::Instant::now();
	while reader.available() == Some(0) {
		assert!(
			started.elapsed() < std::time::Duration::from_secs(10),
			"the closed pipe stayed open"
		);
		std::thread::sleep(std::time::Duration::from_millis(10));
	}
	assert_eq!(reader.available(), None);
}

#[test]
fn a_tiny_window_size_is_taken() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	set_size(&pair.master, WindowSize::of(4, 2, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("'W=' + [Console]::WindowWidth; 'H=' + [Console]::WindowHeight");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("W=4"), "{output:?}");
	assert!(output.contains("H=2"), "{output:?}");
}

#[test]
fn a_command_environment_reaches_the_program_case_insensitively() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo VALUE=%PoopTerm_Test_Var% & echo HOME=%USERPROFILE%")
		.env("PoopTerm_Test_Var", "from-the-command");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	// cmd looks variables up ignoring case, so the mixed-case spelling of
	// the override and of the inherited variable both resolve.
	assert!(output.contains("VALUE=from-the-command"), "{output:?}");
	let profile = std::env::var("USERPROFILE").unwrap();
	assert!(output.contains(&format!("HOME={profile}")), "{output:?}");
}

#[test]
fn a_command_without_a_directory_runs_where_this_process_does() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/d").arg("/c").arg("cd");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	let here = std::env::current_dir().unwrap();
	assert!(
		output
			.to_lowercase()
			.contains(&here.to_string_lossy().to_lowercase()),
		"{output:?} does not name {here:?}"
	);
}

#[test]
fn a_floods_lines_stay_in_order() {
	let lines: Vec<String> = (1..=500).map(|line| format!("line-{line}")).collect();
	let script = format!("for /L %i in (1,1,{}) do @echo line-%i", lines.len());
	let mut pair = open(WindowSize::of(120, 40, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/d").arg("/c").arg(script);
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	let mut at = 0;
	for line in &lines {
		let next = output[at..]
			.find(line.as_str())
			.unwrap_or_else(|| panic!("{line} missing or out of order: {output:?}"));
		at += next + line.len();
	}
}

#[test]
fn a_slow_reader_still_gets_every_line() {
	let mut pair = open(WindowSize::of(120, 40, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("for /L %i in (1,1,300) do @echo slow-%i");
	let mut child = spawn(&command, &pair).unwrap();
	let mut reader = pair.reader().unwrap();
	let mut seen = Vec::new();
	let mut buffer = [0u8; 128];
	loop {
		let read = reader.read(&mut buffer).unwrap();
		if read == 0 {
			break;
		}
		seen.extend_from_slice(&buffer[..read]);
		// A slow terminal: the console's buffer fills and the program waits.
		std::thread::sleep(std::time::Duration::from_millis(1));
	}
	let output = String::from_utf8_lossy(&seen);
	assert_eq!(output.matches("slow-").count(), 300, "output lost lines");
	child.wait().unwrap();
}

#[test]
fn a_zero_size_is_refused() {
	let error = match open(WindowSize::of(0, 0, (0, 0))) {
		Ok(_) => panic!("opened a console with no cells"),
		Err(error) => error,
	};
	assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error:?}");
}

#[test]
fn an_hresult_error_names_the_win32_code_it_wraps() {
	let error = console_error(0x8007_0057u32 as i32);
	assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error:?}");
	let error = console_error(0x8000_4005u32 as i32);
	assert_eq!(error.kind(), io::ErrorKind::Other);
	assert!(error.to_string().contains("0x80004005"), "{error}");
}

#[test]
fn a_working_directory_with_a_nul_fails_to_start() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").cwd("bad\0dir");
	let error = match spawn(&command, &pair) {
		Ok(_) => panic!("started in a directory that cannot be named"),
		Err(error) => error,
	};
	assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error:?}");
}

#[test]
fn a_zero_length_read_returns_at_once() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut reader = pair.reader().unwrap();
	// An idle console has no data and no child that could end it: a
	// zero-length read that polls for data would wait forever.
	let (send, received) = std::sync::mpsc::channel();
	let reading = std::thread::spawn(move || {
		let _ = send.send(reader.read(&mut []).unwrap());
	});
	// The Read contract: a zero-length buffer returns 0 without waiting.
	assert_eq!(
		received.recv_timeout(std::time::Duration::from_secs(2)),
		Ok(0),
		"a zero-length read waited for data"
	);
	reading.join().unwrap();
}

#[test]
fn a_small_buffer_reads_the_console_in_pieces() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo pieces-are-whole");
	let mut child = spawn(&command, &pair).unwrap();
	let mut reader = pair.reader().unwrap();
	let mut all = Vec::new();
	let mut buffer = [0u8; 7];
	loop {
		let read = reader.read(&mut buffer).unwrap();
		if read == 0 {
			break;
		}
		assert!(read <= buffer.len(), "read {read} into {}", buffer.len());
		all.extend_from_slice(&buffer[..read]);
	}
	assert!(
		String::from_utf8_lossy(&all).contains("pieces-are-whole"),
		"{:?}",
		String::from_utf8_lossy(&all)
	);
	child.wait().unwrap();
}

#[test]
fn a_reader_taken_before_the_spawn_delivers_the_output() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut reader = pair.reader().unwrap();
	let command = Command::new("cmd.exe").arg("/C").arg("echo early-reader");
	let mut child = spawn(&command, &pair).unwrap();
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	assert!(output.contains("early-reader"), "{output:?}");
	child.wait().unwrap();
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

#[test]
fn the_shell_is_the_foreground_again_after_the_program_ends() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let child = spawn(&Command::new("cmd.exe"), &pair).unwrap();
	let shell = foreground(&pair.master).unwrap();
	let mut writer = pair.writer().unwrap();
	writer.write_all(b"ping -n 2 127.0.0.1\r\n").unwrap();
	let running = foreground_other_than(&pair.master, shell);
	assert_ne!(running, shell, "ping should be the foreground");
	let mut found = running;
	for _ in 0..200 {
		if found == shell {
			break;
		}
		std::thread::sleep(std::time::Duration::from_millis(20));
		found = foreground(&pair.master).unwrap();
	}
	assert_eq!(found, shell, "the shell takes the foreground back");
	child.hang_up().unwrap();
}

#[test]
fn reading_after_the_end_returns_zero_again_and_again() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut reader = pair.reader().unwrap();
	pair.master.console().close();
	// End of file is not one-shot: every later read still reports it at
	// once, instead of waiting for data that can never arrive.
	let mut buffer = [0u8; 16];
	for round in 0..3 {
		assert_eq!(
			reader.read(&mut buffer).unwrap(),
			0,
			"read {round} after the end"
		);
	}
}

#[test]
fn a_marked_end_still_lets_buffered_output_out_first() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("echo buffered-before-end");
	let mut child = spawn(&command, &pair).unwrap();
	child.wait().unwrap();
	let output_end = pair.master.output.take().unwrap();
	let console = pair.master.console();
	let mut reader = DrainReader {
		inner: File::from(output_end),
		console: console.clone(),
	};
	// The end is already known (the program is gone), but the pipe still
	// holds what it wrote: the reader hands that out before the end.
	console.mark_exited();
	assert!(matches!(reader.available(), Some(ready) if ready > 0));
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	assert!(output.contains("buffered-before-end"), "{output:?}");
	// The peek agrees with the drained pipe, and the next read ends.
	assert_eq!(reader.available(), Some(0));
	let mut buffer = [0u8; 8];
	assert_eq!(reader.read(&mut buffer).unwrap(), 0);
}

#[test]
fn a_resize_after_the_program_ended_is_still_taken() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut child = spawn(&Command::new("cmd.exe").arg("/C").arg("exit 0"), &pair).unwrap();
	child.wait().unwrap();
	// The console outlives the program while the reader drains it: a
	// resize on the still-open console is accepted, not refused.
	set_size(&pair.master, WindowSize::of(90, 30, (0, 0))).unwrap();
}

#[test]
fn a_size_beyond_a_coord_is_saturated_by_the_console() {
	// 40,000 cells do not fit a COORD's SHORT: the console is made at the
	// largest size it can carry, and the program reads that back.
	let mut pair = open(WindowSize::of(40_000, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("'W=' + [Console]::WindowWidth; 'H=' + [Console]::WindowHeight");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert!(output.contains("W=32767"), "{output:?}");
	assert!(output.contains("H=24"), "{output:?}");
}

#[test]
fn two_pairs_keep_their_own_sizes() {
	let mut first = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut second = open(WindowSize::of(132, 43, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("'W=' + [Console]::WindowWidth; 'H=' + [Console]::WindowHeight");
	let (first_exit, first_output) = run(&mut first, &command);
	let (second_exit, second_output) = run(&mut second, &command);
	assert_eq!(first_exit, Exit::Code(0));
	assert!(first_output.contains("W=80"), "{first_output:?}");
	assert!(first_output.contains("H=24"), "{first_output:?}");
	assert_eq!(second_exit, Exit::Code(0));
	assert!(second_output.contains("W=132"), "{second_output:?}");
	assert!(second_output.contains("H=43"), "{second_output:?}");
}

#[test]
fn input_written_in_small_pieces_arrives_in_order() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("powershell.exe")
		.arg("-NoProfile")
		.arg("-NonInteractive")
		.arg("-Command")
		.arg("$line = [Console]::In.ReadLine(); Write-Output ('got-' + $line)");
	let mut child = spawn(&command, &pair).unwrap();
	let mut writer = pair.writer().unwrap();
	// One byte per write: the pipe must join them back into the line.
	for byte in b"piece-by-piece" {
		writer.write_all(&[*byte]).unwrap();
	}
	writer.write_all(b"\r\n").unwrap();
	let mut reader = pair.reader().unwrap();
	let mut output = String::new();
	reader.read_to_string(&mut output).unwrap();
	drop(writer);
	child.wait().unwrap();
	assert!(output.contains("got-piece-by-piece"), "{output:?}");
}

#[test]
fn a_flood_on_stderr_alone_arrives_complete() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe")
		.arg("/d")
		.arg("/c")
		.arg("for /L %i in (1,1,300) do @echo err-%i 1>&2");
	let (exit, output) = run(&mut pair, &command);
	assert_eq!(exit, Exit::Code(0));
	assert_eq!(output.matches("err-").count(), 300, "stderr lost lines");
	assert!(output.contains("err-300"), "{output:?}");
}

#[test]
fn the_foreground_is_the_exited_shell_while_its_handle_is_held() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut child = spawn(&Command::new("cmd.exe").arg("/C").arg("exit 0"), &pair).unwrap();
	let shell = child.id() as i32;
	child.wait().unwrap();
	// The console keeps a duplicate of the child's handle, so the exited
	// shell is still answerable as the foreground.
	assert_eq!(foreground(&pair.master).unwrap(), shell);
}

#[test]
fn registering_another_handle_replaces_the_child() {
	let pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let console = pair.master.console();
	let child = spawn(&Command::new("cmd.exe"), &pair).unwrap();
	assert_eq!(console.process_id(), Some(child.id()));
	// The console holds one handle, not a list: registering a handle that
	// is not a process replaces the child's, so no process is reported.
	let file = File::open(std::env::current_exe().unwrap()).unwrap();
	let not_a_process: OwnedHandle = file.into();
	console.register_process(&not_a_process);
	assert_eq!(console.process_id(), None);
	child.hang_up().unwrap();
}

#[test]
fn closing_one_console_leaves_the_other_readable() {
	let first = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut second = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let mut child = spawn(
		&Command::new("cmd.exe").arg("/C").arg("echo still-here"),
		&second,
	)
	.unwrap();
	first.master.console().close();
	let mut output = String::new();
	second
		.reader()
		.unwrap()
		.read_to_string(&mut output)
		.unwrap();
	child.wait().unwrap();
	assert!(output.contains("still-here"), "{output:?}");
}
