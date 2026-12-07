//! The kitty keyboard protocol's progressive enhancement flags and their
//! stack: what `CSI = flags ; mode u`, `CSI > flags u` and `CSI < n u` set.
//! The terminal keeps one for each screen.

/// The most entries a stack keeps; a push past it forgets the oldest, so a
/// program pushing forever cannot grow it.
pub(crate) const MAX_KEYBOARD_STACK: usize = 16;

/// Every flag the protocol defines: disambiguate (1), event types (2),
/// alternate keys (4), all keys as escape codes (8), associated text (16).
const DEFINED: u8 = 0b1_1111;

/// The flags keys are encoded with, and so the ones a query reports.
const SUPPORTED: u8 = 0b1;

/// The flags in effect and the ones pushes saved, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyboardFlags {
	current: u8,
	saved: Vec<u8>,
}

impl KeyboardFlags {
	/// The flags in effect, as the program set them.
	pub(crate) fn current(&self) -> u8 {
		self.current
	}

	/// How many entries pushes saved.
	#[cfg(test)]
	pub(crate) fn depth(&self) -> usize {
		self.saved.len()
	}

	/// What `CSI ? u` reports: the flags in effect that keys are encoded with.
	pub(crate) fn reported(&self) -> u8 {
		self.current() & SUPPORTED
	}

	/// Whether keys are sent disambiguated (flag 1).
	pub(crate) fn disambiguate(&self) -> bool {
		self.reported() & 1 != 0
	}

	/// `CSI = flags ; mode u`: mode 1 replaces the flags, 2 sets the bits
	/// given, 3 resets them; other modes are ignored.
	pub(crate) fn set(&mut self, flags: u32, mode: u32) {
		let flags = defined(flags);
		self.current = match mode {
			1 => flags,
			2 => self.current | flags,
			3 => self.current & !flags,
			_ => return,
		};
	}

	/// `CSI > flags u`: saves the flags in effect and puts `flags` in effect.
	pub(crate) fn push(&mut self, flags: u32) {
		if self.saved.len() == MAX_KEYBOARD_STACK {
			self.saved.remove(0);
		}
		self.saved.push(self.current);
		self.current = defined(flags);
	}

	/// `CSI < n u`: brings back what the `n`th latest push saved; a pop
	/// that empties the stack resets every flag, even when a full stack
	/// forgot what came before its oldest entry.
	pub(crate) fn pop(&mut self, n: u32) {
		let n = usize::try_from(n).unwrap_or(usize::MAX);
		if n == 0 {
			return;
		}
		if n >= self.saved.len() {
			self.saved.clear();
			self.current = 0;
			return;
		}
		let keep = self.saved.len() - n;
		self.current = self.saved[keep];
		self.saved.truncate(keep);
	}
}

/// The defined bits of `flags`; larger values keep only those.
fn defined(flags: u32) -> u8 {
	(flags & u32::from(DEFINED)) as u8
}
