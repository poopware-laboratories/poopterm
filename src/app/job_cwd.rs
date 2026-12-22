//! Which process's directory a tab remembers: the job in the foreground
//! when one has the terminal, the shell's own while it is at a prompt.
use super::Session;
use std::path::PathBuf;

/// The directory `cwd_of` gives for `job`, else for `shell`. A job group
/// that is the shell's own is not asked twice.
pub(super) fn remembered(
	shell: u32,
	job: Option<i32>,
	cwd_of: impl Fn(u32) -> Option<PathBuf>,
) -> Option<PathBuf> {
	let job = job.and_then(|job| u32::try_from(job).ok());
	job
		.filter(|&job| job != shell)
		.and_then(&cwd_of)
		.or_else(|| cwd_of(shell))
}

#[cfg(test)]
#[path = "job_cwd_tests.rs"]
mod tests;

/// The directory to remember for `session`: the foreground job's when one
/// has the terminal, the shell's own at a prompt, whichever can be read.
pub(super) fn session_cwd(session: &Session) -> Option<PathBuf> {
	let shell = session.pid()?;
	remembered(shell, session.job_group(), cwd_of)
}

/// The directory of the process (group leader) `pid`.
#[cfg(target_os = "linux")]
fn cwd_of(pid: u32) -> Option<PathBuf> {
	std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The directory of the process (group leader) `pid`, through `lsof`; the
/// macOS API for it needs a `proc_pidinfo` call we do not make yet.
#[cfg(target_os = "macos")]
fn cwd_of(pid: u32) -> Option<PathBuf> {
	let output = std::process::Command::new("/usr/sbin/lsof")
		.args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
		.output()
		.ok()?;
	String::from_utf8_lossy(&output.stdout)
		.lines()
		.find_map(|line| line.strip_prefix('n'))
		.map(PathBuf::from)
}
