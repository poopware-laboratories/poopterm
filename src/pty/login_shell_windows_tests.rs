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
fn an_empty_environment_value_counts_as_unset() {
	let chosen = choose_windows(Some(""), Some(POWERSHELL), Some(COMSPEC), exists);
	assert_eq!(chosen, POWERSHELL);
}

#[test]
fn candidates_are_probed_in_order_until_one_is_usable() {
	let asked = std::cell::RefCell::new(Vec::new());
	let probe = |path: &str| {
		asked.borrow_mut().push(path.to_owned());
		path == COMSPEC
	};
	assert_eq!(
		choose_windows(Some(CUSTOM), Some(POWERSHELL), Some(COMSPEC), probe),
		COMSPEC
	);
	assert_eq!(*asked.borrow(), [CUSTOM, POWERSHELL, COMSPEC]);
}

#[test]
fn probing_stops_at_the_first_usable_candidate() {
	let asked = std::cell::RefCell::new(Vec::new());
	let probe = |path: &str| {
		asked.borrow_mut().push(path.to_owned());
		true
	};
	assert_eq!(
		choose_windows(Some(CUSTOM), Some(POWERSHELL), Some(COMSPEC), probe),
		CUSTOM
	);
	assert_eq!(*asked.borrow(), [CUSTOM]);
}

#[test]
fn a_path_with_spaces_is_one_candidate() {
	let spaced = r"C:\Program Files\PowerShell\7\pwsh.exe";
	let usable = |path: &str| path == spaced;
	assert_eq!(
		choose_windows(Some(spaced), Some(POWERSHELL), Some(COMSPEC), usable),
		spaced
	);
}

#[test]
fn a_directory_is_not_a_program() {
	let temp = std::env::temp_dir();
	assert!(!is_program(&temp.to_string_lossy()));
}

#[test]
fn a_missing_path_is_not_a_program() {
	assert!(!is_program(r"C:\no\such\shell.exe"));
	assert!(!is_program(""));
}

#[test]
fn this_test_binary_is_a_program() {
	let exe = std::env::current_exe().unwrap();
	assert!(is_program(&exe.to_string_lossy()));
}

#[test]
fn the_powershell_lookup_names_a_program_that_exists() {
	if let Some(path) = powershell() {
		assert!(is_program(&path), "{path}");
	}
}

#[test]
fn the_real_lookup_names_a_shell_that_can_start() {
	let shell = login_shell();
	assert!(!shell.is_empty());
	assert!(is_program(&shell) || shell == "cmd.exe", "{shell}");
}

#[test]
fn relative_candidates_are_not_probed_or_run() {
	let asked = std::cell::RefCell::new(Vec::new());
	let probe = |path: &str| {
		asked.borrow_mut().push(path.to_owned());
		true
	};
	assert_eq!(
		choose_windows(Some("cmd.exe"), Some(r"bin\pwsh.exe"), Some("."), probe),
		"cmd.exe"
	);
	assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
}

#[test]
fn only_absolute_local_paths_count() {
	assert!(local_absolute(std::path::Path::new(
		r"C:\Windows\System32\cmd.exe"
	)));
	assert!(local_absolute(std::path::Path::new(
		r"C:/Windows/System32/cmd.exe"
	)));
	assert!(!local_absolute(std::path::Path::new("cmd.exe")));
	assert!(!local_absolute(std::path::Path::new(r"bin\cmd.exe")));
	assert!(!local_absolute(std::path::Path::new(
		r"\\server\share\cmd.exe"
	)));
	assert!(!local_absolute(std::path::Path::new(r"\\.\pipe\cmd")));
	assert!(!local_absolute(std::path::Path::new(r"\\?\C:\cmd.exe")));
}

#[test]
fn an_absolute_program_resolves_to_itself() {
	let exe = std::env::current_exe().unwrap();
	let resolved = resolve_program(&exe.to_string_lossy()).expect("this test binary");
	assert_eq!(std::path::Path::new(&resolved), exe.as_path());
}

#[test]
fn a_missing_relative_or_unc_program_resolves_to_nothing() {
	assert_eq!(resolve_program(""), None);
	assert_eq!(resolve_program("bin\\cmd.exe"), None);
	assert_eq!(resolve_program(r"\\server\share\cmd.exe"), None);
	assert_eq!(resolve_program(r"\\.\pipe\cmd"), None);
	assert_eq!(resolve_program(r"C:\no\such\poopterm-shell.exe"), None);
}

#[test]
fn a_bare_name_is_found_on_path_as_an_absolute_path() {
	let Some(found) = resolve_program("cmd.exe") else {
		return; // a PATH without System32 is not a normal Windows setup
	};
	assert!(
		found.starts_with(r"C:\") || found.starts_with(r"c:\"),
		"{found}"
	);
	assert!(is_program(&found), "{found}");
}

#[test]
fn the_cmd_fallback_is_absolute_when_windows_names_its_directory() {
	let command = windows_cmd();
	if let Some(root) = std::env::var_os("SystemRoot") {
		let expected = std::path::PathBuf::from(root)
			.join("System32")
			.join("cmd.exe");
		if expected.is_file() {
			assert_eq!(command, expected.to_string_lossy());
			return;
		}
	}
	assert_eq!(command, "cmd.exe");
}
