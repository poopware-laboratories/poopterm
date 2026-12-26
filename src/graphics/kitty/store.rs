//! Transmitted kitty images by id and number, with a memory quota enforced
//! by evicting the least recently used images.
use std::{sync::Arc, time::Instant};

use super::animation::Animation;
use crate::graphics::{Bitmap, KittyId, Rect};

/// Decoded bytes kept per terminal before old images are evicted.
pub(crate) const QUOTA: usize = 320 << 20;
/// Most virtual placements kept per terminal; past that the oldest go.
pub(crate) const MAX_VIRTUALS: usize = 4096;
/// Most images kept per terminal, so floods of tiny images stay cheap.
pub(crate) const MAX_IMAGES: usize = 4096;

#[derive(Clone)]
pub(crate) struct Image {
	pub id: u32,
	/// The client's image number (`I`), or 0.
	pub number: u32,
	pub animation: Animation,
	/// When the image was last transmitted or placed, for eviction.
	used: u64,
	/// The client's `N=1`: keep this image only briefly, so evict it first.
	pub transient: bool,
}

impl Image {
	/// The frame shown.
	pub(crate) fn bitmap(&self) -> &Arc<Bitmap> {
		self.animation.current_bitmap()
	}
}

/// A virtual placement (`U=1`), shown through Unicode placeholders.
#[derive(Clone, Debug)]
pub(crate) struct Virtual {
	pub key: KittyId,
	/// Columns and rows the image is fitted into.
	pub cells: (usize, usize),
	/// The part of the image shown.
	pub source: Rect,
}

#[derive(Clone)]
pub(crate) struct Store {
	images: Vec<Image>,
	quota: usize,
	bytes: usize,
	clock: u64,
	virtuals: Vec<Virtual>,
	/// Next id handed to images sent with only a number; counts down from
	/// the top so it rarely meets ids that clients choose.
	next_id: u32,
}

impl Default for Store {
	fn default() -> Self {
		Self::with_quota(QUOTA)
	}
}

impl Store {
	pub(crate) fn with_quota(quota: usize) -> Self {
		Self {
			images: Vec::new(),
			quota,
			bytes: 0,
			clock: 0,
			virtuals: Vec::new(),
			next_id: u32::MAX,
		}
	}

	#[cfg(test)]
	pub(crate) fn len(&self) -> usize {
		self.images.len()
	}

	#[cfg(test)]
	pub(crate) fn bytes(&self) -> usize {
		self.bytes
	}

	pub(crate) fn get(&self, id: u32) -> Option<&Image> {
		self.images.iter().find(|image| image.id == id)
	}

	pub(crate) fn ids(&self) -> impl Iterator<Item = u32> {
		self.images.iter().map(|image| image.id)
	}

	/// The newest image with this number.
	pub(crate) fn by_number(&self, number: u32) -> Option<&Image> {
		self
			.images
			.iter()
			.rev()
			.find(|image| image.number == number)
	}

	/// Marks an image as used now.
	pub(crate) fn touch(&mut self, id: u32) {
		self.clock += 1;
		let clock = self.clock;
		if let Some(image) = self.images.iter_mut().find(|image| image.id == id) {
			image.used = clock;
		}
	}

	/// Adds a virtual placement in place of one with the same id, or of the
	/// image's unnamed one: only the newest of those is ever shown.
	pub(crate) fn place_virtual(&mut self, placement: Virtual) {
		self.virtuals.retain(|other| other.key != placement.key);
		if self.virtuals.len() >= MAX_VIRTUALS {
			self.virtuals.remove(0);
		}
		self.virtuals.push(placement);
	}

	pub(crate) fn remove_virtuals(&mut self, remove: impl Fn(KittyId) -> bool) {
		self.virtuals.retain(|placement| !remove(placement.key));
	}

	pub(crate) fn has_virtuals(&self) -> bool {
		!self.virtuals.is_empty()
	}

	pub(crate) fn virtual_ids(&self) -> impl Iterator<Item = u32> {
		self.virtuals.iter().map(|placement| placement.key.image)
	}

	/// The virtual placement `id` names, with its bitmap: the newest of the
	/// image when its placement id is 0.
	pub(crate) fn virtual_placement(&self, id: KittyId) -> Option<(&Virtual, &Arc<Bitmap>)> {
		let placement = self.virtuals.iter().rev().find(|placement| {
			placement.key == id || id.placement == 0 && placement.key.image == id.image
		})?;
		Some((placement, self.get(id.image)?.bitmap()))
	}

	/// Removes an image and its virtual placements.
	pub(crate) fn remove(&mut self, id: u32) {
		self.virtuals.retain(|placement| placement.key.image != id);
		if let Some(index) = self.images.iter().position(|image| image.id == id) {
			let image = self.images.remove(index);
			self.bytes -= image.animation.bytes();
		}
	}

	/// Changes an image's frames, keeping the byte count, and marks it used.
	pub(crate) fn animation_mut<R>(
		&mut self,
		id: u32,
		change: impl FnOnce(&mut Animation) -> R,
	) -> Option<R> {
		self.clock += 1;
		let image = self.images.iter_mut().find(|image| image.id == id)?;
		image.used = self.clock;
		let before = image.animation.bytes();
		let result = change(&mut image.animation);
		self.bytes = self.bytes - before + image.animation.bytes();
		Some(result)
	}

	/// Moves running animations to `now`; returns the images whose shown
	/// frame changed.
	pub(crate) fn advance(&mut self, now: Instant) -> Vec<u32> {
		self
			.images
			.iter_mut()
			.filter_map(|image| image.animation.advance(now).then_some(image.id))
			.collect()
	}

	/// When the next frame of an animation `shown` says is visible is due.
	pub(crate) fn deadline(&self, shown: impl Fn(u32) -> bool) -> Option<Instant> {
		self
			.images
			.iter()
			.filter_map(|image| image.animation.deadline().filter(|_| shown(image.id)))
			.min()
	}

	/// Stores an image under `id`, or under a new id when `id` is 0, then
	/// evicts the least recently used other images until the store fits its
	/// quota, preferring images `shown` says are not on screen. Returns the
	/// id and the evicted ids, whose placements the caller removes.
	pub(crate) fn insert(
		&mut self,
		id: u32,
		number: u32,
		bitmap: Arc<Bitmap>,
		transient: bool,
		shown: impl Fn(u32) -> bool,
	) -> (u32, Vec<u32>) {
		let id = if id == 0 { self.free_id() } else { id };
		self.remove(id);
		let animation = Animation::new(bitmap);
		self.bytes += animation.bytes();
		self.clock += 1;
		self.images.push(Image {
			id,
			number,
			animation,
			used: self.clock,
			transient,
		});
		(id, self.evict(id, shown))
	}

	/// Whether the images fit the quota.
	pub(crate) fn fits(&self) -> bool {
		self.bytes <= self.quota
	}

	/// Evicts the least recently used images other than `keep` until the
	/// store fits its quota and image limit, preferring images `shown` says
	/// are not on screen. Returns the evicted ids.
	pub(crate) fn evict(&mut self, keep: u32, shown: impl Fn(u32) -> bool) -> Vec<u32> {
		let mut evicted = Vec::new();
		while !self.fits() || self.images.len() > MAX_IMAGES {
			let victim = self
				.images
				.iter()
				.filter(|image| image.id != keep)
				.min_by_key(|image| (shown(image.id), !image.transient, image.used))
				.map(|image| image.id);
			let Some(victim) = victim else {
				break;
			};
			self.remove(victim);
			evicted.push(victim);
		}
		evicted
	}

	fn free_id(&mut self) -> u32 {
		loop {
			let id = self.next_id;
			self.next_id = self
				.next_id
				.checked_sub(1)
				.filter(|&id| id != 0)
				.unwrap_or(u32::MAX);
			if self.get(id).is_none() {
				return id;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::graphics::kitty::animation::FRAME_OVERHEAD;

	fn bitmap(pixels: usize) -> Arc<Bitmap> {
		Arc::new(Bitmap::new(pixels, 1, vec![0xff000000; pixels]))
	}

	#[test]
	fn images_are_found_by_id_and_by_newest_number() {
		let mut store = Store::default();
		assert_eq!(store.insert(7, 0, bitmap(1), false, |_| false).0, 7);
		let (first, _) = store.insert(0, 3, bitmap(2), false, |_| false);
		let (second, _) = store.insert(0, 3, bitmap(3), false, |_| false);
		assert!(first != 0 && first != 7 && second != first && second != 7);
		assert_eq!(store.get(7).unwrap().bitmap().width, 1);
		assert_eq!(store.by_number(3).unwrap().id, second);
		assert!(store.by_number(4).is_none());
		// Same id replaces the image.
		store.insert(7, 0, bitmap(5), false, |_| false);
		assert_eq!(store.get(7).unwrap().bitmap().width, 5);
		assert_eq!(store.len(), 3);
		store.remove(7);
		assert!(store.get(7).is_none());
		assert_eq!(store.bytes(), (2 + 3) * 4 + 2 * FRAME_OVERHEAD);
	}

	#[test]
	fn eviction_keeps_the_quota_and_prefers_unplaced_old_images() {
		let mut store = Store::with_quota(10 * 4 + 3 * FRAME_OVERHEAD);
		store.insert(1, 0, bitmap(4), false, |_| false);
		store.insert(2, 0, bitmap(4), false, |_| false);
		store.insert(3, 0, bitmap(1), false, |_| false);
		store.touch(1);
		// Image 2 is the oldest not shown, image 3 is shown.
		let (_, evicted) = store.insert(4, 0, bitmap(4), false, |id| id == 3);
		assert_eq!(evicted, [2]);
		assert!(store.fits());
		// When everything is shown, the least recently used goes anyway.
		let (_, evicted) = store.insert(5, 0, bitmap(6), false, |_| true);
		assert_eq!(evicted, [3, 1]);
		assert_eq!(store.len(), 2);
	}

	#[test]
	fn an_image_larger_than_the_quota_evicts_everything_but_is_kept() {
		let mut store = Store::with_quota(4);
		store.insert(1, 0, bitmap(1), false, |_| false);
		let (_, evicted) = store.insert(2, 0, bitmap(2), false, |_| false);
		assert_eq!(evicted, [1]);
		assert!(store.get(2).is_some());
	}

	#[test]
	fn transient_images_are_evicted_before_older_ones() {
		let mut store = Store::with_quota(8 * 4 + 3 * FRAME_OVERHEAD);
		store.insert(1, 0, bitmap(4), false, |_| false);
		store.insert(2, 0, bitmap(4), true, |_| false);
		let (_, evicted) = store.insert(3, 0, bitmap(1), false, |_| false);
		assert_eq!(evicted, [2], "N=1 goes first even when it is newer");
		assert!(store.get(1).is_some());
	}

	#[test]
	fn the_image_count_is_capped_too() {
		let mut store = Store::default();
		for id in 1..=MAX_IMAGES as u32 {
			store.insert(id, 0, bitmap(1), false, |_| false);
		}
		let (_, evicted) = store.insert(0, 0, bitmap(1), false, |_| false);
		assert_eq!((evicted, store.len()), (vec![1], MAX_IMAGES));
	}

	#[test]
	fn virtual_placements_are_found_by_id_or_else_the_newest() {
		let mut store = Store::default();
		store.insert(1, 0, bitmap(1), false, |_| false);
		store.insert(2, 0, bitmap(2), false, |_| false);
		for (image, placement, cols) in [(1, 3, 10), (1, 4, 11), (2, 0, 12), (1, 3, 13)] {
			store.place_virtual(Virtual {
				key: KittyId { image, placement },
				cells: (cols, 1),
				source: Rect::default(),
			});
		}
		let found = |image, placement| {
			let (shown, bitmap) = store.virtual_placement(KittyId { image, placement })?;
			Some((shown.cells.0, bitmap.width))
		};
		assert_eq!(found(1, 3), Some((13, 1)), "placed again, it is replaced");
		assert_eq!(found(1, 4), Some((11, 1)));
		assert_eq!(found(1, 0), Some((13, 1)), "any will do: the newest");
		assert_eq!(found(2, 0), Some((12, 2)));
		assert_eq!((found(2, 3), found(1, 5), found(3, 0)), (None, None, None));
	}

	#[test]
	fn virtual_placements_are_limited_and_unnamed_ones_replace_each_other() {
		let mut store = Store::default();
		store.insert(1, 0, bitmap(1), false, |_| false);
		let mut place = |placement, cols| {
			store.place_virtual(Virtual {
				key: KittyId {
					image: 1,
					placement,
				},
				cells: (cols, 1),
				source: Rect::default(),
			});
			store.virtual_ids().count()
		};
		assert_eq!((place(0, 1), place(0, 2), place(7, 3)), (1, 1, 2));
		for id in 0..MAX_VIRTUALS as u32 {
			assert!(place(100 + id, 4) <= MAX_VIRTUALS);
		}
		assert_eq!(place(0, 5), MAX_VIRTUALS);
		let cols = |placement| {
			let key = KittyId {
				image: 1,
				placement,
			};
			store.virtual_placement(key).map(|(shown, _)| shown.cells.0)
		};
		assert_eq!(
			(cols(0), cols(7), cols(100), cols(101)),
			(Some(5), None, None, Some(4))
		);
	}
}
