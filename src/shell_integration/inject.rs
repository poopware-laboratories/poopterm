//! Loading the hooks automatically, without editing the user's startup files.
//!
//! - zsh: `ZDOTDIR` points at a loader `.zshenv` that restores the user's
//!   `ZDOTDIR`, runs their `.zshenv`, and sources the hooks; zsh then reads
//!   the user's `.zprofile` and `.zshrc` as usual.
//! - fish: a `vendor_conf.d` script found through `XDG_DATA_DIRS`, which
//!   removes its directory from `XDG_DATA_DIRS` again.
//! - bash: `--rcfile` loads login startup files and then the hooks.
//! - nushell: a vendor autoload script found through `XDG_DATA_DIRS`, run
//!   after `config.nu`, which removes its directory again as fish's does.
//! - PowerShell: `-NoExit -Command` dot-sources the hooks after the user's
//!   profile, then leaves the session interactive.
use std::{ffi::OsString, fs, io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)] // PowerShell ends with the enum's name.
pub(crate) enum Shell {
	Zsh,
	Fish,
	Bash,
	Nu,
	/// PowerShell and pwsh: no login flag, and the profile loads itself.
	PowerShell,
	/// `cmd.exe`: no login flag either.
	Cmd,
	Other,
}

impl Shell {
	/// Recognizes a shell from its path, e.g. `/usr/bin/zsh`.
	pub(crate) fn from_path(path: &str) -> Self {
		let name = Path::new(path).file_name().and_then(|name| name.to_str());
		match name {
			Some("zsh") => Self::Zsh,
			Some("fish") => Self::Fish,
			Some("bash") => Self::Bash,
			Some("nu") => Self::Nu,
			Some(name)
				if ["powershell", "powershell.exe", "pwsh", "pwsh.exe"]
					.iter()
					.any(|known| name.eq_ignore_ascii_case(known)) =>
			{
				Self::PowerShell
			}
			Some(name)
				if ["cmd", "cmd.exe"]
					.iter()
					.any(|known| name.eq_ignore_ascii_case(known)) =>
			{
				Self::Cmd
			}
			_ => Self::Other,
		}
	}
}

/// Writes the loader files under `dir`, rewriting only files that changed.
pub(crate) fn install_scripts(dir: &Path) -> io::Result<()> {
	let fish = include_str!("../../shell-integration/fish-loader.fish").to_owned()
		+ include_str!("../../shell-integration/fish.fish");
	for (path, contents) in [
		(
			dir.join("zsh/.zshenv"),
			include_str!("../../shell-integration/zshenv-loader.zsh").to_owned(),
		),
		(
			dir.join("zsh/poopterm.zsh"),
			include_str!("../../shell-integration/zsh.zsh").to_owned(),
		),
		(dir.join("fish/fish/vendor_conf.d/poopterm.fish"), fish),
		(
			dir.join("bash/rcfile.sh"),
			include_str!("../../shell-integration/bash-loader.sh").to_owned()
				+ include_str!("../../shell-integration/bash.sh"),
		),
		(
			dir.join("nu/nushell/vendor/autoload/poopterm.nu"),
			include_str!("../../shell-integration/nushell-loader.nu").to_owned()
				+ include_str!("../../shell-integration/nushell.nu"),
		),
		(
			dir.join("powershell/poopterm.ps1"),
			include_str!("../../shell-integration/powershell.ps1").to_owned(),
		),
	] {
		if fs::read_to_string(&path).is_ok_and(|current| current == contents) {
			continue;
		}
		fs::create_dir_all(path.parent().expect("loader paths have parents"))?;
		fs::write(&path, contents)?;
	}
	Ok(())
}

/// Environment variables that make `shell` load the hooks from `dir`
/// (as written by [`install_scripts`]). `lookup` reads the current environment.
pub(crate) fn injection_env(
	shell: Shell,
	dir: &Path,
	lookup: impl Fn(&str) -> Option<OsString>,
) -> Vec<(String, OsString)> {
	match shell {
		Shell::Zsh => {
			let mut env = vec![("ZDOTDIR".to_owned(), dir.join("zsh").into_os_string())];
			if let Some(original) = lookup("ZDOTDIR") {
				env.push(("POOPTERM_ORIG_ZDOTDIR".to_owned(), original));
			}
			env
		}
		Shell::Fish => data_dir_first(dir.join("fish"), "POOPTERM_FISH_DATA_DIR", lookup),
		Shell::Nu => data_dir_first(dir.join("nu"), "POOPTERM_NU_DATA_DIR", lookup),
		Shell::Bash => vec![(
			"POOPTERM_BASH_RCFILE".to_owned(),
			dir.join("bash/rcfile.sh").into_os_string(),
		)],
		Shell::PowerShell => vec![(
			"POOPTERM_POWERSHELL_SCRIPT".to_owned(),
			dir.join("powershell/poopterm.ps1").into_os_string(),
		)],
		Shell::Other | Shell::Cmd => Vec::new(),
	}
}

/// Puts `data` first in `XDG_DATA_DIRS`, and names it in `marker` for the
/// loader that takes it out again.
fn data_dir_first(
	data: std::path::PathBuf,
	marker: &str,
	lookup: impl Fn(&str) -> Option<OsString>,
) -> Vec<(String, OsString)> {
	let data = data.into_os_string();
	let mut dirs = data.clone();
	dirs.push(":");
	dirs.push(lookup("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()));
	vec![
		("XDG_DATA_DIRS".to_owned(), dirs),
		(marker.to_owned(), data),
	]
}

/// Prepares automatic loading for `shell_path` per the `shell_integration`
/// setting (`auto`, the default, or `off`), returning the variables to set.
pub(crate) fn prepare(shell_path: &str, setting: Option<&str>) -> Vec<(String, OsString)> {
	if setting.is_some_and(|value| value.trim() == "off") {
		return Vec::new();
	}
	let shell = Shell::from_path(shell_path);
	let Some(dir) = crate::config::data_dir().map(|dir| dir.join("shell-integration")) else {
		return Vec::new();
	};
	if matches!(shell, Shell::Other | Shell::Cmd) || install_scripts(&dir).is_err() {
		return Vec::new();
	}
	injection_env(shell, &dir, |name| std::env::var_os(name))
}

/// Bash ignores --rcfile in login mode. The loader reads login startup files
/// itself; other shells, and disabled integration, retain the normal -l path.
/// PowerShell and `cmd.exe` have no login-shell flag: PowerShell reads `-l`
/// as a command name, fails, and exits, so both start bare. PowerShell instead
/// dot-sources the hooks named in `POOPTERM_POWERSHELL_SCRIPT` from the
/// environment (never interpolated into the command) after its profile, and
/// `-NoExit` keeps it interactive.
pub(crate) fn shell_args(shell: Shell, env: &[(String, OsString)]) -> Vec<OsString> {
	if shell == Shell::Bash
		&& let Some((_, path)) = env.iter().find(|(key, _)| key == "POOPTERM_BASH_RCFILE")
	{
		return vec!["--rcfile".into(), path.clone(), "-i".into()];
	}
	if shell == Shell::PowerShell
		&& env
			.iter()
			.any(|(key, _)| key == "POOPTERM_POWERSHELL_SCRIPT")
	{
		return vec![
			"-NoExit".into(),
			"-Command".into(),
			". $env:POOPTERM_POWERSHELL_SCRIPT".into(),
		];
	}
	if matches!(shell, Shell::PowerShell | Shell::Cmd) {
		return Vec::new();
	}
	vec!["-l".into()]
}

#[cfg(test)]
#[path = "windows_shell_tests.rs"]
mod windows_tests;
