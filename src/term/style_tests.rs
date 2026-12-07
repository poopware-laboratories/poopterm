//! Style bits: bold, brightening and inverse are baked into a printed
//! cell's colors, so cells also record them in their extras, beside marks,
//! links, protection and underline colors, for DECCARA and DECRARA.
use crate::{
	parser::Parser,
	term::{Cell, Term, style},
	theme::{Theme, ThemeKind},
};

const BRIGHT_BOLD: u8 = style::BOLD | style::BRIGHTENED;

fn terminal() -> Term {
	Term::new(8, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// The style bits of the cell at `x` on the top row.
fn style_at(term: &Term, x: usize) -> u8 {
	term.extras.style(term.grid[0][x].extra)
}

/// The style bits of each cell `bytes` prints on the top row.
fn styles(bytes: &str) -> Vec<u8> {
	let mut t = terminal();
	feed(&mut t, bytes);
	(0..t.grid.used(0)).map(|x| style_at(&t, x)).collect()
}

#[test]
fn plain_text_keeps_no_extra() {
	let mut t = terminal();
	feed(&mut t, "ab\x1b[1;7m\x1b[22;27mc\x1b[1m\x1b[0md");
	assert!(t.grid[0][..4].iter().all(|cell| cell.extra == 0));
}

#[test]
fn every_bold_and_inverse_change_is_recorded() {
	let both = BRIGHT_BOLD | style::INVERSE;
	assert_eq!(
		styles("\x1b[31ma\x1b[1mb\x1b[7mc\x1b[22md\x1b[27me\x1b[1;7mf\x1b[mg"),
		[0, BRIGHT_BOLD, both, style::INVERSE, 0, both, 0]
	);
}

#[test]
fn brightening_depends_on_the_color_printed() {
	let bold = style::BOLD;
	assert_eq!(
		styles("\x1b[1;30ma\x1b[37mb\x1b[90mc\x1b[38;5;3md\x1b[38;5;11me\x1b[39mf\x1b[38;2;0;0;1mg"),
		// This theme's default foreground is its palette white.
		[
			BRIGHT_BOLD,
			BRIGHT_BOLD,
			bold,
			BRIGHT_BOLD,
			bold,
			BRIGHT_BOLD,
			bold
		]
	);
}

#[test]
fn colors_changed_while_bold_restyle_the_next_character() {
	assert_eq!(
		styles("\x1b[1;31ma\x1b[91mb\x1b[31mc"),
		[BRIGHT_BOLD, style::BOLD, BRIGHT_BOLD]
	);
}

#[test]
fn wide_characters_carry_the_style_in_both_halves() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;7m猫");
	assert_eq!(
		(style_at(&t, 0), style_at(&t, 1)),
		(BRIGHT_BOLD | style::INVERSE, BRIGHT_BOLD | style::INVERSE)
	);
}

#[test]
fn combining_marks_keep_the_style() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;31me\u{301}");
	assert_eq!(style_at(&t, 0), BRIGHT_BOLD);
	assert_eq!(t.extras.marks(t.grid[0][0].extra), ['\u{301}']);
}

#[test]
fn links_keep_the_style_and_the_style_keeps_links() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[1m\x1b]8;;https://a.example\x1b\\a\x1b[22mb\x1b]8;;\x1b\\\x1b[7mc",
	);
	let links: Vec<u16> = (0..3)
		.map(|x| t.extras.hyperlink(t.grid[0][x].extra))
		.collect();
	assert!(links[0] != 0 && links[0] == links[1] && links[2] == 0);
	assert_eq!(
		(0..3).map(|x| style_at(&t, x)).collect::<Vec<_>>(),
		[BRIGHT_BOLD, 0, style::INVERSE]
	);
}

#[test]
fn protection_and_underline_colors_keep_the_style() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1\"q\x1b[1;31;58;5;2ma\x1b[0\"q\x1b[59mb");
	let first = t.grid[0][0].extra;
	assert!(t.extras.protected(first) && t.extras.underline_color(first).is_some());
	assert_eq!(style_at(&t, 0), BRIGHT_BOLD);
	let second = t.grid[0][1].extra;
	assert!(!t.extras.protected(second) && t.extras.underline_color(second).is_none());
	assert_eq!(style_at(&t, 1), BRIGHT_BOLD);
}

#[test]
fn soft_and_full_resets_end_the_style() {
	for reset in ["\x1b[!p", "\x1bc"] {
		let mut t = terminal();
		feed(&mut t, &format!("\x1b[1;7m{reset}a"));
		assert_eq!(style_at(&t, 0), 0, "{reset:?}");
	}
}

#[test]
fn the_alternate_screen_and_back_keep_the_style() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;7m\x1b[?1049ha");
	assert_eq!(style_at(&t, 0), BRIGHT_BOLD | style::INVERSE);
	feed(&mut t, "\x1b[?1049l\x1b[Hb");
	assert_eq!(style_at(&t, 0), BRIGHT_BOLD | style::INVERSE);
}

#[test]
fn erasing_with_ed_el_and_ech_drops_the_style() {
	for erase in ["\x1b[2J", "\x1b[2K", "\x1b[H\x1b[8X"] {
		let mut t = terminal();
		feed(&mut t, &format!("\x1b[1;7mabc\x1b[m{erase}"));
		assert_eq!(style_at(&t, 0), 0, "{erase:?}");
	}
}

#[test]
fn selective_erase_keeps_the_style_with_the_underline_color() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;31;58;5;4mab\x1b[m\x1b[?2K");
	let extra = t.grid[0][0].extra;
	assert_eq!((t.grid[0][0].ch, t.extras.style(extra)), (' ', BRIGHT_BOLD));
	assert!(t.extras.underline_color(extra).is_some());
}

#[test]
fn plain_styles_share_one_extra_each() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[1ma\x1b[mb\x1b[1mc\x1b[7md\x1b[27;1me\x1b[22;7mf",
	);
	let ids: Vec<u16> = (0..6).map(|x| t.grid[0][x].extra).collect();
	assert_eq!((ids[0], ids[2], ids[4]), (ids[0], ids[0], ids[0]));
	assert_eq!(
		ids[3],
		t.extras
			.remembered_style(BRIGHT_BOLD | style::INVERSE)
			.unwrap()
	);
	assert_eq!(ids[5], t.extras.remembered_style(style::INVERSE).unwrap());
	assert_eq!(t.extras.remembered_style(0), Some(0));
	assert_eq!(
		t.extras.remembered_style(style::BRIGHTENED),
		None,
		"never asked for"
	);
}

#[test]
fn style_bits_tell_extras_apart() {
	let mut extras = crate::term::Extras::default();
	let ids: Vec<u16> = (0..8)
		.map(|bits| extras.with_style(0, bits).unwrap())
		.collect();
	let mut unique = ids.clone();
	unique.sort_unstable();
	unique.dedup();
	assert_eq!(unique.len(), 8);
	assert_eq!(ids[0], 0);
	assert!((0..8).all(|bits| extras.style(ids[bits]) == bits as u8));
	assert_eq!(
		extras.with_style(ids[3], 3),
		Some(ids[3]),
		"unchanged keeps the id"
	);
}

#[test]
fn styled_extras_keep_their_other_content() {
	let mut extras = crate::term::Extras::default();
	let marked = extras.with_mark(0, '\u{301}').unwrap();
	let styled = extras.with_style(marked, style::INVERSE).unwrap();
	assert_eq!(extras.marks(styled), ['\u{301}']);
	assert_eq!(extras.with_style(styled, 0), Some(marked));
	let linked = extras.with_hyperlink(styled, 3).unwrap();
	assert_eq!(
		(extras.style(linked), extras.hyperlink(linked)),
		(style::INVERSE, 3)
	);
}

#[test]
fn style_of_an_unknown_extra_is_none() {
	let mut extras = crate::term::Extras::default();
	assert_eq!(extras.style(u16::MAX), 0);
	assert_eq!(extras.with_style(u16::MAX, style::BOLD), None);
}

#[test]
fn links_with_and_without_a_style_get_stable_ids() {
	let mut t = terminal();
	let link = "\x1b]8;;https://a.example\x1b\\";
	feed(
		&mut t,
		&format!("{link}a\x1b[7mb\x1b[27mc\x1b[7md\x1b]8;;\x1b\\"),
	);
	let ids: Vec<u16> = (0..4).map(|x| t.grid[0][x].extra).collect();
	assert_eq!((ids[0], ids[1]), (ids[2], ids[3]));
	assert_ne!(ids[0], ids[1]);
	assert_eq!(t.extras.hyperlink(ids[1]), t.extras.hyperlink(ids[0]));
}

#[test]
fn styles_of_other_extras_leave_the_plain_cache_alone() {
	let mut extras = crate::term::Extras::default();
	let marked = extras.with_mark(0, '\u{301}').unwrap();
	let styled = extras.with_style(marked, style::BOLD).unwrap();
	assert_eq!(extras.remembered_style(style::BOLD), None);
	let plain = extras.with_style(0, style::BOLD).unwrap();
	assert_ne!(plain, styled);
	assert_eq!(extras.remembered_style(style::BOLD), Some(plain));
	assert_eq!(extras.remembered_style(8), None, "out of range");
}

#[test]
fn concealed_text_keeps_its_colors() {
	let mut t = terminal();
	feed(&mut t, "\x1b[31;42ma\x1b[8mb\x1b[28mc");
	let cells: Vec<_> = (0..3).map(|x| t.grid[0][x]).collect();
	assert_eq!((cells[1].fg, cells[1].bg), (cells[0].fg, cells[0].bg));
	assert_eq!(
		cells[1].attrs & crate::term::attr::CONCEAL,
		crate::term::attr::CONCEAL
	);
	assert_eq!(
		cells[2],
		Cell {
			ch: 'c',
			..cells[0]
		}
	);
}
