//! The window size a session last gave its PTY, so a size is set once and
//! again only when the grid or its cells' pixels change: a zoom that keeps
//! the grid still tells programs, which size images by pixels, the new cell.
use std::{
	io,
	sync::atomic::{AtomicU64, Ordering},
};

use super::device::{self, WindowSize};

/// The size last set, packed as four 16-bit fields.
#[derive(Debug, Default)]
pub(crate) struct SentSize(AtomicU64);

fn pack(size: WindowSize) -> u64 {
	let fields = [size.cols, size.rows, size.pixel_width, size.pixel_height];
	fields
		.iter()
		.fold(0, |packed, &field| packed << 16 | u64::from(field))
}

impl SentSize {
	/// Remembers `size` as already set, as opening a pair at that size does.
	pub(crate) fn new(size: WindowSize) -> Self {
		Self(AtomicU64::new(pack(size)))
	}

	/// Sets `master`'s size to `cols`×`rows` cells of `cell` pixels (width,
	/// height) unless that is the size set last; whether it was set. The
	/// master is the platform's own type (`OwnedFd` on Unix, the ConPTY
	/// master on Windows), which is what `device::set_size` takes there.
	pub(crate) fn set(
		&self,
		master: &device::Master,
		(cols, rows): (usize, usize),
		cell: (usize, usize),
	) -> io::Result<bool> {
		let size = WindowSize::of(cols, rows, cell);
		if pack(size) == self.0.load(Ordering::Relaxed) {
			return Ok(false);
		}
		device::set_size(master, size)?;
		self.0.store(pack(size), Ordering::Relaxed);
		Ok(true)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn size(cols: u16, rows: u16, pixel_width: u16, pixel_height: u16) -> WindowSize {
		WindowSize {
			cols,
			rows,
			pixel_width,
			pixel_height,
		}
	}

	#[test]
	fn packing_gives_each_field_its_own_bits() {
		assert_eq!(pack(size(0, 0, 0, 0)), 0);
		assert_eq!(pack(size(1, 0, 0, 0)), 1 << 48);
		assert_eq!(pack(size(0, 1, 0, 0)), 1 << 32);
		assert_eq!(pack(size(0, 0, 1, 0)), 1 << 16);
		assert_eq!(pack(size(0, 0, 0, 1)), 1);
		assert_eq!(
			pack(size(1, 2, 3, 4)),
			(1 << 48) | (2 << 32) | (3 << 16) | 4
		);
	}

	#[test]
	fn the_widest_fields_still_do_not_run_together() {
		assert_eq!(pack(size(u16::MAX, u16::MAX, u16::MAX, u16::MAX)), u64::MAX);
		assert_ne!(pack(size(u16::MAX, 0, 0, 0)), pack(size(0, u16::MAX, 0, 0)));
		assert_ne!(pack(size(0, 0, u16::MAX, 0)), pack(size(0, 0, 0, u16::MAX)));
	}

	#[test]
	fn window_sizes_saturate_at_zero_and_at_the_huge_end() {
		assert_eq!(WindowSize::of(0, 0, (0, 0)), WindowSize::default());
		let huge = WindowSize::of(usize::MAX, usize::MAX, (usize::MAX, usize::MAX));
		assert_eq!(huge, size(u16::MAX, u16::MAX, u16::MAX, u16::MAX));
		// The multiplication saturates before the field is narrowed, so a
		// huge grid never wraps to a small pixel size.
		let one_row = WindowSize::of(usize::MAX, 1, (2, 0));
		assert_eq!(one_row.pixel_width, u16::MAX);
		assert_eq!(one_row.pixel_height, 0);
	}

	#[test]
	fn the_cell_pixels_of_an_empty_grid_stay_zero() {
		let empty = WindowSize::of(0, 0, (9, 18));
		assert_eq!((empty.pixel_width, empty.pixel_height), (0, 0));
		// A zero cell size gives no pixels even for a real grid.
		let no_cells = WindowSize::of(80, 24, (0, 0));
		assert_eq!((no_cells.cols, no_cells.rows), (80, 24));
		assert_eq!((no_cells.pixel_width, no_cells.pixel_height), (0, 0));
	}

	#[cfg(windows)]
	#[test]
	fn a_conpty_size_is_set_once_and_again_only_when_it_changes() {
		let opened = WindowSize::of(80, 24, (0, 0));
		let pair = device::open(opened).unwrap();
		let sent = SentSize::new(opened);
		assert!(
			!sent.set(&pair.master, (80, 24), (0, 0)).unwrap(),
			"the size the pair opened with"
		);
		assert!(sent.set(&pair.master, (80, 24), (9, 18)).unwrap());
		assert!(!sent.set(&pair.master, (80, 24), (9, 18)).unwrap());
		// A zoom keeps the grid and changes only the pixels.
		assert!(sent.set(&pair.master, (80, 24), (10, 18)).unwrap());
		// A new grid is a change even with the same cells.
		assert!(sent.set(&pair.master, (81, 24), (10, 18)).unwrap());
		assert!(!sent.set(&pair.master, (81, 24), (10, 18)).unwrap());
		// Going back to the size the pair opened with is a change too.
		assert!(sent.set(&pair.master, (80, 24), (0, 0)).unwrap());
	}
}
