//! The kitty keyboard protocol's progressive enhancement: `CSI = flags ;
//! mode u` sets the flags, `CSI > flags u` pushes them and `CSI < n u` pops
//! `n` entries. The query, `CSI ? u`, is answered with the private CSIs.
use super::params::ParamList;
use crate::term::Term;

impl Term {
	/// Applies a set (`=`), push (`>`) or pop (`<`) on this screen's stack.
	pub(super) fn kitty_keyboard_flags(&mut self, params: &(impl ParamList + ?Sized), kind: u8) {
		let value = |index: usize| {
			params
				.get(index)
				.and_then(|group| group.first().copied())
				.map(u32::from)
		};
		let flags = value(0).unwrap_or(0);
		match kind {
			b'=' => self
				.keyboard_flags
				.set(flags, value(1).filter(|&m| m != 0).unwrap_or(1)),
			b'>' => self.keyboard_flags.push(flags),
			b'<' => self
				.keyboard_flags
				.pop(value(0).filter(|&n| n != 0).unwrap_or(1)),
			_ => {}
		}
	}
}
