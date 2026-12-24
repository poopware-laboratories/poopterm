//! A windowed program started from a real console: a copy of this test
//! program, marked as Windows marks a release, runs one test in it.
use super::{attach_to_parent, is_open};
use crate::{
	scratch_tests::Scratch,
	sys::{
		pty::{WindowSize, open},
		spawn::{Command, Exit, spawn},
	},
};
use std::{fs, io::Read, os::windows::io::AsRawHandle, path::Path};

/// Tells `the_windowed_program` it was started by a test, and what to do.
const ROLE: &str = "POOPTERM_TEST_CONSOLE_ROLE";

/// Not a test of its own: what the windowed copies run.
#[test]
fn the_windowed_program() {
	match std::env::var(ROLE).as_deref() {
		Ok("attach") => {
			println!("attached={} marker-out", attach_to_parent());
			eprintln!("marker-err");
		}
		Ok("twice") => {
			let first = attach_to_parent();
			println!("first={first} again={} marker-out", attach_to_parent());
			eprintln!("marker-err");
		}
		Ok("silent") => println!("marker-out"),
		_ => {}
	}
}

/// Copies this program to `to` with a window's subsystem instead of a
/// console's.
fn windowed_copy(to: &Path) {
	let mut bytes = fs::read(std::env::current_exe().unwrap()).unwrap();
	let header = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
	assert_eq!(&bytes[header..header + 4], b"PE\0\0");
	// The signature, the COFF header, and 68 bytes into the optional one.
	let subsystem = header + 4 + 20 + 68;
	assert_eq!(bytes[subsystem..subsystem + 2], [3, 0], "a console program");
	bytes[subsystem] = 2;
	fs::write(to, bytes).unwrap();
}

/// What a console shows, and `out.txt` holds, after a batch file started the
/// windowed program as `role` with `redirect`, for the test `name`. A batch file waits for it,
/// which a prompt does not.
fn shown(name: &str, role: &str, redirect: &str) -> (String, String) {
	let dir = Scratch::new("console", name);
	windowed_copy(&dir.join("windowed.exe"));
	let script = format!(
		"@set {ROLE}={role}\r\n@cd /d \"%~dp0\"\r\n@windowed.exe --exact \
		 sys::console::tests::the_windowed_program --nocapture {redirect}\r\n@echo ended\r\n"
	);
	fs::write(dir.join("run.cmd"), script).unwrap();
	let mut pair = open(WindowSize::of(120, 30, (0, 0))).unwrap();
	let mut reader = pair.reader().unwrap();
	let command = Command::new("cmd.exe").arg("/c").arg(dir.join("run.cmd"));
	let mut child = spawn(&command, &pair).unwrap();
	let mut screen = String::new();
	reader.read_to_string(&mut screen).unwrap();
	assert_eq!(child.wait().unwrap(), Exit::Code(0), "{screen:?}");
	assert!(screen.contains("ended"), "{screen:?}");
	let file = fs::read_to_string(dir.join("out.txt")).unwrap_or_default();
	(screen, file)
}

#[test]
fn a_windowed_program_prints_on_the_console_it_was_started_from() {
	let (screen, _) = shown("prompt", "attach", "");
	assert!(screen.contains("attached=true marker-out"), "{screen:?}");
	assert!(screen.contains("marker-err"), "{screen:?}");
}

#[test]
fn without_attaching_its_output_is_lost() {
	// Why the call exists; if this fails, Windows no longer needs it.
	let (screen, _) = shown("lost", "silent", "");
	assert!(!screen.contains("marker-out"), "{screen:?}");
}

#[test]
fn redirected_output_still_goes_to_the_file() {
	let (screen, file) = shown("file", "attach", "> out.txt");
	assert!(file.contains("marker-out"), "{file:?} {screen:?}");
	assert!(!screen.contains("marker-out"), "{screen:?}");
	// Only what was redirected: errors are still seen.
	assert!(screen.contains("marker-err"), "{screen:?}");
}

#[test]
fn attaching_again_changes_nothing() {
	// A mistake found while a printing command runs attaches a second time.
	let (screen, _) = shown("again", "twice", "");
	assert!(
		screen.contains("first=true again=false marker-out"),
		"{screen:?}"
	);
	assert!(screen.contains("marker-err"), "{screen:?}");
	let (screen, file) = shown("again-file", "twice", "> out.txt");
	assert!(file.contains("again=false marker-out"), "{file:?}");
	assert!(!screen.contains("marker-out"), "{screen:?}");
	assert!(screen.contains("marker-err"), "{screen:?}");
}

#[test]
fn output_and_errors_can_share_a_file() {
	let (screen, file) = shown("both", "attach", "> out.txt 2>&1");
	let output = file.find("marker-out").expect("the output is in the file");
	let error = file.find("marker-err").expect("the error is in the file");
	assert!(output < error, "in the order written: {file:?}");
	assert!(!screen.contains("marker-"), "{screen:?}");
}

#[test]
fn a_file_can_be_appended_to_by_what_runs_next() {
	let redirect = ">> out.txt & @echo last>> out.txt";
	let (screen, file) = shown("append", "attach", redirect);
	let output = file.find("marker-out").expect("the output is in the file");
	assert!(file[output..].contains("last"), "{file:?}");
	assert!(!screen.contains("marker-out"), "{screen:?}");
}

#[test]
fn only_open_files_pipes_and_devices_are_put_back() {
	let dir = Scratch::new("console", "handles");
	let file = fs::File::create(dir.join("file")).unwrap();
	let nul = fs::File::create("NUL").unwrap();
	let (reader, writer) = std::io::pipe().unwrap();
	assert!(is_open(file.as_raw_handle()), "a file");
	assert!(is_open(nul.as_raw_handle()), "a device");
	assert!(is_open(reader.as_raw_handle()), "a pipe's reading end");
	assert!(is_open(writer.as_raw_handle()), "a pipe's writing end");
	// What a windowed program has when nothing was redirected.
	assert!(!is_open(std::ptr::null_mut()), "none");
	assert!(
		!is_open(std::ptr::without_provenance_mut(usize::MAX)),
		"invalid"
	);
}

#[test]
fn redirected_errors_leave_the_output_on_the_console() {
	let (screen, file) = shown("errors", "attach", "2> out.txt");
	assert!(file.contains("marker-err"), "{file:?} {screen:?}");
	assert!(!screen.contains("marker-err"), "{screen:?}");
	assert!(screen.contains("marker-out"), "{screen:?}");
}

#[test]
fn piped_output_reaches_the_next_program() {
	let (screen, file) = shown("pipe", "attach", "| findstr marker-out > out.txt");
	assert!(file.contains("marker-out"), "{file:?} {screen:?}");
	assert!(!screen.contains("marker-out"), "{screen:?}");
}

#[test]
fn discarded_output_stays_off_the_console() {
	// NUL is a device, as a console is, but not one to print on.
	let (screen, _) = shown("nul", "attach", "> NUL 2>&1");
	assert!(!screen.contains("marker-"), "{screen:?}");
}
