//! Property tests of the cgroup and use parsers: arbitrary kernel and
//! cgroupfs text never panics, and the shapes the kernel writes read back.
use super::{cpu, memory, path};
use std::time::Duration;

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
}

fn text(random: &mut Random) -> String {
	let length = random.below(80) as usize;
	(0..length)
		.map(|_| {
			let pick = random.below(6);
			match pick {
				0 => '/',
				1 => '\n',
				2 => ' ',
				3 => '0',
				4 => '9',
				_ => char::from(b'a' + random.below(26) as u8),
			}
		})
		.collect()
}

#[test]
fn arbitrary_proc_cgroup_text_is_rejected_or_one_absolute_path() {
	let mut random = Random(0xc0ff_ee00_0000_0001);
	for case in 0..2_000 {
		let text = text(&mut random);
		if let Some(found) = path(&text) {
			assert!(found.starts_with('/'), "case {case}: {text:?}");
			assert!(!found.contains('\n'), "case {case}: {text:?}");
			assert_eq!(text.lines().count(), 1, "case {case}: {text:?}");
			assert!(text.starts_with("0::"), "case {case}: {text:?}");
		}
	}
}

#[test]
fn a_unified_path_reads_back_whatever_its_segments() {
	let mut random = Random(0xdead_c0de_0000_0001);
	for _ in 0..1_000 {
		let depth = random.below(8) + 1;
		let mut wanted = String::new();
		for _ in 0..depth {
			let length = random.below(20) + 1;
			let segment: String = (0..length)
				.map(|_| char::from(b'a' + random.below(26) as u8))
				.collect();
			wanted.push('/');
			wanted.push_str(&segment);
		}
		let proc = format!("0::{wanted}\n");
		assert_eq!(path(&proc).as_deref(), Some(wanted.as_str()));
	}
}

#[test]
fn only_one_unified_line_is_a_path() {
	assert_eq!(path("0::/\n").as_deref(), Some("/"));
	assert_eq!(path("0::/a/b").as_deref(), Some("/a/b"));
	// A second line, usually another hierarchy, is not unified alone.
	assert_eq!(path("0::/a\n1:cpu:/a\n"), None);
	assert_eq!(path("0::/a\n\n"), None);
	// Other controllers, a relative path, and no prefix.
	assert_eq!(path("1::/a\n"), None);
	assert_eq!(path("0::a\n"), None);
	assert_eq!(path("::/a\n"), None);
}

#[test]
fn arbitrary_memory_text_is_none_or_the_number_it_holds() {
	let mut random = Random(0x1234_5678_0000_0001);
	for case in 0..2_000 {
		let text = text(&mut random);
		if let Some(bytes) = memory(&text) {
			let trimmed = text.trim().trim_start_matches('+');
			let digits = trimmed.trim_start_matches('0');
			let expected = if digits.is_empty() { "0" } else { digits };
			assert_eq!(bytes.to_string(), expected, "case {case}: {text:?}");
		}
	}
	assert_eq!(memory(" 00042\n"), Some(42));
	assert_eq!(memory("18446744073709551615"), Some(u64::MAX));
	assert_eq!(memory("18446744073709551616"), None);
	assert_eq!(memory("-0"), None);
}

#[test]
fn arbitrary_cpu_stats_are_none_or_a_duration() {
	let mut random = Random(0x9876_5432_0000_0001);
	for case in 0..2_000 {
		let text = text(&mut random);
		if let Some(time) = cpu(&text) {
			// Parsed from microseconds, so nanoseconds are those exactly.
			assert_eq!(time.as_nanos(), time.as_micros() * 1_000, "case {case}");
			assert!(time.as_micros() <= u128::from(u64::MAX), "case {case}");
		}
	}
}

#[test]
fn usage_usec_is_found_at_any_line_and_parsed_exactly() {
	let mut random = Random(0x1357_9bdf_0000_0001);
	for _ in 0..500 {
		let mut lines = Vec::new();
		for _ in 0..random.below(8) {
			lines.push(format!(
				"key_{} {}",
				random.below(1000),
				random.below(1 << 20)
			));
		}
		let usec = random.next();
		let at = random.below(lines.len() as u64 + 1) as usize;
		lines.insert(at, format!("usage_usec {usec}"));
		let stat = lines.join("\n");
		assert_eq!(cpu(&stat), Some(Duration::from_micros(usec)), "{stat}");
	}
}

#[test]
fn a_cpu_stat_without_the_key_or_with_a_bad_one_is_none() {
	assert_eq!(cpu("user_usec 10\nsystem_usec 20\n"), None);
	assert_eq!(cpu("usage_usec\n"), None);
	assert_eq!(cpu("usage_usec nope\n"), None);
	assert_eq!(cpu("usage_usec -1\n"), None);
	assert_eq!(cpu("usage_usec 999999999999999999999999\n"), None);
	assert_eq!(cpu(" usage_usec 5\n"), None);
}
