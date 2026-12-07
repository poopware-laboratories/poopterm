//! XTREPORTSGR (`CSI Pt ; Pl ; Pb ; Pr # |`): answers `CSI 0 ; … m` with
//! the attributes and colors every cell of the rectangle shares. Only the
//! look is reported, never the characters. Cells hold colors as RGB, so a
//! color is traced back to the palette (base colors first, then the rest);
//! a direct color equal to a palette entry is reported as that entry.
use super::params::ParamList;
use crate::term::{Cell, Term, attr::*, style};

/// A color as SGR would set it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Color {
	Index(u8),
	Rgb(u32),
}

/// The SGR attribute codes in the order they are reported, by bit.
const CODES: [&str; 10] = ["1", "2", "3", "4", "5", "7", "8", "9", "21", "53"];

/// One cell's look as SGR set it: attribute bits (of [`CODES`]) and the
/// colors before bold and inverse changed them, if they can be told.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rendition {
	codes: u16,
	fg: Option<u32>,
	bg: Option<u32>,
}

impl Rendition {
	/// What `self` and `other` share.
	fn common(self, other: Self) -> Self {
		Self {
			codes: self.codes & other.codes,
			fg: self.fg.filter(|&fg| other.fg == Some(fg)),
			bg: self.bg.filter(|&bg| other.bg == Some(bg)),
		}
	}
}

impl Term {
	/// XTREPORTSGR for the rectangle at parameter 0; one that ends before
	/// it starts gets no answer.
	pub(super) fn report_rendition(&mut self, params: &(impl ParamList + ?Sized)) {
		let Some(rect) = self.rectangle(params, 0) else {
			return;
		};
		let cells =
			(rect.top..=rect.bottom).flat_map(|y| (rect.left..=rect.right).map(move |x| (x, y)));
		let shared = cells
			.map(|(x, y)| self.rendition_of(self.grid[y][x]))
			.reduce(Rendition::common);
		let Some(shared) = shared else {
			return;
		};
		let mut reply = String::from("\x1b[0");
		for (bit, code) in CODES.iter().enumerate() {
			if shared.codes & 1 << bit != 0 {
				reply.push(';');
				reply.push_str(code);
			}
		}
		let fg = shared.fg.filter(|&fg| fg != self.default_fg);
		let bg = shared.bg.filter(|&bg| bg != self.default_bg);
		for (color, base, bright, extended) in [(fg, 30, 90, 38), (bg, 40, 100, 48)] {
			match color.map(|rgb| self.color_of(rgb)) {
				Some(Color::Index(i @ 0..8)) => reply.push_str(&format!(";{}", base + u16::from(i))),
				Some(Color::Index(i @ 8..16)) => reply.push_str(&format!(";{}", bright + u16::from(i) - 8)),
				Some(Color::Index(i)) => reply.push_str(&format!(";{extended}:5:{i}")),
				Some(Color::Rgb(rgb)) => {
					let [_, r, g, b] = rgb.to_be_bytes();
					reply.push_str(&format!(";{extended}:2::{r}:{g}:{b}"));
				}
				None => {}
			}
		}
		reply.push('m');
		self.responses.push(reply.into_bytes());
	}

	/// The look `cell` was printed with, as far as its colors tell.
	fn rendition_of(&self, cell: Cell) -> Rendition {
		let bits = self.extras.style(cell.extra);
		let (mut fg, bg) = if bits & style::INVERSE != 0 {
			(cell.bg, cell.fg)
		} else {
			(cell.fg, cell.bg)
		};
		if bits & style::BRIGHTENED != 0
			&& let Some(index) = (8..16).find(|&i| self.indexed_color(i) == fg)
		{
			fg = self.indexed_color(index - 8);
		}
		let has = |flag: u8| cell.attrs & flag != 0;
		let double = has(DOUBLE_UNDERLINE);
		let flags = [
			bits & style::BOLD != 0,
			has(DIM),
			has(ITALIC),
			has(UNDERLINE) && !double,
			has(BLINK),
			bits & style::INVERSE != 0,
			has(CONCEAL),
			has(STRIKE),
			double,
			has(OVERLINE),
		];
		// Dim blends the foreground into the background and conceal paints
		// it over, so what it was cannot be told.
		let fg_known = !has(DIM) && !has(CONCEAL);
		Rendition {
			codes: flags
				.iter()
				.enumerate()
				.map(|(bit, &on)| u16::from(on) << bit)
				.sum(),
			fg: fg_known.then_some(fg),
			bg: Some(bg),
		}
	}

	/// The palette entry that holds `rgb`, else the color itself.
	fn color_of(&self, rgb: u32) -> Color {
		(0..=255)
			.find(|&i| self.indexed_color(i) == rgb)
			.map_or(Color::Rgb(rgb), Color::Index)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::theme::{Theme, ThemeKind};

	fn term() -> Term {
		Term::new(4, 2, Theme::from_kind(ThemeKind::Poop), "/".into())
	}

	fn rendition(codes: u16, fg: Option<u32>, bg: Option<u32>) -> Rendition {
		Rendition { codes, fg, bg }
	}

	#[test]
	fn codes_are_listed_in_sgr_order() {
		let numbers: Vec<u16> = CODES.iter().map(|code| code.parse().unwrap()).collect();
		assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
		assert_eq!(CODES.len(), 10);
		assert!(CODES.len() <= u16::BITS as usize);
	}

	#[test]
	fn common_keeps_only_shared_codes_and_equal_colors() {
		let a = rendition(0b1011, Some(1), Some(2));
		let b = rendition(0b0110, Some(1), Some(3));
		assert_eq!(a.common(b), rendition(0b0010, Some(1), None));
		assert_eq!(a.common(a), a);
		let unknown = rendition(0, None, Some(2));
		assert_eq!(a.common(unknown), rendition(0, None, Some(2)));
		assert_eq!(unknown.common(a), rendition(0, None, Some(2)));
	}

	#[test]
	fn colors_are_traced_to_the_first_palette_entry_holding_them() {
		let t = term();
		for index in [0u8, 7, 8, 15, 16, 100, 231, 255] {
			let traced = t.color_of(t.indexed_color(index));
			let first = (0..=255)
				.find(|&i| t.indexed_color(i) == t.indexed_color(index))
				.unwrap();
			assert_eq!(traced, Color::Index(first), "{index}");
			assert!(first <= index);
		}
	}

	#[test]
	fn colors_outside_the_palette_stay_direct() {
		let t = term();
		let outside = (0..0x100_0000)
			.find(|&rgb| (0..=255).all(|i| t.indexed_color(i) != rgb))
			.unwrap();
		assert_eq!(t.color_of(outside), Color::Rgb(outside));
	}

	#[test]
	fn renditions_undo_bold_brightening_and_inverse() {
		let mut t = term();
		crate::parser::Parser::new().advance(&mut t, b"\x1b[1;7;31;42mx");
		let cell = t.grid[0][0];
		let seen = t.rendition_of(cell);
		assert_eq!(seen.fg, Some(t.indexed_color(1)));
		assert_eq!(seen.bg, Some(t.indexed_color(2)));
		assert_eq!(seen.codes, 0b10_0001, "bold and inverse");
	}
}
