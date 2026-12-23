//! Mouse events: selection, links, wheel scrolling and mouse reporting.
use super::*;
use crate::input::mouse::{MouseAction, MouseButtonCode};
use crate::input::{
	paste::paste_bytes,
	scroll::{WheelAction, alternate_scroll_bytes, wheel_action},
};
use crate::ui::click_select::{self, chars};
use crate::ui::{
	copy::selection_text,
	drag::drag_after_move,
	header_target::{HeaderTarget, header_target},
	hover::{GridPlace, Hover, hover},
	links::{LinkAction, link_action},
	locator::locator_input,
	mouse_leave::mouse_leave_report,
	mouse_report::{Report, mouse_report},
	window_pointer::pointer_icon,
};
use winit::{dpi::PhysicalPosition, event::MouseScrollDelta};

impl App {
	/// A touch: a tap clicks, a drag scrolls (`input::touch`).
	pub(super) fn handle_touch(&mut self, event_loop: &ActiveEventLoop, touch: winit::event::Touch) {
		use crate::input::touch::{Action, phase};
		// A tap outside a sheet (Settings on a phone) closes it, as there
		// is no window button to.
		if self.touch_ui() && self.settings_window.is_some() {
			if self
				.touches
				.event(phase(touch.phase), touch.id, (0.0, 0.0))
				.is_some()
			{
				self.close_settings_window();
			}
			return;
		}
		let at = (touch.location.x, touch.location.y);
		let action = self.touches.event(phase(touch.phase), touch.id, at);
		// A tap on the key bar is its key's, not the terminal's.
		if let Some(Action::Click(x, y)) = action
			&& let Some(key) = self.bar_key_at((x, y))
		{
			return self.press_bar_key(event_loop, key);
		}
		// A tap on the terminal raises the on-screen keyboard.
		if let Some(Action::Click(x, y)) = action
			&& self.point_at(x, y).is_some()
		{
			self.tap_grid();
		}
		// pr-check: window glue: replays a tap or drag as the mouse events a window sends
		match action {
			Some(Action::Click(x, y)) => {
				self.handle_cursor_moved(PhysicalPosition::new(x, y));
				self.handle_mouse_input(event_loop, ElementState::Pressed, MouseButton::Left);
				self.handle_mouse_input(event_loop, ElementState::Released, MouseButton::Left);
			}
			Some(Action::Scroll(dy)) => {
				self.handle_mouse_wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, dy)))
			}
			None => {}
		}
		// pr-check: end window glue
	}

	/// Where the active terminal's grid sits in the window, without the
	/// terminal's own size and scrolling, so it is found without its lock.
	pub(super) fn grid_place(&self) -> GridPlace {
		let area = self.focused_rect();
		GridPlace {
			left: area.x,
			top: area.y,
			bottom: area.y + area.height,
			cell: (self.cw, self.ch),
		}
	}

	/// The cell drawn under `(x, y)`, one per two columns on double-size rows.
	pub(super) fn point_at(&self, x: f64, y: f64) -> Option<CellPoint> {
		self.grid_place().cell_at(&self.active_term(), x, y)
	}

	/// `point`, a row of the current scrollback and screen, as a line that
	/// keeps naming the same text when full history evicts lines.
	fn to_line(&self, point: CellPoint) -> CellPoint {
		CellPoint {
			row: point.row + self.active_term().history_base,
			col: point.col,
		}
	}

	pub(super) fn selected_text(&self) -> Option<String> {
		selection_text(&self.active_term(), self.selection?)
	}

	pub(super) fn copy_selection(&self) {
		if let Some(text) = self.selected_text()
			&& let Err(error) = clipboard_write(&text)
		{
			crate::warnings::warning!("clipboard copy failed: {error}");
		}
	}

	pub(super) fn token_at(&self, point: CellPoint) -> Option<String> {
		let term = self.active_term();
		let cells = term.row_cells(point.row)?;
		if point.col >= cells.len() || cells[point.col].ch.is_whitespace() {
			return None;
		}
		let is_token_char = |ch: char| !ch.is_whitespace() && !matches!(ch, '"' | '\'' | '<' | '>');
		let mut start = point.col;
		let mut end = point.col + 1;
		while start > 0 && is_token_char(cells[start - 1].ch) {
			start -= 1;
		}
		while end < cells.len() && is_token_char(cells[end].ch) {
			end += 1;
		}
		Some(
			cells[start..end]
				.iter()
				.filter(|cell| cell.width != 0)
				.flat_map(|cell| std::iter::once(cell.ch).chain(term.marks(cell).iter().copied()))
				.collect::<String>()
				.trim_matches(|ch: char| matches!(ch, ')' | ']' | '}' | ',' | '.' | ';' | ':'))
				.to_owned(),
		)
	}

	pub(super) fn open_or_copy_token(&self, x: f64, y: f64) -> bool {
		let Some(point) = self.point_at(x, y) else {
			return false;
		};
		let Some(token) = self.token_at(point) else {
			return false;
		};
		let term = self.active_term();
		let explicit = term
			.row_cells(point.row)
			.and_then(|cells| cells.get(point.col))
			.and_then(|cell| term.hyperlink_uri(cell))
			.filter(|uri| !uri.is_empty());
		let target = explicit.unwrap_or(&token);
		let result = match link_action(target) {
			Some(LinkAction::OpenUrl(url)) => open_external(&url),
			Some(LinkAction::OpenPath(path)) => open_external(&path.to_string_lossy()),
			Some(LinkAction::CopyPath(path)) => clipboard_write(&path),
			None => return false,
		};
		if let Err(error) = result {
			crate::warnings::warning!("could not follow link {target}: {error}");
		}
		true
	}

	/// The OSC 8 target under the pointer, shown in the status bar so a link's
	/// real destination is visible before it is clicked.
	pub(super) fn update_hovered_link(&mut self) {
		let place = self.grid_place();
		let found = hover(&self.active_term(), place, self.cursor_pos);
		self.show_hover(found);
	}

	/// Shows what the pointer is over: its shape, and the link target in the
	/// status bar.
	pub(super) fn show_hover(&mut self, Hover { link, shape }: Hover) {
		// Edges show where they resize, links a hand; otherwise the
		// program's OSC 22 shape, if any.
		let edge = self.hovered_edge();
		let icon = pointer_icon(edge, link.is_some(), shape);
		if icon != self.pointer_icon
			&& let Some(window) = &self.window
		{
			window.set_cursor(icon);
			self.pointer_icon = icon;
		}
		if link != self.hovered_link {
			self.hovered_link = link;
			self.request_redraw();
		}
	}

	pub(super) fn paste_clipboard(&mut self) {
		match clipboard_read() {
			Ok(text) => {
				let (bytes, direct) = {
					let mut term = self.active_term();
					if term.paste_events {
						match term.begin_paste_event(&text, crate::term::clipboard::Selection::Clipboard) {
							Some(bytes) => (bytes, true),
							None => (paste_bytes(&text, term.bracketed_paste), false),
						}
					} else {
						(paste_bytes(&text, term.bracketed_paste), false)
					}
				};
				if direct {
					self.active_session().write(&bytes);
				} else {
					self.write_input(&bytes);
				}
			}
			Err(error) => crate::warnings::warning!("clipboard paste failed: {error}"),
		}
	}

	/// Reports a mouse event to the application when it enabled mouse tracking.
	/// Returns true when the event belongs to the application (even if it could
	/// not be encoded), so the caller skips local selection and scrolling.
	pub(super) fn send_mouse_report(
		&mut self,
		button: MouseButtonCode,
		kind: MouseAction,
		(x, y): (f64, f64),
	) -> bool {
		let place = self.grid_place();
		// pr-check: window glue: sends what the tested locator_input decided
		let locator = locator_input(&mut self.active_term(), place, button, kind, (x, y));
		if let Some(sent) = locator {
			if let Some(bytes) = sent {
				self.active_session().write(&bytes);
			}
			return true;
		}
		// pr-check: end window glue
		let report = mouse_report(&self.active_term(), place, button, kind, (x, y), self.mods);
		let Report::Program(bytes) = report else {
			return false;
		};
		if let Some(bytes) = bytes {
			self.active_session().write(&bytes);
		}
		true
	}

	/// Gives the window the pointer visibility PointerHiding chose, if any.
	pub(super) fn show_pointer(&self, visible: Option<bool>) {
		// pr-check: window glue: only a real window has a pointer to show or hide
		if let (Some(visible), Some(window)) = (visible, &self.window) {
			window.set_cursor_visible(visible);
		}
		// pr-check: end window glue
	}

	/// Reports the pointer leaving the window when the program asked for
	/// SGR pixel reports, where bit 8 of the first number means left.
	pub(super) fn pointer_left(&mut self) {
		let mode = self.active_term().pointer_mode;
		// pr-check: window glue: shows the pointer when the tested PointerHiding says so
		let visible = self.pointer_hiding.left(mode);
		self.show_pointer(visible);
		// pr-check: end window glue
		let place = self.grid_place();
		let report = mouse_leave_report(&self.active_term(), place, self.cursor_pos, self.mods);
		if let Some(bytes) = report {
			self.active_session().write(&bytes);
		}
	}

	/// A press clears the old selection; a new one appears only once the
	/// pointer is dragged to another cell, so clicks leave no mark.
	pub(super) fn begin_selection(&mut self, x: f64, y: f64) {
		if let Some(point) = self.point_at(x, y) {
			if self.select_by_clicks(point) {
				return;
			}
			// Alt drags a rectangle, as in xterm and Alacritty.
			self.drag_anchor = Some((self.to_line(point), self.mods.alt));
			if self.selection.take().is_some() {
				self.request_redraw();
			}
		}
	}

	/// A double click selects the word under `point`, a triple its row;
	/// false for a single click, which starts a drag.
	fn select_by_clicks(&mut self, point: CellPoint) -> bool {
		let count = self.clicks.press(std::time::Instant::now(), point);
		// pr-check: window glue: shows what the tested click model selected
		let (chars, base) = {
			let term = self.active_term();
			(
				term.row_cells(point.row).map(chars).unwrap_or_default(),
				term.history_base,
			)
		};
		let Some(selected) = click_select::selection(count, &chars, point) else {
			return false;
		};
		(self.selection, self.drag_anchor) = (Some(selected.in_lines(base)), None);
		// pr-check: end window glue
		self.request_redraw();
		true
	}

	/// A plain click in the line being edited moves the shell's cursor there
	/// when its prompt asked for that (OSC 133 `cl=`), or reaches the shell
	/// as a mouse report (`click_events`).
	fn move_cursor_to_click(&mut self, x: f64, y: f64) {
		if self.mods.ctrl || self.mods.shift || self.mods.alt || self.mods.super_key {
			return;
		}
		let Some(point) = self.point_at(x, y) else {
			return;
		};
		let moves = {
			let term = self.active_term();
			point
				.row
				.checked_sub(term.scrollback.len())
				.and_then(|row| term.prompt_click(row, point.col))
		};
		if let Some(moves) = moves {
			self.selection = None;
			self.active_session().write(&moves);
		}
	}

	/// Drags past the grid's edges keep selecting up to the nearest cell.
	pub(super) fn extend_selection(&mut self, x: f64, y: f64) {
		let Some((anchor, block)) = self.drag_anchor else {
			return;
		};
		let point = self.grid_place().nearest_cell(&self.active_term(), x, y);
		let point = self.to_line(point);
		let selection = Selection::dragged(anchor, point, self.selection, block);
		if selection.map(Selection::ordered) != self.selection.map(Selection::ordered) {
			self.selection = selection;
			self.request_redraw();
		}
	}
}

impl App {
	pub(super) fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) {
		let (x, y) = self.cursor_pos;
		let scroll_up = match &delta {
			MouseScrollDelta::LineDelta(_, n) => *n > 0.0,
			MouseScrollDelta::PixelDelta(p) => p.y > 0.0,
		};
		if self.handle_vertical_tab_wheel(x, y, scroll_up) {
			return;
		}
		if self.preferences.show_tabs
			&& !self.preferences.vertical_tabs
			&& y >= self.tab_y() as f64
			&& y < self.top as f64
		{
			let layout = self.tab_layout();
			if layout.first_visible > 0 && scroll_up {
				self.tab_scroll -= 1;
			} else if layout.first_visible + layout.visible_count < self.sessions.len() && !scroll_up {
				self.tab_scroll += 1;
			}
			if let Some(window) = &self.window {
				window.request_redraw();
			}
			return;
		}
		let lines = match delta {
			MouseScrollDelta::LineDelta(_, lines) => self.scroll.lines(lines.into()),
			MouseScrollDelta::PixelDelta(p) => self.scroll.pixels(p.y, self.ch as f64),
		};
		if lines == 0 {
			return;
		}
		if self.command_palette {
			if !self.renaming_tab && self.closing.is_none() {
				self.command_selected =
					crate::ui::overlays::palette_wheel(&self.command_query, self.command_selected, lines);
				self.request_redraw();
			}
			return;
		}
		let button = if lines > 0 {
			MouseButtonCode::WheelUp
		} else {
			MouseButtonCode::WheelDown
		};
		for _ in 0..lines.unsigned_abs() {
			if !self.send_mouse_report(button, MouseAction::Press, (x, y)) {
				break;
			}
		}
		let over_grid = self.point_at(x, y).is_some();
		let mut term = self.active_term();
		let alternate = term.primary_screen.is_some();
		match wheel_action(
			term.mouse_tracking != 0,
			over_grid,
			alternate,
			term.alternate_scroll,
		) {
			// pr-check: window glue: carries out what wheel_action chose for a real wheel turn
			WheelAction::Report | WheelAction::Nothing => {}
			WheelAction::Keys => {
				let bytes = alternate_scroll_bytes(lines, term.application_cursor);
				drop(term);
				self.active_session().write(&bytes);
			}
			WheelAction::ScrollView => {
				term.scroll_view(lines);
				drop(term);
				self.request_redraw();
			}
		}
		// pr-check: end window glue
	}

	pub(super) fn handle_cursor_moved(&mut self, position: PhysicalPosition<f64>) {
		let previous = self.cursor_pos;
		self.cursor_pos = (position.x, position.y);
		// pr-check: window glue: shows the pointer when the tested PointerHiding says so
		let visible = self.pointer_hiding.moved();
		self.show_pointer(visible);
		// pr-check: end window glue
		self.update_hovered_link();
		self.hover_search();
		// pr-check: window glue: asks the window system whether the drag's release was lost
		if self.drag_anchor.is_some() {
			let held = crate::platform::held_mouse_buttons();
			self.drag_anchor = drag_after_move(self.drag_anchor.take(), held);
			if self.drag_anchor.is_none() {
				self.held_button = None;
			}
		}
		// pr-check: end window glue
		if self.drag_anchor.is_some() {
			self.extend_selection(position.x, position.y);
		} else {
			let button = self.held_button.unwrap_or(MouseButtonCode::None);
			self.send_mouse_report(button, MouseAction::Motion, self.cursor_pos);
		}
		let over_sidebar =
			self.is_over_vertical_sidebar(previous.0) || self.is_over_vertical_sidebar(position.x);
		if ((previous.1 < self.top as f64 || position.y < self.top as f64) || over_sidebar)
			&& let Some(window) = &self.window
		{
			window.request_redraw();
		}
	}

	pub(super) fn handle_mouse_input(
		&mut self,
		event_loop: &ActiveEventLoop,
		state: ElementState,
		button: MouseButton,
	) {
		let (x, y) = self.cursor_pos;
		let code = match button {
			MouseButton::Left => MouseButtonCode::Left,
			MouseButton::Middle => MouseButtonCode::Middle,
			MouseButton::Right => MouseButtonCode::Right,
			_ => return,
		};
		self.held_button = (state == ElementState::Pressed).then_some(code);
		// pr-check: window glue: routes a tap through the tested palette row hit target
		if state == ElementState::Pressed
			&& button == MouseButton::Left
			&& self.command_palette
			&& let Some(index) = self.palette_row_at((x, y))
		{
			self.command_selected = index;
			self.activate_palette_command(event_loop);
			return;
		}
		// pr-check: end window glue
		// pr-check: window glue: a press on the search box goes to its tested buttons
		if state == ElementState::Pressed && button == MouseButton::Left && self.press_search() {
			return;
		}
		// pr-check: end window glue
		if self.handle_vertical_tab_mouse(event_loop, state, button, (x, y)) {
			return;
		}
		if button == MouseButton::Left && self.handle_window_pointer(event_loop, state) {
			return;
		}
		if self.preferences.show_tabs
			&& state == ElementState::Pressed
			&& button == MouseButton::Left
			&& y < self.top as f64
		{
			let layout = self.tab_layout();
			let bar = (self.tab_y(), self.tab_height);
			// pr-check: window glue: routes a press to what the tested header_target found
			match header_target(&layout, self.sessions.len(), bar, (x, y)) {
				Some(HeaderTarget::Settings) => self.open_settings_window(event_loop),
				Some(HeaderTarget::NewTab) => self.add_tab(),
				Some(HeaderTarget::ScrollLeft) => self.tab_scroll = self.tab_scroll.saturating_sub(1),
				Some(HeaderTarget::ScrollRight) => self.tab_scroll += 1,
				Some(HeaderTarget::Tab { index, close: true }) => self.request_close_tab(index, event_loop),
				Some(HeaderTarget::Tab { index, .. }) => self.activate_tab(index),
				Some(HeaderTarget::Bar) => self.press_bar(),
				None => {}
			}
			// pr-check: end window glue
			self.request_redraw();
		} else if state == ElementState::Pressed
			&& button == MouseButton::Left
			&& y < self.titlebar_height as f64
		{
			if let Some(window) = &self.window {
				let _ = window.drag_window();
			}
		} else if state == ElementState::Pressed && self.press_pane((x, y)) {
			// The press focused another pane.
		} else {
			let kind = if state == ElementState::Pressed {
				MouseAction::Press
			} else {
				MouseAction::Release
			};
			let handled = self.send_mouse_report(code, kind, (x, y));
			if state == ElementState::Pressed && button == MouseButton::Left && !handled {
				let tracking = self.active_term().mouse_tracking != 0;
				let link_click =
					(self.mods.ctrl || self.mods.super_key) && !tracking && self.open_or_copy_token(x, y);
				if !link_click {
					self.begin_selection(x, y);
				}
			}
			if state == ElementState::Released {
				// The press cleared the selection; none means no drag.
				let clicked = self.drag_anchor.take().is_some() && self.selection.is_none();
				if button == MouseButton::Left && !handled && clicked {
					self.move_cursor_to_click(x, y);
				}
			}
		}
	}

	/// The command palette row at the point, if it is open and not a prompt.
	fn palette_row_at(&self, point: (f64, f64)) -> Option<usize> {
		crate::ui::overlays::palette_row_at(
			self.overlay_place((self.width as usize, self.height as usize), self.scale()),
			(&self.command_query, self.renaming_tab),
			self.closing.is_some(),
			point,
			&self.theme,
			(self.preferences.chrome_style, self.command_selected),
		)
	}

	/// The key of the bar above the on-screen keyboard at `point`, while
	/// the bar shows.
	fn bar_key_at(&self, (x, y): (f64, f64)) -> Option<crate::ui::key_bar::BarKey> {
		use crate::ui::key_bar::{key_at, key_rects, strip};
		if !self.key_bar_shown() || x < 0.0 || y < 0.0 {
			return None;
		}
		let size = (self.width as usize, self.height as usize);
		let (sx, sy, sw, _) = strip(size, self.safe.1, self.sides, self.scale());
		key_at(
			(x as usize, y as usize),
			&key_rects((sx, sy), sw, self.scale()),
		)
	}
}
