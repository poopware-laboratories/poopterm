//! Pointer events for the DEC locator: where over the grid they happen and
//! which locator event they are. The terminal decides what to report.
use super::hover::GridPlace;
use crate::{
	input::mouse::{MouseAction, MouseButtonCode},
	term::{
		Term,
		locator::{Button, LocatorEvent, LocatorPoint},
	},
};

/// The locator's view of a `kind` event of `button` at window pixel `at`:
/// `None` when the locator is off or the event is not one of its own (the
/// wheel), so the event goes on as usual; otherwise the report to send, if
/// any.
pub(crate) fn locator_input(
	term: &mut Term,
	place: GridPlace,
	button: MouseButtonCode,
	kind: MouseAction,
	(x, y): (f64, f64),
) -> Option<Option<Vec<u8>>> {
	if !term.locator_on() {
		return None;
	}
	let event = match (kind, button) {
		(MouseAction::Motion, _) => LocatorEvent::Motion,
		(kind, MouseButtonCode::Left | MouseButtonCode::Middle | MouseButtonCode::Right) => {
			let button = [Button::Left, Button::Middle, Button::Right][button as usize];
			if kind == MouseAction::Press {
				LocatorEvent::Press(button)
			} else {
				LocatorEvent::Release(button)
			}
		}
		_ => return None,
	};
	let geometry = place.geometry(term);
	let visible_start = term.scrollback.len().saturating_sub(term.scroll_offset);
	let point = geometry.point_at(x, y).map(|cell| LocatorPoint {
		cell: (cell.row.saturating_sub(visible_start) + 1, cell.col + 1),
		pixel: geometry.pixel_at(x, y).map_or((1, 1), |(px, py)| (py, px)),
	});
	Some(term.locator_event(point, event))
}
