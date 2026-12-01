//! Tests for the two-generation glyph cache.
use std::cell::Cell;

use super::{
	super::{FontSet, MAX_CACHED_GLYPHS, tests::bundled},
	Generations,
};

/// A cache of `budget` entries whose values count how often `make` ran.
fn filled(budget: usize, keys: std::ops::Range<u32>) -> Generations<u32, u32> {
	let mut cache = Generations::new(budget);
	for key in keys {
		cache.get_or_insert_with(key, || key * 10);
	}
	cache
}

/// Looks `key` up, returning its value and whether it had to be made.
fn fetch(cache: &mut Generations<u32, u32>, key: u32) -> (u32, bool) {
	let made = Cell::new(false);
	let value = *cache.get_or_insert_with(key, || {
		made.set(true);
		key * 10
	});
	(value, made.get())
}

#[test]
fn a_hit_returns_the_stored_value_without_making_it_again() {
	let mut cache = filled(8, 0..3);
	assert_eq!(fetch(&mut cache, 1), (10, false));
	assert_eq!(fetch(&mut cache, 7), (70, true));
	assert_eq!(cache.len(), 4);
}

#[test]
fn trim_within_budget_keeps_everything() {
	let mut cache = filled(8, 0..8);
	cache.trim();
	cache.trim();
	assert_eq!(cache.len(), 8, "exactly the budget is not over it");
	for key in 0..8 {
		assert_eq!(fetch(&mut cache, key), (key * 10, false));
	}
}

#[test]
fn trim_over_budget_keeps_entries_used_since_the_last_trim() {
	// The cliff in #376: a working set over the budget used to be cleared
	// every frame and rasterized again; now one frame's glyphs survive.
	let mut cache = filled(4, 0..6);
	cache.trim();
	for key in 0..6 {
		assert_eq!(fetch(&mut cache, key), (key * 10, false), "{key} survives");
	}
	cache.trim();
	for key in 0..6 {
		assert_eq!(fetch(&mut cache, key), (key * 10, false), "{key} again");
	}
}

#[test]
fn entries_unused_for_a_whole_generation_are_dropped() {
	let mut cache = filled(4, 0..5);
	cache.trim();
	// Only 1 and 3 are drawn in the next frame.
	fetch(&mut cache, 1);
	fetch(&mut cache, 3);
	assert_eq!(
		cache.len(),
		5,
		"promotion moves entries, it does not copy them"
	);
	cache.trim();
	assert_eq!(cache.len(), 2, "the unused ones went");
	assert_eq!(fetch(&mut cache, 1), (10, false));
	assert_eq!(fetch(&mut cache, 3), (30, false));
	assert_eq!(fetch(&mut cache, 0), (0, true));
}

#[test]
fn an_idle_oversized_cache_empties_after_two_trims() {
	let mut cache = filled(4, 0..10);
	cache.trim();
	assert_eq!(cache.len(), 10, "one frame of grace");
	cache.trim();
	assert_eq!(cache.len(), 0);
}

#[test]
fn memory_stays_within_the_budget_or_one_frames_working_set() {
	// Frames scroll through distinct keys, 3 new ones each and none reused:
	// a trim keeps at most the budget plus one frame's new keys, so a frame
	// sees at most the budget plus two frames' new keys.
	let mut cache = Generations::new(16);
	let mut peak = 0;
	for frame in 0..100u32 {
		for key in frame * 3..frame * 3 + 3 {
			cache.get_or_insert_with(key, || key);
		}
		peak = peak.max(cache.len());
		assert!(cache.len() <= 16 + 2 * 3, "frame {frame}: {}", cache.len());
		cache.trim();
		assert!(cache.len() <= 16 + 3, "after trim {frame}: {}", cache.len());
	}
	assert_eq!(
		peak, 21,
		"the bound above is reached, so it is the right one"
	);
}

#[test]
fn a_steady_working_set_under_the_budget_settles_after_stale_entries_go() {
	// 10 keys drawn every frame, plus a burst of stale ones that pushes the
	// total over budget once: the burst goes, the working set stays.
	let mut cache = filled(12, 0..10);
	for key in 100..105 {
		fetch(&mut cache, key);
	}
	for _ in 0..3 {
		cache.trim();
		for key in 0..10 {
			assert_eq!(fetch(&mut cache, key), (key * 10, false));
		}
	}
	assert_eq!(cache.len(), 10);
}

#[test]
fn clear_empties_both_generations() {
	let mut cache = filled(4, 0..6);
	cache.trim();
	fetch(&mut cache, 2);
	cache.clear();
	assert_eq!(cache.len(), 0);
	assert_eq!(fetch(&mut cache, 2), (20, true));
}

#[test]
fn promote_finds_entries_in_either_generation_by_a_borrowed_key() {
	let mut cache: Generations<Box<[u32]>, u8> = Generations::new(1);
	cache.insert(vec![1, 2].into_boxed_slice(), 12);
	cache.insert(vec![3].into_boxed_slice(), 3);
	cache.trim();
	assert!(cache.promote(&[1, 2][..]), "found in the older generation");
	assert_eq!(cache.get(&[1, 2][..]), Some(&12));
	assert!(cache.promote(&[1, 2][..]), "and now in the current one");
	assert!(!cache.promote(&[9][..]));
	assert_eq!(cache.get(&[9][..]), None);
	cache.trim();
	assert!(cache.promote(&[1, 2][..]), "promoted, so it survived");
	assert!(!cache.promote(&[3][..]), "never promoted, so it went");
	assert_eq!(cache.len(), 1);
}

#[test]
fn get_does_not_see_the_older_generation_until_promoted() {
	// `get` is the cheap read after `promote` or `insert`; it must not
	// promote by itself, or callers would skip the bookkeeping.
	let mut cache: Generations<u32, u32> = filled(1, 0..2);
	cache.trim();
	assert_eq!(cache.get(&0), None);
	assert!(cache.promote(&0));
	assert_eq!(cache.get(&0), Some(&0));
}

#[test]
#[ignore = "glyph cache benchmark; run explicitly in release mode"]
fn over_budget_frame_throughput() {
	// #376: a screen of more distinct glyphs than the cache budget, drawn
	// frame after frame with a trim before each, as `app::draw` does.
	let keys: Vec<(char, f32)> = (0..60)
		.flat_map(|size| ('!'..='~').map(move |ch| (ch, 10.0 + size as f32 * 0.5)))
		.collect();
	let mut fonts = FontSet::new(bundled(), Vec::new());
	for under in [false, true] {
		let keys = if under { &keys[..4000] } else { &keys[..] };
		let start = std::time::Instant::now();
		for _ in 0..30 {
			fonts.trim();
			for &(ch, px) in keys {
				std::hint::black_box(fonts.glyph(ch, px));
			}
		}
		println!(
			"glyph cache {} distinct: {:?} for 30 frames",
			keys.len(),
			start.elapsed()
		);
	}
}

/// The cache's rule written as plainly as possible, to test against: each
/// key remembers the trim count when it was last used, and a trim over
/// budget forgets every key not used since the trim before.
struct Model {
	budget: usize,
	trims: u32,
	used: std::collections::HashMap<u32, u32>,
}

impl Model {
	/// Whether `key` was missing, as `make` would have run.
	fn fetch(&mut self, key: u32) -> bool {
		self.used.insert(key, self.trims).is_none()
	}

	fn trim(&mut self) {
		if self.used.len() > self.budget {
			let trims = self.trims;
			self.used.retain(|_, &mut used| used == trims);
			self.trims += 1;
		}
	}
}

#[test]
fn the_cache_agrees_with_a_plain_model_of_its_rule() {
	for (budget, keys, per_frame) in [(4, 8, 3), (16, 40, 12), (16, 24, 30), (1, 5, 2)] {
		let mut cache = Generations::new(budget);
		let mut model = Model {
			budget,
			trims: 0,
			used: Default::default(),
		};
		let mut seed = 0x2545_f491_u32;
		for frame in 0..400 {
			for _ in 0..per_frame {
				// xorshift: a fixed, varied sequence of keys.
				seed ^= seed << 13;
				seed ^= seed >> 17;
				seed ^= seed << 5;
				let key = seed % keys;
				let (value, made) = fetch(&mut cache, key);
				assert_eq!(value, key * 10);
				assert_eq!(
					made,
					model.fetch(key),
					"budget {budget}, frame {frame}, key {key}"
				);
			}
			assert_eq!(
				cache.len(),
				model.used.len(),
				"budget {budget}, frame {frame}"
			);
			cache.trim();
			model.trim();
			assert_eq!(
				cache.len(),
				model.used.len(),
				"budget {budget}, after {frame}"
			);
		}
	}
}

#[test]
fn a_glyph_kept_across_trims_is_the_one_rasterized_fresh() {
	let mut fonts = FontSet::new(bundled(), Vec::new());
	fonts.glyph('a', 10.0);
	for ch in (0x100..0x100 + MAX_CACHED_GLYPHS as u32).filter_map(char::from_u32) {
		fonts.glyph(ch, 10.0);
	}
	fonts.trim();
	let (metrics, coverage) = bundled().rasterize('a', 10.0);
	let kept = fonts.glyph('a', 10.0);
	assert_eq!(kept.coverage, coverage);
	assert_eq!(kept.metrics.advance_width, metrics.advance_width);
	assert_eq!(
		(kept.metrics.width, kept.metrics.height),
		(metrics.width, metrics.height)
	);
	assert!(kept.color.is_none());
}

#[test]
fn each_presentation_of_a_character_is_kept_on_its_own() {
	use super::super::Presentation;
	let mut fonts = FontSet::new(bundled(), Vec::new());
	for ch in (0x100..0x101 + MAX_CACHED_GLYPHS as u32).filter_map(char::from_u32) {
		fonts.glyph(ch, 10.0);
	}
	fonts.trim();
	// The next frame draws ☃ as text only; its default form was not drawn.
	fonts.glyph('☃', 10.0);
	fonts.presented('☃', 10.0, Presentation::Text);
	let drawn = fonts.cached();
	fonts.trim();
	assert_eq!(fonts.cached(), 2, "of {drawn}, only the two drawn stay");
	fonts.trim();
	fonts.presented('☃', 10.0, Presentation::Text);
	assert_eq!(fonts.cached(), 2, "a hit, not a third entry");
}
