//! Which process's directory a tab remembers: the job in the foreground
//! when one has the terminal, the shell's own while it is at a prompt.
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
