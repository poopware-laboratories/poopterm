//! A shell's cgroup and its use: the path from `/proc/<pid>/cgroup`, and
//! `memory.current` and `cpu.stat` from the cgroup2 mount. Everything is
//! best effort, since a shell may exit or its leaf be removed while the
//! Diagnostics page reads it.
use std::{fs, path::Path, time::Duration};

/// The cgroup2 mount systemd uses.
const MOUNT: &str = "/sys/fs/cgroup";

/// Where a shell is, and what its cgroup has used so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Usage {
	/// The path under the mount, as `/proc` writes it.
	pub path: String,
	pub memory: Option<u64>,
	pub cpu: Option<Duration>,
}

/// The cgroup of `pid` and its use; `None` when it has no unified cgroup
/// or is already gone.
pub(crate) fn of(pid: u32) -> Option<Usage> {
	let text = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
	let path = path(&text)?;
	let dir = Path::new(MOUNT).join(path.trim_start_matches('/'));
	let memory = fs::read_to_string(dir.join("memory.current"))
		.ok()
		.and_then(|text| memory(&text));
	let cpu = fs::read_to_string(dir.join("cpu.stat"))
		.ok()
		.and_then(|text| cpu(&text));
	Some(Usage { path, memory, cpu })
}

/// The unified path in a `/proc/<pid>/cgroup` file: only cgroup2, and only
/// when it is the whole hierarchy and absolute.
pub(crate) fn path(proc_cgroup: &str) -> Option<String> {
	let mut lines = proc_cgroup.lines();
	let (Some(line), None) = (lines.next(), lines.next()) else {
		return None;
	};
	let path = line.strip_prefix("0::")?;
	path.starts_with('/').then(|| path.to_owned())
}

/// A `memory.current` file's bytes.
pub(crate) fn memory(text: &str) -> Option<u64> {
	text.trim().parse().ok()
}

/// The `usage_usec` total in a `cpu.stat` file.
pub(crate) fn cpu(text: &str) -> Option<Duration> {
	let micros = text
		.lines()
		.find_map(|line| line.strip_prefix("usage_usec "))?
		.trim()
		.parse::<u64>()
		.ok()?;
	Some(Duration::from_micros(micros))
}

#[cfg(test)]
#[path = "usage_property_tests.rs"]
mod property_tests;
#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
