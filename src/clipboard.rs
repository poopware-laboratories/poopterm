//! System clipboard and URL opening through platform helper programs, or
//! the Windows clipboard directly.
use crate::term::clipboard::ClipboardWrite;
#[cfg(unix)]
use crate::term::clipboard::Selection;
#[cfg(all(unix, not(target_os = "macos")))]
use std::env;
#[cfg(windows)]
#[path = "clipboard_windows.rs"]
mod windows;
#[cfg(unix)]
use std::process::Command;
use std::thread;
#[cfg(unix)]
use std::{io::Write, process::Stdio};

#[cfg(unix)]
pub(crate) fn clipboard_write_with(
	program: &str,
	args: &[&str],
	text: &str,
) -> std::io::Result<()> {
	write_bytes_with(program, args, text.as_bytes())
}

#[cfg(unix)]
fn write_bytes_with(program: &str, args: &[&str], data: &[u8]) -> std::io::Result<()> {
	let mut child = Command::new(program)
		.args(args)
		.stdin(Stdio::piped())
		.spawn()?;
	child.stdin.take().unwrap().write_all(data)?;
	let status = child.wait()?;
	if status.success() {
		Ok(())
	} else {
		Err(std::io::Error::other(format!(
			"{program} exited with {status}"
		)))
	}
}

#[cfg(unix)]
pub(crate) fn clipboard_read_with(program: &str, args: &[&str]) -> std::io::Result<String> {
	let output = Command::new(program).args(args).output()?;
	if output.status.success() {
		Ok(String::from_utf8_lossy(&output.stdout).into_owned())
	} else {
		Err(std::io::Error::other(format!(
			"{program} exited with {}",
			output.status
		)))
	}
}

#[cfg(target_os = "macos")]
pub(crate) fn open_external(target: &str) -> std::io::Result<()> {
	let mut child = Command::new("open").arg(target).spawn()?;
	thread::spawn(move || {
		let _ = child.wait();
	});
	Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn open_external(target: &str) -> std::io::Result<()> {
	let mut child = Command::new("xdg-open").arg(target).spawn()?;
	thread::spawn(move || {
		let _ = child.wait();
	});
	Ok(())
}

#[cfg(windows)]
pub(crate) fn open_external(target: &str) -> std::io::Result<()> {
	windows::open_external(target)
}

#[cfg(target_os = "macos")]
pub(crate) fn clipboard_write(text: &str) -> std::io::Result<()> {
	clipboard_write_with("pbcopy", &[], text)
}

#[cfg(target_os = "macos")]
pub(crate) fn clipboard_read() -> std::io::Result<String> {
	clipboard_read_with("pbpaste", &[])
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn clipboard_write(text: &str) -> std::io::Result<()> {
	if env::var_os("WAYLAND_DISPLAY").is_some()
		&& let Ok(()) = clipboard_write_with("wl-copy", &[], text)
	{
		return Ok(());
	}
	clipboard_write_with("xclip", &["-selection", "clipboard"], text)
		.or_else(|_| clipboard_write_with("xsel", &["--clipboard", "--input"], text))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn clipboard_read() -> std::io::Result<String> {
	if env::var_os("WAYLAND_DISPLAY").is_some()
		&& let Ok(text) = clipboard_read_with("wl-paste", &["--no-newline"])
	{
		return Ok(text);
	}
	clipboard_read_with("xclip", &["-selection", "clipboard", "-o"])
		.or_else(|_| clipboard_read_with("xsel", &["--clipboard", "--output"]))
}

#[cfg(windows)]
pub(crate) fn clipboard_write(text: &str) -> std::io::Result<()> {
	windows::write(text)
}

#[cfg(windows)]
pub(crate) fn clipboard_read() -> std::io::Result<String> {
	windows::read()
}

/// Performs a clipboard write a program requested (OSC 52 or 5522) on a
/// helper thread, so a slow helper program never stalls the UI.
pub(crate) fn write_from_program(write: ClipboardWrite) {
	thread::spawn(move || {
		if let Err(error) = write_selection(&write) {
			crate::warnings::warning!("clipboard write from a program failed: {error}");
		}
	});
}

/// Helper programs take one type per write: plain text when offered, else
/// the first type.
fn preferred(write: &ClipboardWrite) -> Option<(&str, &[u8])> {
	let text = |mime: &str| mime == "text/plain" || mime.starts_with("text/plain;");
	write
		.items
		.iter()
		.find(|(mime, _)| text(mime))
		.or(write.items.first())
		.map(|(mime, data)| (mime.as_str(), &data[..]))
}

#[cfg(target_os = "macos")]
fn write_selection(write: &ClipboardWrite) -> std::io::Result<()> {
	match preferred(write) {
		// macOS has no primary selection; pbcopy takes text only.
		Some((mime, data))
			if write.selection == Selection::Clipboard && mime.starts_with("text/plain") =>
		{
			write_bytes_with("pbcopy", &[], data)
		}
		Some(_) => Err(std::io::Error::other(
			"only plain text can be copied on macOS",
		)),
		None => Ok(()),
	}
}

#[cfg(all(unix, not(target_os = "macos")))]
fn write_selection(write: &ClipboardWrite) -> std::io::Result<()> {
	let Some((mime, data)) = preferred(write) else {
		return Ok(());
	};
	let primary = write.selection == Selection::Primary;
	if env::var_os("WAYLAND_DISPLAY").is_some() {
		let mut args = vec!["--type", mime];
		if primary {
			args.push("--primary");
		}
		if let Ok(()) = write_bytes_with("wl-copy", &args, data) {
			return Ok(());
		}
	}
	let selection = if primary { "primary" } else { "clipboard" };
	write_bytes_with("xclip", &["-selection", selection, "-t", mime], data).or_else(|error| {
		if mime.starts_with("text/plain") {
			let selection = if primary { "--primary" } else { "--clipboard" };
			write_bytes_with("xsel", &[selection, "--input"], data)
		} else {
			Err(error)
		}
	})
}

#[cfg(windows)]
fn write_selection(write: &ClipboardWrite) -> std::io::Result<()> {
	let Some((mime, data)) = preferred(write) else {
		return Ok(());
	};
	if !mime.starts_with("text/plain") {
		return Err(std::io::Error::other(
			"only plain text can be copied on Windows",
		));
	}
	windows::write(&String::from_utf8_lossy(data))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::term::clipboard::Selection;
	use std::sync::Arc;

	fn sample(items: &[(&str, &[u8])]) -> ClipboardWrite {
		ClipboardWrite {
			selection: Selection::Clipboard,
			items: items
				.iter()
				.map(|(mime, data)| (mime.to_string(), Arc::from(*data)))
				.collect(),
		}
	}

	#[test]
	fn a_plain_text_item_is_preferred_over_earlier_types() {
		let write = sample(&[("image/png", b"png"), ("text/plain", b"plain")]);
		assert_eq!(preferred(&write), Some(("text/plain", &b"plain"[..])));
	}

	#[test]
	fn a_text_type_with_parameters_counts_as_plain_text() {
		let write = sample(&[
			("application/octet-stream", b"raw"),
			("text/plain;charset=utf-8", b"text"),
		]);
		assert_eq!(
			preferred(&write),
			Some(("text/plain;charset=utf-8", &b"text"[..]))
		);
	}

	#[test]
	fn the_first_text_item_wins_among_several() {
		let write = sample(&[("text/plain", b"one"), ("text/plain;charset=utf-8", b"two")]);
		assert_eq!(preferred(&write), Some(("text/plain", &b"one"[..])));
	}

	#[test]
	fn without_text_the_first_item_is_taken_and_none_for_nothing() {
		let write = sample(&[("image/png", b"png"), ("image/jpeg", b"jpg")]);
		assert_eq!(preferred(&write), Some(("image/png", &b"png"[..])));
		assert_eq!(preferred(&sample(&[])), None);
	}

	#[cfg(windows)]
	#[test]
	fn a_program_write_offers_only_text_to_the_windows_clipboard() {
		// Nothing to write succeeds; a non-text type is refused before the
		// clipboard is touched.
		assert!(write_selection(&sample(&[])).is_ok());
		let error = write_selection(&sample(&[("image/png", b"png")])).unwrap_err();
		assert!(error.to_string().contains("only plain text"), "{error}");
	}
}
