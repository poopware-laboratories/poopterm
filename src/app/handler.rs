//! winit `ApplicationHandler`: window creation and event dispatch.
use super::*;
use crate::ui::scale::rescaled;
use std::time::Instant;
#[cfg(target_os = "macos")]
use winit::platform::macos::WindowAttributesExtMacOS;
use winit::{
	application::ApplicationHandler, event::Ime, event_loop::ControlFlow, window::WindowId,
};

impl ApplicationHandler<UserEvent> for App {
	fn resumed(&mut self, event_loop: &ActiveEventLoop) {
		if self.window.is_some() {
			return;
		}

		// Before the window: a phone's window has no minimum size.
		// pr-check: window glue: the outputs the real event loop knows
		self.sense_outputs(event_loop.available_monitors());
		// pr-check: end window glue
		let attrs = crate::platform::identify(Window::default_attributes()).with_title("💩 poopterm");
		// Where opacity is drawn per pixel, the window takes alpha from the
		// start, so opacity changes apply at once.
		let attrs = attrs.with_transparent(crate::render::translucency::PER_PIXEL);
		// A desktop window starts at a size; on iOS it fills the screen.
		#[cfg(not(target_os = "ios"))]
		let mut attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(900.0, 560.0));
		// pr-check: window glue: assigns the minimum size a pure function computed
		#[cfg(not(target_os = "ios"))]
		{
			let least = crate::ui::touch_ui::min_window_size(self.touch_ui());
			attrs.min_inner_size = least.map(|(w, h)| winit::dpi::LogicalSize::new(w, h).into());
		}
		// pr-check: end window glue

		// On macOS, keep the native frame so the traffic lights exist,
		// but make the title bar transparent and hide the title text.
		// A square window has none of it: a borderless window, which the
		// system leaves resizable and without rounded corners.
		#[cfg(target_os = "macos")]
		let attrs = if self.window_frame.is_frameless() {
			attrs.with_decorations(false)
		} else {
			attrs
				.with_titlebar_transparent(true)
				.with_title_hidden(true)
				.with_fullsize_content_view(true)
		};

		let window = Arc::new(
			event_loop
				.create_window(attrs)
				.expect("failed to create window"),
		);

		let (cols, rows) = {
			let term = self.active_term();
			(term.cols, term.rows)
		};
		let (renderer, drawing) = renderer::Renderer::new(window.clone(), self.preferences.renderer)
			.expect("failed to create renderer");
		(self.renderer, self.drawing) = (Some(renderer), drawing);
		// After the renderer, which may give the view a new layer.
		self.apply_window_effects(&window, Preferences::load());
		self.window = Some(window);
		// pr-check: window glue: runs once the real window exists
		self.apply_scale();
		let appearance = self
			.window
			.as_ref()
			.and_then(|w| w.theme())
			.map(crate::theme_follow::of_window);
		self.follow_appearance(appearance);
		#[cfg(any(target_os = "linux", target_os = "freebsd"))]
		self.start_decorations();
		#[cfg(target_os = "ios")]
		crate::ios_window::attach(self.window.as_ref().unwrap(), self.proxy.clone());
		// pr-check: end window glue
		// pr-check: window glue: AppKit has built the app menu once the app launched
		#[cfg(target_os = "macos")]
		{
			let proxy = self.proxy.clone();
			crate::about_menu::show_about_with(move || {
				let _ = proxy.send_event(UserEvent::About);
			});
		}
		// pr-check: end window glue
		// A desktop window fits the first grid; on a phone the screen is the size.
		#[cfg(not(target_os = "ios"))]
		if !self.touch_ui() {
			let (width, height) = self.layout().window_size((cols, rows), (self.cw, self.ch));
			let size = winit::dpi::PhysicalSize::new(width as u32, height as u32);
			let _ = self.window.as_ref().unwrap().request_inner_size(size);
		}
		#[cfg(target_os = "ios")]
		let _ = (cols, rows);
		self.update_window_title();
		if let Some(millihertz) = window_refresh_millihertz(self.window.as_deref()) {
			self.pacer.set_interval(std::time::Duration::from_micros(
				1_000_000_000 / u64::from(millihertz),
			));
		}

		let s = self.window.as_ref().unwrap().inner_size();
		self.resize(s.width, s.height);
		// A phone starts with its keyboard up, ready to type.
		self.with_phone(|phone| phone.asked = phone.active());
	}

	fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
		// pr-check: window glue: winit still delivers queued events after the last tab closed and asked to exit
		if self.sessions.is_empty() {
			return;
		}
		// pr-check: end window glue
		if self
			.settings_window
			.as_ref()
			.is_some_and(|window| window.id() == id)
		{
			self.settings_window_event(event);
			return;
		}
		// pr-check: window glue: remember Alt held as focus is lost, before the modifier reset
		if matches!(event, WindowEvent::Focused(false)) {
			self.switch_tab.focus_lost(self.mods.alt);
		}
		// pr-check: end window glue
		self.mods.update(&event);
		match event {
			WindowEvent::DroppedFile(path)
				if !self.command_palette
					&& !self.search_active
					&& self.closing.is_none()
					&& self.hint_mode.is_none() =>
			{
				let bracketed = self.active_term().bracketed_paste;
				if let Some(bytes) = crate::input::paste::dropped_file(&path, bracketed) {
					self.write_input(&bytes);
				}
			}
			WindowEvent::CloseRequested => self.close_window(event_loop),
			WindowEvent::Focused(focused) => {
				self.focused = focused;
				self.cursor_blink.restart(Instant::now());
				let reporting = self.active_term().focus_reporting;
				if reporting {
					let report: &[u8] = if focused { b"\x1b[I" } else { b"\x1b[O" };
					self.active_session().write(report);
				}
				self.request_redraw();
			}
			WindowEvent::Occluded(occluded) => self.occluded = occluded,
			// pr-check: window glue: winit sends this when the desktop's appearance changes
			WindowEvent::ThemeChanged(theme) => {
				self.follow_appearance(Some(crate::theme_follow::of_window(theme)))
			}
			// pr-check: end window glue
			WindowEvent::MouseWheel { delta, .. } => self.handle_mouse_wheel(delta),
			// pr-check: window glue: winit sends this when an input method or on-screen keyboard commits text
			WindowEvent::Ime(Ime::Commit(text)) => self.type_committed(event_loop, &text),
			// pr-check: end window glue
			WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
				if let Some(recorder) = &mut self.frame_stats {
					recorder.stats.key(Instant::now());
				}
				self.handle_key(event_loop, event)
			}
			// pr-check: window glue: winit sends this when a key is let go
			WindowEvent::KeyboardInput { event, .. } => self.handle_key_release(event),
			// pr-check: end window glue
			// pr-check: window glue: winit sends this when a mouse or touchpad moves; touches do not
			WindowEvent::CursorMoved { position, .. } => {
				self.with_phone(|phone| phone.device.seen.pointer = true);
				self.handle_cursor_moved(position)
			}
			// pr-check: end window glue
			WindowEvent::MouseInput { state, button, .. } => {
				self.handle_mouse_input(event_loop, state, button)
			}
			// pr-check: window glue: winit sends this when the pointer leaves the window
			WindowEvent::CursorLeft { .. } => self.pointer_left(),
			// pr-check: end window glue
			// pr-check: window glue: winit sends this when a finger touches the screen
			WindowEvent::Touch(touch) => {
				self.with_phone(|phone| phone.device.seen.touch = true);
				self.handle_touch(event_loop, touch)
			}
			// pr-check: end window glue
			WindowEvent::Resized(size) => self.resize(size.width, size.height),
			// pr-check: window glue: winit sends this when the window moves to another output or its scale changes
			WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
				self.sense_outputs(event_loop.available_monitors());
				let (width, height) = rescaled((self.width, self.height), self.sized_for, scale_factor);
				self.apply_scale();
				self.resize(width, height);
			}
			// pr-check: end window glue
			WindowEvent::RedrawRequested => self.draw(),
			_ => {}
		}
	}

	// pr-check: window glue: winit calls this once as the event loop ends
	fn exiting(&mut self, _: &ActiveEventLoop) {
		let size = (self.width as usize, self.height as usize);
		if let Some(Err(error)) = (self.frame_stats.as_ref()).map(|r| r.save(size, self.factor())) {
			crate::warnings::warning!("cannot write frame statistics: {error}");
		}
	}
	// pr-check: end window glue

	fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
		let now = Instant::now();
		let (mut expired, mut animated) = (false, false);
		// The earliest synchronized-output timeout or animation frame.
		let mut term_wake = None;
		// pr-check: window glue: winit calls this before the event loop sleeps; blink timing is ui::cursor_blink's
		if event_loop.exiting() {
			// Closing the last tab left no session to look at.
			return;
		}
		let blinking = {
			let term = self.active_term();
			crate::ui::cursor_blink::blinks(term.cursor_blink, self.focused, term.reduce_motion)
		};
		let due;
		(due, self.blink_deadline) = self.cursor_blink.tick(self.blink_deadline, now, blinking);
		if due {
			self.schedule_redraw();
		}
		// pr-check: end window glue
		for session in self.all_sessions() {
			let mut term = session.term();
			expired |= term.finish_sync_if_expired(now);
			animated |= term.advance_animations(now);
			term_wake = [term_wake, term.sync_deadline, term.animation_deadline()]
				.into_iter()
				.flatten()
				.min();
		}
		// The foreground job names a tab the shell left unnamed, but
		// `tcgetpgrp` is a syscall: ask twice a second, not every wake.
		if now.duration_since(self.job_poll) >= std::time::Duration::from_millis(500) {
			self.job_poll = now;
			let mut changed = false;
			for session in &mut self.sessions {
				changed |= session.refresh_job_title();
			}
			if changed {
				self.update_window_title();
				self.request_redraw();
			}
		}
		if expired {
			self.search_dirty = true;
			self.update_window_title();
		}
		if expired || animated {
			self.schedule_redraw();
		}
		if self.pacer.due(now) {
			self.request_redraw();
		}
		let wake = [term_wake, self.pacer.deadline(), self.blink_deadline]
			.into_iter()
			.flatten()
			.min();
		event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
	}

	fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
		match event {
			UserEvent::Output(id) => self.process_output(id),
			// pr-check: window glue: only a real app menu sends this
			#[cfg(target_os = "macos")]
			UserEvent::About => self.open_about(event_loop),
			// pr-check: end window glue
			// pr-check: window glue: only UIKit's keyboard notifications send this
			#[cfg(target_os = "ios")]
			UserEvent::Keyboard => self.resize(self.width, self.height),
			// pr-check: end window glue
			// pr-check: window glue: only a hardware keyboard's presses on iOS send this
			#[cfg(target_os = "ios")]
			UserEvent::HardwareKey(key, mods) => self.press_hardware_key(event_loop, key, mods),
			#[cfg(target_os = "ios")]
			UserEvent::WallpaperImported(path) => self.wallpaper_imported(path),
			#[cfg(target_os = "ios")]
			UserEvent::WallpaperPickerCancelled => self.wallpaper_picker_cancelled(),
			// pr-check: end window glue
			UserEvent::Notification(key, event) => self.notification_event(key, event),
			#[cfg(any(target_os = "linux", target_os = "freebsd"))]
			UserEvent::ButtonLayout(layout) => self.desktop_buttons(layout),
			UserEvent::Closed(id) => self.close_pane(id, event_loop),
		}
	}
}

/// The refresh rate of the monitor showing `window`, in millihertz.
fn window_refresh_millihertz(window: Option<&Window>) -> Option<u32> {
	window?
		.current_monitor()?
		.refresh_rate_millihertz()
		.filter(|&rate| rate >= 1000)
}
