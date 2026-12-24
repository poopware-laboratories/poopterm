//! The Diagnostics page's Processes section: each shell's tab, program,
//! PID and PTY backend, and on Linux its cgroup and use. Built from plain
//! facts, so the page and the report only format what they are given.
use std::time::Duration;

use crate::warnings::clean;

/// How a shell's terminal is provided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Backend {
	/// Our own PTY (`posix_openpt`).
	Pty,
	/// The in-process shell, where no program may run.
	InProcess,
}

impl Backend {
	pub(crate) fn name(self) -> &'static str {
		match self {
			Self::Pty => "Our PTY",
			Self::InProcess => "In-process",
		}
	}
}

/// Where the shells' cgroups are, on Linux.
#[cfg_attr(
	not(target_os = "linux"),
	allow(dead_code, reason = "cgroups are a Linux feature; the page says so")
)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Delegation {
	/// Not Linux: there are no cgroups to report.
	#[default]
	Unsupported,
	/// systemd delegated this tree to Poopterm, and the shells are in its
	/// leaves.
	Tree(String),
	/// No delegated tree: each shell gets a systemd scope, or runs
	/// unaccounted without systemd.
	FallingBack,
}

impl Delegation {
	/// The line under the section's heading, where there is one.
	pub(crate) fn line(&self) -> Option<String> {
		match self {
			Self::Unsupported => None,
			Self::Tree(path) => Some(format!("systemd scope {}", clean(path))),
			Self::FallingBack => Some("not delegated; each shell gets a systemd scope".into()),
		}
	}
}

/// A shell's cgroup: its path under the mount, and what it has used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cgroup {
	pub path: String,
	pub memory: Option<u64>,
	pub cpu: Option<Duration>,
}

impl Cgroup {
	/// Memory and CPU use, joined, or `None` when neither is known.
	pub(crate) fn use_text(&self) -> Option<String> {
		let parts: Vec<String> = [self.memory.map(memory), self.cpu.map(cpu)]
			.into_iter()
			.flatten()
			.collect();
		(!parts.is_empty()).then(|| parts.join(" \u{b7} "))
	}
}

/// One shell, as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shell {
	/// The tab it runs in, counting from one.
	pub tab: usize,
	/// The program alone, without its path or arguments.
	pub program: String,
	pub pid: Option<u32>,
	pub backend: Backend,
	pub cgroup: Option<Cgroup>,
}

impl Shell {
	/// The PID, or why there is none.
	pub(crate) fn pid_text(&self) -> String {
		match self.pid {
			Some(pid) => pid.to_string(),
			None => "\u{2014}".into(),
		}
	}

	/// The first line: program, PID and backend, as the report lists them.
	pub(crate) fn line(&self) -> String {
		format!(
			"{} \u{b7} PID {} \u{b7} {}",
			self.program,
			self.pid_text(),
			self.backend.name()
		)
	}
}

/// What the app knows about a shell, before the page formats it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
	pub tab: usize,
	/// The command as started, which may be a path.
	pub command: String,
	pub pid: Option<u32>,
	pub backend: Backend,
	pub cgroup: Option<Cgroup>,
}

/// Every shell, in tab order, with the program alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Processes {
	pub delegation: Delegation,
	pub shells: Vec<Shell>,
}

/// The page's processes, from the app's facts: tab order, each command's
/// program alone, and the delegation as it is.
pub(crate) fn processes(mut facts: Vec<Facts>, delegation: Delegation) -> Processes {
	facts.sort_by_key(|fact| (fact.tab, fact.pid.unwrap_or(u32::MAX)));
	let shells = facts
		.into_iter()
		.map(|fact| Shell {
			tab: fact.tab,
			program: clean(&program(&fact.command)),
			pid: fact.pid,
			backend: fact.backend,
			cgroup: fact.cgroup.map(|cgroup| Cgroup {
				path: clean(&cgroup.path),
				..cgroup
			}),
		})
		.collect();
	Processes { delegation, shells }
}

/// The program a command names, without its directory or arguments.
pub(crate) fn program(command: &str) -> String {
	let name = command
		.rsplit('/')
		.find(|part| !part.is_empty())
		.unwrap_or_default()
		.trim();
	if name.is_empty() {
		"shell".into()
	} else {
		name.to_owned()
	}
}

/// Bytes in binary units, one decimal from KiB up.
pub(crate) fn memory(bytes: u64) -> String {
	const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
	if bytes < 1024 {
		return format!("{bytes} B");
	}
	let mut value = bytes as f64;
	let mut unit = 0;
	while value >= 1024.0 && unit + 1 < UNITS.len() {
		value /= 1024.0;
		unit += 1;
	}
	// Rounding can carry into the next unit: 1 MiB - 1 B is 1024.0 KiB
	// before it is 1.0 MiB.
	if unit + 1 < UNITS.len() && format!("{value:.1}").parse::<f64>() == Ok(1024.0) {
		value /= 1024.0;
		unit += 1;
	}
	format!("{value:.1} {}", UNITS[unit])
}

/// A duration of CPU time: milliseconds under a second, seconds under a
/// minute, then minutes and hours.
pub(crate) fn cpu(time: Duration) -> String {
	let millis = time.as_millis();
	if millis < 1000 {
		return format!("{millis} ms");
	}
	let seconds = time.as_secs();
	if seconds < 60 {
		return format!("{:.1} s", time.as_secs_f64());
	}
	let minutes = seconds / 60;
	if minutes < 60 {
		return format!("{minutes} min {} s", seconds % 60);
	}
	format!("{} h {} min", minutes / 60, minutes % 60)
}

/// The report's rows for the section, empty when there are no shells.
pub(crate) fn rows(processes: &Processes) -> Vec<(String, String)> {
	if processes.shells.is_empty() {
		return Vec::new();
	}
	let mut rows = Vec::new();
	if let Some(line) = processes.delegation.line() {
		rows.push(("Delegation".into(), line));
	}
	for shell in &processes.shells {
		rows.push((format!("Tab {}", shell.tab), shell.line()));
		if let Some(cgroup) = &shell.cgroup {
			let value = match cgroup.use_text() {
				Some(used) => format!("{} \u{b7} {used}", cgroup.path),
				None => cgroup.path.clone(),
			};
			rows.push(("cgroup".into(), value));
		}
	}
	rows
}

#[cfg(test)]
#[path = "diagnostics_processes_property_tests.rs"]
mod property_tests;
#[cfg(test)]
#[path = "diagnostics_processes_tests.rs"]
mod tests;
