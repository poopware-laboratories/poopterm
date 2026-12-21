//! Control Sequence Introducer (`CSI`) dispatch: cursor, erase, scroll and modes.
use super::params::ParamList;
use crate::input::mouse::MouseEncoding;
use crate::term::{Charsets, CursorShape, Term, default_tab_stop};

impl Term {
	#[inline(always)]
	pub(super) fn apply_csi_dispatch(
		&mut self,
		params: &(impl ParamList + ?Sized),
		intermediates: &[u8],
		ignore: bool,
		action: char,
	) {
		if ignore {
			return;
		}
		let private = intermediates == b"?";
		if !intermediates.is_empty() && !private {
			if action == 'q' && intermediates == b"> " {
				self.apply_multiple_cursors(params);
				return;
			}
			if action == 'u' && matches!(intermediates, b"=" | b">" | b"<") {
				self.kitty_keyboard_flags(params, intermediates[0]);
				return;
			}
			if action == 'c' && intermediates == b">" {
				// Secondary DA: a VT525 (64), the version as MMmmpp, no ROM
				// cartridge. Requests with a parameter are not DA.
				if params.iter().all(|p| p.first().is_none_or(|&n| n == 0)) {
					self.reply(format!("\x1b[>64;{};0c", version_number()).into_bytes());
				}
				return;
			}
			// Tertiary DA: the unit ID, all zeros as xterm sends by default.
			if action == 'c' && intermediates == b"=" {
				if params.iter().all(|p| p.first().is_none_or(|&n| n == 0)) {
					self.reply(b"\x1bP!|00000000\x1b\\".to_vec());
				}
				return;
			}
			if matches!(action, 't' | 'T') && intermediates == b">" {
				self.set_title_modes(params, action == 't');
				return;
			}
			match (intermediates, action) {
				// DECSCUSR: 0-2 block, 3-4 underline, 5-6 bar; odd ones (and 0,
				// a blinking block) blink.
				(b" ", 'q') => {
					let style = params.iter().next().and_then(|p| p.first().copied());
					self.cursor_shape = match style {
						Some(3 | 4) => CursorShape::Underline,
						Some(5 | 6) => CursorShape::Bar,
						_ => CursorShape::Block,
					};
					self.cursor_blink = matches!(style, None | Some(0 | 1 | 3 | 5));
				}
				// DECIC and DECDC insert and delete columns; SL and SR shift
				// the screen left and right.
				// The DEC locator: DECELR, DECSLE, DECRQLP and DECEFR.
				(b"'", 'z') => self.enable_locator(params),
				(b"'", '{') => self.select_locator_events(params),
				(b"'", '|') => self.request_locator_position(params),
				(b"'", 'w') => self.locator_filter(params),
				(b"'", '}' | '~') | (b" ", '@' | 'A') => {
					let count = params.get(0).and_then(|p| p.first().copied()).unwrap_or(0);
					let count = usize::from(count.max(1));
					match action {
						'}' | '~' => self.edit_columns(count, action == '}'),
						_ => self.shift_region(count, action == 'A'),
					}
				}
				// DECRQCRA: a checksum of a screen rectangle, when the
				// `screen_checksums` setting allows it.
				(b"*", 'y') => self.request_checksum(params),
				// XTVERSION
				(b">", 'q') => {
					self.reply(format!("\x1bP>|poopterm {}\x1b\\", env!("CARGO_PKG_VERSION")).into_bytes())
				}
				// XTSMPOINTER and XTSHIFTESCAPE. No parameter reads as 0, which
				// the tokenizer cannot tell apart.
				(b">", 'p' | 's') => match (action, params.get(0).map_or(0, |p| p[0])) {
					('p', mode @ 0..=3) => self.pointer_mode = mode as u8,
					('s', escape @ 0..=1) => self.shift_selects = escape == 0,
					_ => {}
				},
				(b">", 'e') => self.set_margin_options(params.iter().filter_map(|p| p.first().copied())),
				// DECSTR
				(b"!", 'p') => self.soft_reset(),
				// XTMODKEYS: a resource (with an optional mask subparameter)
				// and its value; no parameters reset them all.
				// XTQFMTKEYS queries each named format resource.
				(b">", 'g') => {
					for index in params.iter().filter_map(|p| p.first().copied()) {
						if let Some(reply) = self.key_options.format_reply(index) {
							self.reply(reply.into_bytes());
						}
					}
				}
				(b">", 'm') => match params.get(0) {
					Some(resource) if !params.is_default() => {
						let value = params.get(1).and_then(|p| p.first().copied());
						let options = &mut self.key_options;
						options.set_modify(resource[0], resource.get(1).copied(), value);
					}
					_ => self.key_options.reset_modify(),
				},
				(b">", 'n') => {
					let index = params.get(0).filter(|_| !params.is_default());
					self.key_options.disable(index.map(|p| p[0]));
				}
				// XTFMTKEYS
				(b">", 'f') => {
					let [index, value] = [0, 1].map(|i| params.get(i).map(|p| p[0]));
					let index = index.filter(|_| !params.is_default());
					self.key_options.set_format(index, value);
				}
				// XTPUSHCOLORS, XTPOPCOLORS: each parameter is a slot; 0 or
				// none pushes or pops.
				(b"#", 'P' | 'Q') => {
					let slots: Vec<usize> = params
						.iter()
						.map(|p| usize::from(p.first().copied().unwrap_or(0)))
						.collect();
					for slot in if slots.is_empty() { vec![0] } else { slots } {
						if action == 'P' {
							self.push_colors(slot);
						} else {
							self.pop_colors(slot);
						}
					}
				}
				(b"\"", 'p') => self.select_conformance(params),
				// DECSSDT and DECSASD, from the VT320 on.
				(b"$", '~') if self.conformance >= 3 => {
					let kind = params.get(0).and_then(|p| p.first().copied()).unwrap_or(0);
					self.status_line.select_type(kind, self.cols);
				}
				(b"$", '}') if self.conformance >= 3 => {
					let display = params.get(0).and_then(|p| p.first().copied()).unwrap_or(0);
					self.status_line.select_display(display);
				}
				(b"\"", 'q') => self.set_protection(params.get(0).map_or(0, |p| p[0])),
				// DECFRA, DECERA, DECSERA, DECCRA, DECCARA and DECRARA edit a
				// rectangle; DECSACE says how DECCARA and DECRARA read theirs.
				(b"$", 'x') => self.fill_rectangle(params),
				(b"$", 'z' | '{') => self.erase_rectangle(params, action == '{'),
				(b"$", 'v') => self.copy_rectangle(params),
				(b"$", 'r' | 't') => self.change_rectangle_attributes(params, action == 't'),
				(b"*", 'x') => self.select_attribute_extent(params.get(0).map_or(0, |p| p[0])),
				// XTPUSHSGR and XTPOPSGR, with their aliases `# p` and `# q`.
				(b"#", '{' | 'p') => self.push_sgr(params),
				(b"#", '}' | 'q') => self.pop_sgr(),
				(b"#", 'S') => self.report_title_position(),
				// DECRQDE: the screen is one page, shown whole from its corner.
				(b"\"", 'v') if self.conformance >= 3 => {
					let (rows, cols) = (self.rows, self.cols);
					self.reply(format!("\x1b[{rows};{cols};1;1;1\"w").into_bytes());
				}
				// DECRQUPSS: the preferred supplemental set is DEC Supplemental.
				(b"&", 'u') if self.conformance >= 3 => self.reply(b"\x1bP0!u%5\x1b\\".to_vec()),
				// XTREPORTSGR: the rendition a rectangle's cells share.
				(b"#", '|') => self.report_rendition(params),
				// DECRQPSR: the cursor information or tab stop report.
				(b"$", 'w') => self.report_presentation(params.get(0).map_or(0, |p| p[0])),
				// XTREPORTCOLORS: the current entry and the number saved.
				(b"#", 'R') => {
					let saved = self.color_stack.len();
					self.reply(format!("\x1b[{saved};{saved}#Q").into_bytes());
				}
				_ => {}
			}
			return;
		}
		if !matches!(action, 'm' | 'n' | 'c' | 'h' | 'l' | 's' | 'u' | 't' | 'x') {
			self.wrap_pending = false;
		}

		// These sequences read at most two parameters; 0 and a missing value
		// both mean the default `d`.
		let leading = [0, 1].map(|i| params.get(i).and_then(|s| s.first().copied()).unwrap_or(0));
		let p = |i: usize, d: u16| usize::from(if leading[i] == 0 { d } else { leading[i] });
		let raw0 = leading[0];

		if private && matches!(action, 'h' | 'l') {
			let enabled = action == 'h';
			for p in params.iter().filter_map(|s| s.first().copied()) {
				match p {
					1 => self.application_cursor = enabled,
					66 => self.application_keypad = enabled,
					6 => {
						self.origin_mode = enabled;
						self.cx = self.origin_column();
						self.cy = if enabled { self.scroll_top } else { 0 };
						self.wrap_pending = false;
					}
					5 => self.reverse_screen = enabled,
					7 => self.auto_wrap = enabled,
					45 => self.reverse_wrap = enabled,
					1045 => self.reverse_wrap_extended = enabled,
					42 => self.national_mode = enabled,
					// DECANM: reset enters VT52 mode; only `ESC <` leaves it.
					2 => self.vt52.on |= !enabled,
					3 => self.select_columns(enabled),
					40 => self.column_switching = enabled,
					41 => self.more_fix = enabled,
					95 => self.keep_text_on_columns = enabled,
					25 => self.cursor_visible = enabled,
					12 => self.cursor_blink = enabled,
					80 => self.sixel_scrolling = enabled,
					69 => {
						self.lr_margin_mode = enabled;
						if !enabled {
							self.reset_lr_margins();
						}
					}
					1048 => {
						if enabled {
							self.save_cursor();
						} else {
							self.restore_cursor();
						}
					}
					1049 | 47 | 1047 if self.alternate_screen_allowed => self.switch_screen(p, enabled),
					1046 => {
						self.alternate_screen_allowed = enabled;
						if !enabled && self.primary_screen.is_some() {
							self.switch_screen(47, false);
						}
					}
					9 | 1000 | 1002 | 1003 => self.mouse_tracking = if enabled { p } else { 0 },
					1004 => self.focus_reporting = enabled,
					1007 => self.alternate_scroll = enabled,
					1005 | 1006 | 1015 | 1016 => {
						let encoding = MouseEncoding::from_mode(p).unwrap_or_default();
						if enabled {
							self.mouse_encoding = encoding;
						} else if self.mouse_encoding == encoding {
							self.mouse_encoding = MouseEncoding::X10;
						}
					}
					2004 => self.bracketed_paste = enabled,
					// Grapheme clustering is not supported: 2027 is accepted
					// and DECRQM reports it permanently reset.
					2027 => {}
					2031 => self.theme_reports = enabled,
					2048 => {
						self.in_band_resize = enabled;
						if enabled {
							self.report_in_band_resize();
						}
					}
					5522 => self.paste_events = enabled,
					8452 => self.sixel_cursor_right = enabled,
					_ if self.stored_modes.set(p, enabled) => {}
					_ => self
						.keyboard
						.mode(p)
						.into_iter()
						.for_each(|flag| *flag = enabled),
				}
			}
			return;
		}
		// XTSAVE and XTRESTORE.
		if private && matches!(action, 's' | 'r') {
			let modes = params.iter().filter_map(|s| s.first().copied());
			if action == 's' {
				self.save_private_modes(modes);
			} else {
				self.restore_private_modes(modes);
			}
			return;
		}
		// XTQMODKEYS and XTQFMTKEYS.
		if private && action == 'm' {
			let reply = params
				.get(0)
				.and_then(|p| self.key_options.modify_reply(p[0]));
			if let Some(reply) = reply {
				self.reply(reply.into_bytes());
			}
			return;
		}
		// DECDSR. DECXCPR: the cursor position with its page, which is always 1.
		if private && action == 'n' {
			if raw0 == 996 {
				let mut report = String::from("\x1b[?997;");
				report.push(char::from(b'0' + self.color_scheme()));
				report.push('n');
				self.reply(report.into_bytes());
			} else if raw0 == 6 {
				let (row, col) = self.reported_cursor();
				self.reply(format!("\x1b[?{row};{col};1R").into_bytes());
			} else if let Some(reply) = super::dsr::dec_status(raw0, leading[1]) {
				self.reply(reply.into_bytes());
			}
			return;
		}
		// The kitty keyboard protocol's query, `CSI ? u`.
		if private && action == 'u' {
			if params.iter().all(|p| p.first().is_none_or(|&n| n == 0)) {
				let flags = self.keyboard_flags.current();
				self.reply(format!("\x1b[?{flags}u").into_bytes());
			}
			return;
		}

		// XTMARGINS reports as the sequence that would set it.
		if private && action == 'e' {
			let mut reply = String::from("\x1b[>");
			reply.push_str(&self.margin_options.to_string());
			reply.push('e');
			self.reply(reply.into_bytes());
			return;
		}
		// XTSMGRAPHICS.
		if private && action == 'S' {
			self.graphics_attribute(params);
			return;
		}
		if private {
			// DECSED and DECSEL: erase in display or line, sparing what
			// DECSCA protected.
			match action {
				'J' => self.selective_erase_display(params.get(0).map_or(0, |p| p[0])),
				'K' => self.selective_erase_line(params.get(0).map_or(0, |p| p[0])),
				// DECST8C, from the VT510 on.
				'W' if raw0 == 5 && self.conformance >= 5 => {
					for (col, stop) in self.tab_stops.iter_mut().enumerate() {
						*stop = default_tab_stop(col);
					}
				}
				_ => {}
			}
			return;
		}
		if matches!(action, 'h' | 'l') {
			let enabled = action == 'h';
			for mode in params.iter().filter_map(|param| param.first().copied()) {
				self.set_ansi_mode(mode, enabled);
			}
			return;
		}
		match action {
			'g' => match raw0 {
				0 => self.tab_stops[self.cx] = false,
				3 => self.tab_stops.fill(false),
				_ => {}
			},
			'I' | 'Z' => {
				// Forward tabs stop at the right margin from inside it; back
				// tabs pass the left one, as xterm's do.
				let end = self.line_end();
				for _ in 0..p(0, 1).min(self.cols) {
					self.cx = if action == 'I' {
						(self.cx + 1..=end)
							.find(|&col| self.tab_stops[col])
							.unwrap_or(end)
					} else {
						(0..self.cx)
							.rev()
							.find(|&col| self.tab_stops[col])
							.unwrap_or(0)
					};
				}
			}
			'd' => {
				self.cy = (p(0, 1) - 1 + if self.origin_mode { self.scroll_top } else { 0 }).min(
					if self.origin_mode {
						self.scroll_bottom
					} else {
						self.rows - 1
					},
				);
			}
			// CNL, CPL, CUU and CUD stop at the margins from inside the region.
			'E' => {
				self.cy = (self.cy + p(0, 1)).min(self.last_row());
				self.carriage_return();
			}
			'F' => {
				self.cy = self.cy.saturating_sub(p(0, 1)).max(self.first_row());
				self.carriage_return();
			}
			'A' => self.cy = self.cy.saturating_sub(p(0, 1)).max(self.first_row()),
			'B' => self.cy = (self.cy + p(0, 1)).min(self.last_row()),
			// VPB and VPR from ECMA-48 stop at the margins only in origin mode.
			'k' => {
				let top = if self.origin_mode { self.scroll_top } else { 0 };
				self.cy = self.cy.saturating_sub(p(0, 1)).max(top);
			}
			'e' => {
				self.cy = (self.cy + p(0, 1)).min(if self.origin_mode {
					self.scroll_bottom
				} else {
					self.rows - 1
				})
			}
			// CUF and HPR.
			// Both stop at the margins from inside them.
			'C' | 'a' => self.cx = (self.cx + p(0, 1)).min(self.line_end()),
			// CUB, and HPB from ECMA-48.
			'D' | 'j' => self.cx = self.cx.saturating_sub(p(0, 1)).max(self.line_start()),
			'G' | '`' => self.cx = self.column(p(0, 1)),
			'H' | 'f' => {
				let row = p(0, 1) - 1 + if self.origin_mode { self.scroll_top } else { 0 };
				self.cy = row.min(if self.origin_mode {
					self.scroll_bottom
				} else {
					self.rows - 1
				});
				self.cx = self.column(p(1, 1));
			}
			'r' => {
				let top = (p(0, 1) - 1).min(self.rows - 1);
				let bottom = (p(1, self.rows as u16) - 1).min(self.rows - 1);
				if top < bottom {
					self.scroll_top = top;
					self.scroll_bottom = bottom;
					self.memory_locked = false;
					self.cx = self.origin_column();
					self.cy = if self.origin_mode { top } else { 0 };
				}
			}
			'S' => self.scroll_region_up(p(0, 1)),
			'T' | '^' => self.scroll_region_down(p(0, 1)),
			's' if self.lr_margin_mode && self.conformance >= 4 => {
				self.set_lr_margins(p(0, 1), p(1, self.cols as u16))
			}
			's' => self.save_cursor(),
			'u' => self.restore_cursor(),
			'J' if self.iso_guard && raw0 <= 2 => self.guarded_erase_display(raw0),
			'J' => match raw0 {
				0 => {
					let from = self.idx(self.cx, self.cy);
					self.clear_range(from, self.rows * self.cols);
					// Rows erased whole become single-width again.
					let first = self.cy + usize::from(self.cx > 0);
					self.grid.clear_line_sizes(first, self.rows);
				}
				1 => {
					self.clear_range(0, self.idx(self.cx + 1, self.cy));
					let whole = self.cx >= self.row_end(self.cy);
					self.grid.clear_line_sizes(0, self.cy + usize::from(whole));
				}
				2 => {
					self.screen_generation += 1;
					self.clear_range(0, self.rows * self.cols);
					self.clear_kitty_placements(false);
					self.grid.clear_line_sizes(0, self.rows);
				}
				3 => self.clear_scrollback(),
				_ => {}
			},
			'K' if self.iso_guard => self.guarded_erase_line(raw0),
			'K' => self.erase_line(raw0),
			'@' | 'P' if self.has_lr_margins() => self.edit_characters(p(0, 1), action == '@'),
			'@' => {
				self.erase_images(self.cy * self.cols, (self.cy + 1) * self.cols);
				let count = p(0, 1).min(self.cols - self.cx);
				let (x, cols) = (self.cx, self.cols);
				self.erase_multicells_for_shift(x, self.cy, count, true);
				self.grid[self.cy].copy_within(x..cols - count, x + count);
				self.clear_row(self.cy, x, x + count);
			}
			'P' => {
				self.erase_images(self.cy * self.cols, (self.cy + 1) * self.cols);
				let count = p(0, 1).min(self.cols - self.cx);
				let (x, cols) = (self.cx, self.cols);
				self.erase_multicells_for_shift(x, self.cy, count, false);
				self.grid[self.cy].copy_within(x + count..cols, x);
				self.clear_row(self.cy, cols - count, cols);
			}
			'X' if self.iso_guard => self.guarded_erase_chars(p(0, 1).min(self.cols - self.cx)),
			'X' => {
				let count = p(0, 1).min(self.cols - self.cx);
				self.clear_row(self.cy, self.cx, self.cx + count);
			}
			'L' | 'M' if self.has_lr_margins() => self.edit_lines(p(0, 1), action == 'L'),
			'L' | 'M' if self.cy >= self.scroll_top && self.cy <= self.scroll_bottom => {
				self.erase_images(self.cy * self.cols, (self.scroll_bottom + 1) * self.cols);
				let bottom = self.scroll_bottom.max(self.cy).min(self.rows - 1);
				let count = p(0, 1).min(bottom + 1 - self.cy);
				// Blocks that lines moving apart would cut are erased.
				let (y, edge) = if action == 'L' {
					(self.cy, bottom + 1 - count)
				} else {
					(self.cy, self.cy + count)
				};
				self.split_multicells_above(&[y, edge, bottom + 1]);
				let blank = self.blank();
				if action == 'L' {
					self.grid.scroll_down(self.cy, bottom, count, blank);
				} else {
					self
						.grid
						.scroll_up(self.cy, bottom, count, blank, |row, _, _| row.len());
				}
			}
			'm' => self.sgr(params),
			'n' => match raw0 {
				5 => self.reply(b"\x1b[0n".to_vec()),
				6 => {
					let (row, col) = self.reported_cursor();
					self.reply(format!("\x1b[{row};{col}R").into_bytes());
				}
				_ => {}
			},
			// A VT525 with Sixel graphics, horizontal scrolling and ANSI color.
			'c' if params.iter().all(|p| p.first().is_none_or(|&n| n == 0)) => {
				self.reply(PRIMARY_DA.to_vec());
			}
			't' if !private => self.window_op(leading[0], leading[1]),
			// DECREQTPARM: no parity, 8 bits, 38400 baud, clock multiplier 1.
			'x' if raw0 <= 1 => {
				let report = raw0 + 2;
				self.reply(format!("\x1b[{report};1;1;128;128;1;0x").into_bytes());
			}
			'b' => {
				if let Some(c) = self.last_printed {
					for _ in 0..p(0, 1).min(self.cols * self.rows) {
						self.apply_print(c);
					}
				}
			}
			_ => {}
		}
		// Erasing or shifting can split a wide character from its spacer.
		match action {
			'@' | 'P' | 'X' => self.repair_wide_rows(self.cy, self.cy + 1),
			// Rows other than the cursor's are erased completely.
			'J' if raw0 <= 1 => self.repair_wide_rows(self.cy, self.cy + 1),
			_ => {}
		}
	}
}

impl Term {
	/// The state of a DEC private mode for DECRQM, or `None` if unsupported.
	pub(crate) fn private_mode(&self, mode: u16) -> Option<bool> {
		Some(match mode {
			1 => self.application_cursor,
			66 => self.application_keypad,
			6 => self.origin_mode,
			5 => self.reverse_screen,
			7 => self.auto_wrap,
			45 => self.reverse_wrap,
			1045 => self.reverse_wrap_extended,
			25 => self.cursor_visible,
			12 => self.cursor_blink,
			47 | 1047 | 1049 => self.primary_screen.is_some(),
			1046 => self.alternate_screen_allowed,
			80 => self.sixel_scrolling,
			9 | 1000 | 1002 | 1003 => self.mouse_tracking == mode,
			1004 => self.focus_reporting,
			1007 => self.alternate_scroll,
			1005 | 1006 | 1015 | 1016 => self.mouse_encoding.mode() == Some(mode),
			2004 => self.bracketed_paste,
			69 => self.lr_margin_mode,
			42 => self.national_mode,
			2027 => false,
			2031 => self.theme_reports,
			2048 => self.in_band_resize,
			5522 => self.paste_events,
			8452 => self.sixel_cursor_right,
			2 => !self.vt52.on,
			3 => self.wide_columns,
			40 => self.column_switching,
			41 => self.more_fix,
			95 => self.keep_text_on_columns,
			_ => {
				return self
					.stored_modes
					.get(mode)
					.or_else(|| self.keyboard.clone().mode(mode).copied());
			}
		})
	}
}

/// Primary DA: a VT525 (65) with Sixel graphics (4), selective erase (6),
/// soft character sets (7), national replacement characters (9), DEC technical characters (15),
/// the DEC locator (16), horizontal scrolling (21), ANSI color (22) and
/// rectangular editing (28), the extensions implemented in full.
pub(super) const PRIMARY_DA: &[u8] = b"\x1b[?65;4;6;7;9;15;16;21;22;28c";

/// The crate version encoded as `major * 10000 + minor * 100 + patch`.
pub(crate) fn version_number() -> u32 {
	let mut parts = env!("CARGO_PKG_VERSION")
		.split(['.', '-'])
		.map(|part| part.parse::<u32>().unwrap_or(0));
	let mut next = || parts.next().unwrap_or(0);
	next() * 10_000 + next() * 100 + next()
}

impl Term {
	/// DECSTR: resets modes, margins, character sets and attributes without
	/// clearing the screen or moving the cursor.
	/// The cursor's row and column for CPR and DECXCPR, counted from 1: from
	/// the scroll region's top in origin mode, and never past the last column.
	pub(super) fn reported_cursor(&self) -> (usize, usize) {
		let top = if self.origin_mode { self.scroll_top } else { 0 };
		let column = self
			.cx
			.min(self.row_end(self.cy))
			.saturating_sub(self.origin_column());
		(self.cy - top + 1, column + 1)
	}

	/// The column CUP, HVP, CHA and HPA move to, counted from 1: from the
	/// left margin in origin mode, and never past the right one there.
	#[inline(always)]
	fn column(&self, column: usize) -> usize {
		let last = if self.origin_mode {
			self.right_margin
		} else {
			self.cols - 1
		};
		(self.origin_column() + column - 1).min(last)
	}

	/// DECSCL: levels 61 to 65 soft-reset the terminal and set the
	/// conformance level; the second parameter picks 7-bit (1) or 8-bit
	/// (0, 2) controls, and level 61 has only 7-bit ones.
	fn select_conformance(&mut self, params: &(impl ParamList + ?Sized)) {
		let level = params.get(0).map_or(0, |p| p[0]);
		if !(61..=65).contains(&level) {
			return;
		}
		self.soft_reset();
		self.conformance = (level - 60) as u8;
		let controls = params.get(1).map_or(0, |p| p[0]);
		self.eight_bit_controls = level > 61 && controls != 1;
	}

	fn soft_reset(&mut self) {
		// DECSTR and DECSCL return to the main display.
		self.status_line.select_display(0);
		self.cursor_visible = true;
		self.insert_mode = false;
		self.keyboard_locked = false;
		self.origin_mode = false;
		self.auto_wrap = true;
		self.application_cursor = false;
		self.application_keypad = false;
		self.scroll_top = 0;
		self.scroll_bottom = self.rows - 1;
		self.lr_margin_mode = false;
		self.reset_lr_margins();
		self.charsets = Charsets::default();
		self.national_mode = false;
		self.protected = false;
		self.iso_guard = false;
		self.reset_style();
		self.update_active_extra();
		self.saved_cursor = None;
		self.wrap_pending = false;
	}
}
