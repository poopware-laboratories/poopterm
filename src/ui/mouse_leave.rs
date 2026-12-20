//! Kitty's pointer-left event, built from one view of the terminal.

use super::hover::GridPlace;
use crate::{
	input::{keys::Modifiers, mouse::MouseEncoding, mouse_leave::encode_mouse_leave},
	term::Term,
};

/// The bytes reporting that the pointer left the window at `at`, when the
/// program tracks the mouse in SGR pixels (`?1016`) and bit 8 matters.
pub(crate) fn mouse_leave_report(
	term: &Term,
	place: GridPlace,
	at: (f64, f64),
	mods: Modifiers,
) -> Option<Vec<u8>> {
	if term.mouse_tracking == 0 || term.mouse_encoding != MouseEncoding::SgrPixels {
		return None;
	}
	let pixel = place.geometry(term).pixel_at(at.0, at.1).unwrap_or((1, 1));
	Some(encode_mouse_leave(pixel, mods))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{
		term::Term,
		theme::{Theme, ThemeKind},
	};

	const PLACE: GridPlace = GridPlace {
		left: 10,
		top: 20,
		bottom: 20 + 3 * 16,
		cell: (8, 16),
	};

	fn terminal(bytes: &[u8]) -> Term {
		let mut term = Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
		crate::parser::Parser::new().advance(&mut term, bytes);
		term
	}

	#[test]
	fn only_sgr_pixel_tracking_gets_the_event() -> Result<(), &'static str> {
		let leaving = mouse_leave_report(
			&terminal(b"\x1b[?1003h\x1b[?1016h"),
			PLACE,
			(50.0, 50.0),
			Modifiers::default(),
		);
		if leaving.as_deref() != Some(&b"\x1b[<160;41;31M"[..]) {
			return Err("the report keeps the pixel inside the grid");
		}
		for other in [
			b"\x1b[?1003h\x1b[?1006h".as_slice(),
			b"\x1b[?1016h".as_slice(),
		] {
			if mouse_leave_report(&terminal(other), PLACE, (50.0, 50.0), Modifiers::default()).is_some() {
				return Err("a mode other than ?1016 keeps the event local");
			}
		}
		let pressed = mouse_leave_report(
			&terminal(b"\x1b[?1000h\x1b[?1016h"),
			PLACE,
			(50.0, 50.0),
			Modifiers::default(),
		);
		if pressed.is_none() {
			return Err("any tracking mode reports the leave in SGR pixels");
		}
		Ok(())
	}

	#[test]
	fn leaving_from_outside_the_grid_still_reports() -> Result<(), &'static str> {
		let found = mouse_leave_report(
			&terminal(b"\x1b[?1003h\x1b[?1016h"),
			PLACE,
			(200.0, 200.0),
			Modifiers::default(),
		);
		if found.as_deref() != Some(&b"\x1b[<160;1;1M"[..]) {
			return Err("an unknown position falls back to the grid's first pixel");
		}
		Ok(())
	}
}

#[cfg(test)]
mod more_tests {
	use super::*;
	use crate::theme::{Theme, ThemeKind};

	const PLACE: GridPlace = GridPlace {
		left: 0,
		top: 0,
		bottom: 48,
		cell: (8, 16),
	};

	fn terminal(bytes: &[u8]) -> Term {
		let mut term = Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
		crate::parser::Parser::new().advance(&mut term, bytes);
		term
	}

	#[test]
	fn every_tracking_mode_works() {
		for mode in [1000, 1002, 1003] {
			let mut term = terminal(b"\x1b[?1016h");
			crate::parser::Parser::new().advance(&mut term, format!("\x1b[?{mode}h").as_bytes());
			if mouse_leave_report(&term, PLACE, (9.0, 17.0), Modifiers::default()).is_none() {
				panic!("tracking mode {mode}");
			}
		}
	}

	#[test]
	fn the_coordinates_are_the_last_pixel() {
		let term = terminal(b"\x1b[?1003h\x1b[?1016h");
		let found = mouse_leave_report(&term, PLACE, (9.0, 17.0), Modifiers::default()).unwrap();
		let text = String::from_utf8(found).unwrap();
		if text != "\x1b[<160;10;18M" {
			panic!("pixel offset inside the cell");
		}
	}

	#[test]
	fn a_position_on_the_last_cell_is_inside() {
		let term = terminal(b"\x1b[?1003h\x1b[?1016h");
		let found = mouse_leave_report(&term, PLACE, (79.0, 47.0), Modifiers::default()).unwrap();
		let text = String::from_utf8(found).unwrap();
		if text != "\x1b[<160;80;48M" {
			panic!("the bottom-right pixel");
		}
	}

	#[test]
	fn sgr_cells_do_not_get_the_pixel_event() {
		let term = terminal(b"\x1b[?1003h\x1b[?1006h");
		if mouse_leave_report(&term, PLACE, (1.0, 1.0), Modifiers::default()).is_some() {
			panic!("only 1016");
		}
	}

	#[test]
	fn no_tracking_means_no_event() {
		for modes in [&b"\x1b[?1016h"[..], b"\x1b[?1016h\x1b[?1000l"] {
			let mut term = terminal(b"");
			crate::parser::Parser::new().advance(&mut term, modes);
			if mouse_leave_report(&term, PLACE, (1.0, 1.0), Modifiers::default()).is_some() {
				panic!("tracking is off");
			}
		}
	}

	#[test]
	fn modifiers_reach_the_report() {
		let term = terminal(b"\x1b[?1003h\x1b[?1016h");
		let mods = Modifiers {
			shift: true,
			ctrl: true,
			super_key: true,
			..Modifiers::default()
		};
		let found = mouse_leave_report(&term, PLACE, (0.0, 0.0), mods).unwrap();
		let text = String::from_utf8(found).unwrap();
		if text != "\x1b[<180;1;1M" {
			panic!("shift and ctrl bits, super ignored");
		}
	}
}
