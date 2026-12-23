//! PowerShell and `cmd.exe`: PowerShell loads the hooks from an environment
//! variable with `-NoExit -Command`, and `cmd.exe` has no hook mechanism and
//! starts bare. A `-l` login flag is fatal to PowerShell (it runs `-l` as a
//! command and exits) and meaningless to `cmd.exe`, so neither may ever
//! appear in their argument lists.
use super::{Shell, injection_env, install_scripts, shell_args};
use std::{
	ffi::OsString,
	path::{Path, PathBuf},
};

struct Scratch(PathBuf);

impl Drop for Scratch {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

fn scratch(name: &str) -> Scratch {
	static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
	let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
	let dir = std::env::temp_dir().join(format!("poopterm-shell-{}-{n}-{name}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	Scratch(dir)
}

#[test]
fn powershell_and_cmd_are_recognized_by_program_name() {
	for path in [
		"C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe",
		"C:/WINDOWS/SYSTEM32/WINDOWSPOWERSHELL/V1.0/POWERSHELL.EXE",
		"powershell",
		"/usr/bin/pwsh",
		"pwsh.exe",
	] {
		assert_eq!(Shell::from_path(path), Shell::PowerShell, "{path}");
	}
	for path in ["C:/Windows/System32/cmd.exe", "CMD.EXE", "cmd"] {
		assert_eq!(Shell::from_path(path), Shell::Cmd, "{path}");
	}
	assert_eq!(Shell::from_path("/bin/zsh"), Shell::Zsh);
	assert_eq!(Shell::from_path("/bin/sh"), Shell::Other);
}

#[test]
fn powershell_loads_the_hooks_from_the_environment() {
	let scripts = scratch("powershell");
	let env = injection_env(Shell::PowerShell, &scripts.0, |_| None);
	assert_eq!(
		env,
		[(
			"POOPTERM_POWERSHELL_SCRIPT".to_owned(),
			scripts.0.join("powershell/poopterm.ps1").into_os_string()
		)]
	);
	// The path stays in the environment: never interpolated into the
	// command, so spaces and quotes in it cannot break it.
	assert_eq!(
		shell_args(Shell::PowerShell, &env),
		[
			OsString::from("-NoExit"),
			OsString::from("-Command"),
			OsString::from(". $env:POOPTERM_POWERSHELL_SCRIPT"),
		]
	);
}

#[test]
fn cmd_starts_bare_and_has_no_hooks() {
	assert!(injection_env(Shell::Cmd, Path::new("scripts"), |_| None).is_empty());
	assert!(shell_args(Shell::Cmd, &[]).is_empty());
	assert!(shell_args(Shell::Cmd, &[("ANY".to_owned(), OsString::from("1"))]).is_empty());
}

#[test]
fn login_flag_is_only_for_shells_that_take_one() {
	assert_eq!(shell_args(Shell::Other, &[]), [OsString::from("-l")]);
	assert_eq!(shell_args(Shell::Zsh, &[]), [OsString::from("-l")]);
}

#[test]
fn the_powershell_hooks_are_installed() {
	let scripts = scratch("install");
	install_scripts(&scripts.0).unwrap();
	let hooks = std::fs::read_to_string(scripts.0.join("powershell/poopterm.ps1")).unwrap();
	assert!(hooks.starts_with("# >>> poopterm shell integration >>>"));
	assert!(
		hooks
			.trim_end()
			.ends_with("# <<< poopterm shell integration <<<")
	);
	for marker in ["133;A", "133;B", "133;C", "133;D", "file://"] {
		assert!(hooks.contains(marker), "{marker}");
	}
}
