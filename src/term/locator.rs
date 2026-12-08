//! The DEC locator: reports of where the pointer is and which buttons
//! changed, in cells or pixels, as xterm's ctlseqs describes them. The
//! parser sets it up (`parser::locator`); the UI hands it pointer events
//! through [`Term::locator_event`].
use super::{Term, c1};

/// Where the pointer is, counted from 1: its cell and its pixel inside
/// the grid, each as (row, column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LocatorPoint {
	pub(crate) cell: (usize, usize),
	pub(crate) pixel: (usize, usize),
}

/// A button, valued as its bit in DECLRP's button mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
	Left = 4,
	Middle = 2,
	Right = 1,
}

impl Button {
	/// DECLRP's event code for the button going down; up is one more.
	const fn down(self) -> u16 {
		match self {
			Self::Left => 2,
			Self::Middle => 4,
			Self::Right => 6,
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocatorEvent {
	Press(Button),
	Release(Button),
	Motion,
}

/// The locator's settings and what it last saw.
#[derive(Clone, Debug, Default)]
pub(crate) struct Locator {
	/// DECELR's `Ps`: off (0), on (1), or on for one report (2).
	pub(crate) reporting: u16,
	/// Positions in pixels rather than cells.
	pub(crate) pixels: bool,
	pub(crate) report_down: bool,
	pub(crate) report_up: bool,
	/// DECEFR's rectangle (top, left, bottom, right) in the units in use.
	pub(crate) filter: Option<[usize; 4]>,
	pub(crate) pointer: Option<LocatorPoint>,
	/// Buttons held, as DECLRP's mask.
	pub(crate) buttons: u8,
}

impl Locator {
	/// `point` in the units reports use, as (row, column).
	pub(crate) fn units(&self, point: LocatorPoint) -> (usize, usize) {
		if self.pixels { point.pixel } else { point.cell }
	}
}

impl Term {
	/// Whether the locator takes pointer events.
	pub(crate) fn locator_on(&self) -> bool {
		self.locator.reporting != 0
	}

	/// Notes a pointer event at `point` (`None` outside the grid) and
	/// returns the report it causes, if any: leaving the filter rectangle,
	/// or a button transition DECSLE selected.
	pub(crate) fn locator_event(
		&mut self,
		point: Option<LocatorPoint>,
		event: LocatorEvent,
	) -> Option<Vec<u8>> {
		if !self.locator_on() {
			return None;
		}
		self.locator.pointer = point;
		match event {
			LocatorEvent::Press(button) => self.locator.buttons |= button as u8,
			LocatorEvent::Release(button) => self.locator.buttons &= !(button as u8),
			LocatorEvent::Motion => {}
		}
		let (row, col) = self.locator.units(point?);
		let code = match (self.locator.filter, event) {
			(Some([top, left, bottom, right]), _)
				if !(top <= row && row <= bottom && left <= col && col <= right) =>
			{
				self.locator.filter = None;
				10
			}
			(_, LocatorEvent::Press(button)) if self.locator.report_down => button.down(),
			(_, LocatorEvent::Release(button)) if self.locator.report_up => button.down() + 1,
			_ => return None,
		};
		Some(self.locator_report(Some((code, row, col))))
	}

	/// DECLRP for `event` at (`row`, `col`), or that the locator is
	/// unavailable; a one-shot locator is off after it.
	pub(crate) fn locator_report(&mut self, report: Option<(u16, usize, usize)>) -> Vec<u8> {
		if self.locator.reporting == 2 {
			self.locator.reporting = 0;
		}
		let text = match report {
			Some((event, row, col)) => {
				format!("\x1b[{event};{};{row};{col};1&w", self.locator.buttons)
			}
			None => "\x1b[0&w".into(),
		};
		if self.eight_bit_controls {
			c1::eight_bit(text.as_bytes())
		} else {
			text.into_bytes()
		}
	}
}
