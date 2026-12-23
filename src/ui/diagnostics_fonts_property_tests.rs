//! Property tests of the Fonts model: any names stay clean and bounded,
//! and every font reaches exactly one row.
use super::{Fonts, fonts, rows};
use crate::warnings::LONGEST;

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

#[test]
fn any_names_stay_one_bounded_clean_line() {
	let mut random = Random(0xf0f0_1234_0000_0001);
	let pieces = ["Mono", " ", "\n", "\u{1b}[31m", ", ", "漢", "", "x"];
	for case in 0..2_000 {
		let count = random.below(8) as usize;
		let name: String = (0..count)
			.map(|_| pieces[random.below(pieces.len() as u64) as usize])
			.collect();
		let fonts = fonts(
			&name,
			std::slice::from_ref(&name),
			std::slice::from_ref(&name),
		);
		for line in [&fonts.primary, &fonts.fallbacks[0], &fonts.system[0]] {
			assert!(!line.contains('\n'), "case {case}: {line:?}");
			assert!(!line.contains('\u{1b}'), "case {case}: {line:?}");
			assert!(
				line.len() <= LONGEST,
				"case {case}: {} > {LONGEST}",
				line.len()
			);
		}
		if !name.is_empty() {
			assert_eq!(rows(&fonts).len(), 3, "case {case}");
		}
	}
}

#[test]
fn every_loaded_font_is_named_once_in_order() {
	let mut random = Random(0x1234_abcd_0000_0001);
	for count in 0..40usize {
		let fallbacks: Vec<String> = (0..count).map(|i| format!("Fallback {i}")).collect();
		let system: Vec<String> = (0..count).map(|i| format!("System {i}")).collect();
		let fonts = fonts("Primary", &fallbacks, &system);
		let rows = rows(&fonts);
		assert_eq!(rows.len(), 3);
		for (at, name) in fallbacks.iter().enumerate() {
			assert!(rows[1].1.contains(name), "fallback {at}: {}", rows[1].1);
		}
		for (at, name) in system.iter().enumerate() {
			assert!(rows[2].1.contains(name), "system {at}: {}", rows[2].1);
		}
		// There are exactly as many separators as names after the first.
		assert_eq!(rows[1].1.matches(", ").count(), count.saturating_sub(1));
		assert_eq!(rows[2].1.matches(", ").count(), count.saturating_sub(1));
		let _ = random.next();
	}
}

#[test]
fn the_primary_name_is_kept_in_full_under_the_limit() {
	let mut random = Random(0x9876_5432_0000_0001);
	for _ in 0..500 {
		let length = random.below(LONGEST as u64 + 1) as usize;
		let name: String = std::iter::repeat_n('f', length).collect();
		let fonts = fonts(&name, &[], &[]);
		assert_eq!(fonts.primary.len(), length);
		assert_eq!(
			rows(&Fonts {
				primary: name.clone(),
				..fonts
			})
			.len(),
			3
		);
	}
}
