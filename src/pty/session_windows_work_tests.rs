//! Real work in a Windows session: the shell makes directories, lists
//! them, writes, reads, copies, searches and removes files, and both the
//! screen and the filesystem are checked afterwards.
use super::windows_tests::{session_in, wait_for};

#[test]
fn a_shell_session_does_real_file_work() {
	use crate::scratch_tests::Scratch;
	let dir = Scratch::new("work", "commands");
	// Tall enough that nothing the session prints scrolls away before the
	// whole screen is checked at the end.
	let session = session_in(&*dir, 100, 120);
	// Steps run in order; each prints a marker when it is done.
	let mut script: Vec<String> = vec![
		// A value built in pieces: the typed lines never show it whole,
		// so seeing it on screen means a command printed it.
		r#"$v = 'hello' + '-output'; $env:N = 'found' + '-in-file'"#.into(),
		// PowerShell's aliases: mkdir, dir, ls, type, copy, del, rmdir.
		"mkdir real-sub".into(),
		"dir real-sub".into(),
		"ls real-sub".into(),
		"echo $v > a.txt".into(),
		"type a.txt".into(),
		"copy a.txt b.txt".into(),
		"del a.txt".into(),
		"rmdir real-sub".into(),
		// cmd.exe's own: redirection, type and findstr, the grep there.
		r#"cmd /d /c "echo %N% > c.txt & type c.txt""#.into(),
		r#"cmd /d /c "findstr %N% c.txt""#.into(),
		r#"cmd /d /c "dir /b c.txt""#.into(),
	];
	// rg and grep only where they are installed, as the POSIX tests skip
	// tools this machine does not have.
	let have = |tool: &str| {
		std::process::Command::new("where.exe")
			.arg(tool)
			.output()
			.is_ok_and(|output| output.status.success())
	};
	let (rg, grep) = (have("rg"), have("grep"));
	if rg {
		script.push("rg --version".into());
	}
	if grep {
		script.push("grep --version".into());
	}
	script.extend([
		r#"cmd /d /c "del c.txt""#.into(),
		// The shell's environment reaches the programs it starts.
		r#"cmd /d /c "echo %N%""#.into(),
		"where.exe cmd".into(),
	]);
	let lines: Vec<String> = script
		.iter()
		.enumerate()
		.map(|(step, line)| format!("{line}; echo ('step-' + {step})\r\n"))
		.collect();
	for line in &lines {
		session.write(line.as_bytes());
	}
	let text = wait_for(&session, &format!("step-{}", script.len() - 1));
	// Every step ran, and in the order it was written.
	let mut at = 0;
	for step in 0..script.len() {
		let marker = format!("step-{step}");
		let next = text[at..]
			.find(&marker)
			.unwrap_or_else(|| panic!("{marker} missing or out of order: {text:?}"));
		at += next + marker.len();
	}
	// Text only the commands could have printed.
	assert!(text.contains("Directory:"), "dir listed nothing: {text:?}");
	assert!(
		text.contains("hello-output"),
		"type printed nothing: {text:?}"
	);
	assert!(text.contains("cmd.exe"), "where named no cmd: {text:?}");
	if rg {
		assert!(text.contains("ripgrep"), "{text:?}");
	}
	if grep {
		assert!(text.contains("GNU grep"), "{text:?}");
	}
	// The filesystem agrees with the screen.
	assert!(!dir.join("real-sub").exists(), "rmdir left the folder");
	assert!(dir.join("b.txt").exists(), "the copy is gone");
	assert!(!dir.join("a.txt").exists(), "del left the original");
	assert!(!dir.join("c.txt").exists(), "del left the cmd file");
}
