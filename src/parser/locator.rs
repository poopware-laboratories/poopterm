//! The DEC locator's sequences: DECELR turns reports on, DECSLE picks
//! button events, DECRQLP asks for the position, DECEFR sets a filter
//! rectangle. The state and the pointer's reports are in `term::locator`.
use super::params::ParamList;
use crate::term::Term;

impl Term {
	/// DECELR (`CSI Ps ; Pu ' z`): off (0), on (1) or once (2), in cells
	/// (0, 2) or pixels (1). Undefined values change nothing.
	pub(super) fn enable_locator(&mut self, params: &(impl ParamList + ?Sized)) {
		let value = |i: usize| params.get(i).map_or(0, |p| p[0]);
		if value(0) <= 2 && value(1) <= 2 {
			self.locator.reporting = value(0);
			self.locator.pixels = value(1) == 1;
		}
	}

	/// DECSLE (`CSI Pm ' {`): 1 and 2 turn reports of buttons going down on
	/// and off, 3 and 4 those of buttons going up; 0 (the default) drops
	/// them all and the filter rectangle, leaving only DECRQLP.
	pub(super) fn select_locator_events(&mut self, params: &(impl ParamList + ?Sized)) {
		for value in params.iter().map(|p| p[0]) {
			match value {
				0 => {
					(self.locator.report_down, self.locator.report_up) = (false, false);
					self.locator.filter = None;
				}
				1 | 2 => self.locator.report_down = value == 1,
				3 | 4 => self.locator.report_up = value == 3,
				_ => {}
			}
		}
	}

	/// DECRQLP (`CSI Ps ' |`, `Ps` 0 or 1): one report of where the
	/// locator is, or that it is unavailable, when reports are on.
	pub(super) fn request_locator_position(&mut self, params: &(impl ParamList + ?Sized)) {
		if !self.locator_on() || params.get(0).is_some_and(|p| p[0] > 1) {
			return;
		}
		let at = self.locator.pointer.map(|point| self.locator.units(point));
		let report = self.locator_report(at.map(|(row, col)| (1, row, col)));
		self.responses.push(report);
	}

	/// DECEFR (`CSI Pt ; Pl ; Pb ; Pr ' w`): report once when the locator
	/// leaves this rectangle; an edge left out is the locator's position,
	/// so with no position known it needs all four.
	pub(super) fn locator_filter(&mut self, params: &(impl ParamList + ?Sized)) {
		let here = self.locator.pointer.map(|point| self.locator.units(point));
		let edge = |i: usize, at: Option<usize>| match params.get(i).map_or(0, |p| p[0]) {
			0 => at,
			value => Some(usize::from(value)),
		};
		let (row, col) = (here.map(|h| h.0), here.map(|h| h.1));
		if let (Some(top), Some(left), Some(bottom), Some(right)) =
			(edge(0, row), edge(1, col), edge(2, row), edge(3, col))
		{
			self.locator.filter = Some([
				top.min(bottom),
				left.min(right),
				top.max(bottom),
				left.max(right),
			]);
		}
	}
}
