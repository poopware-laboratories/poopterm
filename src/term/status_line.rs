//! The DEC host-writable status line (VT320 and up): one row of text a
//! program writes, kept apart from the main display. DECSSDT picks its
//! type and DECSASD sends output to it; Poopterm shows the text in its own
//! status bar.

/// One column of the line.
#[derive(Clone, Debug, Default, PartialEq)]
enum Slot {
	#[default]
	Blank,
	/// A character and the marks joined to it.
	Text(String),
	/// The right half of the wide character to its left.
	Wide,
}

/// DECSSDT's type and DECSASD's choice, with the line's text.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StatusLine {
	kind: u8,
	active: bool,
	/// One slot a column while the type is host-writable, else empty.
	slots: Vec<Slot>,
	/// The column written next.
	cx: usize,
	/// The column of the last character printed, which marks join.
	previous: Option<usize>,
}

impl StatusLine {
	/// DECSSDT: 0 none, 1 indicator, 2 host-writable.
	pub(crate) fn kind(&self) -> u8 {
		self.kind
	}

	/// Whether output goes to the status line.
	#[inline(always)]
	pub(crate) fn active(&self) -> bool {
		self.active
	}

	/// DECSSDT. Another type starts over: output returns to the main
	/// display and a new host-writable line is empty.
	pub(crate) fn select_type(&mut self, kind: u16, cols: usize) {
		let Ok(kind @ 0..=2) = u8::try_from(kind) else {
			return;
		};
		if kind == self.kind {
			return;
		}
		self.kind = kind;
		self.active = false;
		self.cx = 0;
		self.previous = None;
		self.slots = if kind == 2 {
			vec![Slot::Blank; cols]
		} else {
			Vec::new()
		};
	}

	/// DECSASD: 0 the main display, 1 the status line, which only a
	/// host-writable line can be.
	pub(crate) fn select_display(&mut self, display: u16) {
		match display {
			0 => self.active = false,
			1 => self.active = self.kind == 2,
			_ => {}
		}
	}

	/// Back to the main display, as DECSTR and DECSCL do.
	pub(crate) fn leave(&mut self) {
		self.active = false;
	}

	/// The text, without trailing blanks.
	pub(crate) fn text(&self) -> String {
		let mut text = String::new();
		for slot in &self.slots {
			match slot {
				Slot::Blank => text.push(' '),
				Slot::Text(ch) => text.push_str(ch),
				Slot::Wide => {}
			}
		}
		text.truncate(text.trim_end_matches(' ').len());
		text
	}

	/// Keeps the first `cols` columns, dropping a wide character cut in half.
	pub(crate) fn resize(&mut self, cols: usize) {
		if self.slots.is_empty() {
			return;
		}
		self.slots.resize(cols, Slot::Blank);
		self.drop_cut_wide();
		self.cx = self.cx.min(cols - 1);
		self.previous = None;
	}

	/// Blanks the last column if it holds a wide character's left half.
	fn drop_cut_wide(&mut self) {
		let Some(slot) = self.slots.last_mut() else {
			return;
		};
		if let Slot::Text(text) = slot
			&& text
				.chars()
				.next()
				.is_some_and(|ch| crate::width::width(ch) == 2)
		{
			*slot = Slot::Blank;
		}
	}

	/// Writes `ch`, `width` columns wide, at the cursor, inserting room
	/// first when `insert` is set. Text stops at the last column, and a
	/// mark without a width joins the character printed before it.
	pub(crate) fn print(&mut self, ch: char, width: usize, insert: bool) {
		if width == 0 {
			// As many marks as a grid cell keeps.
			if let Some(Slot::Text(text)) = self.previous.and_then(|x| self.slots.get_mut(x))
				&& text.chars().count() <= super::extras::MAX_MARKS
			{
				text.push(ch);
			}
			return;
		}
		let cols = self.slots.len();
		if self.cx + width > cols {
			return;
		}
		if insert {
			self.insert(width);
		}
		self.clear(self.cx, self.cx + width);
		self.slots[self.cx] = Slot::Text(ch.into());
		if width == 2 {
			self.slots[self.cx + 1] = Slot::Wide;
		}
		self.previous = Some(self.cx);
		self.cx = (self.cx + width).min(cols - 1);
	}

	/// Blanks columns `start..end`, and the halves of wide characters
	/// they cut.
	fn clear(&mut self, start: usize, end: usize) {
		let end = end.min(self.slots.len());
		if start >= end {
			return;
		}
		if self.slots[start] == Slot::Wide {
			self.slots[start - 1] = Slot::Blank;
		}
		if self.slots.get(end) == Some(&Slot::Wide) {
			self.slots[end] = Slot::Blank;
		}
		self.slots[start..end].fill(Slot::Blank);
		self.previous = None;
	}

	pub(crate) fn carriage_return(&mut self) {
		self.set_column(0);
	}

	/// Moves to column `x` (from 0), within the line.
	pub(crate) fn set_column(&mut self, x: usize) {
		self.cx = x.min(self.slots.len().saturating_sub(1));
		self.previous = None;
	}

	/// Moves `count` columns right, or left when `count` is negative.
	pub(crate) fn move_by(&mut self, count: isize) {
		self.set_column(self.cx.saturating_add_signed(count));
	}

	/// The next column after the cursor that `stops` marks, or the last.
	pub(crate) fn tab(&mut self, stops: &[bool]) {
		let last = self.slots.len().saturating_sub(1);
		let next = (self.cx + 1..last).find(|&x| stops.get(x).copied().unwrap_or(false));
		self.set_column(next.unwrap_or(last));
	}

	/// EL: 0 from the cursor on, 1 up to and including it, 2 all.
	pub(crate) fn erase_line(&mut self, mode: u16) {
		match mode {
			0 => self.clear(self.cx, self.slots.len()),
			1 => self.clear(0, self.cx + 1),
			2 => self.clear(0, self.slots.len()),
			_ => {}
		}
	}

	/// ECH: blanks `count` columns from the cursor.
	pub(crate) fn erase_chars(&mut self, count: usize) {
		self.clear(self.cx, self.cx.saturating_add(count));
	}

	/// ICH: shifts the rest of the line `count` columns right.
	pub(crate) fn insert(&mut self, count: usize) {
		let count = count.min(self.slots.len() - self.cx);
		// A wide character the cursor splits cannot move apart.
		if self.slots[self.cx] == Slot::Wide {
			self.clear(self.cx, self.cx + 1);
		}
		self.slots[self.cx..].rotate_right(count);
		self.slots[self.cx..self.cx + count].fill(Slot::Blank);
		self.drop_cut_wide();
		self.previous = None;
	}

	/// DCH: shifts the rest of the line `count` columns left.
	pub(crate) fn delete(&mut self, count: usize) {
		let count = count.min(self.slots.len() - self.cx);
		self.clear(self.cx, self.cx + count);
		self.slots[self.cx..].rotate_left(count);
		self.previous = None;
	}
}
