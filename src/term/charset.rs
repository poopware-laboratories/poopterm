//! Character sets: what SCS designates into G0–G3, which of them the
//! locking shifts map into GL and GR, and the single shifts that map G2
//! or G3 into GL for one character. Text arrives as UTF-8, so only GL
//! translates; GR is kept for the cursor information report.
use super::soft_font::{POSITIONS, SoftFont, soft_char};
use crate::parser::dec_graphic;

/// A graphic set a designation can name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Charset {
	#[default]
	Ascii = 0,
	/// DEC Special Graphic: line drawing.
	DecSpecial,
	/// The British set: `£` for `#`.
	Uk,
	DecSupplemental,
	DecTechnical,
	/// ISO Latin-1 Supplemental, the one 96-character set here.
	Latin1,
	// National replacement sets (NRCS), shown while DECNRCM is set.
	Finnish,
	French,
	FrenchCanadian,
	German,
	Italian,
	NorwegianDanish,
	Spanish,
	Swedish,
	Swiss,
	/// The DECDLD soft set, of 94 or 96 characters.
	Soft94,
	Soft96,
}

/// The positions national sets replace, in [`national`]'s order.
const NATIONAL_POSITIONS: [char; 12] =
	['#', '@', '[', '\\', ']', '^', '_', '`', '{', '|', '}', '~'];

/// Shown where a set has no character.
const MISSING: char = '\u{2426}';

/// DEC Technical, from `!` (0x21) to `~` (0x7e). Positions with no
/// character, and the sigma pieces Unicode lacks, show [`MISSING`].
const TECHNICAL: [char; 94] = [
	'⎷', '┌', '─', '⌠', '⌡', '│', '⎡', '⎣', '⎤', '⎦', '⎛', '⎝', '⎞', '⎠', '⎨', //
	'⎬', MISSING, MISSING, MISSING, MISSING, MISSING, MISSING, MISSING, MISSING, MISSING, MISSING,
	MISSING, '≤', '≠', '≥', '∫', //
	'∴', '∝', '∞', '÷', 'Δ', '∇', 'Φ', 'Γ', '∼', '≃', 'Θ', '×', 'Λ', '⇔', '⇒', '≡', //
	'Π', 'Ψ', MISSING, 'Σ', MISSING, MISSING, '√', 'Ω', 'Ξ', 'Υ', '⊂', '⊃', '∩', '∪', '∧',
	'∨', //
	'¬', 'α', 'β', 'χ', 'δ', 'ε', 'φ', 'γ', 'η', 'ι', 'θ', 'κ', 'λ', MISSING, 'ν', '∂', //
	'π', 'ψ', 'ρ', 'σ', 'τ', MISSING, 'ƒ', 'ω', 'ξ', 'υ', 'ζ', '←', '↑', '→', '↓',
];

impl Charset {
	/// The set an SCS sequence names: `intermediates` after the one that
	/// picks G0–G3, and the final byte. `wide` is for the 96-character
	/// intermediates. Sets this terminal lacks are `None`.
	pub(crate) fn named(intermediates: &[u8], last: u8, wide: bool) -> Option<Self> {
		Some(match (wide, intermediates, last) {
			(false, b"", b'B') => Self::Ascii,
			(false, b"", b'0') => Self::DecSpecial,
			(false, b"", b'A') => Self::Uk,
			(false, b"", b'<') | (false, b"%", b'5') => Self::DecSupplemental,
			(false, b"", b'>') => Self::DecTechnical,
			(true, b"", b'A') => Self::Latin1,
			(false, b"", b'C' | b'5') => Self::Finnish,
			(false, b"", b'R' | b'f') => Self::French,
			(false, b"", b'Q' | b'9') => Self::FrenchCanadian,
			(false, b"", b'K') => Self::German,
			(false, b"", b'Y') => Self::Italian,
			(false, b"", b'`' | b'E' | b'6') => Self::NorwegianDanish,
			(false, b"", b'Z') => Self::Spanish,
			(false, b"", b'H' | b'7') => Self::Swedish,
			(false, b"", b'=') => Self::Swiss,
			_ => return None,
		})
	}

	/// Whether the set has 96 characters, space and delete included.
	pub(crate) fn is_wide(self) -> bool {
		matches!(self, Self::Latin1 | Self::Soft96)
	}

	/// The soft set, if `soft` is loaded under the name SCS gives, which
	/// it then takes from a built-in set; else the built-in set.
	pub(crate) fn designated(
		intermediates: &[u8],
		last: u8,
		wide: bool,
		soft: Option<&SoftFont>,
	) -> Option<Self> {
		match soft {
			Some(font) if font.named(intermediates, last, wide) => {
				Some(if wide { Self::Soft96 } else { Self::Soft94 })
			}
			_ => Self::named(intermediates, last, wide),
		}
	}

	/// The intermediates and final that designate the set, as DECCIR
	/// reports them.
	pub(crate) fn designator(self) -> &'static str {
		match self {
			Self::Ascii => "B",
			Self::DecSpecial => "0",
			Self::Uk | Self::Latin1 => "A",
			Self::DecSupplemental => "%5",
			Self::DecTechnical => ">",
			Self::Finnish => "C",
			Self::French => "R",
			Self::FrenchCanadian => "Q",
			Self::German => "K",
			Self::Italian => "Y",
			Self::NorwegianDanish => "E",
			Self::Spanish => "Z",
			Self::Swedish => "H",
			Self::Swiss => "=",
			Self::Soft94 | Self::Soft96 => "",
		}
	}

	/// The character `c` (printable ASCII) shows in this set. National sets
	/// show ASCII unless `national` (DECNRCM) is set.
	pub(crate) fn map(self, c: char, national_mode: bool) -> char {
		let position = (c as usize).wrapping_sub(0x20);
		match self {
			Self::Soft96 if position < POSITIONS => return soft_char(position),
			Self::Soft94 if c.is_ascii_graphic() => return soft_char(position),
			_ => {}
		}
		if let Some(table) = national(self) {
			return match NATIONAL_POSITIONS.iter().position(|&p| p == c) {
				Some(i) if national_mode => table[i],
				_ => c,
			};
		}
		if !c.is_ascii_graphic() {
			// Space, and anything past ASCII, stays; a 96-character set
			// also has a character where space is.
			return if c == ' ' && self.is_wide() {
				'\u{a0}'
			} else {
				c
			};
		}
		match self {
			Self::Ascii => c,
			Self::DecSpecial => dec_graphic(c),
			Self::Uk => {
				if c == '#' {
					'£'
				} else {
					c
				}
			}
			Self::DecSupplemental => supplemental(c),
			Self::DecTechnical => TECHNICAL[c as usize - 0x21],
			Self::Latin1 => char::from(c as u8 + 0x80),
			_ => c,
		}
	}
}

/// What a national set shows at [`NATIONAL_POSITIONS`], from the VT220
/// manual's tables.
fn national(set: Charset) -> Option<[char; 12]> {
	Some(match set {
		Charset::Finnish => ['#', '@', 'Ä', 'Ö', 'Å', 'Ü', '_', 'é', 'ä', 'ö', 'å', 'ü'],
		Charset::French => ['£', 'à', '°', 'ç', '§', '^', '_', '`', 'é', 'ù', 'è', '¨'],
		Charset::FrenchCanadian => ['#', 'à', 'â', 'ç', 'ê', 'î', '_', 'ô', 'é', 'ù', 'è', 'û'],
		Charset::German => ['#', '§', 'Ä', 'Ö', 'Ü', '^', '_', '`', 'ä', 'ö', 'ü', 'ß'],
		Charset::Italian => ['£', '§', '°', 'ç', 'é', '^', '_', 'ù', 'à', 'ò', 'è', 'ì'],
		Charset::NorwegianDanish => ['#', 'Ä', 'Æ', 'Ø', 'Å', 'Ü', '_', 'ä', 'æ', 'ø', 'å', 'ü'],
		Charset::Spanish => ['£', '§', '¡', 'Ñ', '¿', '^', '_', '`', '°', 'ñ', 'ç', '~'],
		Charset::Swedish => ['#', 'É', 'Ä', 'Ö', 'Å', 'Ü', '_', 'é', 'ä', 'ö', 'å', 'ü'],
		Charset::Swiss => ['ù', 'à', 'é', 'ç', 'ê', 'î', 'è', 'ô', 'ä', 'ö', 'ü', 'û'],
		_ => return None,
	})
}

/// DEC Supplemental Graphic: Latin-1's upper half, where DEC differs.
fn supplemental(c: char) -> char {
	match c {
		// Positions DEC leaves blank.
		'$' | '&' | ',' | '-' | '.' | '/' | '4' | '8' | '>' | 'P' | '^' | 'p' | '~' => ' ',
		'(' => '¤',
		'W' => 'Œ',
		']' => 'Ÿ',
		'w' => 'œ',
		'}' => 'ÿ',
		_ => char::from(c as u8 + 0x80),
	}
}

/// G0–G3 and what GL and GR show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Charsets {
	pub(crate) sets: [Charset; 4],
	/// The set locked into GL (SI, SO, LS2, LS3).
	pub(crate) gl: u8,
	/// The set locked into GR (LS1R, LS2R, LS3R).
	pub(crate) gr: u8,
	/// G2 or G3, for the next character only (SS2, SS3).
	pub(crate) single_shift: Option<u8>,
}

impl Default for Charsets {
	fn default() -> Self {
		Self {
			sets: [Charset::Ascii; 4],
			gl: 0,
			gr: 2,
			single_shift: None,
		}
	}
}

impl Charsets {
	/// Applies an SCS sequence (`ESC`, its intermediates, its final);
	/// returns whether it was one. Sets this terminal lacks change nothing.
	pub(crate) fn designate(
		&mut self,
		intermediates: &[u8],
		last: u8,
		soft: Option<&SoftFont>,
	) -> bool {
		let Some((&which, rest)) = intermediates.split_first() else {
			return false;
		};
		let (index, wide) = match which {
			b'(' => (0, false),
			b')' => (1, false),
			b'*' => (2, false),
			b'+' => (3, false),
			b'-' => (1, true),
			b'.' => (2, true),
			b'/' => (3, true),
			_ => return false,
		};
		if let Some(set) = Charset::designated(rest, last, wide, soft) {
			self.sets[index] = set;
		}
		true
	}

	/// Whether printing must go through [`Charsets::translate`].
	#[inline(always)]
	pub(crate) fn translates(&self) -> bool {
		// One test for both, without branches: ASCII is zero.
		(u8::from(self.single_shift.is_some()) | self.sets[usize::from(self.gl & 3)] as u8) != 0
	}

	/// The character `c` shows, using up a single shift; `national` is
	/// DECNRCM.
	pub(crate) fn translate(&mut self, c: char, national: bool) -> char {
		let set = self.single_shift.take().unwrap_or(self.gl);
		self.sets[usize::from(set)].map(c, national)
	}
}

#[cfg(test)]
#[path = "charset_tests.rs"]
mod tests;
