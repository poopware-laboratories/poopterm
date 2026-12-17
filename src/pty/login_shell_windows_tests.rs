//! Which shell a new tab runs on Windows: `$SHELL`, else PowerShell, else
//! `%COMSPEC%`.
use super::*;

const POWERSHELL: &str = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
const COMSPEC: &str = r"C:\Windows\System32\cmd.exe";
const CUSTOM: &str = r"C:\tools\pwsh.exe";

fn exists(path: &str) -> bool {
	matches!(path, POWERSHELL | COMSPEC | CUSTOM)
}

#[test]
fn the_environment_wins_when_it_names_a_usable_shell() {
	let chosen = choose_windows(Some(CUSTOM), Some(POWERSHELL), Some(COMSPEC), exists);
	assert_eq!(chosen, CUSTOM);
}

#[test]
fn powershell_beats_cmd_so_ls_and_dir_both_list() {
	let chosen = choose_windows(None, Some(POWERSHELL), Some(COMSPEC), exists);
	assert_eq!(chosen, POWERSHELL);
}

#[test]
fn comspec_runs_when_there_is_no_powershell() {
	let chosen = choose_windows(None, None, Some(COMSPEC), exists);
	assert_eq!(chosen, COMSPEC);
}

#[test]
fn a_shell_that_is_gone_falls_to_the_next_candidate() {
	let chosen = choose_windows(
		Some(r"C:\gone\shell.exe"),
		Some(POWERSHELL),
		Some(COMSPEC),
		exists,
	);
	assert_eq!(chosen, POWERSHELL);
}

#[test]
fn with_nothing_usable_cmd_runs() {
	assert_eq!(choose_windows(None, None, None, exists), "cmd.exe");
	assert_eq!(
		choose_windows(Some("nope"), Some("gone"), Some("also-gone"), exists),
		"cmd.exe"
	);
}

#[test]
fn the_real_lookup_names_a_shell_that_can_start() {
	let shell = login_shell();
	assert!(!shell.is_empty());
	assert!(is_program(&shell) || shell == "cmd.exe", "{shell}");
}
