//! Opening, switching, closing and persisting tabs.
use super::*;
use crate::{pty::spawn_session, session_store::save_session_dirs};
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "macos")]
use std::process::Command;

use crate::ui::frame::{tab_bar_top, traffic_lights_reserve};
impl App {
	/// Room left of the tabs: for the window buttons on macOS.
	pub(super) fn tab_left_reserve(&self) -> usize {
		traffic_lights_reserve(self.window_frame, cfg!(target_os = "macos")) * self.scale()
	}

	pub(super) fn tab_y(&self) -> usize {
		if self.preferences.show_tabs && self.preferences.vertical_tabs {
			return self.vertical_tab_layout().tab_start_y;
		}
		self.safe.0 + tab_bar_top(self.titlebar_height, self.tab_height)
	}

	/// Where the window buttons sit in the header.
	pub(super) fn window_controls(&self) -> Placement {
		place(&self.window_buttons, self.width as usize, self.scale())
	}

	pub(super) fn tab_layout(&self) -> TabLayout {
		let controls = self.window_controls();
		tab_layout_for_look(
			self.width as usize,
			self.sessions.len(),
			self.scale(),
			TabStripOptions {
				// A phone on its side keeps the tabs clear of its sensor housing,
				// an iPad window clear of its controls.
				left_reserve: self.tab_left_reserve().max(controls.left_reserve)
					+ self.sides.0
					+ self.corner,
				right_reserve: controls.right_reserve + self.sides.1,
				scroll: self.tab_scroll,
				show_plus: self.preferences.show_new_tab_button,
				show_settings: self.preferences.show_settings_button,
				active_tab: self.active,
				compact_tabs: self.preferences.compact_tabs,
			},
			self.preferences.chrome_style,
		)
	}

	pub(super) fn vertical_tab_layout(&self) -> VerticalTabLayout {
		crate::ui::tabs::inset_vertical_tab_layout(
			self.height as usize,
			self.sessions.len(),
			self.scale(),
			VerticalTabOptions {
				top_reserve: self.titlebar_height,
				status_height: self.status_height + self.border,
				scroll: self.tab_scroll,
				active_tab: self.active,
				compact_tabs: self.sidebar_is_rail(),
				show_plus: self.preferences.show_new_tab_button,
				show_settings: self.preferences.show_settings_button,
			},
			crate::ui::tabs::SidebarInsets {
				top: self.safe.0,
				bottom: self.bottom_inset(),
				left: self.sides.0,
			},
		)
	}

	pub(super) fn ensure_active_tab_visible(&mut self) {
		if !self.preferences.show_tabs {
			return;
		}
		let (first_visible, visible_count) = if self.preferences.vertical_tabs {
			let layout = self.vertical_tab_layout();
			(layout.first_visible, layout.visible_count)
		} else {
			let layout = self.tab_layout();
			(layout.first_visible, layout.visible_count)
		};
		let mut first = first_visible;
		if self.active < first {
			first = self.active;
		} else if self.active >= first + visible_count {
			first = self.active + 1 - visible_count;
		}
		self.tab_scroll = first;
	}

	pub(super) fn add_tab(&mut self) {
		self.refresh_directories(true);
		let id = self.next_session_id;
		self.next_session_id += 1;
		// The whole grid: the active tab's focused pane may be smaller.
		let window = (self.width as usize, self.height as usize);
		let (cols, rows) = self.layout().grid_size(window, (self.cw, self.ch));
		let cwd = self.active_term().cwd.clone();
		match spawn_session(
			id,
			cols,
			rows,
			self.theme,
			self.proxy.clone(),
			cwd,
			&self.term_env,
		) {
			Ok(session) => {
				self.describe_window(&mut session.term());
				session.resize((cols, rows), (self.cw, self.ch));
				self.splits.push(super::panes::TabPanes::new(session.id));
				self.sessions.push(session);
				self.active = self.sessions.len() - 1;
				self.ensure_active_tab_visible();
				self.selection = None;
				self.end_search();
				self.sessions[self.active].activity = false;
				self.persist_sessions();
				self.update_window_title();
				if let Some(window) = &self.window {
					window.request_redraw();
				}
			}
			Err(error) => crate::warnings::warning!("could not open tab: {error}"),
		}
	}

	pub(super) fn switch_tab(&mut self, offset: isize) {
		let count = self.sessions.len();
		if count == 0 {
			return;
		}
		let index = (self.active as isize + offset).rem_euclid(count as isize) as usize;
		self.activate_tab(index);
	}

	pub(super) fn activate_tab(&mut self, index: usize) {
		if index >= self.sessions.len() {
			return;
		}
		self.active = index;
		self.sessions[self.active].activity = false;
		self.sessions[self.active].term().bell = false;
		self.ensure_active_tab_visible();
		self.selection = None;
		self.update_window_title();
		self.search_matches.clear();
		self.search_match_index = 0;
		if let Some(window) = &self.window {
			window.request_redraw();
		}
		if self.search_active {
			self.search(1, false);
		}
	}

	/// Closes the active tab's focused pane, and the tab with its last.
	pub(super) fn close_active_tab(&mut self, event_loop: &ActiveEventLoop) {
		let id = self.sessions[self.active].id;
		self.request_close(crate::ui::close_prompt::CloseTarget::Pane(id), event_loop);
	}

	pub(super) fn close_tab(&mut self, index: usize, event_loop: &ActiveEventLoop) {
		if index >= self.sessions.len() {
			return;
		}
		let session = self.sessions.remove(index);
		self.end_session(session);
		for other in self.splits.remove(index).into_others() {
			self.end_session(other);
		}
		self.persist_sessions();
		self.search_matches.clear();
		self.selection = None;
		if self.sessions.is_empty() {
			event_loop.exit();
			return;
		}
		if index < self.active {
			self.active -= 1;
		} else if index == self.active {
			self.active = self.active.min(self.sessions.len() - 1);
		}
		self.tab_scroll = self.tab_scroll.min(self.sessions.len().saturating_sub(1));
		self.ensure_active_tab_visible();
		self.update_window_title();
		if let Some(window) = &self.window {
			window.request_redraw();
		}
	}

	/// Stops `session`'s shell, which is no longer shown.
	pub(super) fn end_session(&mut self, session: Session) {
		self.notifications.forget(session.id);
		// Dropping it hangs up its shell and hands it to the reaper.
		drop(session);
	}

	pub(super) fn update_window_title(&mut self) {
		let title = self.sessions[self.active].title();
		if self.reported_title == title {
			return;
		}
		self.reported_title.clone_from(&title);
		if let Some(window) = &self.window {
			window.set_title(&format!("{title} — poopterm"));
		}
	}

	pub(super) fn refresh_directories(&mut self, only_active: bool) {
		for (index, _session) in self.sessions.iter().enumerate() {
			if only_active && index != self.active {
				continue;
			}
			#[cfg(any(target_os = "linux", target_os = "macos"))]
			if let Some(path) = session_cwd(_session) {
				_session.term().cwd = path;
			}
		}
	}
}

/// The directory to remember for `session`: the foreground job's when one
/// has the terminal, the shell's own at a prompt, whichever can be read.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn session_cwd(session: &Session) -> Option<PathBuf> {
	let shell = session.pid()?;
	super::job_cwd::remembered(shell, session.job_group(), cwd_of)
}

/// The directory of the process (group leader) `pid`.
#[cfg(target_os = "linux")]
fn cwd_of(pid: u32) -> Option<PathBuf> {
	fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The directory of the process (group leader) `pid`, through `lsof`; the
/// macOS API for it needs a `proc_pidinfo` call we do not make yet.
#[cfg(target_os = "macos")]
fn cwd_of(pid: u32) -> Option<PathBuf> {
	let output = Command::new("/usr/sbin/lsof")
		.args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
		.output()
		.ok()?;
	String::from_utf8_lossy(&output.stdout)
		.lines()
		.find_map(|line| line.strip_prefix('n'))
		.map(PathBuf::from)
}

impl App {
	pub(super) fn persist_sessions(&self) {
		let dirs: Vec<_> = self
			.sessions
			.iter()
			.map(|session| session.term().cwd.clone())
			.collect();
		if let Err(error) = save_session_dirs(&dirs) {
			crate::warnings::warning!("could not save sessions: {error}");
		}
	}
}
