//! A windowed program started from a real console: a copy of this test
//! program, marked as Windows marks a release, runs one test in it.
use super::attach_to_parent;
use crate::{
	scratch_tests::Scratch,
	sys::{
		pty::{WindowSize, open},
		spawn::{Command, Exit, spawn},
	},
};
use std::{fs, io::Read, path::Path};

/// Tells `the_windowed_program` it was started by a test, and what to do.
const ROLE: &str = "POOPTERM_TEST_CONSOLE_ROLE";

/// Not a test of its own: what the windowed copies run.
#[test]
fn the_windowed_program() {
	match std::env::var(ROLE).as_deref() {
		Ok("attach") => println!("attached={} marker-out", attach_to_parent()),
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
/// windowed program as `role` with `redirect`. A batch file waits for it,
/// which a prompt does not.
fn shown(role: &str, redirect: &str) -> (String, String) {
	let dir = Scratch::new("console", role);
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
	let (screen, _) = shown("attach", "");
	assert!(screen.contains("attached=true marker-out"), "{screen:?}");
}

#[test]
fn without_attaching_its_output_is_lost() {
	// Why the call exists; if this fails, Windows no longer needs it.
	let (screen, _) = shown("silent", "");
	assert!(!screen.contains("marker-out"), "{screen:?}");
}

#[test]
fn redirected_output_still_goes_to_the_file() {
	let (screen, file) = shown("attach", "> out.txt");
	assert!(file.contains("marker-out"), "{file:?} {screen:?}");
	assert!(!screen.contains("marker-out"), "{screen:?}");
}
