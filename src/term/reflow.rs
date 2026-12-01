//! Reflow: joins the rows auto-wrap split a logical line into and wraps the
//! line again at a new width, so narrowing the window loses no text and
//! widening it again puts the text back as it was.
use super::Cell;

/// A cursor position, with whether a printed character would wrap first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cursor {
	pub(crate) row: usize,
	pub(crate) col: usize,
	pub(crate) pending: bool,
}

/// Rows rewrapped to a new width.
pub(crate) struct Rewrapped {
	/// Each row's cells, without trailing padding unless it wraps, and
	/// whether its line continues on the next row.
	pub(crate) rows: Vec<(Vec<Cell>, bool)>,
	/// Where the cursor's character went.
	pub(crate) cursor: Cursor,
	/// For each old row, the new row holding its first character.
	pub(crate) starts: Vec<usize>,
}

/// Rewraps `rows` (cells and soft-wrap marks, oldest first, `old_cols`
/// wide) to `cols` columns, at least two so any character fits a row.
/// Wrapped rows may be stored without their trailing `pad` cells; a line's
/// own trailing padding is dropped. The cursor's row indexes `rows`.
pub(crate) fn rewrap(
	rows: &[(&[Cell], bool)],
	old_cols: usize,
	cols: usize,
	cursor: Cursor,
	pad: Cell,
) -> Rewrapped {
	assert!(cols >= 2, "reflow needs room for a wide character");
	let mut out = Rewrapped {
		rows: Vec::with_capacity(rows.len()),
		cursor,
		starts: Vec::with_capacity(rows.len()),
	};
	let mut line: Vec<Cell> = Vec::with_capacity(old_cols);
	// Cell offsets in `line` where each of its old rows starts.
	let mut row_offsets = Vec::new();
	let mut cursor_offset = None;
	for (index, &(row, wrapped)) in rows.iter().enumerate() {
		row_offsets.push(line.len());
		if index == cursor.row {
			cursor_offset = Some(line.len() + cursor.col + usize::from(cursor.pending));
		}
		let continues = wrapped && index + 1 < rows.len();
		if continues {
			let mut row = row.to_vec();
			row.resize(row.len().max(old_cols), pad);
			// A wide character that did not fit left a blank at the end.
			let next_wide = rows[index + 1]
				.0
				.first()
				.is_some_and(|cell| cell.width == 2);
			if next_wide && row.last().is_some_and(|cell| blank(cell, pad)) {
				row.pop();
			}
			line.extend_from_slice(&row);
			continue;
		}
		line.extend_from_slice(&row[..trimmed(row, pad)]);
		wrap_line(&line, cols, pad, &row_offsets, cursor_offset, &mut out);
		line.clear();
		row_offsets.clear();
		cursor_offset = None;
	}
	out
}

/// Length of `row` without its trailing blanks: spaces on the padding's
/// background with nothing else to show. Their foreground color is not
/// shown, and rows a scroll filled with it would otherwise rewrap into
/// several blank rows.
fn trimmed(row: &[Cell], pad: Cell) -> usize {
	row
		.iter()
		.rposition(|cell| !blank(cell, pad))
		.map_or(0, |last| last + 1)
}

/// Whether `cell` shows nothing: a space on the padding's background.
fn blank(cell: &Cell, pad: Cell) -> bool {
	(cell.ch, cell.width, cell.bg, cell.attrs, cell.extra) == (' ', 1, pad.bg, 0, pad.extra)
}

/// Appends `line` wrapped to `cols`, recording where its old rows start and
/// where the cursor, `cursor` cells into it (past the character with a
/// pending wrap), lands.
fn wrap_line(
	line: &[Cell],
	cols: usize,
	pad: Cell,
	row_offsets: &[usize],
	cursor: Option<usize>,
	out: &mut Rewrapped,
) {
	let first = out.rows.len();
	let mut row: Vec<Cell> = Vec::with_capacity(cols.min(line.len()));
	// New (row, column) of each cell of the line, by offset.
	let mut places = Vec::with_capacity(line.len());
	let mut i = 0;
	while i < line.len() {
		let cell = line[i];
		let width = if cell.width == 2 && line.get(i + 1).is_some_and(|c| c.width == 0) {
			2
		} else {
			1
		};
		if row.len() + width > cols {
			row.resize(cols, pad);
			out
				.rows
				.push((std::mem::replace(&mut row, Vec::with_capacity(cols)), true));
		}
		for part in &line[i..i + width] {
			places.push((out.rows.len(), row.len()));
			row.push(*part);
		}
		i += width;
	}
	let end = (out.rows.len(), row.len());
	out.rows.push((row, false));
	for &offset in row_offsets {
		out
			.starts
			.push(places.get(offset).map_or(end.0, |place| place.0));
	}
	let Some(offset) = cursor else {
		return;
	};
	let (row, col, pending) = if let Some(&(row, col)) = places.get(offset) {
		(row, col, false)
	} else {
		// Past the text: the cursor keeps its distance from the line's end.
		let past = end.1 + (offset - line.len());
		// At a row's end a character would wrap first, as it would printed
		// at this width (blanks past the text were dropped, not printed).
		if past > 0 && past.is_multiple_of(cols) {
			(end.0 + (past - 1) / cols, cols - 1, true)
		} else {
			(end.0 + past / cols, past % cols, false)
		}
	};
	// Rows the cursor needs past the text belong to its line.
	while out.rows.len() <= row {
		if let Some(last) = out.rows.last_mut() {
			last.0.resize(cols, pad);
			last.1 = true;
		}
		out.rows.push((Vec::new(), false));
	}
	debug_assert!(row >= first);
	out.cursor = Cursor { row, col, pending };
}
