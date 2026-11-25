//! ConPTY on Windows: a program runs on the pseudoconsole, its output
//! arrives, it exits with the status it chose, and its size is set.
use super::*;
use crate::sys::spawn::{Command, Exit, spawn};

#[test]
fn a_program_runs_on_the_pseudoconsole_and_its_output_arrives() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
	let command = Command::new("cmd.exe").arg("/C").arg("echo conpty-ok");
	let mut child = spawn(&command, &pair).unwrap();
	// The reader drains while the program runs; waiting closes the console,
	// which gives the reader end of file, as a closing PTY does.
	let reader = pair.reader().unwrap();
	let reading = std::thread::spawn(move || {
		let mut output = String::new();
		let mut reader = reader;
		reader.read_to_string(&mut output).unwrap();
		output
	});
	// Give the reader a moment to drain what the quick program wrote before
	// closing the console, which discards anything still buffered.
	std::thread::sleep(std::time::Duration::from_millis(300));
	assert_eq!(child.wait().unwrap(), Exit::Code(0));
	let output = reading.join().unwrap();
	assert!(output.contains("conpty-ok"), "{output:?}");
}

#[test]
fn the_programs_exit_status_comes_back() {
	let mut pair = open(WindowSize::of(80, 24, (0, 0))).unwrap();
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
