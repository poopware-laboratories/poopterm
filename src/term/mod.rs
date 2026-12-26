//! Terminal grid, scrollback, cursor and screen state.
#[cfg(test)]
mod alternate_screen_tests;
#[cfg(test)]
mod alternate_scroll_tests;
#[cfg(test)]
mod bright_tests;
pub(crate) mod c1;
#[cfg(test)]
mod cell_tests;
mod charset;
#[cfg(test)]
#[path = "charset_sequence_tests.rs"]
mod charset_sequence_tests;
#[cfg(test)]
mod checksum_tests;
pub(crate) mod checksums;
#[cfg(test)]
mod clear_row_tests;
#[cfg(test)]
mod click_events_tests;
pub(crate) mod clipboard;
#[cfg(test)]
mod clipboard_tests;
mod color_scheme;
#[cfg(test)]
mod color_scheme_tests;
#[cfg(test)]
mod color_tests;
mod colors;
#[cfg(test)]
mod column_mode_tests;
#[cfg(test)]
mod eight_bit_controls_tests;
#[cfg(test)]
mod frame_line_size_tests;
#[cfg(test)]
mod fuzz_tests;
pub(crate) mod line_size;
#[cfg(test)]
mod screen_generation_tests;
pub(crate) mod soft_font;
#[cfg(test)]
mod soft_font_tests;
pub(crate) mod status_line;
#[cfg(test)]
mod status_line_edit_tests;
#[cfg(test)]
mod status_line_mode_tests;
#[cfg(test)]
mod status_line_tests;
pub(crate) mod vt52;
#[cfg(test)]
mod vt52_tests;
pub(crate) use colors::STACK_DEPTH;
#[cfg(test)]
mod allowed_ops_tests;
#[cfg(test)]
mod alternate_allowed_tests;
#[cfg(test)]
mod conemu_tests;
#[cfg(test)]
mod conformance_tests;
#[cfg(test)]
mod context_tests;
pub(crate) mod contexts;
#[cfg(test)]
mod cursor_information_tests;
#[cfg(test)]
mod cwd_host_tests;
pub(crate) mod dcs;
#[cfg(test)]
mod dcs_tests;
#[cfg(test)]
mod device_attributes_tests;
#[cfg(test)]
mod double_size_tests;
#[cfg(test)]
mod dsr_tests;
#[cfg(all(test, unix))]
mod esctest_tests;
mod extras;
mod fill;
#[cfg(test)]
mod fill_tests;
mod frame;
#[cfg(test)]
mod graphics_attribute_tests;
mod grid;
#[cfg(test)]
mod grid_extent_tests;
#[cfg(test)]
mod grid_wrap_tests;
#[cfg(test)]
mod guarded_area_tests;
#[cfg(test)]
mod history_tests;
mod images;
mod in_band;
pub(crate) mod iterm;
#[cfg(test)]
mod iterm_image_tests;
mod iterm_images;
#[cfg(test)]
mod iterm_index_color_tests;
#[cfg(test)]
mod iterm_tests;
#[cfg(test)]
mod key_options_tests;
pub(crate) mod keyboard_flags;
#[cfg(test)]
mod keyboard_flags_tests;
#[cfg(test)]
mod keyboard_mode_tests;
mod kitty;
mod kitty_animation;
#[cfg(test)]
mod kitty_animation_tests;
#[cfg(test)]
mod kitty_bounds_tests;
mod kitty_feature;
#[cfg(test)]
mod kitty_feature_tests;
#[cfg(test)]
mod kitty_media_tests;
#[cfg(test)]
mod kitty_placeholder_tests;
#[cfg(test)]
mod kitty_tests;
pub(crate) mod locator;
#[cfg(test)]
mod locator_tests;
#[cfg(test)]
mod margin_edit_tests;
#[cfg(test)]
mod margin_options_tests;
mod margins;
#[cfg(test)]
mod memory_lock_tests;
#[cfg(test)]
mod mode_additions_tests;
#[cfg(test)]
mod mode_report_tests;
#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod more_fix_tests;
#[cfg(test)]
mod mouse_mode_tests;
#[cfg(test)]
mod movement_tests;
pub(crate) mod multicell;
#[cfg(test)]
mod multicell_tests;
mod multiple_cursors;
#[cfg(test)]
mod multiple_cursors_tests;
#[cfg(test)]
mod notification_tests;
pub(crate) mod notifications;
mod paste_event;
#[cfg(test)]
mod paste_event_tests;
pub(crate) mod pointer;
#[cfg(test)]
mod pointer_shift_tests;
#[cfg(test)]
mod pointer_tests;
#[cfg(test)]
mod presentation_state_tests;
#[cfg(test)]
mod prompt_tests;
#[cfg(all(test, unix))]
mod pty_harness_tests;
mod recolor;
#[cfg(test)]
mod recolor_tests;
#[cfg(test)]
mod rectangle_attribute_tests;
#[cfg(test)]
mod rectangle_tests;
mod reflow;
#[cfg(test)]
mod reflow_property_tests;
#[cfg(test)]
mod reflow_resize_tests;
#[cfg(test)]
mod reflow_tests;
#[cfg(test)]
mod report_rendition_tests;
#[cfg(test)]
mod report_tests;
mod resize;
#[cfg(test)]
mod resize_tests;
#[cfg(test)]
mod reverse_screen_tests;
#[cfg(test)]
mod reverse_wrap_tests;
mod screen;
mod scrollback;
#[cfg(test)]
mod scrollback_tests;
#[cfg(test)]
mod selective_erase_tests;
#[cfg(test)]
mod sgr_stack_tests;
mod shared;
mod shell;
#[cfg(test)]
mod sixel_cursor_tests;
#[cfg(test)]
mod soft_wrap_tests;
pub(crate) mod status;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod style_tests;
mod sync;
pub(crate) mod tab_style;
#[cfg(test)]
mod tab_style_tests;
#[cfg(test)]
mod test_paths;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod title_modes_tests;
mod udk;
#[cfg(test)]
mod udk_tests;
#[cfg(test)]
mod underline_color_tests;
#[cfg(test)]
mod vertical_margin_tests;
#[cfg(test)]
mod width_tests;
#[cfg(test)]
mod window_ops_tests;
#[cfg(test)]
mod xterm_modes_tests;
#[cfg(test)]
mod xterm_reports_tests;

use crate::theme::Theme;
pub(crate) use charset::{Charset, Charsets};
pub(crate) use colors::{Colors, Dynamic, Setting};
pub(crate) use extras::{Extras, NONE as NO_EXTRA, style};
pub(crate) use frame::Frame;
pub(crate) use grid::Grid;
pub(crate) use line_size::LineSize;
pub(crate) use screen::default_tab_stop;
pub(crate) use shared::{SharedTerm, TermGuard};

use std::{path::PathBuf, sync::Arc, time::Instant};

/// Bit flags stored in [`Cell::attrs`] and [`Term::attrs`].
pub(crate) mod attr {
	pub const DIM: u8 = 1;
	pub const ITALIC: u8 = 2;
	pub const UNDERLINE: u8 = 4;
	pub const CONCEAL: u8 = 8;
	pub const STRIKE: u8 = 16;
	pub const BLINK: u8 = 32;
	pub const OVERLINE: u8 = 64;
	pub const DOUBLE_UNDERLINE: u8 = 128;
}

/// Cursor shape set by DECSCUSR (`CSI Ps SP q`); blinking variants draw steady.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CursorShape {
	#[default]
	Block,
	Underline,
	Bar,
}

/// One grid cell (16 bytes). `width` is 1 for normal, 2 for the left half
/// of a wide character and 0 for its right-half spacer. Combining marks and
/// hyperlinks live in [`Term::extras`], referenced by `extra`.
///
/// Aligned to 16 bytes so cells move and compare as single vector words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(16))]
pub(crate) struct Cell {
	pub(crate) ch: char,
	pub(crate) fg: u32,
	pub(crate) bg: u32,
	pub(crate) attrs: u8,
	pub(crate) width: u8,
	pub(crate) extra: u16,
}

// `bits` compiles to one 16-byte load, and whole-cell stores to one
// 16-byte store, because of this layout.
const _: () = assert!(size_of::<Cell>() == 16 && align_of::<Cell>() == 16);

impl Cell {
	/// The cell as one 128-bit word; equal exactly when the cells are.
	#[inline(always)]
	pub(crate) fn bits(self) -> u128 {
		// The fields at their places in memory, low bytes first: one 128-bit
		// load once compiled, as the layout leaves no padding.
		u128::from(self.ch)
			| u128::from(self.fg) << 32
			| u128::from(self.bg) << 64
			| u128::from(self.attrs) << 96
			| u128::from(self.width) << 104
			| u128::from(self.extra) << 112
	}

	/// Writes `template` holding `ch` to `slot`: one 16-byte store of the
	/// whole cell, then the character. `Cell { ch, ..template }` compiles to
	/// a store per field, which costs text floods up to 10%.
	#[inline(always)]
	pub(crate) fn put(slot: &mut Cell, template: Cell, ch: char) {
		*slot = template;
		slot.ch = ch;
	}

	/// Sets every cell of `cells` to `cell` with whole-cell vector stores;
	/// `slice::fill` writes cells field by field.
	#[inline(always)]
	pub(crate) fn fill(cells: &mut [Cell], cell: Cell) {
		if cells.len() >= 4
			&& let Some(v3) = crate::cpu::V3::detect()
		{
			return crate::cpu::run!(v3, fill::pairs(cells, cell));
		}
		cells.fill(cell);
	}
}

impl Default for Cell {
	fn default() -> Self {
		Self {
			attrs: 0,
			ch: ' ',
			fg: 0,
			bg: 0,
			width: 1,
			extra: extras::NONE,
		}
	}
}

#[derive(Clone, Copy)]
pub(crate) struct SavedCursor {
	x: usize,
	y: usize,
	fg: u32,
	fg_id: u32,
	bg: u32,
	attrs: u8,
	bold: bool,
	reverse: bool,
	underline_color: Option<u32>,
	underline_id: u32,
	origin: bool,
	protected: bool,
	iso_guard: bool,
	wrap: bool,
	charsets: Charsets,
}

#[derive(Clone)]
pub(crate) struct Term {
	pub(crate) images: Vec<crate::graphics::Placement>,
	pub(crate) primary_images: Vec<crate::graphics::Placement>,
	pub(crate) sixel_transfer: Option<crate::sixel::Transfer>,
	/// A DECRQSS or XTGETTCAP request being received.
	pub(crate) dcs_request: Option<dcs::Request>,
	pub(crate) sixel_scrolling: bool,
	/// Receives kitty graphics APC strings; always the live terminal's.
	pub(crate) kitty_receiver: crate::graphics::kitty::Receiver,
	/// Transmitted kitty images, shared by both screens.
	pub(crate) kitty_images: crate::graphics::kitty::Store,
	pub(crate) cell_width: usize,
	pub(crate) cell_height: usize,
	/// Physical pixels per logical point of the window showing the terminal.
	pub(crate) scale: f32,
	/// The user asked for reduced motion: animations hold their frame.
	pub(crate) reduce_motion: bool,
	/// What frames show during synchronized output.
	pub(crate) synchronized: Option<Box<Frame>>,
	/// The last block's frame, kept so the next one reuses its buffers.
	pub(crate) spare_frame: Option<Box<Frame>>,
	pub(crate) sync_deadline: Option<Instant>,
	pub(crate) shell: crate::shell_integration::ShellIntegration,
	pub(crate) history_base: usize,
	pub(crate) cols: usize,
	pub(crate) rows: usize,
	/// The visible screen.
	pub(crate) grid: Grid,
	pub(crate) scrollback: scrollback::Scrollback,
	pub(crate) scrollback_limit: usize,
	pub(crate) scroll_offset: usize,
	pub(crate) primary_screen: Option<(Grid, usize, usize, u32, u32)>,
	pub(crate) primary_modes: Option<(usize, usize, bool, bool)>,
	pub(crate) cursor_visible: bool,
	pub(crate) default_fg: u32,
	pub(crate) default_bg: u32,
	/// The theme's default colors, which OSC 110 and 111 restore.
	pub(crate) theme_fg: u32,
	pub(crate) theme_bg: u32,
	/// The theme's cursor and selection colors, under OSC 12, 17 and 19.
	pub(crate) theme_cursor: Option<u32>,
	pub(crate) theme_selection: Option<(u32, u32)>,
	pub(crate) palette: [u32; 8],
	/// Colors 8 to 15, readable on the theme's background.
	pub(crate) bright: [u32; 8],
	pub(crate) color_overrides: [Option<u32>; 256],
	pub(crate) colors: Colors,
	pub(crate) color_stack: Vec<colors::Saved>,
	/// Renditions XTPUSHSGR saved, newest last.
	pub(crate) sgr_stack: Vec<crate::parser::sgr_stack::SavedSgr>,
	pub(crate) cx: usize,
	pub(crate) cy: usize,
	pub(crate) fg: u32,
	/// The foreground as the client set it: an RGB value, a 256-color index,
	/// or 0 for the default. Kitty Unicode placeholders take their image id
	/// from it.
	pub(crate) fg_id: u32,
	/// The foreground SGR chose, before special colors (OSC 5/6) replace it.
	pub(crate) sgr_fg: u32,
	pub(crate) bg: u32,
	pub(crate) scroll_top: usize,
	pub(crate) scroll_bottom: usize,
	/// The left and right margins (inclusive): the screen's edges unless
	/// DECSLRM moved them.
	pub(crate) left_margin: usize,
	pub(crate) right_margin: usize,
	/// DECLRMM (`?69`): `CSI Pl ; Pr s` sets the left and right margins
	/// instead of saving the cursor.
	pub(crate) lr_margin_mode: bool,
	/// XTMARGINS (`CSI > Ps e`): CR goes to the left margin (1), to column
	/// one past the right margin (2), and left/right checks ignore the top
	/// and bottom margins (4).
	pub(crate) margin_options: u8,
	/// `?2048`: report each size in band, as `CSI 48 ; rows ; cols ; h ; w t`.
	pub(crate) in_band_resize: bool,
	/// `?1046`: whether switching to the alternate screen is allowed.
	pub(crate) alternate_screen_allowed: bool,
	/// `?2031`: report dark/light theme changes.
	pub(crate) theme_reports: bool,
	/// DECUDK strings by key number (11–34); the shifted function keys.
	pub(crate) user_keys: [Option<std::sync::Arc<[u8]>>; 35],
	/// `?8452`: after a scrolling Sixel image the cursor stays right of it.
	pub(crate) sixel_cursor_right: bool,
	/// `?5522`: a paste sends the program the clipboard MIME types with a
	/// one-time password and no bracketed paste.
	pub(crate) paste_events: bool,
	/// The paste a program may read with its password.
	pub(crate) paste_grant: Option<clipboard::PasteGrant>,
	/// Kitty multiple cursors: extra cursors to draw, at cells or rectangles.
	pub(crate) extra_cursors: Vec<multiple_cursors::ExtraCursor>,
	/// DEC private modes kept only for DECRQM and XTSAVE.
	pub(crate) stored_modes: crate::parser::modes::StoredModes,
	/// The top margin came from an HP memory lock (`ESC l`).
	pub(crate) memory_locked: bool,
	pub(crate) saved_cursor: Option<SavedCursor>,
	/// The DECSC slot of the screen not shown: each screen has its own.
	pub(crate) other_saved_cursor: Option<SavedCursor>,
	/// The alternate screen 47 left, shown again by the next 47 or 1047.
	pub(crate) kept_alternate: Option<Grid>,
	/// Whether DECRQCRA is answered (`screen_checksums` in the config).
	pub(crate) screen_checksums: checksums::ScreenChecksums,
	pub(crate) bracketed_paste: bool,
	pub(crate) mouse_tracking: u16,
	pub(crate) mouse_encoding: crate::input::mouse::MouseEncoding,
	/// `?1007`: the wheel sends cursor keys on the alternate screen when
	/// the program does not track the mouse. On by default.
	pub(crate) alternate_scroll: bool,
	pub(crate) application_cursor: bool,
	/// DECKPAM / DECNKM: the numeric keypad sends application sequences.
	pub(crate) application_keypad: bool,
	pub(crate) origin_mode: bool,
	pub(crate) auto_wrap: bool,
	/// DECSET 45: backspace in the first column goes to the line above.
	pub(crate) reverse_wrap: bool,
	/// DECSET 1045: reverse wraparound also goes from the top line to the
	/// bottom one, as xterm's original mode 45 did.
	pub(crate) reverse_wrap_extended: bool,
	/// DECSCNM: frames show every cell with its colors swapped.
	pub(crate) reverse_screen: bool,
	pub(crate) insert_mode: bool,
	/// KAM (`CSI 2 h`): keyboard input is discarded.
	pub(crate) keyboard_locked: bool,
	/// SRM reset (`CSI 12 l`): typed input is also shown locally.
	pub(crate) local_echo: bool,
	/// LNM (`CSI 20 h`): line feeds return the carriage; Enter sends CR LF.
	pub(crate) newline_mode: bool,
	/// Private modes saved by XTSAVE, one value per mode.
	pub(crate) saved_modes: Vec<(u16, bool)>,
	/// The kitty keyboard protocol's flags on this screen, and on the other.
	pub(crate) keyboard_flags: keyboard_flags::KeyboardFlags,
	pub(crate) other_keyboard_flags: keyboard_flags::KeyboardFlags,
	/// XTMODKEYS and XTFMTKEYS settings.
	pub(crate) key_options: crate::input::modify::KeyOptions,
	pub(crate) keyboard: crate::input::keyboard_modes::KeyboardModes,
	pub(crate) cursor_shape: CursorShape,
	/// `?12`, and the odd DECSCUSR styles: the cursor should blink.
	pub(crate) cursor_blink: bool,
	/// `?1004`: report window focus changes as `CSI I` / `CSI O`.
	pub(crate) focus_reporting: bool,
	/// The last printed graphic character, repeated by REP (`CSI Ps b`).
	pub(crate) last_printed: Option<char>,
	pub(crate) active_hyperlink: u16,
	/// SGR 58: the color underlines are drawn in, instead of the text's.
	pub(crate) underline_color: Option<u32>,
	/// That color as the client set it, like [`Term::fg_id`]: placeholders
	/// take their placement id from it.
	pub(crate) underline_id: u32,
	/// DECSCA: characters printed now are protected from selective erase.
	pub(crate) protected: bool,
	/// SPA set the protection last, so ED, EL and ECH spare protected
	/// characters too (ISO guarded areas); DECSCA turns it off.
	pub(crate) iso_guard: bool,
	/// DECSACE: DECCARA and DECRARA read their rectangle as a rectangle
	/// rather than as a stream of characters.
	pub(crate) rectangular_extent: bool,
	/// The DECSACE value last set (0, 1 or 2), as DECRQSS reports it.
	pub(crate) attribute_extent: u8,
	/// `extra` id applied to printed cells: the active hyperlink, underline
	/// color, protection and style.
	pub(crate) active_extra: u16,
	/// The [`extras::style`] bits `active_extra` holds.
	pub(crate) active_style: u8,
	/// Combining marks and hyperlinks referenced by [`Cell::extra`], shared
	/// copy-on-write between clones.
	pub(crate) extras: Arc<extras::Extras>,
	/// OSC 8 targets by index; index 0 is no link.
	pub(crate) hyperlinks: Vec<String>,
	/// The index of each target in `hyperlinks`, so a repeated target reuses
	/// its slot instead of filling the bounded table.
	pub(crate) hyperlink_ids: std::collections::HashMap<String, u16>,
	pub(crate) wrap_pending: bool,
	/// Whether blocks of scaled text (OSC 66) may be on screen; printing
	/// and erasing take the slower paths that respect them.
	pub(crate) has_multicells: bool,
	/// Some row was made double-size since the last reset.
	pub(crate) has_double_lines: bool,
	pub(crate) charsets: Charsets,
	/// DECNRCM (`CSI ? 42 h`): national replacement sets show their
	/// characters.
	pub(crate) national_mode: bool,
	/// S8C1T: replies start with C1 controls (see [`c1`]).
	pub(crate) eight_bit_controls: bool,
	/// VT52 mode (DECANM reset) and its pending cursor address.
	pub(crate) vt52: vt52::Vt52,
	/// The DECDLD soft character set, shared with frames.
	pub(crate) soft_font: Option<std::sync::Arc<soft_font::SoftFont>>,
	/// A DECDLD string being received.
	pub(crate) soft_load: Option<soft_font::Loader>,
	/// The DEC host-writable status line (DECSSDT, DECSASD).
	pub(crate) status_line: status_line::StatusLine,
	/// DECCOLM (`?3`): 132-column mode was selected. The window keeps its
	/// size; only DEC's effects on the screen apply.
	pub(crate) wide_columns: bool,
	/// DECSCL's conformance level, 1 (VT100) to 5 (VT500): lower levels
	/// leave out what later terminals added.
	pub(crate) conformance: u8,
	/// XTSMPOINTER: when typing hides the pointer, 0 (never) to 3.
	pub(crate) pointer_mode: u8,
	/// XTSHIFTESCAPE 0: Shift overrides mouse tracking, so it selects.
	pub(crate) shift_selects: bool,
	/// The DEC locator's settings and the pointer it last saw.
	pub(crate) locator: locator::Locator,
	/// `?40`: DECCOLM may switch columns at all.
	pub(crate) column_switching: bool,
	/// `?41`: xterm's more(1) fix; a TAB after a full line wraps first.
	pub(crate) more_fix: bool,
	/// DECNCSM (`?95`): DECCOLM leaves the screen's text alone.
	pub(crate) keep_text_on_columns: bool,
	pub(crate) tab_stops: Vec<bool>,
	pub(crate) attrs: u8,
	pub(crate) bold: bool,
	pub(crate) reverse: bool,
	pub(crate) responses: Vec<Vec<u8>>,
	/// Clipboard writes for the UI thread to perform.
	pub(crate) clipboard_writes: Vec<clipboard::ClipboardWrite>,
	pub(crate) clipboard_upload: Option<clipboard::Upload>,
	/// Desktop notifications: requests for the UI thread and live state.
	pub(crate) notifications: notifications::Notifications,
	/// What programs report they are doing (OSC 7501, OSC 9;4).
	pub(crate) status: status::Status,
	/// iTerm2's OSC 1337 state.
	pub(crate) iterm: iterm::Iterm,
	/// Focus and attention requests for the UI thread.
	pub(crate) window_requests: Vec<iterm::WindowRequest>,
	/// OSC 3008 contexts, kept across resets.
	pub(crate) contexts: contexts::Contexts,
	/// OSC 22 pointer shapes of the main and alternate screens.
	pub(crate) pointer_shapes: pointer::PointerShapes,
	pub(crate) title: String,
	pub(crate) title_generation: u64,
	/// Moves each time the screen's text is replaced as a whole: alternate
	/// screen switches, full resets, erasing the display or the history.
	/// Kept across resets, so it never comes back to a value seen before.
	pub(crate) screen_generation: u64,
	/// xterm's icon name (OSC 0 and 1).
	pub(crate) icon_name: String,
	/// Titles and icon names saved by XTWINOPS 22, newest last.
	pub(crate) title_stack: Vec<String>,
	pub(crate) icon_stack: Vec<String>,
	/// XTSMTITLE features 0 to 3 as bits: hex and UTF-8 titles and queries.
	pub(crate) title_modes: u8,
	/// ConEmu's tab name (OSC 9;3), shown instead of the title.
	pub(crate) tab_title: Option<String>,
	/// iTerm2's tab color and session status.
	pub(crate) tab_style: tab_style::TabStyle,
	pub(crate) cwd: PathBuf,
	pub(crate) cwd_generation: u64,
	pub(crate) bell: bool,
}

impl Term {
	pub(crate) fn save_cursor(&mut self) {
		self.saved_cursor = Some(SavedCursor {
			x: self.cx,
			y: self.cy,
			fg: self.fg,
			fg_id: self.fg_id,
			bg: self.bg,
			attrs: self.attrs,
			bold: self.bold,
			reverse: self.reverse,
			underline_color: self.underline_color,
			underline_id: self.underline_id,
			origin: self.origin_mode,
			protected: self.protected,
			iso_guard: self.iso_guard,
			wrap: self.wrap_pending,
			charsets: self.charsets,
		});
	}

	pub(crate) fn restore_cursor(&mut self) {
		if let Some(saved) = self.saved_cursor {
			self.cx = saved.x.min(self.cols - 1);
			self.cy = saved.y.min(self.rows - 1);
			self.fg = saved.fg;
			self.fg_id = saved.fg_id;
			self.bg = saved.bg;
			self.attrs = saved.attrs;
			self.bold = saved.bold;
			self.reverse = saved.reverse;
			self.protected = saved.protected;
			self.iso_guard = saved.iso_guard;
			self.underline_color = saved.underline_color;
			self.underline_id = saved.underline_id;
			self.update_active_extra();
			self.origin_mode = saved.origin;
			self.wrap_pending = saved.wrap && self.cx == self.cols - 1;
			self.charsets = saved.charsets;
		} else {
			self.cx = 0;
			self.cy = 0;
			self.wrap_pending = false;
		}
		self.keep_cursor_in_origin();
	}

	/// Origin mode keeps the cursor inside the margins. They may have moved
	/// since the position now restored was saved.
	pub(crate) fn keep_cursor_in_origin(&mut self) {
		if !self.origin_mode {
			return;
		}
		let cx = self.cx.clamp(self.left_margin, self.right_margin);
		let cy = self.cy.clamp(self.scroll_top, self.scroll_bottom);
		self.wrap_pending &= (cx, cy) == (self.cx, self.cy);
		(self.cx, self.cy) = (cx, cy);
	}

	#[inline(always)]
	pub(crate) fn row_cells(&self, row: usize) -> Option<&[Cell]> {
		if row < self.scrollback.len() {
			self.scrollback.get(row)
		} else {
			let row = row - self.scrollback.len();
			(row < self.rows).then(|| self.grid[row].as_slice())
		}
	}

	#[inline(always)]
	/// The cell trimmed from the end of scrollback rows: a blank in the
	/// default colors.
	pub(crate) fn padding(&self) -> Cell {
		Cell {
			fg: self.default_fg,
			bg: self.default_bg,
			..Cell::default()
		}
	}

	pub(crate) fn blank(&self) -> Cell {
		Cell {
			attrs: self.attrs,
			ch: ' ',
			fg: self.fg,
			bg: self.bg,
			width: 1,
			extra: extras::NONE,
		}
	}

	pub(crate) fn new(cols: usize, rows: usize, theme: Theme, cwd: PathBuf) -> Self {
		let cols = cols.max(1);
		let rows = rows.max(1);
		Self {
			images: Vec::new(),
			primary_images: Vec::new(),
			sixel_transfer: None,
			dcs_request: None,
			sixel_scrolling: true,
			kitty_receiver: Default::default(),
			kitty_images: Default::default(),
			cell_width: 10,
			cell_height: 20,
			scale: 1.0,
			reduce_motion: false,
			synchronized: None,
			spare_frame: None,
			sync_deadline: None,
			shell: Default::default(),
			history_base: 0,
			cols,
			rows,
			grid: Grid::new(
				cols,
				rows,
				Cell {
					fg: theme.fg,
					bg: theme.bg,
					..Cell::default()
				},
			),
			scrollback: scrollback::Scrollback::default(),
			scrollback_limit: 5000,
			scroll_offset: 0,
			primary_screen: None,
			primary_modes: None,
			cursor_visible: true,
			cx: 0,
			cy: 0,
			default_fg: theme.fg,
			default_bg: theme.bg,
			theme_fg: theme.fg,
			theme_bg: theme.bg,
			theme_cursor: theme.cursor,
			theme_selection: theme.selection,
			palette: theme.palette,
			bright: theme.bright_colors(),
			color_overrides: [None; 256],
			colors: Colors::default(),
			color_stack: Vec::new(),
			sgr_stack: Vec::new(),
			fg: theme.fg,
			fg_id: 0,
			sgr_fg: theme.fg,
			bg: theme.bg,
			scroll_top: 0,
			scroll_bottom: rows.saturating_sub(1),
			left_margin: 0,
			right_margin: cols.saturating_sub(1),
			lr_margin_mode: false,
			margin_options: 0,
			in_band_resize: false,
			alternate_screen_allowed: true,
			theme_reports: false,
			user_keys: std::array::from_fn(|_| None),
			sixel_cursor_right: false,
			paste_events: false,
			paste_grant: None,
			extra_cursors: Vec::new(),
			stored_modes: Default::default(),
			memory_locked: false,
			saved_cursor: None,
			other_saved_cursor: None,
			kept_alternate: None,
			screen_checksums: checksums::ScreenChecksums::DEFAULT,
			bracketed_paste: false,
			mouse_tracking: 0,
			mouse_encoding: Default::default(),
			alternate_scroll: true,
			application_cursor: false,
			application_keypad: false,
			origin_mode: false,
			auto_wrap: true,
			reverse_wrap: true,
			reverse_wrap_extended: false,
			reverse_screen: false,
			insert_mode: false,
			keyboard_locked: false,
			local_echo: false,
			newline_mode: false,
			saved_modes: Vec::new(),
			keyboard_flags: Default::default(),
			other_keyboard_flags: Default::default(),
			key_options: Default::default(),
			keyboard: Default::default(),
			cursor_shape: CursorShape::Block,
			cursor_blink: false,
			focus_reporting: false,
			last_printed: None,
			active_hyperlink: 0,
			underline_color: None,
			underline_id: 0,
			protected: false,
			iso_guard: false,
			rectangular_extent: false,
			attribute_extent: 0,
			active_extra: extras::NONE,
			active_style: 0,
			extras: Arc::default(),
			hyperlinks: vec![String::new()],
			hyperlink_ids: std::collections::HashMap::new(),
			wrap_pending: false,
			has_multicells: false,
			has_double_lines: false,
			charsets: Charsets::default(),
			national_mode: false,
			eight_bit_controls: false,
			vt52: vt52::Vt52::default(),
			soft_font: None,
			soft_load: None,
			status_line: status_line::StatusLine::default(),
			wide_columns: false,
			column_switching: false,
			locator: locator::Locator::default(),
			more_fix: false,
			conformance: 5,
			pointer_mode: 1,
			shift_selects: true,
			keep_text_on_columns: false,
			tab_stops: (0..cols).map(default_tab_stop).collect(),
			attrs: 0,
			bold: false,
			reverse: false,
			responses: Vec::new(),
			clipboard_writes: Vec::new(),
			clipboard_upload: None,
			notifications: notifications::Notifications::default(),
			status: status::Status::default(),
			contexts: contexts::Contexts::default(),
			iterm: iterm::Iterm::default(),
			window_requests: Vec::new(),
			pointer_shapes: pointer::PointerShapes::default(),
			title: "Shell".into(),
			title_generation: 0,
			screen_generation: 0,
			icon_name: String::new(),
			title_stack: Vec::new(),
			icon_stack: Vec::new(),
			title_modes: crate::parser::title_modes::DEFAULT_TITLE_MODES,
			tab_title: None,
			tab_style: tab_style::TabStyle::default(),
			cwd,
			cwd_generation: 0,
			bell: false,
		}
	}

	/// Shows typed input as if the program had echoed it (SRM reset).
	pub(crate) fn echo_input(&mut self, bytes: &[u8]) {
		crate::parser::Parser::new().advance(self, bytes);
	}

	#[inline(always)]
	pub(crate) fn idx(&self, x: usize, y: usize) -> usize {
		y * self.cols + x
	}

	/// Combining marks attached to `cell`.
	pub(crate) fn marks(&self, cell: &Cell) -> &[char] {
		self.extras.marks(cell.extra)
	}

	/// The OSC 8 target of `cell`, if any.
	pub(crate) fn hyperlink_uri(&self, cell: &Cell) -> Option<&str> {
		let link = self.extras.hyperlink(cell.extra);
		(link != 0).then(|| self.hyperlinks.get(link as usize).map(String::as_str))?
	}
}
