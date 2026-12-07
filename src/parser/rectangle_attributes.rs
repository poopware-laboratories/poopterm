//! DECCARA (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ r`) sets or clears, and DECRARA
//! (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ t`) reverses, the four attributes DEC
//! defines for them: bold, underline, blink and inverse. DECSACE chooses
//! whether they change a rectangle or the stream of characters from one
//! corner to the other.
use super::params::ParamList;
use crate::term::{
	Term,
	attr::{BLINK, DOUBLE_UNDERLINE, UNDERLINE},
	style,
};

const BOLD: u8 = 1;
const UNDERLINED: u8 = 2;
const BLINKING: u8 = 4;
const INVERSE: u8 = 8;
const ALL: u8 = BOLD | UNDERLINED | BLINKING | INVERSE;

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
			22 | 24 | 25 | 27 => {
				// 22 resets bold, 24 underline, 25 blink and 27 inverse.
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
		let Some(rect) = self.rectangle(params, 0) else {
			return;
		};
		let codes: Vec<u16> = (4..params.group_count())
			.filter_map(|i| params.get(i).map(|p| p[0]))
			.collect();
		let change = if reverse {
			reversals(&codes)
		} else {
			changes(&codes)
		};
		let (start, end) = if self.origin_mode {
			(self.left_margin, self.right_margin + 1)
		} else {
			(0, self.cols)
		};
		for y in rect.top..=rect.bottom {
			// A stream runs through whole rows between its corners and skips
			// cells nothing was written to.
			let (from, to) = if self.rectangular_extent {
				(rect.left, rect.right + 1)
			} else {
				let from = if y == rect.top { rect.left } else { start };
				let to = if y == rect.bottom {
					rect.right + 1
				} else {
					end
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
			| has(bits & style::INVERSE != 0, INVERSE);
		let wanted = ((current | change.set) & !change.clear) ^ change.toggle;
		if wanted == current {
			return;
		}
		if bits & style::INVERSE != 0 {
			std::mem::swap(&mut cell.fg, &mut cell.bg);
		}
		let mut brightened = bits & style::BRIGHTENED != 0;
		if (wanted ^ current) & BOLD != 0 {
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
		if wanted & INVERSE != 0 {
			std::mem::swap(&mut cell.fg, &mut cell.bg);
		}
		let bits = has(wanted & BOLD != 0, style::BOLD)
			| has(brightened && wanted & BOLD != 0, style::BRIGHTENED)
			| has(wanted & INVERSE != 0, style::INVERSE);
		let extras = std::sync::Arc::make_mut(&mut self.extras);
		cell.extra = extras.with_style(cell.extra, bits).unwrap_or(cell.extra);
		self.grid.row_upto(y, x + 1)[x] = cell;
	}
}
