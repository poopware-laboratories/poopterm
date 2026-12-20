//! XTSMGRAPHICS (`CSI ? Pi ; Pa ; Pv S`): the Sixel color registers and
//! geometry, read-only since an image cannot change the window.

use super::params::ParamList;
use crate::term::Term;

/// Sixel color registers Poopterm keeps.
const COLOR_REGISTERS: u16 = 256;
/// The largest Sixel side the decoder accepts.
const MAX_SIDE: u16 = 4096;

impl Term {
	pub(super) fn graphics_attribute(&mut self, params: &(impl ParamList + ?Sized)) {
		let item = params.get(0).map_or(0, |p| p[0]);
		let action = params.get(1).map_or(0, |p| p[0]);
		let (status, values): (u8, Vec<u16>) = match item {
			1 => match action {
				// The count, its default and its maximum are all the same.
				1 | 2 | 4 => (0, vec![COLOR_REGISTERS]),
				3 => (3, Vec::new()),
				_ => (2, Vec::new()),
			},
			2 => match action {
				1 | 2 => {
					let (cw, ch) = self.cell_size();
					let width = u16::try_from(self.cols * cw).unwrap_or(u16::MAX);
					let height = u16::try_from(self.rows * ch).unwrap_or(u16::MAX);
					(0, vec![width, height])
				}
				4 => (0, vec![MAX_SIDE, MAX_SIDE]),
				3 => (3, Vec::new()),
				_ => (2, Vec::new()),
			},
			_ => (1, Vec::new()),
		};
		let mut reply = String::from("\x1b[?");
		reply.push_str(&item.to_string());
		reply.push(';');
		reply.push_str(&status.to_string());
		for value in values {
			reply.push(';');
			reply.push_str(&value.to_string());
		}
		reply.push('S');
		self.reply(reply.into_bytes());
	}
}
