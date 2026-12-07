//! Character sets: what SCS designates into G0–G3, which of them the
//! locking shifts map into GL and GR, and the single shifts that map G2
//! or G3 into GL for one character. Text arrives as UTF-8, so only GL
//! translates; GR is kept for the cursor information report.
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
}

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
			_ => return None,
		})
	}

	/// Whether the set has 96 characters, space and delete included.
	pub(crate) fn is_wide(self) -> bool {
		self == Self::Latin1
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
		}
	}

	/// The character `c` (printable ASCII) shows in this set.
	pub(crate) fn map(self, c: char) -> char {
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
		}
	}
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
	pub(crate) fn designate(&mut self, intermediates: &[u8], last: u8) -> bool {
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
		if let Some(set) = Charset::named(rest, last, wide) {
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

	/// The character `c` shows, using up a single shift.
	pub(crate) fn translate(&mut self, c: char) -> char {
		let set = self.single_shift.take().unwrap_or(self.gl);
		self.sets[usize::from(set)].map(c)
	}
}

#[cfg(test)]
#[path = "charset_tests.rs"]
mod tests;
