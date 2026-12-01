//! The touch UI in the window: the key bar and the on-screen keyboard,
//! applied as `ui::touch_ui` decides.
use super::*;
use crate::ui::touch_ui::{Phone, effects};
use winit::monitor::MonitorHandle;

impl App {
	/// Whether the window shows the touch UI.
	pub(super) fn touch_ui(&self) -> bool {
		self.phone.active()
	}

	/// Whether the key bar shows above the on-screen keyboard.
	pub(super) fn key_bar_shown(&self) -> bool {
		self.phone.bar_shown((self.safe.1, self.home))
	}

	/// Changes the touch UI's state by `change`, then does what that calls
	/// for: allows the input method or stops, lays the window out again,
	/// frees its size.
	pub(super) fn with_phone(&mut self, change: impl FnOnce(&mut Phone)) {
		let before = self.phone;
		change(&mut self.phone);
		let effects = effects(before, self.phone, (self.safe.1, self.home));
		// pr-check: window glue: applies the tested effects to the real window
		if let Some(window) = &self.window {
			if let Some(allowed) = effects.ime {
				// squeekboard shows its terminal layout (Ctrl, Alt, arrows).
				window.set_ime_purpose(winit::window::ImePurpose::Terminal);
				window.set_ime_allowed(allowed);
			}
			if effects.free_size {
				window.set_min_inner_size(None::<winit::dpi::LogicalSize<f64>>);
			}
		}
		// pr-check: end window glue
		// Before the window opens, it is laid out as it opens.
		if effects.relayout && self.window.is_some() {
			self.apply_scale();
			self.resize(self.width, self.height);
		}
	}

	/// Notes whether every output is a phone's, as `outputs` are reported.
	pub(super) fn sense_outputs(&mut self, outputs: impl Iterator<Item = MonitorHandle>) {
		let narrow = crate::ui::touch_ui::all_narrow(outputs.map(|output| {
			// pr-check: window glue: reads a real output's mode and scale
			let size = output.size();
			((size.width, size.height), output.scale_factor())
			// pr-check: end window glue
		}));
		self.with_phone(|phone| phone.device.narrow = narrow);
	}

	/// A tap on the grid: raises the on-screen keyboard in the touch UI.
	pub(super) fn tap_grid(&mut self) {
		let mut again = false;
		self.with_phone(|phone| again = phone.tapped_grid());
		// pr-check: window glue: raises the on-screen keyboard the user swiped away
		if let Some(window) = self.window.as_ref().filter(|_| again) {
			// iOS raises it on every allow; text-input-v3 on enabling.
			#[cfg(not(target_os = "ios"))]
			window.set_ime_allowed(false);
			window.set_ime_allowed(true);
		}
		// pr-check: end window glue
	}
}
