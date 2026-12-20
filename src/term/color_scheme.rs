//! Contour's color-scheme reports (mode 2031): `CSI ? 996 n` asks whether
//! the theme is dark or light, and the terminal repeats the report while
//! the mode is set and the theme changes.

use super::Term;

impl Term {
	/// 1 for a dark theme, 2 for a light one, from the default background.
	pub(crate) fn color_scheme(&self) -> u8 {
		let (r, g, b) = (
			(self.default_bg >> 16) & 0xff,
			(self.default_bg >> 8) & 0xff,
			self.default_bg & 0xff,
		);
		if 299 * r + 587 * g + 114 * b < 128_000 {
			1
		} else {
			2
		}
	}

	/// The report, `CSI ? 997 ; Ps n`, when the program enabled mode 2031.
	pub(crate) fn report_color_scheme(&mut self) {
		if !self.theme_reports {
			return;
		}
		let mut report = String::from("\x1b[?997;");
		report.push(char::from(b'0' + self.color_scheme()));
		report.push('n');
		self.reply(report.into_bytes());
	}
}
