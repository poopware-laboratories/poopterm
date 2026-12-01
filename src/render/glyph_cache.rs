//! A bounded cache that keeps what was used recently instead of emptying.
//!
//! Entries live in two generations. A lookup finds the current one first and
//! moves a hit from the previous one into it; [`Generations::trim`], once per
//! frame, drops the previous generation when the two hold more than the
//! budget and starts a new one. What a frame draws so survives the next trim,
//! and what no frame drew since the last trim goes, so a screen of more
//! distinct glyphs than the budget is not rasterized again on every frame.
use std::{borrow::Borrow, collections::hash_map::Entry, hash::Hash};

use super::super::fxhash::FxHashMap;

pub(crate) struct Generations<K, V> {
	current: FxHashMap<K, V>,
	previous: FxHashMap<K, V>,
	budget: usize,
}

impl<K: Hash + Eq, V> Generations<K, V> {
	pub(crate) fn new(budget: usize) -> Self {
		Self {
			current: FxHashMap::default(),
			previous: FxHashMap::default(),
			budget,
		}
	}

	/// The value for `key`, made with `make` only when neither generation
	/// has it. A hit in the current generation costs one hash lookup.
	#[inline]
	pub(crate) fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
		match self.current.entry(key) {
			Entry::Occupied(entry) => entry.into_mut(),
			Entry::Vacant(entry) => {
				let value = self.previous.remove(entry.key()).unwrap_or_else(make);
				entry.insert(value)
			}
		}
	}

	/// Whether either generation has `key`, moving it into the current one;
	/// [`Self::get`] then finds it.
	pub(crate) fn promote<Q>(&mut self, key: &Q) -> bool
	where
		K: Borrow<Q>,
		Q: Hash + Eq + ?Sized,
	{
		if self.current.contains_key(key) {
			return true;
		}
		let Some((key, value)) = self.previous.remove_entry(key) else {
			return false;
		};
		self.current.insert(key, value);
		true
	}

	/// The value for `key` in the current generation, after [`Self::promote`]
	/// or [`Self::insert`].
	pub(crate) fn get<Q>(&self, key: &Q) -> Option<&V>
	where
		K: Borrow<Q>,
		Q: Hash + Eq + ?Sized,
	{
		self.current.get(key)
	}

	pub(crate) fn insert(&mut self, key: K, value: V) {
		self.current.insert(key, value);
	}

	/// Bounds memory use: over budget, drops what was not used since the
	/// last trim. Call once per frame, before drawing.
	pub(crate) fn trim(&mut self) {
		if self.len() > self.budget {
			// Reuses the dropped generation's allocation for the next one.
			std::mem::swap(&mut self.current, &mut self.previous);
			self.current.clear();
		}
	}

	/// Drops every entry, e.g. after the font size changes.
	pub(crate) fn clear(&mut self) {
		self.current.clear();
		self.previous.clear();
	}

	pub(crate) fn len(&self) -> usize {
		self.current.len() + self.previous.len()
	}
}

#[cfg(test)]
#[path = "glyph_cache_tests.rs"]
mod tests;
