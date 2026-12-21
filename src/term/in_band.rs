//! In-band resize reports (`?2048`): `CSI 48 ; rows ; cols ; pixels-high ;
//! pixels-wide t`, sent when the mode is set and whenever the size changes.

use super::Term;

impl Term {
	pub(crate) fn report_in_band_resize(&mut self) {
		let (cw, ch) = self.cell_size();
		let mut reply = String::from("\x1b[48;");
		reply.push_str(&self.rows.to_string());
		reply.push(';');
		reply.push_str(&self.cols.to_string());
		reply.push(';');
		reply.push_str(&(self.rows * ch).to_string());
		reply.push(';');
		reply.push_str(&(self.cols * cw).to_string());
		reply.push('t');
		self.reply(reply.into_bytes());
	}
}
