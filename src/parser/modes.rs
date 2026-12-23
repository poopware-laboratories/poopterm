//! ANSI modes (SM, RM), DECRQM answers, and saving DEC private modes with
//! XTSAVE / XTRESTORE.
use crate::term::Term;

/// DEC private modes kept only so programs read back what they set: DECSCLM
/// (smooth scrolling, ?4), DECPFF and DECPEX (printer form feed and extent,
/// ?18, ?19) and DECHEBM (Hebrew keyboard, ?35). All start reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StoredModes(u8);

const STORED: [u16; 4] = [4, 18, 19, 35];

impl StoredModes {
	fn bit(mode: u16) -> Option<u8> {
		STORED.iter().position(|&m| m == mode).map(|i| 1 << i)
	}

	pub(crate) fn get(self, mode: u16) -> Option<bool> {
		Self::bit(mode).map(|bit| self.0 & bit != 0)
	}

	/// Sets or resets `mode`; false if it is not a stored mode.
	pub(crate) fn set(&mut self, mode: u16, enabled: bool) -> bool {
		let Some(bit) = Self::bit(mode) else {
			return false;
		};
		self.0 = if enabled { self.0 | bit } else { self.0 & !bit };
		true
	}
}

/// ANSI modes with no effect here, which DECRQM reports as permanently
/// reset: GATM, SRTM, VEM, HEM, PUM, FEAM, FETM, MATM, TTM, SATM, TSM, EBM.
const PERMANENT_ANSI: [u16; 12] = [1, 5, 7, 10, 11, 13, 14, 15, 16, 17, 18, 19];

/// DEC private modes DECRQM reports as permanently reset: DECHCCM (?60),
/// which only matters with horizontal scrolling; grapheme clustering
/// (?2027), since widths follow each character, not the cluster; and
/// xterm's scrolling to the bottom on output (?1010), East Asian
/// ambiguous width (?1021) and emoji variation-selector width (?1022).
const PERMANENT_DEC: [u16; 5] = [60, 1010, 1021, 1022, 2027];

/// DEC private modes DECRQM reports as permanently set: scrolling to the
/// bottom on a key press (?1011), UTF-8 (?1020) and single-width
/// private-use characters (?1023).
const PERMANENT_SET_DEC: [u16; 3] = [1011, 1020, 1023];

/// A DECRQM status: 0 unrecognized, 1 set, 2 reset, 3 permanently set
/// and 4 permanently reset.
pub(super) fn mode_status(state: Option<bool>, permanent: Option<bool>) -> u8 {
	match (permanent, state) {
		(Some(true), _) => 3,
		(Some(false), _) => 4,
		(None, Some(true)) => 1,
		(None, Some(false)) => 2,
		(None, None) => 0,
	}
}

/// The state DECRQM reports `mode` as permanently in, if any.
pub(super) fn permanent(mode: u16, private: bool) -> Option<bool> {
	match private {
		true if PERMANENT_SET_DEC.contains(&mode) => Some(true),
		true if PERMANENT_DEC.contains(&mode) => Some(false),
		false if PERMANENT_ANSI.contains(&mode) => Some(false),
		_ => None,
	}
}

impl Term {
	pub(super) fn set_ansi_mode(&mut self, mode: u16, enabled: bool) {
		match mode {
			2 => self.keyboard_locked = enabled,
			4 => self.insert_mode = enabled,
			// SRM set means no local echo.
			12 => self.local_echo = !enabled,
			20 => self.newline_mode = enabled,
			_ => {}
		}
	}

	/// The state of an ANSI mode for DECRQM, or `None` if unsupported.
	pub(crate) fn ansi_mode(&self, mode: u16) -> Option<bool> {
		Some(match mode {
			2 => self.keyboard_locked,
			4 => self.insert_mode,
			12 => !self.local_echo,
			20 => self.newline_mode,
			_ => return None,
		})
	}

	/// XTSAVE: remembers the current value of each known private mode.
	pub(super) fn save_private_modes(&mut self, modes: impl Iterator<Item = u16>) {
		for mode in modes {
			let Some(value) = self.private_mode(mode) else {
				continue;
			};
			match self
				.saved_modes
				.iter_mut()
				.find(|(saved, _)| *saved == mode)
			{
				Some(entry) => entry.1 = value,
				None => self.saved_modes.push((mode, value)),
			}
		}
	}

	/// XTRESTORE: sets each saved mode back to its saved value. Resets go
	/// first, so a reset mouse mode cannot turn off one restored as set.
	pub(super) fn restore_private_modes(&mut self, modes: impl Iterator<Item = u16>) {
		let mut restored: Vec<(u16, bool)> = modes
			.filter_map(|mode| self.saved_modes.iter().find(|(saved, _)| *saved == mode))
			.copied()
			.collect();
		restored.sort_by_key(|&(_, set)| set);
		for (mode, set) in restored {
			self.apply_csi_dispatch(&[mode][..], b"?", false, if set { 'h' } else { 'l' });
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn stored_modes_ignore_other_numbers() {
		let mut modes = StoredModes::default();
		assert!(!modes.set(8, true), "DECARM is a keyboard mode");
		assert!(!modes.set(60, true));
		assert_eq!(modes, StoredModes::default());
		assert_eq!(modes.get(8), None);
		assert!(modes.set(35, true));
		assert_eq!((modes.get(35), modes.get(4)), (Some(true), Some(false)));
		assert!(!modes.set(42, true), "DECNRCM is a real mode now");
	}

	#[test]
	fn permanence_wins_over_the_state() {
		assert_eq!(mode_status(Some(true), Some(false)), 4);
		assert_eq!(mode_status(None, Some(false)), 4);
		assert_eq!(mode_status(Some(false), Some(true)), 3);
		assert_eq!(mode_status(None, Some(true)), 3);
		assert_eq!(
			[Some(true), Some(false), None].map(|state| mode_status(state, None)),
			[1, 2, 0]
		);
	}

	#[test]
	fn permanent_states_depend_on_the_mode_kind() {
		assert_eq!(permanent(1020, true), Some(true));
		assert_eq!(permanent(1020, false), None);
		assert_eq!(permanent(13, false), Some(false));
		assert_eq!(permanent(13, true), None);
		assert_eq!(permanent(1045, true), None);
	}
}
