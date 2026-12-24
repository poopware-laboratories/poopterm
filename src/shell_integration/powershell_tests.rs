//! The shipped PowerShell hooks, run in the real shell: the prompt markers
//! and the OSC 7 directory report go to the console and parse back in the
//! terminal, and the URI encoder keeps control characters out.
use std::path::{Path, PathBuf};

use crate::{
	parser::Parser,
	shell_integration::inject::Shell,
	term::Term,
	theme::{Theme, ThemeKind},
};

/// The shell to test with: PowerShell 7 when installed, else Windows
/// PowerShell. `None` when neither starts, so the tests skip.
fn powershell() -> Option<&'static str> {
	["pwsh.exe", "powershell.exe"].into_iter().find(|program| {
		std::process::Command::new(program)
			.args(["-NoProfile", "-Command", "exit 0"])
			.status()
			.is_ok_and(|status| status.success())
	})
}

/// Runs `script` in `powershell`, with the checkout as the directory,
/// returning its standard output.
fn run(script: &str) -> Option<String> {
	let program = powershell()?;
	let output = std::process::Command::new(program)
		.args(["-NoProfile", "-Command", script])
		.current_dir(env!("CARGO_MANIFEST_DIR"))
		.output()
		.ok()?;
	assert!(
		output.status.success(),
		"{program}: {}",
		String::from_utf8_lossy(&output.stderr)
	);
	Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The hooks, dot-sourced in a fresh shell.
const HOOKS: &str = ". 'shell-integration/powershell.ps1'; ";

fn root() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

#[test]
fn the_prompt_reports_the_directory_as_an_osc7_uri() {
	let Some(output) = run(&format!("{HOOKS}Prompt")) else {
		return;
	};
	assert!(
		output.contains("]7;file://"),
		"{output:?} does not report a file URI"
	);
	// The prompt's own markers bracket the input line.
	let a = output.find("]133;A\x07").expect("an A marker");
	let b = output.find("]133;B\x07").expect("a B marker");
	assert!(a < b, "{output:?}");
	let mut term = Term::new(80, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, output.as_bytes());
	assert_eq!(term.cwd, root());
}

#[test]
fn a_finished_command_reports_its_exit_status() {
	let Some(output) = run(&format!(
		"{HOOKS}$global:LASTEXITCODE = 3; cmd.exe /c exit 3; Prompt"
	)) else {
		return;
	};
	assert!(output.contains("]133;D;3\x07"), "{output:?}");
}

#[test]
fn the_uri_encoder_escapes_unreserved_bytes_only() {
	let Some(output) = run(&format!("{HOOKS}__poopterm_url_encode 'a b/c:d\\e~f-._'")) else {
		return;
	};
	assert_eq!(output.trim_end(), "a%20b/c%3Ad%5Ce~f-._");
	let Some(output) = run(&format!("{HOOKS}__poopterm_url_encode 'é'")) else {
		return;
	};
	assert_eq!(output.trim_end(), "%C3%A9");
	// Control characters are escaped too, so none can end the OSC early.
	let Some(output) = run(&format!(
		"{HOOKS}__poopterm_url_encode ([string][char]9 + 'a' + [char]10 + [char]27)"
	)) else {
		return;
	};
	assert_eq!(output.trim_end(), "%09a%0A%1B");
}

#[test]
fn a_directory_with_spaces_is_reported_as_its_encoded_uri() {
	let dir = std::env::temp_dir()
		.join(format!("poopterm links test {}", std::process::id()))
		.display()
		.to_string();
	std::fs::create_dir_all(&dir).unwrap();
	let quoted = dir.replace('\'', "''");
	let Some(output) = run(&format!("{HOOKS}Set-Location '{quoted}'; Prompt")) else {
		return;
	};
	assert!(output.contains("%20"), "{output:?} has an encoded space");
	let mut term = Term::new(80, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, output.as_bytes());
	assert_eq!(
		term.cwd.canonicalize().unwrap(),
		PathBuf::from(&dir).canonicalize().unwrap()
	);
	let _ = std::fs::remove_dir(&dir);
}

#[test]
fn a_non_file_provider_reports_no_directory() {
	let Some(output) = run(&format!("{HOOKS}Set-Location Env:; Prompt")) else {
		return;
	};
	// The environment provider has no directory to report: only the prompt
	// markers go out.
	assert!(!output.contains("]7;"), "{output:?}");
	assert!(output.contains("]133;A\x07"), "{output:?}");
}

#[test]
fn the_hooks_load_once() {
	let Some(output) = run(&format!("{HOOKS}{HOOKS}$env:__POOPTERM_INTEGRATION_LOADED")) else {
		return;
	};
	assert_eq!(output.trim_end(), "1");
	// A second load returns early but leaves the first one's functions.
	let Some(output) = run(&format!(
		"{HOOKS}{HOOKS}(Get-Command __poopterm_url_encode).Name"
	)) else {
		return;
	};
	assert_eq!(output.trim_end(), "__poopterm_url_encode");
}

#[test]
fn the_hooks_are_printable_as_the_shells_script() {
	let printed = crate::shell_integration::script("powershell").unwrap();
	assert_eq!(printed, crate::shell_integration::script("pwsh").unwrap());
	assert!(printed.contains(">>> poopterm shell integration >>>"));
	assert_eq!(Shell::from_path("pwsh.exe"), Shell::PowerShell);
}
