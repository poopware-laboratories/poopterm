//! Where image data comes from (`t=`): the payload itself, a file, a
//! temporary file deleted after reading, or a POSIX shared memory object.
//!
//! Files are read only when they are regular files outside `/proc`, `/sys`
//! and `/dev`, without blocking (FIFOs) and up to [`MAX_TRANSFER`] bytes.
//! Only marked files in temporary directories are deleted. Whatever keeps a
//! file from being shown, the program gets the same reply.
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
	fs::{File, OpenOptions},
	io::{self, Read, Seek, SeekFrom},
	path::{Path, PathBuf},
};

use super::{Command, Error, MAX_TRANSFER};
#[cfg(unix)]
use crate::sys::mem;

/// Temporary files must contain this in their path to be deleted.
const TEMP_MARKER: &str = "tty-graphics-protocol";

/// The transmission media (`t`) this platform has.
pub(crate) const MEDIA: &[u8] = if cfg!(unix) { b"dfts" } else { b"dft" };

/// Makes something of the image data a command refers to with `decode`.
///
/// The program may run on another machine or in a sandbox, so it learns only
/// that a file could not be shown; the reason goes to the local user.
pub(crate) fn load_with<T>(
	command: &Command,
	payload: Vec<u8>,
	decode: impl FnOnce(&[u8]) -> Result<T, Error>,
) -> Result<T, Error> {
	let medium = command.letter(b't', b'd');
	if !MEDIA.contains(&medium) {
		return Err(invalid("transmission medium not available"));
	}
	let result = load(command, payload).and_then(|data| decode(&data));
	if medium == b'd' {
		return result;
	}
	result.map_err(|error| {
		crate::warnings::warning!("kitty graphics: no image from a file: {error}");
		Error::new("EBADF", "Failed to read image file")
	})
}

/// Returns the image data a command refers to; `payload` is the decoded
/// payload (the data itself, or a path or shared memory name).
fn load(command: &Command, payload: Vec<u8>) -> Result<Vec<u8>, Error> {
	match command.letter(b't', b'd') {
		b'd' => Ok(payload),
		b'f' => read_file(&file_path(&payload)?, command),
		b't' => {
			let path = file_path(&payload)?;
			let data = read_file(&path, command);
			// Delete it even when it could not be decoded, as clients expect.
			if is_temporary(&path, &temporary_directories()) {
				let _ = std::fs::remove_file(&path);
			}
			data
		}
		#[cfg(unix)]
		b's' => read_shared_memory(&payload, command),
		_ => Err(invalid("transmission medium not available")),
	}
}

fn invalid(message: &str) -> Error {
	Error::new("EINVAL", message)
}

fn io_error(error: &io::Error) -> Error {
	match error.kind() {
		io::ErrorKind::NotFound => Error::new("ENOENT", "no such file"),
		io::ErrorKind::PermissionDenied => Error::new("EPERM", "permission denied"),
		_ => Error::new("EBADF", error.to_string()),
	}
}

/// An absolute path, with symlinks resolved, outside the special file systems.
fn file_path(payload: &[u8]) -> Result<PathBuf, Error> {
	let text = std::str::from_utf8(payload).ok();
	// UNC and device paths are refused before anything resolves them:
	// touching one makes Windows contact that server, and opening a pipe
	// or console device can block the parser.
	if text.is_some_and(crate::shell_integration::is_unc_or_device_path) {
		return Err(invalid("UNC and device paths are not read"));
	}
	let path = text
		.map(Path::new)
		.filter(|path| path.is_absolute())
		.ok_or_else(|| invalid("path must be absolute UTF-8"))?;
	let special = |path: &Path| {
		!path.starts_with("/dev/shm")
			&& ["/proc", "/sys", "/dev"]
				.iter()
				.any(|prefix| path.starts_with(prefix))
	};
	if special(path) {
		return Err(invalid("special files are not read"));
	}
	let path = path.canonicalize().map_err(|error| io_error(&error))?;
	if special(&path) {
		return Err(invalid("special files are not read"));
	}
	Ok(path)
}

/// The known temporary directories, free of links.
fn temporary_directories() -> Vec<PathBuf> {
	let known = [
		std::env::temp_dir(),
		"/tmp".into(),
		"/var/tmp".into(),
		"/dev/shm".into(),
	];
	known
		.iter()
		.filter_map(|directory| directory.canonicalize().ok())
		.collect()
}

/// Whether `path`, free of links, is marked as a temporary file and lies
/// below one of `directories`, with only directories of ours in between.
fn is_temporary(path: &Path, directories: &[PathBuf]) -> bool {
	path.to_str().is_some_and(|text| text.contains(TEMP_MARKER))
		&& directories.iter().any(|directory| {
			let parents = path.ancestors().skip(1);
			path.starts_with(directory)
				&& parents
					.take_while(|parent| parent != directory)
					.all(is_private)
		})
}

/// Whether only we can change what `directory` holds. Anyone else who can
/// could put a link in its place after the check, and choose what we delete.
#[cfg(unix)]
fn is_private(directory: &Path) -> bool {
	use std::os::unix::fs::MetadataExt;
	directory
		.symlink_metadata()
		.is_ok_and(|metadata| metadata.uid() == crate::sys::user::uid() && metadata.mode() & 0o022 == 0)
}

/// Windows keeps temporary directories inside the user's profile.
#[cfg(not(unix))]
fn is_private(_: &Path) -> bool {
	true
}

/// The byte range `O`/`S` selects in data of `len` bytes (`S=0`: to the end).
fn range(command: &Command, len: usize) -> Result<(usize, usize), Error> {
	let offset = (command.uint(b'O') as usize).min(len);
	let size = match command.uint(b'S') as usize {
		0 => len - offset,
		size => size.min(len - offset),
	};
	if size > MAX_TRANSFER {
		return Err(Error::new("EFBIG", "image data too large"));
	}
	Ok((offset, size))
}

fn read_file(path: &Path, command: &Command) -> Result<Vec<u8>, Error> {
	// Non-blocking, so a FIFO swapped in after the checks cannot hang us.
	let mut options = OpenOptions::new();
	options.read(true);
	#[cfg(unix)]
	options.custom_flags(libc::O_NONBLOCK);
	let file = options.open(path).map_err(|error| io_error(&error))?;
	let metadata = file.metadata().map_err(|error| io_error(&error))?;
	if !metadata.is_file() {
		return Err(invalid("not a regular file"));
	}
	read_range(file, metadata.len() as usize, command)
}

/// Reads the `O`/`S` range of an open file of `len` bytes.
fn read_range(mut file: File, len: usize, command: &Command) -> Result<Vec<u8>, Error> {
	let (offset, size) = range(command, len)?;
	file
		.seek(SeekFrom::Start(offset as u64))
		.map_err(|error| io_error(&error))?;
	let mut data = Vec::with_capacity(size);
	file
		.take(size as u64)
		.read_to_end(&mut data)
		.map_err(|error| io_error(&error))?;
	Ok(data)
}

#[cfg(unix)]
fn read_shared_memory(payload: &[u8], command: &Command) -> Result<Vec<u8>, Error> {
	// Passed on as sent: which names are valid, and whether one needs its
	// leading slash, differs between systems.
	let c_name = std::ffi::CString::new(payload).map_err(|_| invalid("bad shared memory name"))?;
	let file = File::from(mem::shm_open(&c_name, false).map_err(|error| io_error(&error))?);
	// The object is consumed: unlink it whatever happens next.
	let _ = mem::shm_unlink(&c_name);
	let len = file.metadata().map_err(|error| io_error(&error))?.len() as usize;
	read_shared(file, len, command)
}

/// Linux and FreeBSD read shared memory like a file, so a client shrinking
/// it while we read only shortens the data.
#[cfg(not(target_os = "macos"))]
#[cfg_attr(
	windows,
	expect(dead_code, reason = "Windows rejects kitty shared-memory transfers")
)]
fn read_shared(file: File, len: usize, command: &Command) -> Result<Vec<u8>, Error> {
	read_range(file, len, command)
}

/// macOS cannot `read` shared memory, so it is mapped.
#[cfg(target_os = "macos")]
fn read_shared(file: File, len: usize, command: &Command) -> Result<Vec<u8>, Error> {
	let (offset, size) = range(command, len)?;
	if size == 0 {
		return Ok(Vec::new());
	}
	let fd = std::os::fd::AsFd::as_fd(&file);
	let map = mem::Map::read(fd, offset + size, true).map_err(|error| io_error(&error))?;
	Ok(map.bytes()[offset..].to_vec())
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::path::PathBuf;

	fn command(control: &str) -> Command {
		Command::parse(control.as_bytes()).unwrap()
	}

	fn code(result: Result<Vec<u8>, Error>) -> &'static str {
		result.unwrap_err().code
	}

	fn temp_file(name: &str, contents: &[u8]) -> PathBuf {
		let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
		std::fs::write(&path, contents).unwrap();
		path
	}

	#[test]
	fn direct_data_is_the_payload() {
		assert_eq!(load(&command("t=d"), b"abc".to_vec()).unwrap(), b"abc");
		assert_eq!(load(&command(""), b"abc".to_vec()).unwrap(), b"abc");
		assert_eq!(code(load(&command("t=x"), Vec::new())), "EINVAL");
	}

	#[test]
	fn files_are_read_with_offset_and_size_and_kept() {
		let path = temp_file("poopterm-kitty-file", b"0123456789");
		let name = path.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(load(&command("t=f"), name.clone()).unwrap(), b"0123456789");
		assert_eq!(load(&command("t=f,O=2,S=3"), name.clone()).unwrap(), b"234");
		assert_eq!(load(&command("t=f,O=8,S=5"), name.clone()).unwrap(), b"89");
		assert!(path.exists());
		std::fs::remove_file(&path).unwrap();
		assert_eq!(code(load(&command("t=f"), name)), "ENOENT");
	}

	#[test]
	fn special_files_and_directories_are_refused() {
		for path in ["/proc/self/environ", "/dev/zero", "/sys/kernel/notes", "/"] {
			let result = load(&command("t=f"), path.as_bytes().to_vec());
			assert_eq!(code(result), "EINVAL", "{path}");
		}
		assert_eq!(code(load(&command("t=f"), b"relative".to_vec())), "EINVAL");
	}

	#[test]
	fn marked_temporary_files_are_deleted_and_others_read_and_kept() {
		let path = temp_file("tty-graphics-protocol-test", b"pixels");
		let name = path.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(load(&command("t=t"), name).unwrap(), b"pixels");
		assert!(!path.exists());
		// Without the marker a file is only read, as `t=f` would.
		let unmarked = temp_file("poopterm-unmarked", b"pixels");
		let name = unmarked.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(load(&command("t=t"), name).unwrap(), b"pixels");
		assert!(unmarked.exists());
		std::fs::remove_file(unmarked).unwrap();
	}

	/// A shared memory object named `name` holding `bytes`, made the way
	/// clients do: macOS cannot `write` shared memory, so it is sized and
	/// mapped.
	#[cfg(unix)]
	fn shared_memory(name: &str, bytes: &[u8]) {
		let c_name = std::ffi::CString::new(name).unwrap();
		let file = File::from(mem::shm_open(&c_name, true).unwrap());
		file.set_len(bytes.len() as u64).unwrap();
		if !bytes.is_empty() {
			let mut map = mem::Map::shared(std::os::fd::AsFd::as_fd(&file), bytes.len()).unwrap();
			map.bytes_mut().unwrap().copy_from_slice(bytes);
		}
	}

	#[cfg(unix)]
	#[test]
	fn shared_memory_is_read_and_unlinked() {
		let name = format!("/poopterm-kitty-{}", std::process::id());
		shared_memory(&name, b"shared");
		assert_eq!(
			load(&command("t=s,S=4"), name.clone().into_bytes()).unwrap(),
			b"shar"
		);
		assert_eq!(code(load(&command("t=s"), name.into_bytes())), "ENOENT");
	}

	#[cfg(unix)]
	#[test]
	fn shared_memory_names_never_reach_other_directories() {
		let file = temp_file("poopterm-kitty-not-shared", b"pixels");
		for name in [
			format!("..{}", file.display()),
			format!("/..{}", file.display()),
			format!("/../..{}", file.display()),
		] {
			assert!(
				load(&command("t=s"), name.clone().into_bytes()).is_err(),
				"{name}"
			);
		}
		assert!(file.exists());
		std::fs::remove_file(file).unwrap();
	}

	#[cfg(target_os = "linux")]
	#[test]
	fn a_fifo_among_shared_memory_does_not_hang_the_terminal() {
		let name = format!("poopterm-kitty-fifo-{}", std::process::id());
		let path = format!("/dev/shm/{name}");
		let made = std::process::Command::new("mkfifo").arg(&path).status();
		assert!(made.unwrap().success());
		let (send, done) = std::sync::mpsc::channel();
		std::thread::spawn(move || {
			let _ = send.send(load(&command("t=s"), name.into_bytes()).is_err());
		});
		let answer = done.recv_timeout(std::time::Duration::from_secs(5));
		let _ = std::fs::remove_file(&path);
		assert_eq!(answer, Ok(true), "opening it must not wait for a writer");
	}

	#[cfg(unix)]
	#[test]
	fn shared_memory_is_read_from_an_offset() {
		let name = format!("/poopterm-kitty-offset-{}", std::process::id());
		for (keys, expected) in [
			("t=s,O=2,S=3", &b"are"[..]),
			("t=s,O=4,S=2", b"ed"),
			("t=s,O=0,S=1", b"s"),
		] {
			shared_memory(&name, b"shared");
			let read = load(&command(keys), name.clone().into_bytes()).unwrap();
			assert_eq!(read, expected, "{keys}");
			// Each read consumes the object.
			assert_eq!(
				code(load(&command("t=s"), name.clone().into_bytes())),
				"ENOENT"
			);
		}
	}

	/// macOS rounds shared memory up to whole pages, so only other systems
	/// know where the client's data ends.
	#[cfg(all(unix, not(target_os = "macos")))]
	#[test]
	fn shared_memory_reads_stop_at_its_end() {
		let name = format!("/poopterm-kitty-empty-{}", std::process::id());
		shared_memory(&name, b"");
		assert_eq!(
			load(&command("t=s"), name.clone().into_bytes()).unwrap(),
			b""
		);
		shared_memory(&name, b"shared");
		assert_eq!(
			load(&command("t=s,O=6"), name.clone().into_bytes()).unwrap(),
			b""
		);
		shared_memory(&name, b"shared");
		assert_eq!(
			load(&command("t=s,O=5,S=9"), name.into_bytes()).unwrap(),
			b"d"
		);
	}

	/// Linux drops a name's leading slash; elsewhere a name without one is
	/// refused, or is another object.
	#[cfg(target_os = "linux")]
	#[test]
	fn shared_memory_names_may_leave_out_the_slash_on_linux() {
		let name = format!("poopterm-kitty-bare-{}", std::process::id());
		let slashed = format!("/{name}");
		shared_memory(&slashed, b"bare");
		assert_eq!(
			load(&command("t=s,S=4"), name.into_bytes()).unwrap(),
			b"bare"
		);
		// Both names are one object, unlinked by the read.
		assert_eq!(code(load(&command("t=s"), slashed.into_bytes())), "ENOENT");
	}

	#[cfg(unix)]
	#[test]
	fn shared_memory_names_past_the_systems_limit_are_refused() {
		let long = format!("/{}", "x".repeat(5000));
		assert!(load(&command("t=s"), long.into_bytes()).is_err());
	}

	#[cfg(unix)]
	#[test]
	fn shared_memory_names_are_passed_on_as_sent() {
		// A NUL cannot be; which other names are valid is up to the system.
		assert_eq!(
			code(load(&command("t=s"), b"/poopterm\0kitty".to_vec())),
			"EINVAL"
		);
		assert!(load(&command("t=s"), b"/poopterm-\xff".to_vec()).is_err());
		assert!(load(&command("t=s"), Vec::new()).is_err());
	}

	/// A shared memory object of `len` bytes that are never written, so it
	/// takes no memory however large.
	#[cfg(unix)]
	fn sparse_shared_memory(name: &str, len: usize) {
		let c_name = std::ffi::CString::new(name).unwrap();
		let file = File::from(mem::shm_open(&c_name, true).unwrap());
		file.set_len(len as u64).unwrap();
	}

	#[cfg(unix)]
	#[test]
	fn shared_memory_too_large_to_transfer_is_refused_and_still_unlinked() {
		let name = format!("/poopterm-kitty-large-{}", std::process::id());
		sparse_shared_memory(&name, MAX_TRANSFER + 1);
		assert_eq!(
			code(load(&command("t=s"), name.clone().into_bytes())),
			"EFBIG"
		);
		// The client handed the object over: it is gone even though refused.
		assert_eq!(
			code(load(&command("t=s"), name.clone().into_bytes())),
			"ENOENT"
		);
		// A part of it within the limit is read.
		sparse_shared_memory(&name, MAX_TRANSFER + 1);
		let part = load(&command("t=s,O=4096,S=8"), name.into_bytes()).unwrap();
		assert_eq!(part, [0; 8]);
	}

	/// An empty file of `len` bytes, which takes no space until written.
	fn sparse_file(name: &str, len: usize) -> PathBuf {
		let path = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
		let file = File::create(&path).unwrap();
		file.set_len(len as u64).unwrap();
		path
	}

	#[test]
	fn direct_transfers_ignore_range_keys() {
		assert_eq!(
			load(&command("t=d,O=2,S=1"), b"abc".to_vec()).unwrap(),
			b"abc"
		);
		assert_eq!(load(&command("t=d,O=99"), b"abc".to_vec()).unwrap(), b"abc");
	}

	#[test]
	fn ranges_clamp_to_the_data_and_stop_at_the_transfer_limit() {
		let range = |keys: &str, len| super::range(&command(keys), len);
		assert_eq!(range("", 10).unwrap(), (0, 10));
		assert_eq!(range("O=2,S=3", 10).unwrap(), (2, 3));
		assert_eq!(range("O=8,S=5", 10).unwrap(), (8, 2));
		assert_eq!(range("O=10,S=5", 10).unwrap(), (10, 0));
		assert_eq!(range("O=99", 10).unwrap(), (10, 0));
		assert_eq!(range("O=2,S=0", 10).unwrap(), (2, 8));
		assert_eq!(range("S=11", 10).unwrap(), (0, 10));
		// Negative values are 0, and a huge offset is the end.
		assert_eq!(range("O=-1,S=-1", 10).unwrap(), (0, 10));
		assert_eq!(range("O=4294967295,S=4294967295", 10).unwrap(), (10, 0));
		assert_eq!(range("", 0).unwrap(), (0, 0));
		assert_eq!(range("O=1", 0).unwrap(), (0, 0));
		// Exactly the limit is allowed; one more is refused.
		assert_eq!(
			range(&format!("S={MAX_TRANSFER}"), MAX_TRANSFER).unwrap(),
			(0, MAX_TRANSFER)
		);
		assert_eq!(
			range(&format!("S={}", MAX_TRANSFER + 1), MAX_TRANSFER + 1)
				.unwrap_err()
				.code,
			"EFBIG"
		);
		// A range clamped by the data is small even when S is huge.
		assert_eq!(range("O=5,S=4294967295", 10).unwrap(), (5, 5));
	}

	#[test]
	fn file_ranges_are_clamped_and_oversized_ones_refused() {
		let path = sparse_file("poopterm-kitty-range", MAX_TRANSFER + 1);
		let name = path.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(code(load(&command("t=f"), name.clone())), "EFBIG");
		assert_eq!(
			code(load(
				&command(&format!("t=f,S={}", MAX_TRANSFER + 1)),
				name.clone()
			)),
			"EFBIG"
		);
		// Starting at the end leaves nothing to read, whatever S says.
		assert_eq!(
			load(
				&command(&format!("t=f,O={}", MAX_TRANSFER + 1)),
				name.clone()
			)
			.unwrap(),
			b""
		);
		assert_eq!(
			load(&command(&format!("t=f,O={MAX_TRANSFER},S=9")), name.clone()).unwrap(),
			[0]
		);
		// A part within the limit is read.
		assert_eq!(load(&command("t=f,O=4096,S=8"), name).unwrap(), [0; 8]);
		assert!(path.exists(), "t=f keeps its file");
		std::fs::remove_file(&path).unwrap();
	}

	#[test]
	fn temporary_files_are_deleted_even_when_the_read_is_refused() {
		let path = sparse_file("tty-graphics-protocol-large", MAX_TRANSFER + 1);
		let name = path.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(code(load(&command("t=t"), name)), "EFBIG");
		assert!(!path.exists(), "clients expect the file gone");
		// A marked temporary file that is already gone reports that.
		let missing = std::env::temp_dir().join(format!(
			"tty-graphics-protocol-missing-{}",
			std::process::id()
		));
		assert_eq!(
			code(load(
				&command("t=t"),
				missing.to_str().unwrap().as_bytes().to_vec()
			)),
			"ENOENT"
		);
	}

	#[test]
	fn temporary_files_are_read_by_range_and_deleted() {
		let path = temp_file("tty-graphics-protocol-range", b"0123456789");
		let name = path.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(load(&command("t=t,O=2,S=3"), name).unwrap(), b"234");
		assert!(!path.exists());
	}

	/// A new directory of ours in `parent`, for one test.
	fn directory(parent: &Path, name: &str) -> PathBuf {
		let path = parent.join(format!("{name}-{}", std::process::id()));
		std::fs::create_dir(&path).unwrap();
		#[cfg(unix)]
		set_mode(&path, 0o700);
		path
	}

	#[cfg(unix)]
	fn set_mode(path: &Path, mode: u32) {
		use std::os::unix::fs::PermissionsExt;
		std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
	}

	/// Reads `path` as a temporary file: whether it was deleted.
	fn deleted(path: &Path) -> bool {
		std::fs::write(path, b"pixels").unwrap();
		let name = path.to_str().unwrap().as_bytes().to_vec();
		assert_eq!(load(&command("t=t"), name).unwrap(), b"pixels", "{path:?}");
		!path.exists()
	}

	#[test]
	fn the_marker_counts_anywhere_in_the_path_below_a_temporary_directory() {
		// nix-shell and many programs give their children a TMPDIR of their own.
		let plain = directory(&std::env::temp_dir(), "poopterm-kitty-plain");
		assert!(deleted(&plain.join("tty-graphics-protocol-1.png")));
		assert!(!deleted(&plain.join("image.png")));
		let marked = directory(&plain, "tty-graphics-protocol");
		assert!(deleted(&marked.join("image.png")));
		assert!(deleted(&directory(&marked, "deeper").join("image.png")));
		std::fs::remove_dir_all(&plain).unwrap();
	}

	#[test]
	fn marked_files_outside_temporary_directories_are_kept() {
		let base = directory(&std::env::temp_dir(), "poopterm-kitty-places")
			.canonicalize()
			.unwrap();
		let (temporary, other) = (directory(&base, "a"), directory(&base, "b"));
		let known = [other.join("missing"), temporary.clone()];
		let inside = temporary.join("tty-graphics-protocol.png");
		assert!(is_temporary(&inside, &known));
		assert!(!is_temporary(
			&other.join("tty-graphics-protocol.png"),
			&known
		));
		// The directory itself is no file in it, nor is a name that starts alike.
		assert!(!is_temporary(
			&base.join("a-tty-graphics-protocol.png"),
			&known
		));
		assert!(!is_temporary(&inside, &[]));
		std::fs::remove_dir_all(&base).unwrap();
	}

	#[cfg(unix)]
	#[test]
	fn a_link_in_a_temporary_directory_does_not_reach_files_elsewhere() {
		let here = std::env::current_dir().unwrap().join("target");
		std::fs::create_dir_all(&here).unwrap();
		let outside = directory(&here, "poopterm-kitty-linked");
		let kept = outside.join("image.png");
		std::fs::write(&kept, b"pixels").unwrap();
		let link =
			std::env::temp_dir().join(format!("tty-graphics-protocol-link-{}", std::process::id()));
		std::os::unix::fs::symlink(&outside, &link).unwrap();
		let name = link.join("image.png").to_str().unwrap().as_bytes().to_vec();
		assert_eq!(load(&command("t=t"), name).unwrap(), b"pixels");
		assert!(kept.exists(), "the marker is only in the link's name");
		std::fs::remove_file(&link).unwrap();
		std::fs::remove_dir_all(&outside).unwrap();
	}

	#[cfg(unix)]
	#[test]
	fn files_in_a_directory_others_can_change_are_kept() {
		// Whoever can write there could swap a link in between our check and
		// the deletion, and have us delete a file of ours elsewhere.
		let shared = directory(&std::env::temp_dir(), "poopterm-kitty-shared");
		let inner = directory(&shared, "inner");
		let file = inner.join("tty-graphics-protocol.png");
		for mode in [0o777, 0o770, 0o702] {
			set_mode(&shared, mode);
			assert!(!deleted(&file), "{mode:o}");
		}
		set_mode(&shared, 0o755);
		assert!(deleted(&file));
		std::fs::remove_dir_all(&shared).unwrap();
	}

	#[test]
	fn paths_must_be_absolute_utf8_and_exist() {
		for payload in [&b""[..], b"relative/x", b"/tmp/\xff"] {
			assert_eq!(
				code(load(&command("t=f"), payload.to_vec())),
				"EINVAL",
				"{payload:?}"
			);
		}
		let missing =
			std::env::temp_dir().join(format!("poopterm-kitty-missing-{}", std::process::id()));
		assert_eq!(
			code(load(
				&command("t=f"),
				missing.to_str().unwrap().as_bytes().to_vec()
			)),
			"ENOENT"
		);
	}

	#[test]
	fn directories_are_not_read_as_files() {
		let dir = std::env::temp_dir();
		let result = load(&command("t=f"), dir.to_str().unwrap().as_bytes().to_vec());
		#[cfg(unix)]
		assert_eq!(result.unwrap_err().code, "EINVAL");
		// Windows cannot open a directory for reading at all.
		#[cfg(windows)]
		assert_eq!(result.unwrap_err().code, "EPERM");
	}

	#[cfg(windows)]
	#[test]
	fn unc_and_device_paths_are_refused_before_they_are_opened() {
		for path in [
			r"\\server\share\image.png",
			r"\\?\C:\image.png",
			r"\\.\pipe\poopterm",
			r"C:\dir\NUL",
		] {
			let error = load(&command("t=f"), path.as_bytes().to_vec()).unwrap_err();
			assert_eq!(error.code, "EINVAL", "{path}");
			assert!(
				error.message.contains("UNC and device"),
				"{path}: {}",
				error.message
			);
		}
	}

	#[cfg(not(unix))]
	#[test]
	fn shared_memory_transfers_are_unavailable() {
		for keys in ["t=s", "t=s,O=1,S=2"] {
			let error = load(&command(keys), b"/poopterm".to_vec()).unwrap_err();
			assert_eq!(error.code, "EINVAL", "{keys}");
			assert!(
				error.message.contains("not available"),
				"{keys}: {}",
				error.message
			);
		}
	}
}
