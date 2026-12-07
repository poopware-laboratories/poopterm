//! 8-bit controls in replies (S8C1T): each 7-bit introducer, `ESC`
//! followed by a byte from `@` to `_`, becomes its C1 control. The stream
//! is UTF-8, so the control goes out as its code point, U+0080–U+009F.

/// `reply` with C1 controls in place of its 7-bit introducers.
pub(crate) fn eight_bit(reply: &[u8]) -> Vec<u8> {
	let mut out = Vec::with_capacity(reply.len());
	let mut bytes = reply.iter().copied().peekable();
	while let Some(byte) = bytes.next() {
		match bytes.peek() {
			Some(&next @ 0x40..=0x5f) if byte == 0x1b => {
				// U+0080 + (next − 0x40) is the two bytes C2, next + 0x40.
				out.extend([0xc2, next + 0x40]);
				bytes.next();
			}
			_ => out.push(byte),
		}
	}
	out
}

impl super::Term {
	/// Queues `bytes` for the program, with C1 controls while S8C1T is set.
	pub(crate) fn reply(&mut self, bytes: Vec<u8>) {
		let bytes = if self.eight_bit_controls {
			eight_bit(&bytes)
		} else {
			bytes
		};
		self.responses.push(bytes);
	}
}
