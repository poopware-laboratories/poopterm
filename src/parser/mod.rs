//! Applies escape sequences to a [`Term`].
//!
//! [`crate::vt`] tokenizes the byte stream; the [`Handler`] impl here routes
//! each event to the submodule that applies it.
mod ascii;
#[cfg(test)]
mod ascii_tests;
mod checksum;
mod cie_color;
mod cluster;
mod color_spec;
mod column_mode;
mod csi;
#[cfg(test)]
pub(crate) use csi::version_number;
mod dcs;
#[cfg(all(test, target_arch = "x86_64"))]
mod dispatch_tests;
mod dsr;
mod erase;
mod esc;
mod graphics_attribute;
mod guarded_area;
pub(crate) mod modes;
mod narrow;
mod osc;
mod osc_allowed;
mod osc_clipboard;
mod osc_color;
mod osc_iterm;
mod osc_notify;
mod osc_pointer;
mod osc_shell;
mod osc_status;
mod osc_tab;
mod osc_text_size;
pub(crate) mod params;
mod presentation_state;
mod print;
pub(crate) use print::dec_graphic;
pub(crate) mod kitty_keyboard;
mod locator;
mod rectangle;
mod rectangle_attributes;
mod report_rendition;
mod selective_erase;
mod sgr;
pub(crate) mod sgr_stack;
#[cfg(test)]
mod sgr_tests;
mod status_line;
pub(crate) mod title_modes;
mod vt52;
mod window_ops;

use crate::{
	term::Term,
	vt::{self, Handler, Text},
};
#[cfg(test)]
pub(crate) use color_spec::encode16 as encode_color;
use params::ParamList;

/// Stateful parser for one PTY stream. Keep it beside `Term` in a session so
/// escape sequences and UTF-8 characters split across reads remain intact.
#[derive(Default)]
pub(crate) struct Parser(vt::Parser);

impl Parser {
	pub(crate) fn new() -> Self {
		Self::default()
	}

	/// Feeds one PTY read to the terminal.
	#[inline]
	pub(crate) fn advance(&mut self, term: &mut Term, bytes: &[u8]) {
		self.0.advance(term, bytes);
	}
}

impl Handler for Term {
	#[inline(always)]
	fn print_ascii(&mut self, mut text: &[u8]) {
		if self.status_line.active() {
			// Printable ASCII is UTF-8.
			return self.print_status(std::str::from_utf8(text).unwrap_or_default().into());
		}
		if self.vt52.address != crate::term::vt52::Address::None {
			text = &text[self.take_vt52_address(text)..];
		}
		if self.iterm.capture.is_some() {
			// Printable ASCII is UTF-8.
			self
				.iterm
				.capture(std::str::from_utf8(text).unwrap_or_default());
		}
		self.print_ascii(text);
	}
	#[inline(always)]
	fn print(&mut self, mut text: Text<'_>) {
		if self.status_line.active() {
			return self.print_status(text);
		}
		if self.vt52.address != crate::term::vt52::Address::None {
			text = text.split_at(self.take_vt52_address(text.as_bytes())).1;
		}
		if self.iterm.capture.is_some() {
			self
				.iterm
				.capture(std::str::from_utf8(text.as_bytes()).unwrap_or_default());
		}
		self.print_text(text);
	}
	#[inline(always)]
	fn execute(&mut self, byte: u8) {
		if self.status_line.active() {
			return self.execute_status(byte);
		}
		if self.iterm.capture.is_some() && matches!(byte, b'\n' | 0x0b | 0x0c) {
			self.iterm.capture("\n");
		}
		self.apply_execute(byte);
	}
	#[inline(always)]
	fn csi_dispatch(&mut self, params: &vt::Params, intermediates: &[u8], ignore: bool, action: u8) {
		self.dispatch_csi(params, intermediates, ignore, action as char);
	}
	#[inline(always)]
	fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
		if self.status_line.active() && !status_line::status_esc(intermediates, byte) {
			return;
		}
		self.apply_esc_dispatch(intermediates, ignore, byte);
	}
	#[inline(always)]
	fn osc_dispatch(&mut self, params: &[&[u8]], bell: bool) {
		self.apply_osc_dispatch(params, bell);
	}
	#[inline(always)]
	fn hook(&mut self, params: &vt::Params, intermediates: &[u8], ignore: bool, action: u8) {
		self.dispatch_hook(params, intermediates, ignore, action as char);
	}
	#[inline(always)]
	fn put(&mut self, bytes: &[u8]) {
		if let Some(transfer) = &mut self.sixel_transfer {
			transfer.extend(bytes);
		} else if let Some(request) = &mut self.dcs_request {
			request.extend(bytes);
		} else if let Some(load) = &mut self.soft_load {
			load.put(bytes);
		}
	}
	#[inline(always)]
	fn unhook(&mut self) {
		self.finish_sixel();
		if let Some(request) = self.dcs_request.take() {
			self.answer_dcs(request);
		}
		if let Some(load) = self.soft_load.take()
			&& let Some(font) = load.finish(self.soft_font.as_deref())
		{
			self.soft_font = Some(std::sync::Arc::new(font));
		}
	}
	fn apc_start(&mut self) {
		self.kitty_receiver.start();
	}
	fn apc_put(&mut self, bytes: &[u8]) {
		self.kitty_receiver.put(bytes);
	}
	fn apc_end(&mut self, complete: bool) {
		if let Some(transmission) = self.kitty_receiver.end(complete)
			&& let Some(reply) = self.apply_kitty(transmission)
		{
			self.reply(reply);
		}
	}
}

impl Term {
	fn dispatch_hook(
		&mut self,
		params: &impl ParamList,
		intermediates: &[u8],
		ignore: bool,
		action: char,
	) {
		use crate::term::dcs::{Kind, Request};
		let target = &mut *self;
		target.sixel_transfer = if !ignore && intermediates.is_empty() && action == 'q' {
			let mut values = params.iter().map(|p| p.first().copied().unwrap_or(0));
			Some(crate::sixel::Transfer::new(
				values.next().unwrap_or(0),
				values.next().unwrap_or(0),
			))
		} else {
			None
		};
		// DECDLD: Pfn, Pcn, Pe, Pcmw, Pss, Pt, Pcmh and Pcss.
		target.soft_load = (!ignore && intermediates.is_empty() && action == '{')
			.then(|| std::array::from_fn(|i| params.get(i).and_then(|p| p.first().copied()).unwrap_or(0)))
			.and_then(crate::term::soft_font::Loader::new);
		// DECRSPS takes which state to restore (1 or 2);
		// DECRQSS and XTGETTCAP take no parameters.
		let first = params.get(0).and_then(|p| p.first().copied()).unwrap_or(0);
		let kind = match (intermediates, action) {
			_ if ignore => None,
			(b"$", 't') if params.group_count() == 1 && matches!(first, 1 | 2) => {
				Some(Kind::Presentation(first))
			}
			// DECUDK carries its clear and lock parameters before the `|`.
			(b"", '|') => Some(Kind::UserKeys {
				clear_all: first == 0,
			}),
			_ if params
				.iter()
				.any(|param| param.iter().any(|&value| value != 0)) =>
			{
				None
			}
			(b"$", 'q') => Some(Kind::Status),
			(b"+", 'q') => Some(Kind::Capabilities),
			_ => None,
		};
		target.dcs_request = kind.map(Request::new);
	}

	#[inline(always)]
	fn dispatch_csi(
		&mut self,
		params: &impl ParamList,
		intermediates: &[u8],
		ignore: bool,
		action: char,
	) {
		if ignore || self.vt52.on {
			return;
		}
		if self.status_line.active() && !self.status_csi(params, intermediates, action) {
			return;
		}
		// Most sequences have no intermediates; skip the checks below for them.
		if !intermediates.is_empty() {
			self.dispatch_mode_sequences(params, intermediates, action);
			if matches!(intermediates, b"?$" | b"$") && action == 'p' {
				return;
			}
		}
		self.apply_csi_dispatch(params, intermediates, false, action);
	}

	/// DECRQM (`CSI ? Ps $ p`, `CSI Ps $ p`) and synchronized output (`CSI ? 2026 h/l`),
	/// which the terminal answers itself.
	fn dispatch_mode_sequences(
		&mut self,
		params: &impl ParamList,
		intermediates: &[u8],
		action: char,
	) {
		// DECRQM came with the VT300 (level 3).
		if action == 'p' && matches!(intermediates, b"?$" | b"$") && self.conformance < 3 {
			return;
		}
		if intermediates == b"?$" && action == 'p' {
			for param in params.iter() {
				let mode = param[0];
				let state = if mode == 2026 {
					Some(self.synchronized.is_some())
				} else {
					self.private_mode(mode)
				};
				let status = modes::mode_status(state, modes::permanently_reset(mode, true));
				self.reply(format!("\x1b[?{mode};{status}$y").into_bytes());
			}
			return;
		}
		if intermediates == b"$" && action == 'p' {
			let mode = params.get(0).map_or(0, |p| p[0]);
			let status = modes::mode_status(self.ansi_mode(mode), modes::permanently_reset(mode, false));
			self.reply(format!("\x1b[{mode};{status}$y").into_bytes());
			return;
		}
		if intermediates == b"?"
			&& matches!(action, 'h' | 'l')
			&& params.iter().any(|p| p.first() == Some(&2026))
		{
			if action == 'h' {
				self.begin_sync();
			} else {
				self.finish_sync();
			}
		}
	}
}

/// vte driving a [`Term`] one character at a time: the reference that the
/// batched paths are compared against in tests.
#[cfg(test)]
pub(crate) struct PerCharacter<'a>(pub &'a mut Term);

#[cfg(test)]
impl vte::Perform for PerCharacter<'_> {
	fn print(&mut self, c: char) {
		if self.0.status_line.active() {
			let mut bytes = [0; 4];
			return self.0.print_status((&*c.encode_utf8(&mut bytes)).into());
		}
		if self
			.0
			.take_vt52_address(c.encode_utf8(&mut [0; 4]).as_bytes())
			> 0
		{
			return;
		}
		self.0.apply_print(c);
	}
	fn execute(&mut self, byte: u8) {
		self.0.execute(byte);
	}
	fn hook(&mut self, params: &vte::Params, intermediates: &[u8], ignore: bool, action: char) {
		self.0.dispatch_hook(params, intermediates, ignore, action);
	}
	fn put(&mut self, byte: u8) {
		self.0.put(&[byte]);
	}
	fn unhook(&mut self) {
		self.0.unhook();
	}
	fn osc_dispatch(&mut self, params: &[&[u8]], bell: bool) {
		self.0.osc_dispatch(params, bell);
	}
	fn csi_dispatch(
		&mut self,
		params: &vte::Params,
		intermediates: &[u8],
		ignore: bool,
		action: char,
	) {
		self.0.dispatch_csi(params, intermediates, ignore, action);
	}
	fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
		self.0.esc_dispatch(intermediates, ignore, byte);
	}
}
