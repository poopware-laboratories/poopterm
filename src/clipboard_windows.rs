//! The Windows clipboard: `CF_UNICODETEXT` in global memory, opened for the
//! short time a read or write takes. Windows has no primary selection, so
//! both selections are the one clipboard.
#![allow(unsafe_code, reason = "Win32 clipboard and global memory calls")]

use std::{ffi::c_void, io, ptr};

type Handle = *mut c_void;

#[link(name = "user32")]
unsafe extern "system" {
	fn OpenClipboard(owner: Handle) -> i32;
	fn CloseClipboard() -> i32;
	fn EmptyClipboard() -> i32;
	fn GetClipboardData(format: u32) -> Handle;
	fn SetClipboardData(format: u32, memory: Handle) -> Handle;
	fn IsClipboardFormatAvailable(format: u32) -> i32;
	#[cfg(test)]
	fn RegisterClipboardFormatW(name: *const u16) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
	fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
	fn GlobalLock(memory: Handle) -> *mut c_void;
	fn GlobalUnlock(memory: Handle) -> i32;
	fn GlobalFree(memory: Handle) -> Handle;
	fn GlobalSize(memory: Handle) -> usize;
}

#[link(name = "shell32")]
unsafe extern "system" {
	fn ShellExecuteW(
		window: Handle,
		verb: *const u16,
		file: *const u16,
		parameters: *const u16,
		directory: *const u16,
		show: i32,
	) -> Handle;
}

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;
/// A clipboard text larger than this is refused instead of allocating it:
/// another program owns the block, and the size is not trusted.
const MAX_CLIPBOARD_BYTES: usize = 64 << 20;

pub(super) fn write(text: &str) -> io::Result<()> {
	// Check the upper bound before allocating the UTF-16 copy.
	if text
		.len()
		.saturating_mul(std::mem::size_of::<u16>())
		.saturating_add(std::mem::size_of::<u16>())
		> MAX_CLIPBOARD_BYTES
	{
		return Err(too_large());
	}
	let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
	let bytes = units.len() * std::mem::size_of::<u16>();
	if bytes > MAX_CLIPBOARD_BYTES {
		return Err(too_large());
	}
	// SAFETY: opens the clipboard for this thread; takes no memory.
	if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
		return Err(io::Error::last_os_error());
	}
	let result = write_open(&units, bytes);
	// SAFETY: closes the clipboard opened just above.
	unsafe { CloseClipboard() };
	result
}

fn write_open(units: &[u16], bytes: usize) -> io::Result<()> {
	// SAFETY: empties the clipboard we opened.
	if unsafe { EmptyClipboard() } == 0 {
		return Err(io::Error::last_os_error());
	}
	// SAFETY: allocates movable global memory of `bytes`, owned by us.
	let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) };
	if memory.is_null() {
		return Err(io::Error::last_os_error());
	}
	// SAFETY: locks the allocation we just made.
	let destination = unsafe { GlobalLock(memory) };
	if destination.is_null() {
		// SAFETY: frees the allocation we still own.
		unsafe { GlobalFree(memory) };
		return Err(io::Error::last_os_error());
	}
	// SAFETY: the block holds `units.len()` UTF-16 units and is ours.
	unsafe { ptr::copy_nonoverlapping(units.as_ptr(), destination.cast::<u16>(), units.len()) };
	// SAFETY: unlocks the block; the clipboard takes it on success below.
	unsafe { GlobalUnlock(memory) };
	// SAFETY: hands the block to the open clipboard.
	if unsafe { SetClipboardData(CF_UNICODETEXT, memory) }.is_null() {
		// SAFETY: the clipboard refused it, so we still own the block.
		unsafe { GlobalFree(memory) };
		return Err(io::Error::last_os_error());
	}
	Ok(())
}

pub(super) fn read() -> io::Result<String> {
	// SAFETY: opens the clipboard for this thread; takes no memory.
	if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
		return Err(io::Error::last_os_error());
	}
	let result = read_open();
	// SAFETY: closes the clipboard opened just above.
	unsafe { CloseClipboard() };
	result
}

fn read_open() -> io::Result<String> {
	// SAFETY: asks whether a format is present; takes no memory.
	if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
		return Ok(String::new());
	}
	// SAFETY: gets a handle the clipboard owns; it stays valid while open.
	let memory = unsafe { GetClipboardData(CF_UNICODETEXT) };
	if memory.is_null() {
		return Err(io::Error::last_os_error());
	}
	// SAFETY: locks the clipboard block while we copy out of it.
	let source = unsafe { GlobalLock(memory) };
	if source.is_null() {
		return Err(io::Error::last_os_error());
	}
	// Another program's block is not guaranteed to be NUL-terminated inside
	// its allocation, so the scan is bounded by the block's own size.
	// SAFETY: asks the size of the locked clipboard block we hold.
	let capacity = match clipboard_units(unsafe { GlobalSize(memory) }) {
		Ok(capacity) => capacity,
		Err(error) => {
			// SAFETY: unlocks the clipboard block; it is the clipboard's memory.
			unsafe { GlobalUnlock(memory) };
			return Err(error);
		}
	};
	// SAFETY: `capacity` UTF-16 units are inside the locked block.
	let slice = unsafe { std::slice::from_raw_parts(source.cast::<u16>(), capacity) };
	let text = String::from_utf16_lossy(&slice[..bounded_len(slice)]);
	// SAFETY: unlocks the clipboard block; it is the clipboard's memory.
	unsafe { GlobalUnlock(memory) };
	Ok(text)
}

/// The number of UTF-16 units in a clipboard block of `bytes` bytes, or an
/// error when it is larger than [`MAX_CLIPBOARD_BYTES`].
fn clipboard_units(bytes: usize) -> io::Result<usize> {
	if bytes > MAX_CLIPBOARD_BYTES {
		return Err(too_large());
	}
	Ok(bytes / std::mem::size_of::<u16>())
}

fn too_large() -> io::Error {
	io::Error::other("clipboard text is too large")
}

/// The text in a clipboard block: up to its NUL terminator, never past
/// the units the block holds.
fn bounded_len(units: &[u16]) -> usize {
	units
		.iter()
		.position(|&unit| unit == 0)
		.unwrap_or(units.len())
}

/// Opens `target` with its associated application, through the shell —
/// never through `cmd.exe`, whose parser would read `&`, `|`, `%VAR%` and
/// friends in a link target a program printed.
pub(super) fn open_external(target: &str) -> io::Result<()> {
	// `wide` would end the string at the NUL, opening a different target.
	if target.contains('\0') {
		return Err(io::Error::from(io::ErrorKind::InvalidInput));
	}
	let verb = wide("open");
	let file = wide(target);
	// SAFETY: both strings are NUL-terminated UTF-16 owned by this call;
	// null parameters and directory take no memory.
	let result = unsafe {
		ShellExecuteW(
			ptr::null_mut(),
			verb.as_ptr(),
			file.as_ptr(),
			ptr::null(),
			ptr::null(),
			1,
		)
	};
	// ShellExecute reports success only above 32.
	if (result as isize) <= 32 {
		Err(io::Error::other(format!(
			"ShellExecuteW failed for {target:?}: {result:p}"
		)))
	} else {
		Ok(())
	}
}

fn wide(text: &str) -> Vec<u16> {
	text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
	use super::{
		CF_UNICODETEXT, CloseClipboard, EmptyClipboard, GMEM_MOVEABLE, GlobalAlloc, GlobalFree,
		GlobalLock, GlobalUnlock, IsClipboardFormatAvailable, MAX_CLIPBOARD_BYTES, OpenClipboard,
		RegisterClipboardFormatW, SetClipboardData, bounded_len, clipboard_units, open_external, read,
		wide, write,
	};
	use std::{io, ptr};

	#[test]
	fn the_scan_stops_at_the_nul_or_the_end_of_the_block() {
		assert_eq!(bounded_len(&[]), 0);
		assert_eq!(bounded_len(&[0]), 0);
		assert_eq!(bounded_len(&[b'a' as u16, 0, b'b' as u16]), 1);
		assert_eq!(bounded_len(&[b'a' as u16, b'b' as u16]), 2);
	}

	#[test]
	fn wide_strings_are_nul_terminated_utf16() {
		assert_eq!(wide(""), [0]);
		assert_eq!(wide("ab"), [b'a' as u16, b'b' as u16, 0]);
		assert_eq!(wide("é"), [0xe9, 0]);
	}

	#[test]
	fn wide_strings_encode_surrogate_pairs_and_keep_embedded_nuls() {
		assert_eq!(wide("𝄞"), [0xD834, 0xDD1E, 0]);
		assert_eq!(wide("a\0b"), [b'a' as u16, 0, b'b' as u16, 0]);
	}

	/// Runs `attempt` until it succeeds or the clipboard stays busy for a
	/// second: another program can hold it for a moment.
	fn with_retries<T>(mut attempt: impl FnMut() -> io::Result<T>) -> Option<T> {
		(0..20).find_map(|_| match attempt() {
			Ok(value) => Some(value),
			Err(_) => {
				std::thread::sleep(std::time::Duration::from_millis(50));
				None
			}
		})
	}

	/// The clipboard is one per session: tests that use it take turns.
	fn clipboard_tests() -> std::sync::MutexGuard<'static, ()> {
		static TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
		TESTS
			.lock()
			.unwrap_or_else(|poisoned| poisoned.into_inner())
	}

	/// Puts `text` back, as text, after a test changed the clipboard.
	fn restore(text: &str) {
		let _ = with_retries(|| write(text));
	}

	/// `units` as the bytes a clipboard block holds.
	fn utf16_bytes(units: &[u16]) -> Vec<u8> {
		units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
	}

	/// Puts `bytes` on the clipboard as `format`, as another program would.
	fn put_raw(format: u32, bytes: &[u8]) -> io::Result<()> {
		// SAFETY: opens the clipboard for this thread; takes no memory.
		if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
			return Err(io::Error::last_os_error());
		}
		let result = put_raw_open(format, bytes);
		// SAFETY: closes the clipboard opened just above.
		unsafe { CloseClipboard() };
		result
	}

	fn put_raw_open(format: u32, bytes: &[u8]) -> io::Result<()> {
		// SAFETY: empties the clipboard we opened.
		if unsafe { EmptyClipboard() } == 0 {
			return Err(io::Error::last_os_error());
		}
		// SAFETY: allocates movable global memory of `bytes.len()`, ours.
		let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
		if memory.is_null() {
			return Err(io::Error::last_os_error());
		}
		// SAFETY: locks the allocation just made.
		let destination = unsafe { GlobalLock(memory) };
		if destination.is_null() {
			// SAFETY: frees the allocation we still own.
			unsafe { GlobalFree(memory) };
			return Err(io::Error::last_os_error());
		}
		// SAFETY: the block holds `bytes.len()` bytes and is ours.
		unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), destination.cast::<u8>(), bytes.len()) };
		// SAFETY: unlocks the block; the clipboard takes it on success below.
		unsafe { GlobalUnlock(memory) };
		// SAFETY: hands the block to the open clipboard.
		if unsafe { SetClipboardData(format, memory) }.is_null() {
			// SAFETY: the clipboard refused it, so we still own the block.
			unsafe { GlobalFree(memory) };
			return Err(io::Error::last_os_error());
		}
		Ok(())
	}

	/// [`put_raw`] once the clipboard is free; false when it stays busy.
	fn put(format: u32, bytes: &[u8]) -> bool {
		with_retries(|| put_raw(format, bytes)).is_some()
	}

	#[test]
	fn text_written_to_the_clipboard_reads_back() {
		let _clipboard = clipboard_tests();
		// Reading first skips the test where no clipboard can be opened.
		let Some(previous) = with_retries(read) else {
			return;
		};
		let text = "poopterm: héllo ☃ 𝄞 ".repeat(500);
		if with_retries(|| write(&text)).is_none() {
			return;
		}
		assert_eq!(with_retries(read).as_deref(), Some(text.as_str()));
		// Empty text is just the terminator, and reads back empty.
		if with_retries(|| write("")).is_some() {
			assert_eq!(with_retries(read).as_deref(), Some(""));
		}
		// Put back what was there, as text.
		let _ = with_retries(|| write(&previous));
	}

	#[test]
	fn huge_text_round_trips() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		let unit = "poopterm: héllo ☃ 𝄞 南 ";
		let text = unit.repeat((256 << 10) / unit.len());
		assert!(text.len() >= 128 << 10);
		if with_retries(|| write(&text)).is_none() {
			return;
		}
		assert_eq!(with_retries(read).as_deref(), Some(text.as_str()));
		restore(&previous);
	}

	#[test]
	fn an_embedded_nul_ends_the_text_read_back() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		if with_retries(|| write("before\0after")).is_none() {
			return;
		}
		// A clipboard block is NUL-terminated: what follows the first NUL is
		// not part of the string, as for any other program's block.
		assert_eq!(with_retries(read).as_deref(), Some("before"));
		restore(&previous);
	}

	#[test]
	fn a_text_that_is_only_a_nul_reads_back_empty() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		// The first NUL is the terminator, so a block holding nothing else
		// is empty text, as an empty write is.
		if with_retries(|| write("\0")).is_some() {
			assert_eq!(with_retries(read).as_deref(), Some(""));
		}
		restore(&previous);
	}

	#[test]
	fn a_multiline_selection_round_trips_exactly() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		// What copying a selection writes: the lines as they are on screen,
		// endings and trailing blanks kept.
		let selection = "first line\r\nsecond line\r\n\tindented  \r\n";
		if with_retries(|| write(selection)).is_none() {
			return;
		}
		assert_eq!(with_retries(read).as_deref(), Some(selection));
		restore(&previous);
	}

	#[test]
	fn mixed_line_endings_round_trip_exactly() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		// CF_UNICODETEXT is not converted like CF_TEXT: a lone LF or CR stays
		// as written, next to CRLF and blank lines.
		let text = "crlf\r\nlf\ncr\r\n\r\nlast line\n";
		if with_retries(|| write(text)).is_some() {
			assert_eq!(with_retries(read).as_deref(), Some(text));
		}
		restore(&previous);
	}

	#[test]
	fn reading_another_format_gives_empty_text() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		// A private format: unlike CF_TEXT, Windows has nothing to convert
		// it to, so there is no CF_UNICODETEXT to read.
		let name = wide("PooptermTestFormat");
		// SAFETY: registers a name for this process; the name outlives the call.
		let format = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
		assert_ne!(format, 0);
		if put(format, b"not text") {
			assert_eq!(read().unwrap(), "");
		}
		restore(&previous);
	}

	#[test]
	fn invalid_utf16_from_another_program_is_replaced() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		// An unpaired high surrogate, then a character and the terminator.
		let units = [0xD800u16, b'x' as u16, 0];
		if put(CF_UNICODETEXT, &utf16_bytes(&units)) {
			assert_eq!(read().unwrap(), "\u{FFFD}x");
		}
		restore(&previous);
	}

	/// Claims `CF_UNICODETEXT` with no data: Windows asks the owner to
	/// render it when it is read.
	fn claim_delayed_text() -> io::Result<()> {
		// SAFETY: opens the clipboard for this thread; takes no memory.
		if unsafe { OpenClipboard(ptr::null_mut()) } == 0 {
			return Err(io::Error::last_os_error());
		}
		let result = claim_delayed_text_open();
		// SAFETY: closes the clipboard opened just above.
		unsafe { CloseClipboard() };
		result
	}

	fn claim_delayed_text_open() -> io::Result<()> {
		// SAFETY: empties the clipboard we opened.
		if unsafe { EmptyClipboard() } == 0 {
			return Err(io::Error::last_os_error());
		}
		// SAFETY: claims the format for delayed rendering; no memory changes
		// hands.
		let _ = unsafe { SetClipboardData(CF_UNICODETEXT, ptr::null_mut()) };
		Ok(())
	}

	#[test]
	fn a_delayed_block_that_cannot_render_is_an_error() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		if with_retries(claim_delayed_text).is_some() {
			// Reading asks the owner to render the block; this owner has no
			// window to answer, so the read fails instead of returning a
			// block that is not there.
			assert!(read().is_err());
		}
		// Emptying the clipboard for the text drops the unrendered claim.
		restore(&previous);
	}

	#[test]
	fn another_programs_ansi_text_is_converted() {
		// CF_TEXT is converted to CF_UNICODETEXT by Windows itself, in the
		// system code page; plain ASCII means the same in all of them.
		const CF_TEXT: u32 = 1;
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		if put(CF_TEXT, b"ansi text\0") {
			assert_eq!(read().unwrap(), "ansi text");
		}
		restore(&previous);
	}

	#[test]
	fn writing_again_replaces_the_text() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		if with_retries(|| write("first")).is_some() && with_retries(|| write("second")).is_some() {
			assert_eq!(with_retries(read).as_deref(), Some("second"));
		}
		restore(&previous);
	}

	#[test]
	fn a_written_text_is_offered_as_unicode_text() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		if with_retries(|| write("offered")).is_some() {
			// SAFETY: asks whether a format is present; takes no memory.
			assert_ne!(unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }, 0);
		}
		restore(&previous);
	}

	#[test]
	fn an_empty_write_still_offers_unicode_text() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		if with_retries(|| write("")).is_some() {
			// The terminator alone is a text block, not an empty clipboard.
			// SAFETY: asks whether a format is present; takes no memory.
			assert_ne!(unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }, 0);
			assert_eq!(with_retries(read).as_deref(), Some(""));
		}
		restore(&previous);
	}

	#[test]
	fn a_target_with_an_embedded_nul_is_refused() {
		let error = open_external("https://example.com/\0evil").unwrap_err();
		assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
	}

	#[test]
	fn a_clipboard_block_is_bounded_before_it_is_read() {
		assert_eq!(clipboard_units(0).unwrap(), 0);
		assert_eq!(clipboard_units(2).unwrap(), 1);
		assert_eq!(clipboard_units(3).unwrap(), 1, "a partial unit is ignored");
		assert_eq!(
			clipboard_units(MAX_CLIPBOARD_BYTES).unwrap(),
			MAX_CLIPBOARD_BYTES / 2
		);
		let error = clipboard_units(MAX_CLIPBOARD_BYTES + 2).unwrap_err();
		assert!(error.to_string().contains("too large"), "{error}");
	}

	#[test]
	fn a_text_too_large_to_copy_is_refused_before_the_clipboard_is_opened() {
		let text = "x".repeat(MAX_CLIPBOARD_BYTES / 2 + 1);
		let error = write(&text).unwrap_err();
		assert!(error.to_string().contains("too large"), "{error}");
	}

	#[test]
	fn text_after_the_terminator_in_another_block_is_ignored() {
		let _clipboard = clipboard_tests();
		let Some(previous) = with_retries(read) else {
			return;
		};
		// Another program's block can hold more than its string: only the
		// units before the first terminator are text.
		let units = [b'a' as u16, b'b' as u16, 0, b'c' as u16, 0];
		if put(CF_UNICODETEXT, &utf16_bytes(&units)) {
			assert_eq!(read().unwrap(), "ab");
		}
		restore(&previous);
	}
}

#[cfg(test)]
mod hardening_tests {
	use super::*;

	#[test]
	fn the_clipboard_limit_is_in_whole_utf16_units() {
		assert_eq!(clipboard_units(0).unwrap(), 0);
		assert_eq!(clipboard_units(1).unwrap(), 0);
		assert_eq!(clipboard_units(2).unwrap(), 1);
		assert_eq!(clipboard_units(3).unwrap(), 1);
		assert_eq!(clipboard_units(4).unwrap(), 2);
	}

	#[test]
	fn an_exactly_limit_sized_block_is_allowed() {
		let units = clipboard_units(MAX_CLIPBOARD_BYTES).unwrap();
		assert_eq!(units * 2, MAX_CLIPBOARD_BYTES);
	}

	#[test]
	fn a_block_one_unit_past_the_limit_is_refused() {
		let error = clipboard_units(MAX_CLIPBOARD_BYTES + 1).unwrap_err();
		assert_eq!(error.kind(), io::ErrorKind::Other);
		assert!(error.to_string().contains("too large"));
	}

	#[test]
	fn the_check_does_not_overflow_near_usize_max() {
		assert!(clipboard_units(usize::MAX).is_err());
	}

	#[test]
	fn every_nul_position_in_an_external_target_is_refused() {
		for target in ["\0https://example.com", "https://example.com/\0", "a\0b"] {
			let error = open_external(target).unwrap_err();
			assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{target:?}");
		}
	}
}
