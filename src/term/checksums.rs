//! Whether the terminal answers DECRQCRA. Asked cell by cell, its
//! checksums read the screen back to whoever sent the request, a remote
//! host included, so release builds answer only when the config asks;
//! development builds answer by default, for vttest and esctest.
use super::Term;

/// The `screen_checksums` setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScreenChecksums {
	Off,
	/// Only on the alternate screen, which holds a full-screen program's
	/// own drawing rather than the shell's history.
	Alternate,
	On,
}

impl ScreenChecksums {
	/// On in development builds, off in release builds.
	pub(crate) const DEFAULT: Self = if cfg!(debug_assertions) {
		Self::On
	} else {
		Self::Off
	};

	/// The setting `name` names, as `config.toml` writes it.
	pub(crate) fn named(name: &str) -> Option<Self> {
		match name {
			"off" => Some(Self::Off),
			"alternate" => Some(Self::Alternate),
			"on" => Some(Self::On),
			_ => None,
		}
	}

	/// The setting's name in `config.toml`, which [`Self::named`] reads.
	#[cfg(test)]
	pub(crate) const fn name(self) -> &'static str {
		match self {
			Self::Off => "off",
			Self::Alternate => "alternate",
			Self::On => "on",
		}
	}
}

impl Term {
	/// Whether a DECRQCRA request is answered now.
	pub(crate) fn answers_checksums(&self) -> bool {
		match self.screen_checksums {
			ScreenChecksums::Off => false,
			ScreenChecksums::Alternate => self.primary_screen.is_some(),
			ScreenChecksums::On => true,
		}
	}
}
