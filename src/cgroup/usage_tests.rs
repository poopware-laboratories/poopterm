//! Tests of reading a shell's cgroup and use from `/proc` and cgroupfs.
use super::{cpu, memory, of, path};
use std::time::Duration;

#[test]
fn a_cgroup_path_comes_from_the_unified_hierarchy_alone() {
	assert_eq!(
		path("0::/user.slice/app-poopterm-terminal-1.scope/tab-3\n").as_deref(),
		Some("/user.slice/app-poopterm-terminal-1.scope/tab-3")
	);
	assert_eq!(path("0::/\n").as_deref(), Some("/"));
	// Hybrid hierarchies list more than the unified one.
	assert_eq!(path("0::/user.slice\n1:cpu:/user.slice\n"), None);
	// Not cgroup2, not absolute, or missing.
	assert_eq!(path("2:cpu:/user.slice\n"), None);
	assert_eq!(path("0::user.slice\n"), None);
	assert_eq!(path(""), None);
}

#[test]
fn memory_current_is_the_number_it_holds() {
	assert_eq!(memory("0\n"), Some(0));
	assert_eq!(memory("1536\n"), Some(1536));
	assert_eq!(memory(" 42 "), Some(42));
	assert_eq!(memory(""), None);
	assert_eq!(memory("12 KiB"), None);
	assert_eq!(memory("-1"), None);
}

#[test]
fn our_own_process_has_a_unified_cgroup() {
	// The kernel gives every Linux process a cgroup2 path, even the root.
	let usage = of(std::process::id()).expect("our own cgroup");
	assert!(usage.path.starts_with('/'), "{usage:?}");
	// Whatever the mount grants, the numbers are absent or parsable.
	let _ = (usage.memory, usage.cpu);
}

#[test]
fn a_process_that_is_gone_has_no_cgroup() {
	// A pid no process can have: u32::MAX is above pid_max.
	assert_eq!(of(u32::MAX), None);
}

#[test]
fn cpu_use_is_the_usage_usec_total() {
	let stat = "usage_usec 2500\nuser_usec 1000\nsystem_usec 1500\nnr_periods 0\n";
	assert_eq!(cpu(stat), Some(Duration::from_micros(2500)));
	assert_eq!(cpu("usage_usec 0\n"), Some(Duration::ZERO));
	// Other keys around it, and no key at all.
	assert_eq!(
		cpu("user_usec 1\nusage_usec 9\nsystem_usec 2\n"),
		Some(Duration::from_micros(9))
	);
	assert_eq!(cpu("user_usec 1\n"), None);
	assert_eq!(cpu("usage_usec nope\n"), None);
	assert_eq!(cpu(""), None);
}
