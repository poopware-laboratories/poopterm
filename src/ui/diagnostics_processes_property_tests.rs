//! Property tests of the Processes model: every path, size and duration
//! stays one clean line, and every shell reaches the report once.
use super::*;
use std::time::Duration;

/// A deterministic xorshift, so a failure reproduces.
struct Random(u64);

impl Random {
	fn next(&mut self) -> u64 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		self.0
	}

	fn below(&mut self, n: u64) -> u64 {
		self.next() % n
	}

	fn pick<'a>(&mut self, values: &'a [&'a str]) -> &'a str {
		values[self.below(values.len() as u64) as usize]
	}
}

#[test]
fn any_command_becomes_one_nonempty_program_without_a_directory() {
	let mut random = Random(0x51f1_1e57_0000_0001);
	let pieces = ["/", "bin", "s", "fish", " ", "", "\\", "zsh", "a.b-c_d"];
	for case in 0..2_000 {
		let length = random.below(12) as usize;
		let command: String = (0..length)
			.map(|_| random.pick(&pieces))
			.collect::<String>()
			.chars()
			.take(80)
			.collect();
		let program = program(&command);
		assert!(!program.is_empty(), "case {case}: {command:?}");
		assert!(!program.contains('/'), "case {case}: {command:?}");
		assert_eq!(program, program.trim(), "case {case}: {command:?}");
		assert!(!program.contains('\0'), "case {case}: {command:?}");
	}
}

#[test]
fn memory_is_always_a_number_in_the_unit_it_says() {
	let units = ["B", "KiB", "MiB", "GiB", "TiB"];
	let mut sizes = vec![
		0,
		1,
		1023,
		1024,
		1025,
		1536,
		1024 * 1024 - 1,
		1024 * 1024,
		1024 * 1024 + 1,
		3 * 1024 * 1024 * 1024,
		u64::MAX,
	];
	let mut random = Random(0x1234_5678_9abc_def0);
	for _ in 0..500 {
		sizes.push(random.next());
	}
	for bytes in sizes {
		let text = memory(bytes);
		if bytes < 1024 {
			assert_eq!(text, format!("{bytes} B"), "{bytes}");
			continue;
		}
		let (number, unit) = text.split_once(' ').expect(&text);
		assert!(units.contains(&unit), "{bytes}: {text}");
		assert_eq!(number.split('.').count(), 2, "{bytes}: {text}");
		let value: f64 = number.parse().unwrap();
		assert!(value >= 1.0, "{bytes}: {text}");
		// The last unit has nowhere larger to round into.
		if unit != "TiB" {
			assert!(value < 1024.0, "{bytes}: {text}");
		}
	}
}

#[test]
fn cpu_time_is_one_line_whose_unit_matches_its_length() {
	let mut random = Random(0xfeed_face_0000_0001);
	let mut values = vec![
		Duration::ZERO,
		Duration::from_millis(1),
		Duration::from_millis(999),
		Duration::from_millis(1000),
		Duration::from_secs(59),
		Duration::from_secs(60),
		Duration::from_secs(3599),
		Duration::from_secs(3600),
		Duration::from_secs(u64::MAX),
	];
	for _ in 0..500 {
		values.push(Duration::from_millis(random.next() % 10_000_000));
	}
	for time in values {
		let text = cpu(time);
		assert!(!text.is_empty() && !text.contains('\n'), "{time:?}");
		let millis = time.as_millis();
		if millis < 1000 {
			assert!(text.ends_with(" ms"), "{time:?}: {text}");
		} else if time.as_secs() < 60 {
			assert!(
				text.ends_with(" s") && text.contains('.'),
				"{time:?}: {text}"
			);
		} else if time.as_secs() < 3600 {
			assert!(
				text.contains(" min ") && text.ends_with(" s"),
				"{time:?}: {text}"
			);
		} else {
			assert!(
				text.ends_with(" min") && text.contains(" h "),
				"{time:?}: {text}"
			);
		}
	}
}

#[test]
fn every_fact_reaches_the_list_exactly_once_in_tab_order() {
	let mut random = Random(0x0bad_cafe_f00d_d00d);
	let commands = ["/bin/bash", "/usr/bin/fish", "built-in shell", "/", ""];
	let mut facts = Vec::new();
	for _ in 0..200 {
		let tab = random.below(6) as usize;
		let pid = (random.below(3) != 0).then(|| random.below(50_000) as u32);
		facts.push(Facts {
			tab,
			command: random.pick(&commands).into(),
			pid,
			backend: if pid.is_some() {
				Backend::Pty
			} else {
				Backend::InProcess
			},
			cgroup: None,
		});
	}
	let before: Vec<(usize, Option<u32>, String)> = facts
		.iter()
		.map(|fact| (fact.tab, fact.pid, program(&fact.command)))
		.collect();
	let listed = processes(facts, Delegation::Unsupported);
	assert_eq!(listed.shells.len(), before.len());
	let keys: Vec<(usize, Option<u32>)> = listed
		.shells
		.iter()
		.map(|shell| (shell.tab, shell.pid))
		.collect();
	let mut ordered = keys.clone();
	// The None PID sorts last within a tab, as the model does.
	ordered.sort_by_key(|&(tab, pid)| (tab, pid.unwrap_or(u32::MAX)));
	assert_eq!(keys, ordered);
	let mut expected = before;
	let mut seen: Vec<(usize, Option<u32>, String)> = listed
		.shells
		.iter()
		.map(|shell| (shell.tab, shell.pid, shell.program.clone()))
		.collect();
	expected.sort();
	seen.sort();
	assert_eq!(seen, expected);
}

#[test]
fn rows_pair_every_shell_with_its_cgroup_and_nothing_else() {
	let mut random = Random(0xdead_beef_0000_0001);
	for count in 0..50 {
		let mut facts = Vec::new();
		for tab in 0..count {
			facts.push(Facts {
				tab: tab + 1,
				command: "/bin/bash".into(),
				pid: None,
				backend: Backend::InProcess,
				cgroup: Some(Cgroup {
					path: format!("/tab-{}", tab + 1),
					memory: (random.below(2) == 0).then(|| random.next()),
					cpu: (random.below(2) == 0).then(|| Duration::from_millis(random.next() % 5000)),
				}),
			});
		}
		let listed = processes(facts, Delegation::FallingBack);
		let rows = rows(&listed);
		if count == 0 {
			assert!(rows.is_empty());
			continue;
		}
		assert_eq!(rows.len(), 1 + 2 * count, "{count}");
		assert_eq!(rows[0].0, "Delegation");
		for tab in 1..=count {
			let first = 1 + 2 * (tab - 1);
			let second = first + 1;
			assert_eq!(rows[first].0, format!("Tab {tab}"));
			assert_eq!(rows[second].0, "cgroup");
			assert!(rows[second].1.starts_with(&format!("/tab-{tab}")));
		}
	}
}

#[test]
fn a_cgroup_says_memory_then_cpu_and_never_a_trailing_separator() {
	let mut random = Random(0xabcd_ef01_2345_6789);
	for _ in 0..500 {
		let group = Cgroup {
			path: "/x".into(),
			memory: (random.below(2) == 0).then(|| random.next()),
			cpu: (random.below(2) == 0).then(|| Duration::from_millis(random.next() % 10_000)),
		};
		let text = group.use_text();
		match (group.memory, group.cpu) {
			(None, None) => assert_eq!(text, None),
			(memory_value, cpu_value) => {
				let text = text.expect("use");
				assert!(!text.starts_with(' ') && !text.ends_with(' '));
				assert_eq!(
					text.matches(" \u{b7} ").count(),
					usize::from(memory_value.is_some() && cpu_value.is_some())
				);
				if let Some(bytes) = memory_value {
					assert!(text.starts_with(&memory(bytes)), "{text}");
				}
				if let Some(time) = cpu_value {
					assert!(text.ends_with(&cpu(time)), "{text}");
				}
			}
		}
	}
}

#[test]
fn a_hostile_command_or_path_stays_clean_on_the_page_and_in_the_report() {
	let hostile = "/bin/ba\u{1b}[2Jsh\nrm";
	let facts = vec![Facts {
		tab: 1,
		command: hostile.into(),
		pid: Some(1),
		backend: Backend::Pty,
		cgroup: Some(Cgroup {
			path: "/tab\u{1b}[31m".into(),
			memory: None,
			cpu: None,
		}),
	}];
	let listed = processes(facts, Delegation::Tree("/scope\u{1b}[0m".into()));
	for text in [
		listed.shells[0].program.clone(),
		listed.shells[0].cgroup.as_ref().unwrap().path.clone(),
		listed.delegation.line().unwrap(),
	] {
		assert!(!text.contains('\u{1b}'), "{text:?}");
		assert!(!text.contains('\n'), "{text:?}");
	}
	let text = rows(&listed)
		.into_iter()
		.map(|(_, value)| value)
		.collect::<String>();
	assert!(!text.contains('\u{1b}') && !text.contains('\n'), "{text:?}");
}

#[test]
fn memory_and_cpu_text_are_the_only_things_use_text_joins() {
	let group = Cgroup {
		path: "/x".into(),
		memory: Some(1024),
		cpu: Some(Duration::from_millis(1500)),
	};
	assert_eq!(group.use_text().unwrap(), format!("1.0 KiB \u{b7} 1.5 s"));
}
