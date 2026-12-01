//! Reflow checked against printing itself: text printed at one width and
//! then resized must look exactly as if it had been printed at the new
//! width, and a resize there and back must restore what was there.
use crate::{
	bench::corpus::Rng,
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal(cols: usize, rows: usize) -> Term {
	let mut t = Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into());
	t.scrollback_limit = 100_000;
	t
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// Shell-like output: words, spaces, colors, wide characters, combining
/// marks and line breaks. Some output is the same at one width and
/// ambiguous at another, so it is left out:
/// - a wide character after a space: a space before a wide character that
///   wrapped looks like the blank such a character leaves at a row's end;
/// - a space before a line break: a line's trailing blanks are not kept;
/// - background colors: rows a scroll fills take the background then in
///   force, and where scrolls happen depends on the width.
fn output(rng: &mut Rng, len: usize) -> String {
	let mut text = String::new();
	let mut after_space = false;
	for _ in 0..len {
		let roll = rng.below(100);
		after_space = match roll {
			0..8 => {
				if after_space {
					text.push('.');
				}
				text.push_str("\r\n");
				false
			}
			8..12 => {
				text.push_str(rng.pick(&["\x1b[31m", "\x1b[32m", "\x1b[1m", "\x1b[m"]));
				after_space
			}
			12..18 if !after_space => {
				text.push(*rng.pick(&['界', '猫', '字', '🦀']));
				false
			}
			18..20 => {
				text.push_str("e\u{301}");
				false
			}
			20..34 => {
				text.push(' ');
				true
			}
			_ => {
				text.push(*rng.pick(&['a', 'b', 'c', 'x', 'y', 'z', '0', '-']));
				false
			}
		};
	}
	text
}

/// What a cell shows: character, width, colors, attributes and marks.
type Shown = (char, u8, u32, u32, u8, Vec<char>);
/// A row's cells and whether it wraps.
type Row = (Vec<Shown>, bool);
/// Rows, the cursor's absolute row and column, and its pending wrap.
type State = (Vec<Row>, usize, usize, bool);

/// Every row, history first, as what each cell shows (character, width,
/// colors, attributes and marks) without trailing blanks, and whether it
/// wraps.
fn rows(term: &Term) -> Vec<Row> {
	let pad = term.padding();
	// Spaces that show nothing: their foreground color is never seen.
	let blank = |cell: &crate::term::Cell| {
		(cell.ch, cell.width, cell.bg, cell.attrs, cell.extra) == (' ', 1, pad.bg, 0, pad.extra)
	};
	let show = |cells: &[crate::term::Cell]| {
		let end = cells
			.iter()
			.rposition(|cell| !blank(cell))
			.map_or(0, |last| last + 1);
		cells[..end]
			.iter()
			.map(|cell| {
				let marks = term.marks(cell).to_vec();
				let fg = if blank(cell) { 0 } else { cell.fg };
				(cell.ch, cell.width, fg, cell.bg, cell.attrs, marks)
			})
			.collect::<Vec<_>>()
	};
	let mut all: Vec<_> = (0..term.scrollback.len())
		.map(|row| {
			(
				show(term.scrollback.get(row).unwrap()),
				term.scrollback.wrapped(row),
			)
		})
		.collect();
	all.extend((0..term.rows).map(|y| (show(&term.grid[y]), term.grid.wrapped(y))));
	// Blank rows past the text depend only on the screen's height.
	while all
		.last()
		.is_some_and(|(cells, wrapped)| cells.is_empty() && !wrapped)
	{
		all.pop();
	}
	all
}

/// Fails with the first row or cursor field where `got` and `want` differ.
#[track_caller]
fn check(got: &State, want: &State, case: &str) {
	let rows = got.0.iter().zip(&want.0).position(|(a, b)| a != b);
	if let Some(row) = rows {
		panic!(
			"{case}\nrow {row}:\n  got  {:?}\n  want {:?}",
			got.0[row], want.0[row]
		);
	}
	assert_eq!(got.0.len(), want.0.len(), "{case}: row count");
	assert_eq!(
		(got.1, got.2, got.3),
		(want.1, want.2, want.3),
		"{case}: cursor"
	);
}

/// Everything a later character or resize depends on.
fn state(term: &Term) -> State {
	let absolute = term.scrollback.len() + term.cy;
	(rows(term), absolute, term.cx, term.wrap_pending)
}

#[test]
fn resizing_matches_printing_at_the_new_width() {
	let mut rng = Rng::new(0x5eed);
	for case in 0..300 {
		let (from, to, height) = (2 + rng.below(24), 2 + rng.below(24), 1 + rng.below(6));
		let len = 10 + rng.below(80);
		let text = output(&mut rng, len);
		let mut resized = terminal(from, height);
		feed(&mut resized, &text);
		resized.resize(to, height);
		let mut printed = terminal(to, height);
		feed(&mut printed, &text);
		check(
			&state(&resized),
			&state(&printed),
			&format!("case {case}: {from} -> {to} columns, {height} rows, {text:?}"),
		);
	}
}

#[test]
fn printing_after_a_resize_continues_as_at_that_width() {
	let mut rng = Rng::new(0xc0ffee);
	for case in 0..200 {
		let (from, to, height) = (2 + rng.below(20), 2 + rng.below(20), 1 + rng.below(5));
		let (before, after) = (output(&mut rng, 40), output(&mut rng, 40));
		let mut resized = terminal(from, height);
		feed(&mut resized, &before);
		resized.resize(to, height);
		feed(&mut resized, &after);
		let mut printed = terminal(to, height);
		feed(&mut printed, &format!("{before}{after}"));
		check(
			&state(&resized),
			&state(&printed),
			&format!("case {case}: {from} -> {to}, {before:?} then {after:?}"),
		);
	}
}

#[test]
fn a_resize_there_and_back_restores_everything() {
	let mut rng = Rng::new(0xbacc);
	for case in 0..300 {
		let (cols, other, height) = (2 + rng.below(24), 2 + rng.below(24), 1 + rng.below(6));
		let len = 10 + rng.below(80);
		let text = output(&mut rng, len);
		let mut t = terminal(cols, height);
		feed(&mut t, &text);
		let before = state(&t);
		t.resize(other, height);
		t.resize(cols, height);
		check(
			&state(&t),
			&before,
			&format!("case {case}: {cols} -> {other} -> {cols}, {text:?}"),
		);
	}
}

#[test]
fn the_shell_screen_under_a_full_screen_program_reflows_the_same_way() {
	let mut rng = Rng::new(0xa17);
	for case in 0..100 {
		let (from, to, height) = (2 + rng.below(20), 2 + rng.below(20), 1 + rng.below(5));
		let text = output(&mut rng, 60);
		let mut hidden = terminal(from, height);
		feed(&mut hidden, &format!("{text}\x1b[?1049hfull screen"));
		hidden.resize(to, height);
		feed(&mut hidden, "\x1b[?1049l");
		let mut shown = terminal(from, height);
		feed(&mut shown, &text);
		shown.resize(to, height);
		check(
			&state(&hidden),
			&state(&shown),
			&format!("case {case}: {from} -> {to}, {text:?}"),
		);
	}
}

#[test]
fn several_resizes_in_a_row_match_one() {
	let mut rng = Rng::new(0x5ca1e);
	for case in 0..100 {
		let height = 1 + rng.below(5);
		let widths: Vec<usize> = (0..4).map(|_| 2 + rng.below(20)).collect();
		let text = output(&mut rng, 60);
		let mut stepped = terminal(widths[0], height);
		feed(&mut stepped, &text);
		for &width in &widths[1..] {
			stepped.resize(width, height);
		}
		let mut once = terminal(widths[0], height);
		feed(&mut once, &text);
		once.resize(widths[3], height);
		check(
			&state(&stepped),
			&state(&once),
			&format!("case {case}: {widths:?}, {text:?}"),
		);
	}
}
