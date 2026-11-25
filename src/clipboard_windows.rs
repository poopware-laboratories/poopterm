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
}

#[link(name = "kernel32")]
unsafe extern "system" {
	fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
	fn GlobalLock(memory: Handle) -> *mut c_void;
	fn GlobalUnlock(memory: Handle) -> i32;
	fn GlobalFree(memory: Handle) -> Handle;
}

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

pub(super) fn write(text: &str) -> io::Result<()> {
	let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
	let bytes = units.len() * std::mem::size_of::<u16>();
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
	let units = source.cast::<u16>();
	let mut length = 0;
	loop {
		// SAFETY: `length` is within the NUL-terminated UTF-16 block.
		let ptr = unsafe { units.add(length) };
		// SAFETY: `ptr` points inside the locked clipboard block.
		let unit = unsafe { *ptr };
		if unit == 0 {
			break;
		}
		length += 1;
	}
	// SAFETY: `length` units were just counted inside the locked block.
	let slice = unsafe { std::slice::from_raw_parts(units, length) };
	let text = String::from_utf16_lossy(slice);
	// SAFETY: unlocks the clipboard block; it is the clipboard's memory.
	unsafe { GlobalUnlock(memory) };
	Ok(text)
}
