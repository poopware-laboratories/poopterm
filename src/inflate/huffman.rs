//! Canonical Huffman decoding tables (RFC 1951, section 3.2.2).
//!
//! An entry packs the code length in bits 0..4, the kind in bits 4..7, a
//! count of extra bits in bits 8..12 and the value from bit 16 on.

pub(super) const KIND: u32 = 7 << 4;
/// A literal byte, or a code length symbol.
pub(super) const LITERAL: u32 = 0;
/// The extra bits field of a literal byte counts the bytes the entry holds.
pub(super) const ONE: u32 = 1 << 8;
/// A length or distance: the value is the base, plus the extra bits.
pub(super) const BASE: u32 = 1 << 4;
pub(super) const END: u32 = 2 << 4;
/// Points at the subtable for longer codes: the value is its offset, and
/// the extra bits field its size in bits.
const LINK: u32 = 3 << 4;
/// A code that is not assigned, or a symbol that is not allowed.
pub(super) const INVALID: u32 = 4 << 4;

/// A table resolving codes of up to `log2(SIZE)` bits in one lookup; longer
/// codes go through a subtable.
pub(super) struct Table<const SIZE: usize> {
	primary: [u32; SIZE],
	sub: Vec<u32>,
}

impl<const SIZE: usize> Table<SIZE> {
	const PRIMARY: u32 = SIZE.trailing_zeros();

	pub(super) fn new() -> Self {
		Self {
			primary: [INVALID; SIZE],
			sub: Vec::new(),
		}
	}

	/// The entry for the code at the start of `bits`.
	#[inline(always)]
	pub(super) fn entry(&self, bits: u64) -> u32 {
		self.resolve(self.first(bits), bits)
	}

	/// The primary table's entry for the code at the start of `bits`: the
	/// code's own entry, unless it is longer than the primary table covers.
	#[inline(always)]
	pub(super) fn first(&self, bits: u64) -> u32 {
		self.primary[bits as usize & (SIZE - 1)]
	}

	/// The entry for the code at the start of `bits`, given `first(bits)`.
	#[inline(always)]
	pub(super) fn resolve(&self, entry: u32, bits: u64) -> u32 {
		if entry & KIND != LINK {
			return entry;
		}
		let index = (bits >> Self::PRIMARY) as usize & ((1 << extra(entry)) - 1);
		self.sub[(entry >> 16) as usize + index]
	}

	/// Adds to each literal byte whose code leaves room for the whole code of
	/// a second one that second byte, so that one lookup decodes both.
	pub(super) fn pair_literals(&mut self) {
		// Going down, the entry for the bits after a code is still single:
		// its index is lower, except for index 0, which is its own.
		for index in (0..SIZE).rev() {
			let first = self.primary[index];
			let second = self.primary[index >> length(first)];
			let bits = length(first) + length(second);
			let literals = (first | second) & KIND == LITERAL;
			let both = (first & 0xff_0000) | (second & 0xff_0000) << 8 | (2 * ONE) | bits;
			self.primary[index] =
				std::hint::select_unpredictable(literals & (bits <= Self::PRIMARY), both, first);
		}
	}

	/// How many subtable entries the table holds.
	#[cfg(test)]
	pub(super) fn subtable_len(&self) -> usize {
		self.sub.len()
	}

	/// Builds the table for codes of `lengths[symbol]` bits (0 for unused
	/// symbols), each decoding to `entry(symbol)`. Refuses over-subscribed
	/// codes, and incomplete ones unless they have one code at most.
	pub(super) fn build(&mut self, lengths: &[u8], entry: impl Fn(usize) -> u32) -> Option<()> {
		let mut count = [0u32; 16];
		for &length in lengths {
			count[length as usize] += 1;
		}
		count[0] = 0;
		let mut left = 1i32;
		for &codes in &count[1..] {
			left = 2 * left - codes as i32;
			if left < 0 {
				return None;
			}
		}
		if left > 0 && count.iter().sum::<u32>() > 1 {
			return None;
		}
		// The symbols in the order of their codes: by length, then by value.
		let mut starts = [0usize; 17];
		for length in 1..16 {
			starts[length + 1] = starts[length] + count[length] as usize;
		}
		let mut sorted = [0u16; 320];
		let mut ends = starts;
		for (symbol, &length) in lengths
			.iter()
			.enumerate()
			.filter(|(_, length)| **length != 0)
		{
			sorted[ends[length as usize]] = symbol as u16;
			ends[length as usize] += 1;
		}
		let symbols = |length: u32| {
			let length = length as usize;
			sorted[starts[length]..starts[length + 1]]
				.iter()
				.map(|&symbol| usize::from(symbol))
		};
		// Codes are packed starting with their top bit, so look them up with
		// their bits reversed. A table for codes of up to `length` bits is
		// the one for shorter codes twice over, plus the codes of `length`.
		let mut code = 0u32;
		self.primary[0] = INVALID;
		for length in 1..=Self::PRIMARY {
			code <<= 1;
			let half = 1 << (length - 1);
			self.primary.copy_within(..half, half);
			for symbol in symbols(length) {
				self.primary[reversed(code, length)] = entry(symbol) | length;
				code += 1;
			}
		}
		self.sub.clear();
		if starts[Self::PRIMARY as usize + 1] == starts[16] {
			return Some(());
		}
		// The longest code behind each prefix sizes the prefix's subtable.
		let mut longest = [0u8; SIZE];
		let first_long = code;
		for length in Self::PRIMARY + 1..16 {
			code <<= 1;
			for _ in symbols(length) {
				longest[reversed(code, length) & (SIZE - 1)] = length as u8;
				code += 1;
			}
		}
		code = first_long;
		for length in Self::PRIMARY + 1..16 {
			code <<= 1;
			for symbol in symbols(length) {
				let index = reversed(code, length);
				code += 1;
				let link = &mut self.primary[index & (SIZE - 1)];
				if *link == INVALID {
					let bits = u32::from(longest[index & (SIZE - 1)]) - Self::PRIMARY;
					*link = LINK | (self.sub.len() as u32) << 16 | bits << 8 | Self::PRIMARY;
					self.sub.resize(self.sub.len() + (1 << bits), INVALID);
				}
				let start = (*link >> 16) as usize;
				let sub = &mut self.sub[start..start + (1 << extra(*link))];
				for slot in sub[index >> Self::PRIMARY..]
					.iter_mut()
					.step_by(1 << (length - Self::PRIMARY))
				{
					*slot = entry(symbol) | length;
				}
			}
		}
		Some(())
	}
}

/// The low `length` bits of `code` in reverse order.
fn reversed(code: u32, length: u32) -> usize {
	(code.reverse_bits() >> (32 - length)) as usize
}

/// The length of the code an entry decodes, in bits.
#[inline(always)]
pub(super) fn length(entry: u32) -> u32 {
	entry & 15
}

/// The extra bits that follow the code.
#[inline(always)]
pub(super) fn extra(entry: u32) -> u32 {
	(entry >> 8) & 15
}

/// Whether literals, whose code lengths these are, take an eighth of the code
/// or more: a code of n bits stands for symbols seen once in 2^n. In blocks
/// made of matches, pairing literals costs more time than it saves.
pub(super) fn literals_are_common(lengths: &[u8]) -> bool {
	let share = |&length: &u8| if length == 0 { 0 } else { 1 << 15 >> length };
	lengths.iter().map(share).sum::<u32>() >= 1 << 12
}

/// The bytes of a literal entry; the second counts only if it holds two.
#[inline(always)]
pub(super) fn pair(entry: u32) -> [u8; 2] {
	((entry >> 16) as u16).to_le_bytes()
}
