//! DECCARA (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ r`) sets or clears, and DECRARA
//! (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ t`) reverses, the four attributes DEC
//! defines for them: bold, underline, blink and inverse. DECSACE chooses
//! whether they change a rectangle or the stream of characters from one
//! corner to the other.
use super::params::ParamList;
use crate::graphics::kitty::PLACEHOLDER;
use crate::term::{
	Term,
	attr::{BLINK, CONCEAL, DOUBLE_UNDERLINE, UNDERLINE},
	style,
};

const BOLD: u8 = 1;
const UNDERLINED: u8 = 2;
const BLINKING: u8 = 4;
const INVERSE: u8 = 8;
const CONCEALED: u8 = 16;
const ALL: u8 = BOLD | UNDERLINED | BLINKING | INVERSE | CONCEALED;

/// What happens to each attribute: set, then clear, then toggle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Change {
	set: u8,
	clear: u8,
	toggle: u8,
}

/// The attribute an SGR code names: 1, 4, 5 or 7.
fn attribute(code: u16) -> Option<u8> {
	match code {
		1 => Some(BOLD),
		4 => Some(UNDERLINED),
		5 => Some(BLINKING),
		7 => Some(INVERSE),
		8 => Some(CONCEALED),
		_ => None,
	}
}

/// DECCARA's list: each code sets (1, 4, 5, 7) or clears (22, 24, 25, 27)
/// an attribute, 0 or an empty list clears all four, the last word wins,
/// and other codes are ignored.
pub(super) fn changes(codes: &[u16]) -> Change {
	let mut change = Change {
		clear: if codes.is_empty() { ALL } else { 0 },
		..Change::default()
	};
	for &code in codes {
		match code {
			0 => {
				change = Change {
					clear: ALL,
					..Change::default()
				}
			}
			22 | 24 | 25 | 27 | 28 => {
				// 22 resets bold, 24 underline, 25 blink, 27 inverse and 28
				// concealment.
				let bit = attribute(if code == 22 { 1 } else { code - 20 }).unwrap_or(0);
				(change.set, change.clear) = (change.set & !bit, change.clear | bit);
			}
			_ => {
				let bit = attribute(code).unwrap_or(0);
				(change.set, change.clear) = (change.set | bit, change.clear & !bit);
			}
		}
	}
	change
}

/// DECRARA's list: each of 1, 4, 5 and 7 reverses its attribute, 0 or an
/// empty list reverses all four, and other codes are ignored.
pub(super) fn reversals(codes: &[u16]) -> Change {
	let toggle = codes
		.iter()
		.fold(if codes.is_empty() { ALL } else { 0 }, |toggle, &code| {
			toggle
				^ if code == 0 {
					ALL
				} else {
					attribute(code).unwrap_or(0)
				}
		});
	Change {
		toggle,
		..Change::default()
	}
}

impl Term {
	/// DECCARA, or DECRARA when `reverse`: the rectangle at parameter 0, the
	/// attribute codes after it.
	pub(super) fn change_rectangle_attributes(
		&mut self,
		params: &(impl ParamList + ?Sized),
		reverse: bool,
	) {
		let rect = self.corners(params, 0);
		let ends_after = (rect.top, rect.left) <= (rect.bottom, rect.right);
		let valid = if self.rectangular_extent {
			rect.top <= rect.bottom && rect.left <= rect.right
		} else {
			rect.top < rect.bottom || ends_after
		};
		if !valid {
			return;
		}
		let codes: Vec<u16> = (4..params.group_count())
			.filter_map(|i| params.get(i).map(|p| p[0]))
			.collect();
		let change = if reverse {
			reversals(&codes)
		} else {
			changes(&codes)
		};
		for y in rect.top..=rect.bottom {
			// A stream runs through whole rows between its corners, in origin
			// mode too, and skips cells nothing was written to.
			let (from, to) = if self.rectangular_extent {
				(rect.left, rect.right + 1)
			} else {
				let from = if y == rect.top { rect.left } else { 0 };
				let to = if y == rect.bottom {
					rect.right + 1
				} else {
					self.cols
				};
				(from, to.min(self.grid.used(y)))
			};
			for x in from..to {
				self.change_cell_attributes(x, y, change);
			}
		}
	}

	/// Applies `change` to the cell at `x`, `y`, recoloring it as SGR would
	/// have: bold brightens the eight base colors, inverse swaps the colors.
	fn change_cell_attributes(&mut self, x: usize, y: usize, change: Change) {
		let mut cell = self.grid[y][x];
		let bits = self.extras.style(cell.extra);
		let has = |on: bool, flag: u8| if on { flag } else { 0 };
		let current = has(bits & style::BOLD != 0, BOLD)
			| has(cell.attrs & UNDERLINE != 0, UNDERLINED)
			| has(cell.attrs & BLINK != 0, BLINKING)
			| has(bits & style::INVERSE != 0, INVERSE)
			| has(cell.attrs & CONCEAL != 0, CONCEALED);
		let wanted = ((current | change.set) & !change.clear) ^ change.toggle;
		if wanted == current {
			return;
		}
		// Kitty placeholders hold an image id where colors would be.
		let recolor = cell.ch != PLACEHOLDER;
		if recolor && bits & style::INVERSE != 0 {
			std::mem::swap(&mut cell.fg, &mut cell.bg);
		}
		let mut brightened = bits & style::BRIGHTENED != 0;
		if recolor && (wanted ^ current) & BOLD != 0 {
			let (from, to) = if wanted & BOLD != 0 { (0, 8) } else { (8, 0) };
			let index = (from..from + 8).find(|&i| self.indexed_color(i) == cell.fg);
			if let Some(index) = index.filter(|_| brightened == (wanted & BOLD == 0)) {
				cell.fg = self.indexed_color(index - from + to);
				brightened = !brightened;
			}
		}
		if (wanted ^ current) & UNDERLINED != 0 {
			cell.attrs ^= if wanted & UNDERLINED != 0 {
				UNDERLINE
			} else {
				cell.attrs & (UNDERLINE | DOUBLE_UNDERLINE)
			};
		}
		if (wanted ^ current) & BLINKING != 0 {
			cell.attrs ^= BLINK;
		}
		if (wanted ^ current) & CONCEALED != 0 {
			cell.attrs ^= CONCEAL;
		}
		if recolor && wanted & INVERSE != 0 {
			std::mem::swap(&mut cell.fg, &mut cell.bg);
		}
		let bits = has(wanted & BOLD != 0, style::BOLD)
			| has(brightened && wanted & BOLD != 0, style::BRIGHTENED)
			| has(wanted & INVERSE != 0, style::INVERSE);
		// With the table full the style cannot be recorded, so nothing changes.
		let extras = std::sync::Arc::make_mut(&mut self.extras);
		let Some(extra) = extras.with_style(cell.extra, bits) else {
			return;
		};
		cell.extra = extra;
		self.grid.row_upto(y, x + 1)[x] = cell;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn change(set: u8, clear: u8, toggle: u8) -> Change {
		Change { set, clear, toggle }
	}

	#[test]
	fn each_code_sets_or_clears_its_attribute() {
		for (code, bit) in [
			(1, BOLD),
			(4, UNDERLINED),
			(5, BLINKING),
			(7, INVERSE),
			(8, CONCEALED),
		] {
			assert_eq!(changes(&[code]), change(bit, 0, 0), "{code}");
			assert_eq!(
				changes(&[code + if code == 1 { 21 } else { 20 }]),
				change(0, bit, 0),
				"{code}"
			);
		}
	}

	#[test]
	fn zero_or_nothing_clears_all_four() {
		assert_eq!(changes(&[]), change(0, ALL, 0));
		assert_eq!(changes(&[0]), change(0, ALL, 0));
		assert_eq!(changes(&[1, 7, 0]), change(0, ALL, 0));
		assert_eq!(changes(&[0, 1]), change(BOLD, ALL & !BOLD, 0));
	}

	#[test]
	fn the_last_code_for_an_attribute_wins() {
		assert_eq!(changes(&[1, 22]), change(0, BOLD, 0));
		assert_eq!(changes(&[22, 1]), change(BOLD, 0, 0));
		assert_eq!(changes(&[4, 5, 24]), change(BLINKING, UNDERLINED, 0));
	}

	#[test]
	fn other_codes_change_nothing() {
		for code in [2, 3, 6, 9, 21, 23, 26, 30, 38, 58, 65535] {
			assert_eq!(changes(&[code]), change(0, 0, 0), "{code}");
			assert_eq!(reversals(&[code]), change(0, 0, 0), "{code}");
		}
	}

	#[test]
	fn reversals_toggle_and_cancel_out() {
		assert_eq!(reversals(&[]), change(0, 0, ALL));
		assert_eq!(reversals(&[0]), change(0, 0, ALL));
		assert_eq!(reversals(&[1, 4]), change(0, 0, BOLD | UNDERLINED));
		assert_eq!(reversals(&[7, 7]), change(0, 0, 0));
		assert_eq!(reversals(&[0, 5]), change(0, 0, ALL & !BLINKING));
	}

	#[test]
	fn reversals_ignore_resets() {
		assert_eq!(reversals(&[22, 24, 25, 27, 28]), change(0, 0, 0));
	}
}
