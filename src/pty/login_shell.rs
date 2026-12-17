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
		.find(|path| usable(path))
		.unwrap_or("cmd.exe")
		.to_string()
}

/// Where PowerShell is: `powershell.exe` on `PATH`, else its standard home
/// under `%SystemRoot%`.
#[cfg(windows)]
fn powershell() -> Option<String> {
	let on_path = std::env::var_os("PATH").and_then(|paths| {
		std::env::split_paths(&paths)
			.map(|dir| dir.join("powershell.exe"))
			.find(|candidate| candidate.is_file())
	});
	on_path
		.or_else(|| {
			std::env::var_os("SystemRoot").and_then(|root| {
				let candidate = std::path::PathBuf::from(root)
					.join("System32")
					.join("WindowsPowerShell")
					.join("v1.0")
					.join("powershell.exe");
				candidate.is_file().then_some(candidate)
			})
		})
		.map(|path| path.to_string_lossy().into_owned())
}

/// The shell for a new tab.
#[cfg(windows)]
pub(crate) fn login_shell() -> String {
	let env = std::env::var("SHELL").ok();
	let comspec = std::env::var("COMSPEC").ok();
	choose_windows(
		env.as_deref(),
		powershell().as_deref(),
		comspec.as_deref(),
		is_program,
	)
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
