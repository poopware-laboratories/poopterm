//! DECRQCRA: the checksum of a screen rectangle, answered with DECCKSR as
//! the VT420 computes it, the negated 16-bit sum of the characters.
use super::params::ParamList;
use crate::term::Term;

impl Term {
	/// Answers `Pid ; Pp ; Pt ; Pl ; Pb ; Pr`, when the setting allows it.
	/// The rectangle reads as the rectangle operations read theirs; one that
	/// ends before it starts sums nothing.
	pub(super) fn request_checksum(&mut self, params: &(impl ParamList + ?Sized)) {
		if !self.answers_checksums() {
			return;
		}
		let id = params.get(0).map_or(0, |p| p[0]);
		let sum = self.rectangle(params, 2).map_or(0u32, |r| {
			(r.top..=r.bottom)
				.flat_map(|y| &self.grid[y][r.left..=r.right])
				.fold(0, |sum, cell| sum.wrapping_add(cell.ch as u32))
		});
		let checksum = 0u32.wrapping_sub(sum) & 0xffff;
		self.reply(format!("\x1bP{id}!~{checksum:04X}\x1b\\").into_bytes());
	}
}
