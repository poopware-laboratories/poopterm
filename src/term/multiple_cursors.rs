//! Kitty's multiple cursors protocol: extra block, beam and underline
//! cursors at cells or inside rectangles, set by
//! `CSI > SHAPE;CO-ORD TYPE:CO-ORDINATES… SP q`.

use super::{CursorShape, Term};
use crate::parser::params::ParamList;

/// Most cells all extra cursors may cover together: a program can ask for a
/// whole screen, but not for a screen per sequence.
pub(crate) const MAX_EXTRA_CURSOR_CELLS: usize = 4096;

/// How an extra cursor is drawn; [`FollowMain`](Self::FollowMain) takes the
/// main cursor's shape when a frame is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExtraShape {
	Block,
	Beam,
	Underline,
	FollowMain,
}

/// Where the cursor is: one cell, or a rectangle with inclusive corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExtraArea {
	Cell(usize, usize),
	Rect {
		top: usize,
		left: usize,
		bottom: usize,
		right: usize,
	},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ExtraCursor {
	pub shape: ExtraShape,
	pub area: ExtraArea,
}

impl ExtraCursor {
	fn cells(self) -> usize {
		match self.area {
			ExtraArea::Cell(..) => 1,
			ExtraArea::Rect {
				top,
				left,
				bottom,
				right,
			} => (bottom - top + 1) * (right - left + 1),
		}
	}
}

/// The shapes and operations this terminal supports, as the support query
/// replies. 30 and 40 are absent: text and cursor recoloring are not drawn.
const SUPPORTED: &[u8] = b"\x1b[>1;2;3;29;100;101 q";

impl Term {
	pub(crate) fn apply_multiple_cursors(&mut self, params: &(impl ParamList + ?Sized)) {
		if params.is_default() {
			// No shape: the support query.
			self.reply(SUPPORTED.to_vec());
			return;
		}
		let shape = params.get(0).and_then(|p| p.first().copied()).unwrap_or(0);
		match shape {
			100 => self.reply(self.multiple_cursor_report().into_bytes()),
			0 => self.clear_multiple_cursors(params),
			shape => {
				let Some(shape) = shape_of(shape) else {
					return;
				};
				self.add_multiple_cursors(shape, params);
			}
		}
	}

	fn add_multiple_cursors(&mut self, shape: ExtraShape, params: &(impl ParamList + ?Sized)) {
		let screen = ExtraCursor {
			shape,
			area: ExtraArea::Rect {
				top: 0,
				left: 0,
				bottom: self.rows - 1,
				right: self.cols - 1,
			},
		};
		for group in params.iter().skip(1) {
			let Some((&kind, rest)) = group.split_first() else {
				continue;
			};
			let mut areas = Vec::new();
			match kind {
				0 => areas.push(ExtraArea::Cell(self.cy, self.cx)),
				2 => {
					for pair in rest.as_chunks::<2>().0 {
						let (y, x) = (pair[0], pair[1]);
						if y >= 1 && x >= 1 && usize::from(y) <= self.rows && usize::from(x) <= self.cols {
							areas.push(ExtraArea::Cell(usize::from(y - 1), usize::from(x - 1)));
						}
					}
				}
				4 if rest.is_empty() => areas.push(screen.area),
				4 => {
					for rect in rest.as_chunks::<4>().0 {
						let (top, left, bottom, right) = (rect[0], rect[1], rect[2], rect[3]);
						if top == 0 || left == 0 || top > bottom || left > right {
							continue;
						}
						let top = usize::from(top - 1);
						let left = usize::from(left - 1);
						let bottom = usize::from(bottom - 1).min(self.rows - 1);
						let right = usize::from(right - 1).min(self.cols - 1);
						if top <= bottom && left <= right {
							areas.push(ExtraArea::Rect {
								top,
								left,
								bottom,
								right,
							});
						}
					}
				}
				_ => {}
			}
			for area in areas {
				let cursor = ExtraCursor { shape, area };
				if self.extra_cursors.iter().any(|other| other.area == area) {
					if let Some(other) = self.extra_cursors.iter_mut().find(|c| c.area == area) {
						other.shape = shape;
					}
					continue;
				}
				let used: usize = self.extra_cursors.iter().map(|cursor| cursor.cells()).sum();
				if used + cursor.cells() > MAX_EXTRA_CURSOR_CELLS {
					continue;
				}
				self.extra_cursors.push(cursor);
			}
		}
	}

	fn clear_multiple_cursors(&mut self, params: &(impl ParamList + ?Sized)) {
		let mut all = false;
		let mut cells = Vec::new();
		for group in params.iter().skip(1) {
			let Some((&kind, rest)) = group.split_first() else {
				continue;
			};
			match kind {
				4 if rest.is_empty() => all = true,
				4 => {
					for rect in rest.as_chunks::<4>().0 {
						let (top, left, bottom, right) = (rect[0], rect[1], rect[2], rect[3]);
						if top == 0 || left == 0 || top > bottom || left > right {
							continue;
						}
						let (top, left) = (usize::from(top - 1), usize::from(left - 1));
						let (bottom, right) = (usize::from(bottom - 1), usize::from(right - 1));
						self.extra_cursors.retain(|cursor| match cursor.area {
							ExtraArea::Cell(row, col) => {
								!((top..=bottom).contains(&row) && (left..=right).contains(&col))
							}
							ExtraArea::Rect {
								top: t,
								left: l,
								bottom: b,
								right: r,
							} => t > bottom || b < top || l > right || r < left,
						});
					}
				}
				2 => {
					for pair in rest.as_chunks::<2>().0 {
						let (y, x) = (pair[0], pair[1]);
						if y >= 1 && x >= 1 {
							cells.push((usize::from(y - 1), usize::from(x - 1)));
						}
					}
				}
				_ => {}
			}
		}
		if all {
			self.extra_cursors.clear();
			return;
		}
		self.extra_cursors.retain(|cursor| match cursor.area {
			ExtraArea::Cell(row, col) => !cells.contains(&(row, col)),
			ExtraArea::Rect {
				top,
				left,
				bottom,
				right,
			} => !cells
				.iter()
				.any(|&(row, col)| (top..=bottom).contains(&row) && (left..=right).contains(&col)),
		});
	}

	fn multiple_cursor_report(&self) -> String {
		let mut report = String::from("\x1b[>100");
		for cursor in &self.extra_cursors {
			report.push(';');
			report.push_str(&shape_code(cursor.shape).to_string());
			report.push(':');
			match cursor.area {
				ExtraArea::Cell(row, col) => {
					report.push_str("2:");
					report.push_str(&(row + 1).to_string());
					report.push(':');
					report.push_str(&(col + 1).to_string());
				}
				ExtraArea::Rect {
					top,
					left,
					bottom,
					right,
				} => {
					report.push_str("4:");
					for value in [top, left, bottom, right] {
						report.push_str(&(value + 1).to_string());
						report.push(':');
					}
					report.pop();
				}
			}
		}
		report.push_str(" q");
		report
	}
}

fn shape_of(code: u16) -> Option<ExtraShape> {
	Some(match code {
		1 => ExtraShape::Block,
		2 => ExtraShape::Beam,
		3 => ExtraShape::Underline,
		29 => ExtraShape::FollowMain,
		_ => return None,
	})
}

fn shape_code(shape: ExtraShape) -> u16 {
	match shape {
		ExtraShape::Block => 1,
		ExtraShape::Beam => 2,
		ExtraShape::Underline => 3,
		ExtraShape::FollowMain => 29,
	}
}

impl ExtraShape {
	pub(crate) fn resolved(self, main: CursorShape) -> CursorShape {
		match self {
			Self::Block => CursorShape::Block,
			Self::Beam => CursorShape::Bar,
			Self::Underline => CursorShape::Underline,
			Self::FollowMain => main,
		}
	}
}
