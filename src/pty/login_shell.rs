//! Which shell a new tab runs: `$SHELL` when it names one that exists, else
//! the login shell from the account database (what `chsh` sets), else
//! `/bin/sh`. A program started from the Dock or Finder has no `$SHELL`.
//! On Windows there is no account shell: `$SHELL` when usable, else
//! PowerShell, else `%COMSPEC%` (`cmd.exe`).

/// The shell to run. `usable` says whether a path can be started.
#[cfg(unix)]
pub(super) fn choose(
	env: Option<&str>,
	account: Option<&str>,
	usable: impl Fn(&str) -> bool,
) -> String {
	// Only absolute paths: a bare name would be found in the current directory.
	let good = |path: &&str| path.starts_with('/') && usable(path);
	[env, account]
		.into_iter()
		.flatten()
		.find(good)
		.unwrap_or("/bin/sh")
		.to_string()
}

/// The login shell the account database lists for the current user.
#[cfg(unix)]
pub(super) fn account_shell() -> Option<String> {
	crate::sys::user::shell(crate::platform::uid())
}

/// The shell to run on Windows. `usable` says whether a path can be started.
/// PowerShell comes before `%COMSPEC%`: there both `ls` and `dir` list a
/// directory, while `cmd.exe` knows only `dir`.
#[cfg(windows)]
pub(super) fn choose_windows(
	env: Option<&str>,
	powershell: Option<&str>,
	comspec: Option<&str>,
	usable: impl Fn(&str) -> bool,
) -> String {
	[env, powershell, comspec]
		.into_iter()
		.flatten()
		// A bare or relative name would be found in the current directory
		// by CreateProcessW. Resolve those before choosing instead.
		.find(|path| local_absolute(std::path::Path::new(path)) && usable(path))
		.unwrap_or("cmd.exe")
		.to_string()
}

/// An absolute, local path, or `None`. UNC and device paths are refused:
/// checking whether one is a file can make Windows contact a server or open
/// a device.
#[cfg(windows)]
fn local_absolute(path: &std::path::Path) -> bool {
	path.is_absolute() && !crate::shell_integration::is_unc_or_device_path(&path.to_string_lossy())
}

/// Resolve a configured program to an absolute path. A bare name is looked
/// up only in the absolute entries of `PATH`, never in the current directory;
/// a relative path with a separator is not a shell at all.
#[cfg(windows)]
fn resolve_program(path: &str) -> Option<String> {
	let path = std::path::Path::new(path);
	if !local_absolute(path) && path.components().count() != 1 {
		return None;
	}
	if path.is_absolute() {
		return local_absolute(path)
			.then(|| path.is_file())
			.filter(|exists| *exists)
			.map(|_| path.to_string_lossy().into_owned());
	}
	let paths = std::env::var_os("PATH")?;
	std::env::split_paths(&paths)
		.filter(|dir| local_absolute(dir))
		.map(|dir| dir.join(path))
		.find(|candidate| candidate.is_file())
		.map(|candidate| candidate.to_string_lossy().into_owned())
}

/// The system's `cmd.exe`, so a fallback never searches the current directory.
#[cfg(windows)]
fn windows_cmd() -> String {
	if let Some(root) = std::env::var_os("SystemRoot")
		.map(std::path::PathBuf::from)
		.filter(|root| local_absolute(root))
	{
		let candidate = root.join("System32").join("cmd.exe");
		if candidate.is_file() {
			return candidate.to_string_lossy().into_owned();
		}
	}
	"cmd.exe".to_owned()
}

/// Where PowerShell is: its standard home under `%SystemRoot%`, else
/// `powershell.exe` in an absolute `PATH` entry.
#[cfg(windows)]
fn powershell() -> Option<String> {
	let system = std::env::var_os("SystemRoot")
		.map(std::path::PathBuf::from)
		.filter(|root| local_absolute(root))
		.map(|root| {
			root
				.join("System32")
				.join("WindowsPowerShell")
				.join("v1.0")
				.join("powershell.exe")
		})
		.filter(|candidate| candidate.is_file());
	system
		.or_else(|| {
			let paths = std::env::var_os("PATH")?;
			std::env::split_paths(&paths)
				.filter(|dir| local_absolute(dir))
				.map(|dir| dir.join("powershell.exe"))
				.find(|candidate| candidate.is_file())
		})
		.map(|path| path.to_string_lossy().into_owned())
}

/// The shell for a new tab.
#[cfg(windows)]
pub(crate) fn login_shell() -> String {
	let env = std::env::var("SHELL")
		.ok()
		.as_deref()
		.and_then(resolve_program);
	let comspec = std::env::var("COMSPEC")
		.ok()
		.as_deref()
		.and_then(resolve_program);
	let chosen = choose_windows(
		env.as_deref(),
		powershell().as_deref(),
		comspec.as_deref(),
		is_program,
	);
	if chosen == "cmd.exe" {
		windows_cmd()
	} else {
		chosen
	}
}

/// The shell for a new tab.
#[cfg(unix)]
pub(crate) fn login_shell() -> String {
	let env = std::env::var("SHELL").ok();
	let account = account_shell();
	choose(env.as_deref(), account.as_deref(), is_program)
}

/// Whether `path` is an existing file (a directory cannot be run as a shell).
pub(super) fn is_program(path: &str) -> bool {
	std::path::Path::new(path).is_file()
}

#[cfg(all(test, unix))]
#[path = "login_shell_tests.rs"]
mod tests;

#[cfg(all(test, windows))]
#[path = "login_shell_windows_tests.rs"]
mod windows_tests;
