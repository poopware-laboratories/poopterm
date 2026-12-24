//! The nushell hook: recognizing nushell, loading the hook through its
//! vendor autoload directories, and the command lines it reports with
//! OSC 633 E next to nushell's own OSC 133 marks. The tests that run nushell
//! skip when it is not installed.
use super::inject::{Shell, injection_env, install_scripts, shell_args};
use super::tests::{COMMAND, Scratch, shell_command};
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};
use std::{ffi::OsString, path::Path, process::Command};

fn nu_installed() -> bool {
	Command::new("nu").arg("--version").output().is_ok()
}

/// Runs `script` in nushell without startup files, with `env` set.
fn nu(script: &str, env: &[(&str, &str)]) -> Option<(String, String)> {
	if !nu_installed() {
		return None;
	}
	let output = shell_command("nu")
		.args(["-n", "-c", script])
		.envs(env.iter().copied())
		.output()
		.unwrap();
	Some((
		String::from_utf8_lossy(&output.stdout).into_owned(),
		String::from_utf8_lossy(&output.stderr).into_owned(),
	))
}

/// The command line a terminal records from `output`.
fn recorded_command(output: &str) -> Option<String> {
	let mut term = Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, output.as_bytes());
	term.shell.command_line
}

#[test]
fn nushell_is_recognized_by_its_executable_name() {
	assert_eq!(Shell::from_path("/usr/bin/nu"), Shell::Nu);
	assert_eq!(
		Shell::from_path("/nix/store/abc-nushell-0.117.0/bin/nu"),
		Shell::Nu
	);
	assert_eq!(Shell::from_path("nu"), Shell::Nu);
	// Other programs whose names merely start with nu.
	assert_eq!(Shell::from_path("/usr/bin/nushell"), Shell::Other);
	assert_eq!(Shell::from_path("/usr/bin/nuke"), Shell::Other);
}

#[test]
fn nushell_finds_the_hook_through_xdg_data_dirs() {
	let dir = Path::new("/data/poopterm/shell-integration");
	let env = injection_env(Shell::Nu, dir, |name| {
		(name == "XDG_DATA_DIRS").then(|| OsString::from("/a/share:/b/share"))
	});
	assert_eq!(
		env,
		[
			(
				"XDG_DATA_DIRS".to_owned(),
				OsString::from("/data/poopterm/shell-integration/nu:/a/share:/b/share")
			),
			(
				"POOPTERM_NU_DATA_DIR".to_owned(),
				OsString::from("/data/poopterm/shell-integration/nu")
			),
		]
	);
	// Without XDG_DATA_DIRS, the specification's default stays searched.
	let env = injection_env(Shell::Nu, dir, |_| None);
	assert_eq!(
		env[0].1,
		OsString::from("/data/poopterm/shell-integration/nu:/usr/local/share:/usr/share")
	);
	// nushell understands -l, so it starts as a login shell like the others.
	assert_eq!(shell_args(Shell::Nu, &env), [OsString::from("-l")]);
}

#[test]
fn the_installed_autoload_file_is_the_loader_then_the_hooks() {
	let scratch = Scratch::new("nu-install");
	install_scripts(&scratch.0).unwrap();
	let installed = scratch.0.join("nu/nushell/vendor/autoload/poopterm.nu");
	let contents = std::fs::read_to_string(installed).unwrap();
	assert_eq!(
		contents,
		include_str!("../../shell-integration/nushell-loader.nu").to_owned()
			+ include_str!("../../shell-integration/nushell.nu")
	);
}

#[test]
fn the_hooks_print_for_nu_and_nushell() {
	let hooks = include_str!("../../shell-integration/nushell.nu");
	assert_eq!(super::script("nu"), Ok(hooks));
	assert_eq!(super::script("nushell"), Ok(hooks));
	let error = super::script("tcsh").unwrap_err();
	assert_eq!(
		error,
		"unsupported shell: tcsh; choose zsh, bash, fish, nu, or powershell"
	);
}

#[test]
fn command_lines_survive_escaping_byte_for_byte() {
	// Semicolons, backslashes and control characters would otherwise end
	// the sequence early or run the rest as terminal commands.
	let lines = [
		COMMAND,
		"ls | where size > 1kb; echo done",
		"print 'a\\b' \\x41",
		"first line\nsecond\tline\r\x7f",
		"\x01\x1f",
		"",
	];
	for line in lines {
		let script = "source shell-integration/nushell.nu; \
			print --no-newline $\"\\e]633;E;($env.LINE | __poopterm_escape_command)\\e\\\\\"";
		let Some((stdout, stderr)) = nu(script, &[("LINE", line)]) else {
			return;
		};
		assert_eq!(stderr, "", "{line:?}");
		let escaped = &stdout["\x1b]633;E;".len()..stdout.len() - 2];
		assert!(
			!escaped.contains(|c: char| c == ';' || c.is_control()),
			"{escaped:?}"
		);
		assert_eq!(
			recorded_command(&stdout).as_deref(),
			Some(line),
			"{stdout:?}"
		);
	}
}

#[test]
fn the_hook_is_added_once_and_keeps_the_users_hooks() {
	let script = "$env.config.hooks.pre_execution = [{|| print -n user}]; \
		source shell-integration/nushell.nu; source shell-integration/nushell.nu; \
		let hooks = $env.config.hooks; \
		print -n ($hooks.pre_execution | length) ($hooks.pre_prompt | length); \
		do ($hooks.pre_execution | first); do ($hooks.pre_execution | last)";
	let Some((stdout, stderr)) = nu(script, &[]) else {
		return;
	};
	assert_eq!(stderr, "");
	// Outside the line editor there is no command line: an empty report.
	assert_eq!(stdout, "21user\x1b]633;E;\x1b\\");
}

#[test]
fn injection_loads_the_hook_and_restores_xdg_data_dirs() {
	if !nu_installed() {
		return;
	}
	let scratch = Scratch::new("nu-auto");
	let scripts = scratch.0.join("scripts with spaces");
	install_scripts(&scripts).unwrap();
	let config = scratch.0.join("config");
	std::fs::create_dir_all(config.join("nushell")).unwrap();
	std::fs::write(
		config.join("nushell/config.nu"),
		"$env.USER_CONFIG = 'loaded'\n",
	)
	.unwrap();
	for original in [Some("/x/share:/y/share"), None] {
		let lookup = |name: &str| {
			(name == "XDG_DATA_DIRS")
				.then(|| original.map(OsString::from))
				.flatten()
		};
		let env = injection_env(Shell::Nu, &scripts, lookup);
		let probe = "print -n ([($env.config.hooks.pre_execution | length) $env.XDG_DATA_DIRS \
			($env.POOPTERM_NU_DATA_DIR? | default unset) $env.USER_CONFIG] | str join ' '); exit";
		// -e runs after the startup files, which -c skips.
		let output = shell_command("nu")
			.args(shell_args(Shell::Nu, &env))
			.args(["-e", probe])
			.env("XDG_CONFIG_HOME", &config)
			.envs(env)
			.output()
			.unwrap();
		let stdout = String::from_utf8_lossy(&output.stdout);
		let expected = original.unwrap_or("/usr/local/share:/usr/share");
		assert!(
			stdout.ends_with(&format!("1 {expected} unset loaded")),
			"{stdout:?}, stderr: {}",
			String::from_utf8_lossy(&output.stderr)
		);
	}
}

/// TERM while a command line runs, after the next prompt, and the agent
/// socket the command sees, with `env` set before the hook runs.
fn term_around(line: &str, env: &[(&str, &str)]) -> Option<String> {
	let script = "source shell-integration/nushell.nu; \
		__poopterm_before_command $env.LINE; let during = $env.TERM; \
		let socket = $env.SSH_AUTH_SOCK; __poopterm_before_prompt; \
		print -n $'($during) ($env.TERM) ($socket) ($env.__POOPTERM_RESTORE_TERM? | default cleared)'";
	let mut vars = vec![
		("LINE", line),
		("TERM", "xterm-poopterm"),
		("SSH_AUTH_SOCK", "/run/agent.sock"),
	];
	vars.extend_from_slice(env);
	let (stdout, stderr) = nu(script, &vars)?;
	assert_eq!(stderr, "", "{line:?}");
	// What follows the command line the hook reports.
	Some(stdout.rsplit_once("\x1b\\")?.1.to_owned())
}

#[test]
fn command_lines_running_ssh_get_a_common_term_until_the_next_prompt() {
	let lines = [
		"ssh host",
		"^ssh -A host",
		"ls; ssh host",
		"open hosts.txt | ssh host",
		"(ssh host)",
		"ssh",
		"git commit -S -m x; ssh host",
	];
	for line in lines {
		assert_eq!(
			term_around(line, &[]).as_deref(),
			nu_installed().then_some("xterm-256color xterm-poopterm /run/agent.sock cleared"),
			"{line:?}"
		);
	}
}

#[test]
fn other_command_lines_keep_the_term() {
	let lines = [
		"sshfs host: /mnt",
		"my-ssh host",
		"ssh-add -l",
		"echo xssh",
		"git push",
		"",
	];
	for line in lines {
		assert_eq!(
			term_around(line, &[]).as_deref(),
			nu_installed().then_some("xterm-poopterm xterm-poopterm /run/agent.sock cleared"),
			"{line:?}"
		);
	}
}

#[test]
fn ssh_keeps_the_term_when_asked_or_when_it_is_not_poopterms() {
	let keep = term_around("ssh host", &[("POOPTERM_SSH_KEEP_TERM", "1")]);
	assert_eq!(
		keep.as_deref(),
		nu_installed().then_some("xterm-poopterm xterm-poopterm /run/agent.sock cleared")
	);
	// Inside tmux or another terminal TERM is theirs, and stays after the
	// prompt too.
	let tmux = term_around("ssh host", &[("TERM", "tmux-256color")]);
	assert_eq!(
		tmux.as_deref(),
		nu_installed().then_some("tmux-256color tmux-256color /run/agent.sock cleared")
	);
}

#[test]
fn a_prompt_without_ssh_before_it_leaves_the_term_alone() {
	let script = "source shell-integration/nushell.nu; $env.TERM = 'xterm-poopterm'; \
		__poopterm_before_prompt; print -n $'($env.TERM) ($env.__POOPTERM_RESTORE_TERM? | default none)'";
	let Some((stdout, stderr)) = nu(script, &[]) else {
		return;
	};
	assert_eq!(
		(stdout.as_str(), stderr.as_str()),
		("xterm-poopterm none", "")
	);
}
