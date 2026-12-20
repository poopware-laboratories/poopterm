//! DECDLD soft character sets (VT220 and up): a program loads glyphs as
//! sixel columns into a set named by a Dscs designator, and SCS with that
//! designator maps them into G0–G3. Printing a character of the set gives
//! its private-use code point, which the renderer draws from the glyph.
//!
//! One set is kept, as the VT510 uses one at a time: a load with another
//! designator, cell size or set size replaces it.

/// The most pixel rows a soft glyph has (Pcmh).
pub(crate) const MAX_HEIGHT: usize = 16;

/// The most pixel columns a soft glyph has (Pcmw).
pub(crate) const MAX_WIDTH: usize = 10;

/// Positions in a set, from space (0x20) to delete (0x7f).
pub(crate) const POSITIONS: usize = 96;

/// The private-use code point of position 0 (space), in Plane 16.
const BASE: u32 = 0x10_fc00;

/// The code point a soft set's character at `position` prints as.
pub(crate) fn soft_char(position: usize) -> char {
	char::from_u32(BASE + position.min(POSITIONS - 1) as u32).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The position in the soft set that `c` prints, if it is one.
pub(crate) fn soft_position(c: char) -> Option<usize> {
	let offset = (c as u32).checked_sub(BASE)? as usize;
	(offset < POSITIONS).then_some(offset)
}

/// One glyph: a bit a pixel, bit `x` of row `y`, from the top left.
pub(crate) type Glyph = [u16; MAX_HEIGHT];

/// A loaded soft set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SoftFont {
	/// Dscs: up to two intermediates and a final.
	designator: Vec<u8>,
	/// A 96-character set (Pcss 1) rather than 94.
	wide: bool,
	/// The cell the glyphs fill, in pixels.
	size: (usize, usize),
	glyphs: [Option<Glyph>; POSITIONS],
}

impl SoftFont {
	/// The glyph at `position`, if one was loaded there.
	pub(crate) fn glyph(&self, position: usize) -> Option<&Glyph> {
		self.glyphs.get(position)?.as_ref()
	}

	/// Width and height in pixels.
	pub(crate) fn size(&self) -> (usize, usize) {
		self.size
	}

	pub(crate) fn designator(&self) -> &[u8] {
		&self.designator
	}

	/// Whether SCS's `intermediates` (after the one picking G0–G3) and
	/// `last` name this set, as one of 96 characters when `wide`.
	pub(crate) fn named(&self, intermediates: &[u8], last: u8, wide: bool) -> bool {
		wide == self.wide && self.designator.split_last() == Some((&last, intermediates))
	}
}

/// What Pe erases before the load.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Erase {
	/// Every glyph of the set (Pe 0 and 2).
	All,
	/// Only the positions loaded (Pe 1).
	Loaded,
}

/// A DECDLD string being received.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loader {
	erase: Erase,
	font: SoftFont,
	/// The position the glyph being received goes to.
	position: usize,
	/// The glyph being received, and whether anything was sent for it.
	glyph: Glyph,
	started: bool,
	/// Where the next sixel goes: its column and its first row.
	column: usize,
	row: usize,
	/// The designator is complete, so glyph data follows.
	designated: bool,
	/// The designator was malformed: the load is ignored.
	invalid: bool,
	/// Which positions this load defined.
	loaded: [bool; POSITIONS],
}

impl Loader {
	/// Starts a load from DECDLD's parameters (Pfn, Pcn, Pe, Pcmw, Pss,
	/// Pt, Pcmh, Pcss); `None` if one is illegal, which ignores it.
	pub(crate) fn new(params: [u16; 8]) -> Option<Self> {
		let [pfn, pcn, pe, pcmw, pss, _pt, pcmh, pcss] = params;
		let narrow = matches!(pss, 2 | 12 | 22);
		if pfn > 2 || !matches!(pss, 0 | 1 | 2 | 11 | 12 | 21 | 22) || pcss > 1 {
			return None;
		}
		let erase = match pe {
			0 | 2 => Erase::All,
			1 => Erase::Loaded,
			_ => return None,
		};
		let height = match usize::from(pcmh) {
			0 => MAX_HEIGHT,
			height => height,
		};
		let size = match usize::from(pcmw) {
			0 if narrow => (6, height),
			0 => (MAX_WIDTH, height),
			// The VT200's widths, ten rows high.
			width @ 2..=4 => (width + 3, 10),
			width => (width, height),
		};
		if size.0 > MAX_WIDTH || size.1 > MAX_HEIGHT {
			return None;
		}
		Some(Self {
			erase,
			font: SoftFont {
				designator: Vec::new(),
				wide: pcss == 1,
				size,
				glyphs: [None; POSITIONS],
			},
			position: usize::from(pcn),
			glyph: [0; MAX_HEIGHT],
			started: false,
			column: 0,
			row: 0,
			designated: false,
			invalid: false,
			loaded: [false; POSITIONS],
		})
	}

	/// Takes the next bytes of the string.
	pub(crate) fn put(&mut self, bytes: &[u8]) {
		for &byte in bytes {
			if self.designated {
				self.glyph_byte(byte);
			} else {
				self.designator_byte(byte);
			}
		}
	}

	/// Dscs: intermediates (0x20–0x2f), at most two, then a final.
	fn designator_byte(&mut self, byte: u8) {
		let designator = &mut self.font.designator;
		match byte {
			0x20..=0x2f if designator.len() < 2 => designator.push(byte),
			0x30..=0x7e => {
				designator.push(byte);
				self.designated = true;
			}
			_ => self.invalid = true,
		}
	}

	fn glyph_byte(&mut self, byte: u8) {
		match byte {
			b'?'..=b'~' => {
				self.started = true;
				let (width, height) = self.font.size;
				let bits = byte - b'?';
				if self.column < width {
					for (bit, y) in (self.row..height).take(6).enumerate() {
						if bits & 1 << bit != 0 {
							self.glyph[y] |= 1 << self.column;
						}
					}
				}
				self.column = self.column.saturating_add(1);
			}
			b'/' => {
				self.started = true;
				self.row = self.row.saturating_add(6);
				self.column = 0;
			}
			b';' => {
				self.started = true;
				self.store();
				self.position = self.position.saturating_add(1);
			}
			_ => {}
		}
	}

	/// Keeps the glyph received at its position, unless the set has no
	/// such position, and starts the next.
	fn store(&mut self) {
		let glyph = std::mem::replace(&mut self.glyph, [0; MAX_HEIGHT]);
		// A 94-character set has no space or delete.
		let kept = self.font.wide || (self.position != 0 && self.position != POSITIONS - 1);
		if kept && self.position < POSITIONS {
			self.font.glyphs[self.position] = Some(glyph);
			self.loaded[self.position] = true;
		}
		(self.column, self.row, self.started) = (0, 0, false);
	}

	/// Ends the load: the set to use, given the one loaded before.
	/// `None` if the designator was malformed or never came.
	pub(crate) fn finish(mut self, previous: Option<&SoftFont>) -> Option<SoftFont> {
		if self.invalid || !self.designated {
			return None;
		}
		if self.started {
			self.store();
		}
		let mut font = self.font;
		if self.erase == Erase::Loaded
			&& let Some(previous) = previous
			&& (&previous.designator, previous.wide, previous.size)
				== (&font.designator, font.wide, font.size)
		{
			for (position, glyph) in font.glyphs.iter_mut().enumerate() {
				if !self.loaded[position] {
					*glyph = previous.glyphs[position];
				}
			}
		}
		Some(font)
	}
}
