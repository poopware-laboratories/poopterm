//! VT52 mode's state: whether it is on, whether its graphics set is in
//! use, and how far a direct cursor address (`ESC Y row col`) has come.

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Vt52 {
	/// DECANM reset: only VT52 escapes are understood.
	pub(crate) on: bool,
	/// `ESC F` put the graphics set in G0.
	pub(crate) graphics: bool,
	pub(crate) address: Address,
}

/// The bytes still due after `ESC Y`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Address {
	#[default]
	None,
	/// The row comes next.
	Row,
	/// The column comes next; the row was this byte.
	Column(u8),
}
