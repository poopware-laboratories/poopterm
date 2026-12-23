//! PowerShell and `cmd.exe`: PowerShell loads the hooks from an environment
//! variable with `-NoExit -Command`, and `cmd.exe` has no hook mechanism and
//! starts bare. A `-l` login flag is fatal to PowerShell (it runs `-l` as a
//! command and exits) and meaningless to `cmd.exe`, so neither may ever
//! appear in their argument lists. The rest covers what every other shell
//! gets instead, and the loaders written for them, on every target.
use super::{Shell, injection_env, install_scripts, prepare, shell_args};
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

#[test]
fn every_shell_is_recognized_by_its_program_name() {
	for (path, shell) in [
		("zsh", Shell::Zsh),
		("/bin/zsh", Shell::Zsh),
		("/bin/zsh/", Shell::Zsh),
		("fish", Shell::Fish),
		("/usr/bin/fish", Shell::Fish),
		("bash", Shell::Bash),
		("/usr/bin/bash", Shell::Bash),
		("nu", Shell::Nu),
		("/nix/store/x-nushell/bin/nu", Shell::Nu),
		("sh", Shell::Other),
		("/bin/dash", Shell::Other),
		("/usr/bin/nushell", Shell::Other),
		("", Shell::Other),
	] {
		assert_eq!(Shell::from_path(path), shell, "{path}");
	}
	// A directory named like a shell does not name the program.
	assert_eq!(Shell::from_path("/opt/zsh/bin/helper"), Shell::Other);
}

#[test]
fn zsh_gets_the_loader_and_keeps_the_original_zdotdir() {
	let dir = Path::new("/data/poopterm/shell-integration");
	assert_eq!(
		injection_env(Shell::Zsh, dir, |key| {
			(key == "ZDOTDIR").then(|| OsString::from("/home/me/.config/zsh"))
		}),
		[
			("ZDOTDIR".to_owned(), dir.join("zsh").into_os_string()),
			(
				"POOPTERM_ORIG_ZDOTDIR".to_owned(),
				OsString::from("/home/me/.config/zsh")
			),
		]
	);
	// With no ZDOTDIR of the user's, there is nothing to restore.
	assert_eq!(
		injection_env(Shell::Zsh, dir, |_| None),
		[("ZDOTDIR".to_owned(), dir.join("zsh").into_os_string())]
	);
}

#[test]
fn fish_and_nu_put_their_data_dir_first_in_xdg_data_dirs() {
	let dir = Path::new("/data/poopterm/shell-integration");
	for (shell, marker, name) in [
		(Shell::Fish, "POOPTERM_FISH_DATA_DIR", "fish"),
		(Shell::Nu, "POOPTERM_NU_DATA_DIR", "nu"),
	] {
		let data = dir.join(name).into_os_string();
		let mut dirs = data.clone();
		dirs.push(":");
		dirs.push("/a/share:/b/share");
		assert_eq!(
			injection_env(shell, dir, |key| {
				(key == "XDG_DATA_DIRS").then(|| OsString::from("/a/share:/b/share"))
			}),
			[
				("XDG_DATA_DIRS".to_owned(), dirs),
				(marker.to_owned(), data),
			],
			"{shell:?}"
		);
		// Without XDG_DATA_DIRS, the specification's default stays searched.
		let env = injection_env(shell, dir, |_| None);
		let mut defaults = dir.join(name).into_os_string();
		defaults.push(":/usr/local/share:/usr/share");
		assert_eq!(env[0].1, defaults, "{shell:?}");
	}
}

#[test]
fn bash_and_powershell_name_the_scripts_to_load() {
	let dir = Path::new("/data/poopterm/shell-integration");
	assert_eq!(
		injection_env(Shell::Bash, dir, |_| None),
		[(
			"POOPTERM_BASH_RCFILE".to_owned(),
			dir.join("bash/rcfile.sh").into_os_string()
		)]
	);
	assert_eq!(
		injection_env(Shell::PowerShell, dir, |_| None),
		[(
			"POOPTERM_POWERSHELL_SCRIPT".to_owned(),
			dir.join("powershell/poopterm.ps1").into_os_string()
		)]
	);
	// These shells have no hook mechanism: not even a lookup is made.
	for shell in [Shell::Cmd, Shell::Other] {
		assert!(
			injection_env(shell, dir, |_| panic!("looked up for {shell:?}")).is_empty(),
			"{shell:?}"
		);
	}
}

#[test]
fn shell_args_follow_what_the_environment_provides() {
	let dir = Path::new("/data/poopterm/shell-integration");
	// Shells that read their hooks without arguments start as login shells.
	for shell in [Shell::Zsh, Shell::Fish, Shell::Nu, Shell::Other] {
		let env = injection_env(shell, dir, |_| None);
		assert_eq!(shell_args(shell, &env), [OsString::from("-l")], "{shell:?}");
	}
	let bash = injection_env(Shell::Bash, dir, |_| None);
	assert_eq!(
		shell_args(Shell::Bash, &bash),
		[
			OsString::from("--rcfile"),
			dir.join("bash/rcfile.sh").into_os_string(),
			OsString::from("-i"),
		]
	);
	// The variable is found wherever it is in the environment.
	let mut buried = vec![("ANY".to_owned(), OsString::from("1"))];
	buried.extend(bash);
	assert_eq!(
		shell_args(Shell::Bash, &buried)[0],
		OsString::from("--rcfile")
	);
	// Without it, bash takes the normal login path.
	assert_eq!(shell_args(Shell::Bash, &[]), [OsString::from("-l")]);
	// Variables of other shells change nothing.
	let unrelated = [("POOPTERM_FISH_DATA_DIR".to_owned(), OsString::from("/x"))];
	assert_eq!(shell_args(Shell::Bash, &unrelated), [OsString::from("-l")]);
	assert!(shell_args(Shell::PowerShell, &unrelated).is_empty());
}

#[test]
fn install_scripts_writes_every_loader_and_hook() {
	let scripts = scratch("every-loader");
	install_scripts(&scripts.0).unwrap();
	for (path, contents) in [
		(
			"zsh/.zshenv",
			include_str!("../../shell-integration/zshenv-loader.zsh").to_owned(),
		),
		(
			"zsh/poopterm.zsh",
			include_str!("../../shell-integration/zsh.zsh").to_owned(),
		),
		(
			"fish/fish/vendor_conf.d/poopterm.fish",
			include_str!("../../shell-integration/fish-loader.fish").to_owned()
				+ include_str!("../../shell-integration/fish.fish"),
		),
		(
			"bash/rcfile.sh",
			include_str!("../../shell-integration/bash-loader.sh").to_owned()
				+ include_str!("../../shell-integration/bash.sh"),
		),
		(
			"nu/nushell/vendor/autoload/poopterm.nu",
			include_str!("../../shell-integration/nushell-loader.nu").to_owned()
				+ include_str!("../../shell-integration/nushell.nu"),
		),
		(
			"powershell/poopterm.ps1",
			include_str!("../../shell-integration/powershell.ps1").to_owned(),
		),
	] {
		assert_eq!(
			std::fs::read_to_string(scripts.0.join(path)).unwrap(),
			contents,
			"{path}"
		);
	}
}

#[test]
fn install_scripts_leaves_matching_files_alone() {
	let scripts = scratch("idempotent");
	let root = scripts.0.join("shell integration");
	install_scripts(&root).unwrap();
	let hooks = root.join("zsh/poopterm.zsh");
	let contents = std::fs::read_to_string(&hooks).unwrap();
	let modified = std::fs::metadata(&hooks).unwrap().modified().unwrap();
	install_scripts(&root).unwrap();
	assert_eq!(std::fs::read_to_string(&hooks).unwrap(), contents);
	assert_eq!(
		std::fs::metadata(&hooks).unwrap().modified().unwrap(),
		modified,
		"an unchanged loader is not rewritten"
	);
	// A file that changed is put back; the rest stay as they are.
	std::fs::write(&hooks, "edited\n").unwrap();
	install_scripts(&root).unwrap();
	assert_eq!(std::fs::read_to_string(&hooks).unwrap(), contents);
}

#[test]
fn install_scripts_reports_a_directory_it_cannot_make() {
	let scripts = scratch("blocked");
	// A file where the loader's directory must go: the write fails.
	std::fs::write(scripts.0.join("zsh"), "not a directory").unwrap();
	assert!(install_scripts(&scripts.0).is_err());
}

#[test]
fn powershell_finds_its_script_anywhere_in_the_environment() {
	let env = [
		("ANY".to_owned(), OsString::from("1")),
		(
			"POOPTERM_POWERSHELL_SCRIPT".to_owned(),
			OsString::from(r"C:\data\poopterm.ps1"),
		),
	];
	assert_eq!(
		shell_args(Shell::PowerShell, &env),
		[
			OsString::from("-NoExit"),
			OsString::from("-Command"),
			OsString::from(". $env:POOPTERM_POWERSHELL_SCRIPT"),
		]
	);
	// Without the script there is nothing to load: it starts bare.
	assert!(shell_args(Shell::PowerShell, &[]).is_empty());
}

#[test]
fn each_printed_hook_is_the_one_the_loader_sources() {
	let scripts = scratch("printed");
	install_scripts(&scripts.0).unwrap();
	for (shell, loader) in [
		("zsh", "zsh/poopterm.zsh"),
		("bash", "bash/rcfile.sh"),
		("fish", "fish/fish/vendor_conf.d/poopterm.fish"),
		("nu", "nu/nushell/vendor/autoload/poopterm.nu"),
		("powershell", "powershell/poopterm.ps1"),
	] {
		let printed = crate::shell_integration::script(shell).unwrap();
		let installed = std::fs::read_to_string(scripts.0.join(loader)).unwrap();
		assert!(
			installed.ends_with(printed),
			"{shell}: the loader sources what --print-shell-integration prints"
		);
	}
	// The other spellings print the same hooks.
	assert_eq!(
		crate::shell_integration::script("nushell"),
		crate::shell_integration::script("nu")
	);
	assert_eq!(
		crate::shell_integration::script("pwsh"),
		crate::shell_integration::script("powershell")
	);
}

#[test]
fn prepare_can_be_turned_off_and_skips_shells_without_hooks() {
	for setting in [Some("off"), Some(" off ")] {
		assert!(prepare("/bin/bash", setting).is_empty(), "{setting:?}");
	}
	assert!(prepare("/bin/sh", None).is_empty());
	assert!(prepare("cmd.exe", None).is_empty());
}
