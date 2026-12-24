//! Shell integration: prompt/command markers (OSC 133), working-directory
//! reports (OSC 7), and the optional shell hooks that emit them.
#[cfg(all(test, unix))]
mod bash_command_tests;
pub(crate) mod command_line;
#[cfg(all(test, unix))]
mod continuation_tests;
#[cfg(all(test, unix))]
mod fish_tests;
#[cfg(all(test, unix))]
mod host_tests;
pub(crate) mod inject;
mod markers;
#[cfg(all(test, unix))]
mod nushell_tests;
#[cfg(all(test, windows))]
mod powershell_tests;
#[cfg(all(test, unix))]
mod tests;
#[cfg(test)]
mod uri_tests;

use std::path::PathBuf;

pub(crate) use markers::{Phase, ShellIntegration};

/// `path` percent-decoded and as text, or `None` if it is malformed, not
/// UTF-8, or holds a NUL or other control character.
pub(crate) fn decode_uri_text(path: &str) -> Option<String> {
	let mut decoded = Vec::with_capacity(path.len());
	let mut bytes = path.bytes();
	while let Some(byte) = bytes.next() {
		let byte = if byte == b'%' {
			let high = (bytes.next()? as char).to_digit(16)?;
			let low = (bytes.next()? as char).to_digit(16)?;
			(high * 16 + low) as u8
		} else {
			byte
		};
		if byte < 32 || byte == 0x7f {
			return None;
		}
		decoded.push(byte);
	}
	String::from_utf8(decoded).ok()
}

/// The path a decoded `file://` URI names: a Windows URI spells its drive
/// path with a leading slash (`/C:/Users`), which is removed, while POSIX
/// paths keep theirs.
pub(crate) fn uri_path(text: &str) -> PathBuf {
	#[cfg(windows)]
	{
		if let Some(rest) = text.strip_prefix('/')
			&& is_windows_path(rest)
		{
			return PathBuf::from(rest);
		}
	}
	PathBuf::from(text)
}

/// The absolute path a URI names, if it is one.
pub(crate) fn decode_uri_path(path: &str) -> Option<PathBuf> {
	let path = uri_path(&decode_uri_text(path)?);
	path.is_absolute().then_some(path)
}

/// Whether `text` spells a Windows path: a drive with a separator
/// (`C:\Users`, `C:/Users`) or a UNC share (`\\server\share`). Kept
/// platform-neutral so every target's tests pin the same rule.
pub(crate) fn is_windows_path(text: &str) -> bool {
	let bytes = text.as_bytes();
	let drive = bytes.len() >= 3
		&& bytes[0].is_ascii_alphabetic()
		&& bytes[1] == b':'
		&& matches!(bytes[2], b'/' | b'\\');
	drive || (text.len() >= 3 && text.starts_with(r"\\"))
}

/// Whether `text` spells a UNC share or a device path: `\\server\share`,
/// `\\?\C:\…`, `\\.\pipe\…`, or (as a `file://` URI decodes it)
/// `//server/share`. Touching one makes Windows open an SMB connection and
/// send the user's credentials to that server, so callers must copy, refuse
/// or ignore such a path without resolving it first. On Windows the reserved
/// device names (`CON`, `NUL`, `COM1`, …) count too: opening one can block
/// or misbehave where a regular file was expected.
pub(crate) fn is_unc_or_device_path(text: &str) -> bool {
	if text.starts_with(r"\\") {
		return true;
	}
	if let Some(rest) = text.strip_prefix("//")
		&& !rest.starts_with('/')
		&& rest.contains('/')
	{
		return true;
	}
	#[cfg(windows)]
	{
		let is_device = |part: &str| {
			let name = part.split('.').next().unwrap_or_default();
			// Windows counts the superscript digits as digits too: COM¹ is
			// the same device as COM1, as its naming rules say.
			let normal: String = name
				.chars()
				.map(|c| match c {
					'¹' => '1',
					'²' => '2',
					'³' => '3',
					other => other,
				})
				.collect();
			if !normal.is_ascii() {
				return false;
			}
			let upper = normal.to_ascii_uppercase();
			matches!(
				upper.as_str(),
				"CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
			) || (upper.len() == 4
				&& (upper.starts_with("COM") || upper.starts_with("LPT"))
				&& upper[3..].chars().all(|c| ('1'..='9').contains(&c)))
		};
		if text
			.split(['\\', '/'])
			.any(|part| !part.is_empty() && is_device(part))
		{
			return true;
		}
	}
	false
}

/// Returns the optional prompt hooks for `shell`, as printed by
/// `poopterm --print-shell-integration SHELL`.
pub(crate) fn script(shell: &str) -> Result<&'static str, String> {
	match shell {
		"zsh" => Ok(include_str!("../../shell-integration/zsh.zsh")),
		"bash" => Ok(include_str!("../../shell-integration/bash.sh")),
		"fish" => Ok(include_str!("../../shell-integration/fish.fish")),
		"nu" | "nushell" => Ok(include_str!("../../shell-integration/nushell.nu")),
		"powershell" | "pwsh" => Ok(include_str!("../../shell-integration/powershell.ps1")),
		_ => Err(format!(
			"unsupported shell: {shell}; choose zsh, bash, fish, nu, or powershell"
		)),
	}
}
