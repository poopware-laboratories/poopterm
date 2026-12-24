//! Tests of the Processes section's model: programs, units, delegation,
//! and the rows the report lists.
use super::{
	Backend, Cgroup, Delegation, Facts, Processes, Shell, cpu, memory, processes, program, rows,
};
use std::time::Duration;

fn cgroup(path: &str) -> Cgroup {
	Cgroup {
		path: path.into(),
		memory: None,
		cpu: None,
	}
}

fn fact(tab: usize, command: &str, pid: Option<u32>) -> Facts {
	Facts {
		tab,
		command: command.into(),
		pid,
		backend: if pid.is_some() {
			Backend::Pty
		} else {
			Backend::InProcess
		},
		cgroup: None,
	}
}

#[test]
fn a_command_is_listed_by_its_program_alone() {
	assert_eq!(program("/usr/bin/fish"), "fish");
	assert_eq!(program("fish"), "fish");
	assert_eq!(program(""), "shell");
	assert_eq!(program("/"), "shell");
	assert_eq!(program("  "), "shell");
	// The app hands over the program, never its arguments.
	let shell = processes(vec![fact(1, "/bin/zsh", Some(7))], Delegation::Unsupported);
	assert_eq!(shell.shells[0].program, "zsh");
}

#[test]
fn shells_are_listed_in_tab_order_with_their_pids() {
	let facts = vec![
		fact(2, "/bin/bash", Some(20)),
		fact(1, "/bin/fish", Some(10)),
		fact(1, "built-in shell", None),
	];
	let listed = processes(facts, Delegation::Unsupported);
	let tabs: Vec<usize> = listed.shells.iter().map(|shell| shell.tab).collect();
	assert_eq!(tabs, [1, 1, 2]);
	assert_eq!(listed.shells[0].program, "fish");
	assert_eq!(listed.shells[1].pid_text(), "\u{2014}");
	assert_eq!(listed.shells[2].pid_text(), "20");
}

#[test]
fn each_backend_names_how_the_shell_runs() {
	let listed = processes(
		vec![
			fact(1, "/bin/bash", Some(10)),
			fact(2, "built-in shell", None),
		],
		Delegation::Unsupported,
	);
	assert_eq!(listed.shells[0].backend.name(), "Our PTY");
	assert_eq!(listed.shells[1].backend.name(), "In-process");
	assert_eq!(listed.shells[0].line(), "bash \u{b7} PID 10 \u{b7} Our PTY");
	assert_eq!(
		listed.shells[1].line(),
		"built-in shell \u{b7} PID \u{2014} \u{b7} In-process"
	);
}

#[test]
fn memory_uses_binary_units() {
	assert_eq!(memory(0), "0 B");
	assert_eq!(memory(1023), "1023 B");
	assert_eq!(memory(1024), "1.0 KiB");
	assert_eq!(memory(1536), "1.5 KiB");
	assert_eq!(memory(12 * 1024 * 1024 + 300 * 1024), "12.3 MiB");
	assert_eq!(memory(3 * 1024 * 1024 * 1024), "3.0 GiB");
	// Larger than any u64 holds in TiB: TiB is the last unit.
	assert_eq!(memory(u64::MAX), "16777216.0 TiB");
}

#[test]
fn memory_rounds_into_the_next_unit_instead_of_saying_1024() {
	assert_eq!(memory(1024 * 1024 - 1), "1.0 MiB");
	assert_eq!(memory(1024 * 1024 * 1024 - 1), "1.0 GiB");
	// A value that only rounds up at one decimal stays below the next unit
	// when it does not carry.
	assert_eq!(memory(1024 * 1024 + 100 * 1024), "1.1 MiB");
}

#[test]
fn programs_lose_trailing_and_doubled_directories() {
	assert_eq!(program("/bin/"), "bin");
	assert_eq!(program("//usr///bin/zsh"), "zsh");
	assert_eq!(program("a b"), "a b");
	assert_eq!(program("\t"), "shell");
	assert_eq!(program("\u{0}"), "\u{0}");
}

#[test]
fn pid_text_keeps_every_pid_the_kernel_can_give() {
	for pid in [0, 1, 999, 4_194_304, u32::MAX] {
		let shell = Shell {
			tab: 1,
			program: "sh".into(),
			pid: Some(pid),
			backend: Backend::Pty,
			cgroup: None,
		};
		assert_eq!(shell.pid_text(), pid.to_string());
	}
}

#[test]
fn shells_of_one_tab_keep_their_order_when_neither_has_a_pid() {
	let facts = vec![fact(1, "/bin/first", None), fact(1, "/bin/second", None)];
	let listed = processes(facts, Delegation::Unsupported);
	let programs: Vec<&str> = listed.shells.iter().map(|s| s.program.as_str()).collect();
	assert_eq!(programs, ["first", "second"]);
}

#[test]
fn a_delegated_path_is_cleaned_like_every_other_line() {
	let line = Delegation::Tree("/scope\u{1b}[31m".into()).line().unwrap();
	assert!(!line.contains('\u{1b}'), "{line:?}");
	assert!(line.starts_with("systemd scope /scope"), "{line:?}");
}

#[test]
fn a_cgroup_path_is_cleaned_when_the_shell_is_built() {
	let facts = vec![Facts {
		cgroup: Some(Cgroup {
			path: "/tab\u{7}".into(),
			memory: None,
			cpu: None,
		}),
		..fact(1, "/bin/sh", Some(1))
	}];
	let listed = processes(facts, Delegation::Unsupported);
	let path = &listed.shells[0].cgroup.as_ref().unwrap().path;
	assert!(!path.contains('\u{7}'), "{path:?}");
}

#[test]
fn cpu_time_reads_in_ms_s_min_and_h() {
	assert_eq!(cpu(Duration::ZERO), "0 ms");
	assert_eq!(cpu(Duration::from_millis(999)), "999 ms");
	assert_eq!(cpu(Duration::from_millis(1000)), "1.0 s");
	assert_eq!(cpu(Duration::from_millis(1250)), "1.2 s");
	assert_eq!(cpu(Duration::from_secs(59)), "59.0 s");
	assert_eq!(cpu(Duration::from_secs(60)), "1 min 0 s");
	assert_eq!(cpu(Duration::from_secs(125)), "2 min 5 s");
	assert_eq!(cpu(Duration::from_secs(3600)), "1 h 0 min");
	assert_eq!(cpu(Duration::from_secs(7325)), "2 h 2 min");
}

#[test]
fn a_cgroup_reports_the_use_it_knows() {
	let mut group = cgroup("/user.slice/tab-1");
	assert_eq!(group.use_text(), None);
	group.memory = Some(1536);
	assert_eq!(group.use_text().as_deref(), Some("1.5 KiB"));
	group.cpu = Some(Duration::from_secs(2));
	assert_eq!(group.use_text().as_deref(), Some("1.5 KiB \u{b7} 2.0 s"));
	let only_cpu = Cgroup {
		path: "/tab-2".into(),
		memory: None,
		cpu: Some(Duration::from_millis(20)),
	};
	assert_eq!(only_cpu.use_text().as_deref(), Some("20 ms"));
}

#[test]
fn delegation_says_where_the_shells_cgroups_are() {
	assert_eq!(Delegation::Unsupported.line(), None);
	assert_eq!(
		Delegation::Tree("/user.slice/app-poopterm-terminal-1.scope".into())
			.line()
			.as_deref(),
		Some("systemd scope /user.slice/app-poopterm-terminal-1.scope")
	);
	assert_eq!(
		Delegation::FallingBack.line().as_deref(),
		Some("not delegated; each shell gets a systemd scope")
	);
}

#[test]
fn the_report_rows_put_the_delegation_first_and_a_cgroup_under_its_shell() {
	let mut group = cgroup("/user.slice/tab-1");
	group.memory = Some(1024);
	group.cpu = Some(Duration::from_millis(1500));
	let facts = vec![
		Facts {
			cgroup: Some(group),
			..fact(1, "/bin/bash", Some(10))
		},
		fact(2, "/bin/fish", Some(20)),
	];
	let listed = processes(facts, Delegation::Tree("scope".into()));
	let rows = rows(&listed);
	let labels: Vec<&str> = rows.iter().map(|(label, _)| label.as_str()).collect();
	assert_eq!(labels, ["Delegation", "Tab 1", "cgroup", "Tab 2"]);
	assert_eq!(rows[0].1, "systemd scope scope");
	assert_eq!(rows[1].1, "bash \u{b7} PID 10 \u{b7} Our PTY");
	assert_eq!(rows[2].1, "/user.slice/tab-1 \u{b7} 1.0 KiB \u{b7} 1.5 s");
	assert_eq!(rows[3].1, "fish \u{b7} PID 20 \u{b7} Our PTY");
}

#[test]
fn no_shells_means_no_section() {
	let empty = Processes::default();
	assert!(rows(&empty).is_empty());
	// A delegation alone is not a section either.
	let delegated = Processes {
		delegation: Delegation::FallingBack,
		shells: Vec::new(),
	};
	assert!(rows(&delegated).is_empty());
}

#[test]
fn a_shell_without_a_cgroup_has_no_cgroup_row() {
	let listed = processes(
		vec![Facts {
			cgroup: None,
			..fact(1, "/bin/bash", Some(10))
		}],
		Delegation::Unsupported,
	);
	let rows = rows(&listed);
	assert_eq!(rows.len(), 1);
	assert_eq!(rows[0].0, "Tab 1");
	assert_eq!(
		listed.shells,
		[Shell {
			tab: 1,
			program: "bash".into(),
			pid: Some(10),
			backend: Backend::Pty,
			cgroup: None,
		}]
	);
}
