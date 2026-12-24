//! Starting a program on a pseudoconsole, from `CreateProcessW`: in a
//! process of its own, with the console made by [`super::pty::open`] as its
//! standard streams through `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE`.
//!
//! Windows has no `fork`, so there is no child-side `exec` to prepare: the
//! program, its arguments, environment and directory are handed to
//! `CreateProcessW` in one call, which reports a failure before returning.
use std::{
	ffi::{OsStr, OsString, c_void},
	io,
	os::windows::{
		ffi::OsStrExt,
		io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
	},
	path::{Path, PathBuf},
	ptr,
};

use super::pty::{Console, Hpcon, Pair};

pub(crate) use super::process::Exit;

/// What to start: a program, its arguments, environment and directory.
pub(crate) struct Command {
	program: OsString,
	args: Vec<OsString>,
	env: Vec<(OsString, OsString)>,
	cwd: Option<PathBuf>,
}

impl Command {
	/// `program`, found in `PATH` unless it has a directory, named
	/// `program` in its command line.
	pub(crate) fn new(program: impl AsRef<OsStr>) -> Self {
		let program = program.as_ref().to_os_string();
		Self {
			program,
			args: Vec::new(),
			env: Vec::new(),
			cwd: None,
		}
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
		merge_environment(std::env::vars_os().collect(), &self.env)
	}
}

/// A started program, not yet waited for.
pub(crate) struct Child {
	pid: u32,
	process: OwnedHandle,
	/// Closing the console when the child ends gives the reader end of file.
	console: std::sync::Arc<Console>,
}

impl Child {
	pub(crate) fn id(&self) -> u32 {
		self.pid
	}

	/// Waits for the program to end.
	///
	/// The console is deliberately not closed here: closing it discards
	/// output the reader thread has not drained yet, so a fast program
	/// loses its last output. The reader drains the pipe to end of file on
	/// its own once the program is gone; the console closes when the
	/// session hangs up or the last owner drops.
	pub(crate) fn wait(&mut self) -> io::Result<Exit> {
		// SAFETY: waits on a process handle this child owns.
		let waited = unsafe { WaitForSingleObject(self.process.as_raw_handle(), INFINITE) };
		if waited != WAIT_OBJECT_0 {
			return Err(io::Error::last_os_error());
		}
		let exit = self.exit_code()?;
		// The reader drains what the program left in the pipe and then
		// sees end of file; it must not lose that output to a close here.
		self.console.mark_exited();
		Ok(exit)
	}

	/// Ends the program, as a terminal does when it closes.
	pub(crate) fn hang_up(&self) -> io::Result<()> {
		// SAFETY: terminates the process this child owns.
		if unsafe { TerminateProcess(self.process.as_raw_handle(), 1) } == 0 {
			return Err(io::Error::last_os_error());
		}
		self.console.mark_exited();
		self.console.close();
		Ok(())
	}

	fn exit_code(&self) -> io::Result<Exit> {
		let mut code = 0u32;
		// SAFETY: writes the exit code into the local we own.
		if unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) } == 0 {
			return Err(io::Error::last_os_error());
		}
		Ok(exit_of(code))
	}
}

/// A Windows exit code as an [`Exit`]. Ordinary codes pass through;
/// fatal NTSTATUS codes (severity "error", high bit set) are crashes, not
/// exit codes — casting `0xC0000005` to `i32` would report a negative
/// status — so the familiar ones name the signal they correspond to on
/// POSIX: access violations and stack overflow read as SIGSEGV, an
/// illegal instruction as SIGILL, and the rest as SIGABRT.
fn exit_of(code: u32) -> Exit {
	match code {
		0xC000_0005 | 0xC000_00FD => Exit::Signal(11),
		0xC000_001D | 0xC000_0096 => Exit::Signal(4),
		0x8000_0000.. => Exit::Signal(6),
		_ => Exit::Code(code as i32),
	}
}

/// Whether `text` contains a NUL, which would cut the command line or an
/// environment entry short before the rest of it.
fn contains_nul(text: &OsStr) -> bool {
	text.encode_wide().any(|unit| unit == 0)
}

/// Refuses a command whose program, arguments or environment overrides would
/// end an entry early: the pieces are NUL-separated in the block and line.
fn validate(command: &Command) -> io::Result<()> {
	let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
	if contains_nul(&command.program) || command.args.iter().any(|arg| contains_nul(arg)) {
		return Err(invalid());
	}
	if command.env.iter().any(|(name, value)| {
		let units: Vec<u16> = name.encode_wide().collect();
		units.is_empty() || units.contains(&(b'=' as u16)) || contains_nul(name) || contains_nul(value)
	}) {
		return Err(invalid());
	}
	Ok(())
}

/// Starts `command` on the pseudoconsole of `pair`.
pub(crate) fn spawn(command: &Command, pair: &Pair) -> io::Result<Child> {
	validate(command)?;
	let mut line = Vec::new();
	push_arg(&mut line, &command.program);
	for arg in &command.args {
		push_arg(&mut line, arg);
	}
	line.push(0);
	let environment = environment_block(command);
	let cwd = command
		.cwd
		.as_ref()
		.map(|dir| wide(dir.as_os_str()))
		.transpose()?;
	// SAFETY: a plain C struct for which all zeroes is a valid value.
	let mut startup: StartupInfoExW = unsafe { std::mem::zeroed() };
	startup.startup.cb = std::mem::size_of::<StartupInfoExW>() as u32;
	// With null standard handles, the child makes fresh ConIn/ConOut against
	// the pseudoconsole; without the flag it would inherit ours instead.
	startup.startup.flags = STARTF_USESTDHANDLES;
	let mut size = 0usize;
	// SAFETY: the first call only measures the list.
	unsafe {
		InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size);
	}
	// The list needs pointer alignment, which a `Vec<u8>` does not promise.
	let mut list = vec![0usize; size.div_ceil(std::mem::size_of::<usize>()).max(1)];
	let list_ptr = list.as_mut_ptr().cast::<c_void>();
	// SAFETY: the buffer is at least `size` bytes and pointer aligned.
	if unsafe { InitializeProcThreadAttributeList(list_ptr, 1, 0, &mut size) } == 0 {
		return Err(io::Error::last_os_error());
	}
	let console: Hpcon = pair.master.handle();
	// SAFETY: the list is initialized for one attribute and `console` is the
	// handle value the child should see.
	let updated = unsafe {
		UpdateProcThreadAttribute(
			list_ptr,
			0,
			PSEUDOCONSOLE_ATTRIBUTE,
			console,
			std::mem::size_of::<Hpcon>(),
			ptr::null_mut(),
			ptr::null_mut(),
		)
	};
	if updated == 0 {
		let error = io::Error::last_os_error();
		// SAFETY: deletes the list initialized above.
		unsafe { DeleteProcThreadAttributeList(list_ptr) };
		return Err(error);
	}
	startup.attribute_list = list_ptr;
	// SAFETY: as above; all zeroes is a valid PROCESS_INFORMATION.
	let mut info: ProcessInformation = unsafe { std::mem::zeroed() };
	// SAFETY: every pointer is valid for the call, `line` is mutable and
	// NUL-terminated, and the environment is a UTF-16 block.
	let started = unsafe {
		CreateProcessW(
			ptr::null(),
			line.as_mut_ptr(),
			ptr::null(),
			ptr::null(),
			0,
			EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
			environment.as_ptr().cast(),
			cwd.as_ref().map_or(ptr::null(), |dir| dir.as_ptr()),
			&startup.startup,
			&mut info,
		)
	};
	// SAFETY: deletes the list initialized above.
	unsafe { DeleteProcThreadAttributeList(list_ptr) };
	if started == 0 {
		return Err(io::Error::last_os_error());
	}
	// SAFETY: the thread handle is ours and not used again.
	unsafe { CloseHandle(info.thread) };
	// SAFETY: the process handle was just created and nothing else owns it.
	let process = unsafe { OwnedHandle::from_raw_handle(info.process) };
	let console = pair.master.console();
	// The reader watches this handle to learn the child ended (see
	// `pty::DrainReader`); it keeps its own duplicate.
	console.register_process(&process);
	Ok(Child {
		pid: info.process_id,
		process,
		console,
	})
}

/// Appends `arg` to a Windows command line, quoting as
/// `CommandLineToArgvW` reads it.
fn push_arg(line: &mut Vec<u16>, arg: &OsStr) {
	let text: Vec<u16> = arg.encode_wide().collect();
	let needs_quotes = text.is_empty()
		|| text
			.iter()
			.any(|&unit| unit == b' ' as u16 || unit == b'\t' as u16 || unit == b'"' as u16);
	if !needs_quotes {
		line.extend(text);
		line.push(b' ' as u16);
		return;
	}
	line.push(b'"' as u16);
	let mut backslashes = 0;
	for unit in text {
		if unit == b'\\' as u16 {
			backslashes += 1;
			continue;
		}
		if unit == b'"' as u16 {
			// Backslashes before a quote are doubled, and the quote escaped.
			line.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2 + 1));
		} else {
			line.extend(std::iter::repeat_n(b'\\' as u16, backslashes));
		}
		line.push(unit);
		backslashes = 0;
	}
	// Trailing backslashes would escape the closing quote.
	line.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2));
	line.push(b'"' as u16);
	line.push(b' ' as u16);
}

/// `inherited` with `overrides` applied, later ones winning. Windows
/// variable names are case-insensitive, so an override replaces an
/// inherited entry under any spelling (`TERM` over `Term`).
fn merge_environment(
	mut vars: Vec<(OsString, OsString)>,
	overrides: &[(OsString, OsString)],
) -> Vec<(OsString, OsString)> {
	for (name, value) in overrides {
		vars.retain(|(other, _)| !same_name(other, name));
		vars.push((name.clone(), value.clone()));
	}
	vars
}

fn same_name(a: &OsStr, b: &OsStr) -> bool {
	match (a.to_str(), b.to_str()) {
		(Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
		_ => a == b,
	}
}

/// The entries of an environment block: sorted by name, case-insensitively,
/// as `CreateProcessW` expects, without names that would end an entry
/// early. The hidden per-drive variables (`=C:`) start with `=` by
/// definition and are kept; an `=` anywhere else in a name is not.
fn block_entries(vars: &[(OsString, OsString)]) -> Vec<&(OsString, OsString)> {
	let mut entries: Vec<&(OsString, OsString)> = vars
		.iter()
		.filter(|(name, _)| {
			let name: Vec<u16> = name.encode_wide().collect();
			!name.is_empty() && (name[0] == b'=' as u16 || !name.contains(&(b'=' as u16)))
		})
		.collect();
	entries.sort_by(|a, b| {
		a.0
			.to_string_lossy()
			.to_ascii_lowercase()
			.cmp(&b.0.to_string_lossy().to_ascii_lowercase())
	});
	entries
}

/// `command`'s environment as the block `CreateProcessW` takes.
fn environment_block(command: &Command) -> Vec<u16> {
	encode_environment(&command.environment())
}

/// `vars` as the NUL-separated, double-NUL-terminated block
/// `CreateProcessW` takes with `CREATE_UNICODE_ENVIRONMENT`.
fn encode_environment(vars: &[(OsString, OsString)]) -> Vec<u16> {
	let mut block = Vec::new();
	for (name, value) in block_entries(vars) {
		block.extend(name.encode_wide());
		block.push(b'=' as u16);
		block.extend(value.encode_wide());
		block.push(0);
	}
	block.push(0);
	block
}

/// `text` with a terminating NUL, as the wide strings Win32 takes.
fn wide(text: &OsStr) -> io::Result<Vec<u16>> {
	let mut wide: Vec<u16> = text.encode_wide().collect();
	if wide.contains(&0) {
		return Err(io::ErrorKind::InvalidInput.into());
	}
	wide.push(0);
	Ok(wide)
}

#[repr(C)]
struct StartupInfoW {
	cb: u32,
	reserved: *mut u16,
	desktop: *mut u16,
	title: *mut u16,
	x: u32,
	y: u32,
	x_size: u32,
	y_size: u32,
	x_count_chars: u32,
	y_count_chars: u32,
	fill_attribute: u32,
	flags: u32,
	show_window: u16,
	reserved2: u16,
	reserved2_len: *mut u8,
	std_input: RawHandle,
	std_output: RawHandle,
	std_error: RawHandle,
}

#[repr(C)]
struct StartupInfoExW {
	startup: StartupInfoW,
	attribute_list: *mut c_void,
}

#[repr(C)]
struct ProcessInformation {
	process: RawHandle,
	thread: RawHandle,
	process_id: u32,
	thread_id: u32,
}

/// `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE`: the `HPCON` the child gets. The
/// `0x20000` bit marks an input attribute, as the SDK's header defines it.
const PSEUDOCONSOLE_ATTRIBUTE: usize = 0x0002_0016;
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
const WAIT_OBJECT_0: u32 = 0;
const INFINITE: u32 = 0xFFFF_FFFF;

#[link(name = "kernel32")]
unsafe extern "system" {
	fn InitializeProcThreadAttributeList(
		list: *mut c_void,
		count: u32,
		flags: u32,
		size: *mut usize,
	) -> i32;
	fn UpdateProcThreadAttribute(
		list: *mut c_void,
		flags: u32,
		attribute: usize,
		value: *mut c_void,
		size: usize,
		previous: *mut c_void,
		returned: *mut usize,
	) -> i32;
	fn DeleteProcThreadAttributeList(list: *mut c_void);
	fn CreateProcessW(
		application: *const u16,
		line: *mut u16,
		process_attributes: *const c_void,
		thread_attributes: *const c_void,
		inherit: i32,
		flags: u32,
		environment: *const c_void,
		directory: *const u16,
		startup: *const StartupInfoW,
		info: *mut ProcessInformation,
	) -> i32;
	fn WaitForSingleObject(handle: RawHandle, milliseconds: u32) -> u32;
	fn GetExitCodeProcess(handle: RawHandle, code: *mut u32) -> i32;
	fn TerminateProcess(handle: RawHandle, code: u32) -> i32;
	fn CloseHandle(handle: RawHandle) -> i32;
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::os::windows::ffi::OsStringExt;

	fn text(line: &[u16]) -> String {
		String::from_utf16(line).unwrap()
	}

	#[test]
	fn arguments_are_quoted_as_command_line_to_argv_reads_them() {
		let mut line = Vec::new();
		push_arg(&mut line, OsStr::new("plain"));
		push_arg(&mut line, OsStr::new("a b"));
		push_arg(&mut line, OsStr::new("a\"b"));
		push_arg(&mut line, OsStr::new("a\\"));
		assert_eq!(text(&line), "plain \"a b\" \"a\\\"b\" a\\ ");
	}

	#[test]
	fn the_environment_block_ends_with_two_nuls_and_keeps_overrides() {
		let command = Command::new("cmd.exe").env("POOPTERM_TEST", "kept");
		let block = environment_block(&command);
		assert!(block.ends_with(&[0, 0]));
		let entry: Vec<u16> = "POOPTERM_TEST=kept\0".encode_utf16().collect();
		assert!(block.windows(entry.len()).any(|window| window == entry));
	}

	fn pairs(entries: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
		entries
			.iter()
			.map(|(name, value)| (OsString::from(name), OsString::from(value)))
			.collect()
	}

	#[test]
	fn overrides_replace_inherited_names_under_any_case() {
		let merged = merge_environment(
			pairs(&[("Term", "old"), ("PATH", "a"), ("Path", "b")]),
			&pairs(&[("TERM", "new"), ("path", "c")]),
		);
		assert_eq!(merged, pairs(&[("TERM", "new"), ("path", "c")]));
	}

	#[test]
	fn entries_sort_by_name_case_insensitively_and_keep_drive_variables() {
		let vars = pairs(&[
			("zebra", "1"),
			("Alpha", "2"),
			("=C:", r"C:\work"),
			("beta", "3"),
		]);
		let names: Vec<String> = block_entries(&vars)
			.iter()
			.map(|(name, _)| name.to_string_lossy().into_owned())
			.collect();
		assert_eq!(names, ["=C:", "Alpha", "beta", "zebra"]);
	}

	#[test]
	fn a_leading_equals_keeps_the_rest_of_the_name_whole() {
		let vars = pairs(&[
			("=C:", r"C:\"),
			("=A:", r"A:\"),
			("=A=B", "kept"),
			("A=B", "dropped"),
		]);
		let names: Vec<&str> = block_entries(&vars)
			.iter()
			.map(|(name, _)| name.to_str().unwrap())
			.collect();
		assert_eq!(names, ["=A:", "=A=B", "=C:"]);
	}

	#[test]
	fn sorting_equal_names_keeps_all_of_them_in_input_order() {
		let vars = pairs(&[("b", "1"), ("A", "2"), ("a", "3"), ("B", "4"), ("a", "5")]);
		let values: Vec<&str> = block_entries(&vars)
			.iter()
			.map(|(_, value)| value.to_str().unwrap())
			.collect();
		assert_eq!(values, ["2", "3", "5", "1", "4"]);
	}

	#[test]
	fn entries_drop_empty_and_embedded_equals_names() {
		let vars = pairs(&[("", "x"), ("A=B", "y"), ("GOOD", "z"), ("=D:", r"D:\")]);
		let kept: Vec<(OsString, OsString)> = block_entries(&vars)
			.iter()
			.map(|(name, value)| (name.clone(), value.clone()))
			.collect();
		assert_eq!(kept, pairs(&[("=D:", r"D:\"), ("GOOD", "z")]));
	}

	#[test]
	fn ordinary_exit_codes_pass_through_and_crashes_name_signals() {
		assert_eq!(exit_of(0), Exit::Code(0));
		assert_eq!(exit_of(3), Exit::Code(3));
		assert_eq!(exit_of(0x7fff_ffff), Exit::Code(0x7fff_ffff));
		assert_eq!(exit_of(0xC000_0005), Exit::Signal(11));
		assert_eq!(exit_of(0xC000_00FD), Exit::Signal(11));
		assert_eq!(exit_of(0xC000_001D), Exit::Signal(4));
		assert_eq!(exit_of(0xC000_013A), Exit::Signal(6));
	}

	#[test]
	fn a_program_with_a_nul_cannot_be_started() {
		let name = OsString::from_wide(&[b'a' as u16, 0, b'b' as u16]);
		assert!(wide(&name).is_err());
	}

	#[test]
	fn wide_strings_end_with_a_nul() {
		let wide = wide(OsStr::new("café")).unwrap();
		assert_eq!(wide, [b'c' as u16, b'a' as u16, b'f' as u16, 0xE9, 0]);
	}

	#[test]
	fn an_empty_wide_string_is_only_its_terminator() {
		assert_eq!(wide(OsStr::new("")).unwrap(), [0]);
	}

	#[test]
	fn a_nul_in_the_program_arguments_or_environment_is_refused() {
		let nul = OsString::from_wide(&[b'a' as u16, 0, b'b' as u16]);
		assert!(
			validate(&Command {
				program: nul.clone(),
				args: Vec::new(),
				env: Vec::new(),
				cwd: None,
			})
			.is_err()
		);
		assert!(
			validate(&Command {
				program: OsString::from("cmd.exe"),
				args: vec![nul.clone()],
				env: Vec::new(),
				cwd: None,
			})
			.is_err()
		);
		assert!(
			validate(&Command {
				program: OsString::from("cmd.exe"),
				args: Vec::new(),
				env: vec![(nul.clone(), OsString::from("x"))],
				cwd: None,
			})
			.is_err()
		);
		assert!(
			validate(&Command {
				program: OsString::from("cmd.exe"),
				args: Vec::new(),
				env: vec![(OsString::from("X"), nul)],
				cwd: None,
			})
			.is_err()
		);
	}

	#[test]
	fn an_empty_or_equals_bearing_environment_name_is_refused() {
		for name in ["", "A=B", "=C:"] {
			let command = Command::new("cmd.exe").env(name, "value");
			assert!(validate(&command).is_err(), "{name:?}");
		}
	}

	#[test]
	fn an_ordinary_program_arguments_and_environment_validate() {
		let command = Command::new("cmd.exe")
			.arg("/d")
			.env("POOPTERM_TEST", "kept");
		assert!(validate(&command).is_ok());
	}

	#[test]
	fn a_nul_is_refused_at_any_position_as_invalid_input() {
		let leading = OsString::from_wide(&[0, b'a' as u16]);
		assert_eq!(
			wide(&leading).unwrap_err().kind(),
			io::ErrorKind::InvalidInput
		);
	}

	#[test]
	fn a_nul_at_the_end_is_refused_like_any_other() {
		// The terminator is appended after the check, so a trailing NUL in
		// the text would otherwise leave two of them.
		let trailing = OsString::from_wide(&[b'a' as u16, 0]);
		assert_eq!(
			wide(&trailing).unwrap_err().kind(),
			io::ErrorKind::InvalidInput
		);
	}

	#[test]
	fn wide_keeps_units_that_are_not_unicode() {
		let name = OsString::from_wide(&[0xD800, b'x' as u16]);
		assert_eq!(wide(&name).unwrap(), [0xD800, b'x' as u16, 0]);
	}

	#[test]
	fn wide_keeps_a_lone_surrogate_at_the_end() {
		// A half pair at the end is a unit like any other and does not
		// swallow the terminator.
		let name = OsString::from_wide(&[b'x' as u16, 0xD800]);
		assert_eq!(wide(&name).unwrap(), [b'x' as u16, 0xD800, 0]);
	}

	#[test]
	fn wide_keeps_both_units_of_a_surrogate_pair() {
		let crab = wide(OsStr::new("🦀")).unwrap();
		assert_eq!(crab.len(), 3, "a surrogate pair plus the terminator");
		assert_eq!(crab[2], 0);
		assert_eq!(String::from_utf16(&crab[..2]).unwrap(), "🦀");
	}

	/// `CommandLineToArgvW`'s reading of a command line, argument by
	/// argument: the documented algorithm, so quoting is checked as a round
	/// trip rather than against our own writer.
	fn split(line: &str) -> Vec<String> {
		let chars: Vec<char> = line.chars().collect();
		let mut args = Vec::new();
		let mut at = 0;
		loop {
			while at < chars.len() && matches!(chars[at], ' ' | '\t') {
				at += 1;
			}
			if at == chars.len() {
				return args;
			}
			let mut arg = String::new();
			let mut quoted = false;
			loop {
				let mut slashes = 0;
				while at < chars.len() && chars[at] == '\\' {
					slashes += 1;
					at += 1;
				}
				if at == chars.len() {
					arg.extend(std::iter::repeat_n('\\', slashes));
					break;
				}
				match chars[at] {
					'"' => {
						arg.extend(std::iter::repeat_n('\\', slashes / 2));
						if slashes % 2 == 0 {
							quoted = !quoted;
						} else {
							arg.push('"');
						}
						at += 1;
					}
					space @ (' ' | '\t') if !quoted => {
						arg.extend(std::iter::repeat_n('\\', slashes));
						let _ = space;
						break;
					}
					other => {
						arg.extend(std::iter::repeat_n('\\', slashes));
						arg.push(other);
						at += 1;
					}
				}
			}
			args.push(arg);
		}
	}

	fn quoted(arg: &str) -> String {
		let mut line = Vec::new();
		push_arg(&mut line, OsStr::new(arg));
		text(&line)
	}

	#[test]
	fn quoting_round_trips_every_awkward_argument() {
		for arg in [
			"",
			"plain",
			"a b",
			"a\tb",
			"a\"b",
			"a\\",
			"a\\\"b",
			"a b\\",
			r"\\server\share\file name",
			"one two three",
			"\\\\\\\"",
			"\"",
			"\\",
			"café ☕",
		] {
			let line = quoted(arg);
			assert_eq!(split(&line), [arg], "{arg:?} quoted as {line:?}");
		}
	}

	#[test]
	fn several_arguments_keep_their_boundaries() {
		let args = ["cmd.exe", "/d", "/c", "echo hi", "a\\", "\"quoted\""];
		let mut line = Vec::new();
		for arg in args {
			push_arg(&mut line, OsStr::new(arg));
		}
		assert_eq!(split(&text(&line)), args);
	}

	#[test]
	fn an_argument_without_spaces_or_quotes_is_not_quoted() {
		assert_eq!(quoted("plain"), "plain ");
		assert_eq!(quoted(r"C:\Windows"), "C:\\Windows ");
	}

	/// Expected command lines derived by hand from `CommandLineToArgvW`'s
	/// documented algorithm, not from our writer.
	#[test]
	fn quoting_matches_hand_derived_command_lines() {
		let cases = [
			("", "\"\" "),
			("plain", "plain "),
			("a b", r#""a b" "#),
			("a\tb", "\"a\tb\" "),
			("\t", "\"\t\" "),
			("a\"b", r#""a\"b" "#),
			("a\\", r#"a\ "#),
			("a\\\\", r#"a\\ "#),
			("a b\\", r#""a b\\" "#),
			("a b\\\\", r#""a b\\\\" "#),
			("\\", r#"\ "#),
			("\"", r#""\"" "#),
			("a\\ b", r#""a\ b" "#),
			("a\\\\\"b", r#""a\\\\\"b" "#),
			(r"C:\Windows", r#"C:\Windows "#),
			("a\\b", r#"a\b "#),
			("café ☕", "\"café ☕\" "),
		];
		for (arg, expected) in cases {
			assert_eq!(quoted(arg), expected, "{arg:?}");
		}
	}

	/// Every argument up to four units of the awkward alphabet: the parser
	/// oracle must read back exactly what the writer quoted.
	#[test]
	fn every_short_argument_round_trips_through_the_parser() {
		let alphabet = ['a', ' ', '\t', '\\', '"'];
		for length in 0..=4 {
			for mut n in 0..alphabet.len().pow(length as u32) {
				let mut arg = String::new();
				for _ in 0..length {
					arg.push(alphabet[n % alphabet.len()]);
					n /= alphabet.len();
				}
				let line = quoted(&arg);
				assert_eq!(split(&line), [arg.clone()], "{arg:?} quoted as {line:?}");
			}
		}
	}

	#[test]
	fn every_pair_of_awkward_arguments_keeps_its_boundary() {
		let args = [
			"",
			"a",
			"a b",
			"a\\",
			"\\",
			"\"",
			"a\\\"b",
			"\\\"",
			"café 🦀",
		];
		for first in args {
			for second in args {
				let mut line = Vec::new();
				push_arg(&mut line, OsStr::new(first));
				push_arg(&mut line, OsStr::new(second));
				assert_eq!(
					split(&text(&line)),
					[first, second],
					"{first:?} then {second:?}"
				);
			}
		}
	}

	/// `OsStr` on Windows is UTF-16: units that are not Unicode (a lone
	/// surrogate) pass through, and quoting counts them like any other unit.
	#[test]
	fn non_unicode_arguments_are_quoted_by_their_wide_units() {
		let lone = OsString::from_wide(&[0xD800]);
		let mut line = Vec::new();
		push_arg(&mut line, &lone);
		assert_eq!(line, [0xD800, b' ' as u16]);

		let spaced = OsString::from_wide(&[0xD800, b' ' as u16]);
		line.clear();
		push_arg(&mut line, &spaced);
		assert_eq!(
			line,
			[b'"' as u16, 0xD800, b' ' as u16, b'"' as u16, b' ' as u16]
		);
	}

	#[test]
	fn a_command_keeps_its_program_arguments_environment_and_directory() {
		let command = Command::new("cmd.exe")
			.arg("/d")
			.arg("/c")
			.env("A", "1")
			.env("B", "2")
			.cwd(r"C:\work");
		assert_eq!(command.program, OsString::from("cmd.exe"));
		assert_eq!(command.args, [OsString::from("/d"), OsString::from("/c")]);
		assert_eq!(command.env, pairs(&[("A", "1"), ("B", "2")]));
		assert_eq!(command.cwd.as_deref(), Some(Path::new(r"C:\work")));
	}

	#[test]
	fn a_new_command_starts_with_no_arguments_environment_or_directory() {
		let command = Command::new("cmd.exe");
		assert!(command.args.is_empty());
		assert!(command.env.is_empty());
		assert!(command.cwd.is_none());
	}

	#[test]
	fn a_command_environment_has_one_path_under_its_override_spelling() {
		let command = Command::new("cmd.exe").env("Path", "overridden");
		let environment = command.environment();
		let paths: Vec<&(OsString, OsString)> = environment
			.iter()
			.filter(|(name, _)| same_name(name, OsStr::new("PATH")))
			.collect();
		assert_eq!(paths.len(), 1);
		assert_eq!(paths[0].1, OsString::from("overridden"));
	}

	#[test]
	fn later_overrides_replace_earlier_ones_and_keep_their_order() {
		let merged = merge_environment(
			pairs(&[("One", "1"), ("Two", "2"), ("THREE", "3")]),
			&pairs(&[("one", "a"), ("two", "b"), ("three", "c")]),
		);
		assert_eq!(merged, pairs(&[("one", "a"), ("two", "b"), ("three", "c")]));
	}

	#[test]
	fn an_override_replaces_every_spelling_of_its_name() {
		let merged = merge_environment(
			pairs(&[("PATH", "a"), ("Path", "b"), ("path", "c"), ("KEEP", "k")]),
			&pairs(&[("pAtH", "new")]),
		);
		assert_eq!(merged, pairs(&[("KEEP", "k"), ("pAtH", "new")]));
	}

	#[test]
	fn a_repeated_override_replaces_the_earlier_override_too() {
		let merged = merge_environment(
			pairs(&[("A", "inherited"), ("B", "b")]),
			&pairs(&[("A", "first"), ("B", "over"), ("a", "second")]),
		);
		assert_eq!(merged, pairs(&[("B", "over"), ("a", "second")]));
	}

	#[test]
	fn a_non_unicode_name_is_replaced_only_by_the_same_units() {
		let lone = OsString::from_wide(&[0xD800]);
		let other = OsString::from_wide(&[0xD801]);
		let merged = merge_environment(
			vec![
				(lone.clone(), OsString::from("old")),
				(other.clone(), OsString::from("other")),
			],
			&[(lone.clone(), OsString::from("new"))],
		);
		assert_eq!(
			merged,
			vec![
				(other, OsString::from("other")),
				(lone, OsString::from("new"))
			]
		);
	}

	#[test]
	fn names_that_are_not_unicode_compare_exactly() {
		let lone = OsString::from_wide(&[0xD800]);
		let other = OsString::from_wide(&[0xDC00]);
		assert!(same_name(&lone, &lone.clone()));
		assert!(!same_name(&lone, &other));
	}

	#[test]
	fn a_lossy_lookalike_is_not_the_same_name() {
		let lone = OsString::from_wide(&[0xD800]);
		assert!(!same_name(&lone, OsStr::new("\u{FFFD}")));
	}

	#[test]
	fn sorting_by_name_keeps_the_order_of_names_that_differ_only_in_case() {
		let vars = pairs(&[("Path", "first"), ("PATH", "second")]);
		let entries = block_entries(&vars);
		assert_eq!(entries[0].1, "first");
		assert_eq!(entries[1].1, "second");
	}

	#[test]
	fn the_environment_block_holds_each_entry_once_in_sorted_order() {
		let command = Command::new("cmd.exe")
			.env("b", "2")
			.env("A", "1")
			.env("=C:", r"C:\work");
		let block = environment_block(&command);
		assert_eq!(block.last(), Some(&0));
		assert_eq!(block[block.len() - 2], 0);
		// No entry is empty: only the final terminator is a double nul.
		assert!(
			!block[..block.len() - 1]
				.windows(2)
				.any(|pair| pair == [0, 0])
		);
		let text = String::from_utf16(&block[..block.len() - 2]).unwrap();
		let entries: Vec<&str> = text.split('\0').collect();
		// The name of an entry, with a per-drive `=C:` variable kept whole.
		fn name(entry: &str) -> String {
			match entry.strip_prefix('=') {
				Some(rest) => entry[..rest.find('=').map_or(entry.len(), |at| at + 1)].to_owned(),
				None => entry.split('=').next().unwrap().to_owned(),
			}
		}
		let names: Vec<String> = entries.iter().map(|entry| name(entry)).collect();
		let expected: Vec<String> = block_entries(&command.environment())
			.iter()
			.map(|(name, _)| name.to_string_lossy().into_owned())
			.collect();
		assert_eq!(names, expected);
		assert!(entries.contains(&r"=C:=C:\work"));
		assert!(entries.contains(&"A=1"));
		assert!(entries.contains(&"b=2"));
	}

	#[test]
	fn the_encoded_block_is_the_sorted_entries_with_their_values_whole() {
		let vars = vec![
			(OsString::from("B"), OsString::from("2")),
			(OsString::from("=C:"), OsString::from(r"C:\work")),
			(OsString::from("A"), OsString::from("café 🦀")),
			(OsString::from("A=B"), OsString::from("dropped")),
			(OsString::new(), OsString::from("dropped")),
		];
		let expected: Vec<u16> = "=C:=C:\\work\0A=café 🦀\0B=2\0\0".encode_utf16().collect();
		assert_eq!(encode_environment(&vars), expected);
	}

	#[test]
	fn fatal_status_codes_are_signals_even_at_the_boundary() {
		assert_eq!(exit_of(0x8000_0000), Exit::Signal(6));
		assert_eq!(exit_of(0xC000_0006), Exit::Signal(6));
		assert_eq!(exit_of(0x4000_0000), Exit::Code(0x4000_0000u32 as i32));
	}

	#[test]
	fn codes_next_to_the_named_ones_classify_by_severity() {
		assert_eq!(exit_of(0x8000_0001), Exit::Signal(6));
		assert_eq!(exit_of(0xFFFF_FFFF), Exit::Signal(6));
		assert_eq!(exit_of(0xC000_0004), Exit::Signal(6));
		assert_eq!(exit_of(0xC000_0096), Exit::Signal(4));
		assert_eq!(exit_of(0xC000_00FE), Exit::Signal(6));
	}
}

#[cfg(test)]
mod hardening_tests {
	use super::*;
	use std::os::windows::ffi::OsStringExt;

	fn os(text: &[u16]) -> OsString {
		OsString::from_wide(text)
	}

	fn command(program: &str) -> Command {
		Command::new(program)
	}

	#[test]
	fn an_empty_or_nul_program_is_refused() {
		assert!(
			validate(&command("")).is_ok(),
			"CreateProcessW names the error"
		);
		assert!(
			validate(&Command {
				program: os(&[b'a' as u16, 0, b'b' as u16]),
				args: Vec::new(),
				env: Vec::new(),
				cwd: None,
			})
			.is_err()
		);
	}

	#[test]
	fn every_argument_is_checked_not_only_the_first() {
		let mut command = command("cmd.exe");
		command = command.arg("first");
		command = command.arg("second\0hidden");
		assert!(validate(&command).is_err());
	}

	#[test]
	fn an_environment_name_with_an_equals_is_not_an_override() {
		for name in ["A=B", "=", "=C:"] {
			assert!(
				validate(&command("cmd.exe").env(name, "x")).is_err(),
				"{name:?}"
			);
		}
	}

	#[test]
	fn an_environment_value_with_a_nul_is_refused() {
		assert!(validate(&command("cmd.exe").env("X", "a\0b")).is_err());
		assert!(validate(&command("cmd.exe").env("X", "a")).is_ok());
	}

	#[test]
	fn contains_nul_only_finds_u16_zero() {
		assert!(!contains_nul(&OsString::from("")));
		assert!(!contains_nul(&OsString::from("poopterm")));
		assert!(!contains_nul(&OsString::from("é")));
		assert!(contains_nul(&os(&[b'a' as u16, 0])));
	}

	#[test]
	fn validation_checks_program_and_all_arguments_before_any_wide_build() {
		let mut command = command("cmd.exe");
		for index in 0..32 {
			command = command.arg(format!("arg-{index}"));
		}
		assert!(validate(&command).is_ok());
		command = command.arg("nul\0tail");
		assert!(validate(&command).is_err());
	}

	#[test]
	fn environment_overrides_are_checked_under_their_names() {
		let mut command = command("cmd.exe");
		for index in 0..32 {
			command = command.env(format!("POOPTERM_{index}"), "value");
		}
		assert!(validate(&command).is_ok());
		command = command.env("POOPTERM_BAD\0NAME", "value");
		assert!(validate(&command).is_err());
	}

	#[test]
	fn a_relative_program_is_still_quoted_as_one_argument() {
		let mut line = Vec::new();
		push_arg(&mut line, OsStr::new(r".\cmd.exe"));
		assert_eq!(String::from_utf16(&line).unwrap().trim_end(), r".\cmd.exe");
	}
}
