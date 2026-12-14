//! PowerShell and `cmd.exe`: recognized by program name, started with no
//! arguments and no injected environment. A `-l` login flag is fatal to
//! PowerShell (it runs `-l` as a command and exits) and meaningless to
//! `cmd.exe`, so neither may ever appear in their argument lists.
use super::{Shell, injection_env, shell_args};
use std::{ffi::OsString, path::Path};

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
fn powershell_and_cmd_start_bare_while_login_shells_keep_their_flag() {
	for shell in [Shell::PowerShell, Shell::Cmd] {
		assert!(shell_args(shell, &[]).is_empty(), "{shell:?}");
		assert!(
			injection_env(shell, Path::new("scripts"), |_| None).is_empty(),
			"{shell:?}"
		);
	}
	assert_eq!(shell_args(Shell::Other, &[]), [OsString::from("-l")]);
	assert_eq!(shell_args(Shell::Zsh, &[]), [OsString::from("-l")]);
}
