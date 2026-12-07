//! The three alternate screen modes as xterm defines them: 47 switches
//! and keeps the alternate text, 1047 clears it when leaving, 1049 saves
//! and restores the cursor as DECSC does. Each screen has its own saved
//! cursor.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn row(term: &Term, y: usize) -> String {
	let text: String = term.grid[y].iter().map(|cell| cell.ch).collect();
	text.trim_end().to_owned()
}

/// The cursor as 1-based row and column.
fn cursor(term: &Term) -> (usize, usize) {
	(term.cy + 1, term.cx + 1)
}

#[test]
fn modes_47_and_1047_leave_the_cursor_where_it_is() {
	for mode in [47, 1047] {
		let mut t = terminal();
		feed(&mut t, "abc\r\nabc");
		feed(&mut t, &format!("\x1b[?{mode}h"));
		assert_eq!(cursor(&t), (2, 4), "{mode} on entering");
		feed(&mut t, "\x1b[3;6H");
		feed(&mut t, &format!("\x1b[?{mode}l"));
		assert_eq!(cursor(&t), (3, 6), "{mode} on leaving");
		assert_eq!((row(&t, 0), row(&t, 1)), ("abc".into(), "abc".into()));
	}
}

#[test]
fn mode_1049_saves_and_restores_the_cursor() {
	let mut t = terminal();
	feed(&mut t, "abc\r\nab");
	feed(&mut t, "\x1b[?1049h");
	assert_eq!(cursor(&t), (1, 1), "a cleared screen, cursor home");
	feed(&mut t, "\x1b[3;6Hxyz\x1b[?1049l");
	assert_eq!(cursor(&t), (2, 3));
	assert_eq!(row(&t, 1), "ab");
}

#[test]
fn mode_47_keeps_the_alternate_text_for_next_time() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?47h\x1b[2;1Hdef\x1b[?47l");
	assert_eq!(row(&t, 1), "");
	feed(&mut t, "\x1b[?47h");
	assert_eq!(row(&t, 1), "def");
	feed(&mut t, "\x1b[?47l\x1b[?1047h");
	assert_eq!(row(&t, 1), "def", "1047 shows it too");
}

#[test]
fn mode_1047_clears_the_alternate_screen_when_leaving() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?1047h\x1b[2;1Hdef\x1b[?1047l\x1b[?47h");
	assert_eq!(row(&t, 1), "");
}

#[test]
fn mode_1049_starts_from_a_cleared_alternate_screen() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?47hdef\x1b[?47l\x1b[?1049h");
	assert_eq!(row(&t, 0), "");
	feed(&mut t, "ghi\x1b[?1049l\x1b[?47h");
	assert_eq!(row(&t, 0), "", "1049 left nothing behind");
}

#[test]
fn each_screen_has_its_own_saved_cursor() {
	// esctest SaveRestoreCursor AltVsMain, with DECSC, SCOSC and 1048.
	for (save, restore) in [
		("\x1b7", "\x1b8"),
		("\x1b[s", "\x1b[u"),
		("\x1b[?1048h", "\x1b[?1048l"),
	] {
		let mut t = terminal();
		feed(
			&mut t,
			&format!("\x1b[3;2H{save}\x1b[?47h\x1b[4;3H{save}\x1b[?47l{restore}"),
		);
		assert_eq!(cursor(&t), (3, 2), "{save:?} main");
		feed(&mut t, &format!("\x1b[?47h{restore}"));
		assert_eq!(cursor(&t), (4, 3), "{save:?} alternate");
	}
}

#[test]
fn mode_1049_restores_the_rendition_and_character_sets() {
	let mut t = terminal();
	feed(&mut t, "\x1b[1;4;31m\x1b(0\x1b[?1049h\x1b[m\x1b(Bq");
	assert_eq!(t.grid[0][0].ch, 'q');
	feed(&mut t, "\x1b[?1049l\x1b[Hq");
	let cell = t.grid[0][0];
	assert_eq!(cell.ch, '─');
	assert!(t.bold && cell.attrs & crate::term::attr::UNDERLINE != 0);
}

#[test]
fn mode_1049_overwrites_the_main_screens_saved_cursor() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[4;4H\x1b7\x1b[2;2H\x1b[?1049h\x1b[?1049l\x1b[1;1H\x1b8",
	);
	assert_eq!(cursor(&t), (2, 2));
}

#[test]
fn the_alternate_screens_saved_cursor_outlives_1049() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[?1049h\x1b[3;3H\x1b7\x1b[?1049l\x1b[?47h\x1b[H\x1b8",
	);
	assert_eq!(cursor(&t), (3, 3));
}

#[test]
fn switching_to_the_screen_already_shown_changes_nothing() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2;2Hab\x1b[?1049l\x1b[?47l\x1b[?1047l");
	assert_eq!((cursor(&t), row(&t, 1)), ((2, 4), " ab".into()));
	feed(&mut t, "\x1b[?1049hxy\x1b[?1049h\x1b[?47h\x1b[?1047h");
	assert_eq!((cursor(&t), row(&t, 0)), ((1, 3), "xy".into()));
}

#[test]
fn leaving_47_or_1047_keeps_the_current_colors() {
	let mut t = terminal();
	feed(&mut t, "\x1b[31m\x1b[?47h\x1b[32m\x1b[?47l");
	let green = t.fg;
	feed(&mut t, "\x1b[32m");
	assert_eq!(green, t.fg);
}

#[test]
fn a_kept_alternate_screen_follows_a_resize() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?47h\x1b[4;1Hlast\x1b[?47l");
	t.resize(6, 2);
	feed(&mut t, "\x1b[?47h");
	assert_eq!((t.grid.iter().count(), t.grid[0].len()), (2, 6));
	feed(&mut t, "\x1b[?47l");
	t.resize(12, 5);
	feed(&mut t, "\x1b[?47h");
	assert_eq!(t.grid[0].len(), 12);
}

#[test]
fn a_kept_alternate_screen_takes_a_new_theme() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?47h\x1b[31mred\x1b[?47l");
	t.set_theme(Theme::from_kind(ThemeKind::Dracula));
	feed(&mut t, "\x1b[?47h");
	assert_eq!(
		t.grid[0][0].fg,
		Theme::from_kind(ThemeKind::Dracula).palette[1]
	);
}

#[test]
fn colors_saved_by_decsc_follow_new_default_colors() {
	let mut t = terminal();
	feed(&mut t, "\x1b7\x1b]10;#102030\x1b\\\x1b8");
	assert_eq!(t.fg, 0x102030);
	feed(&mut t, "\x1b[?1049h\x1b]11;#405060\x1b\\\x1b[?1049l");
	assert_eq!(t.bg, 0x405060);
}

#[test]
fn a_full_reset_forgets_the_kept_screen_and_both_saved_cursors() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[?47h\x1b[2;2H\x1b7def\x1b[?47l\x1b7\x1bc\x1b[?47h\x1b8",
	);
	assert_eq!((row(&t, 1), cursor(&t)), (String::new(), (1, 1)));
}

#[test]
fn decrqm_reports_every_alternate_mode_while_the_alternate_screen_shows() {
	for enter in [47, 1047, 1049] {
		let mut t = terminal();
		feed(
			&mut t,
			&format!("\x1b[?{enter}h\x1b[?47$p\x1b[?1047$p\x1b[?1049$p"),
		);
		let replies: Vec<String> = t
			.responses
			.drain(..)
			.map(|r| String::from_utf8(r).unwrap())
			.collect();
		assert_eq!(
			replies,
			["\x1b[?47;1$y", "\x1b[?1047;1$y", "\x1b[?1049;1$y"],
			"{enter}"
		);
	}
}

#[test]
fn mode_1049_restores_origin_mode_and_margins() {
	let mut t = terminal();
	feed(&mut t, "\x1b[2;3r\x1b[?6h\x1b[2;2H\x1b[?1049h");
	assert!(!t.origin_mode, "the alternate screen starts without");
	feed(&mut t, "\x1b[?1049l");
	assert!(t.origin_mode);
	assert_eq!((t.scroll_top, t.scroll_bottom, cursor(&t)), (1, 2, (3, 2)));
}

#[test]
fn a_cursor_left_past_a_smaller_screen_is_clamped_when_leaving() {
	let mut t = terminal();
	feed(&mut t, "\x1b[?47h\x1b[4;10H");
	t.resize(5, 2);
	feed(&mut t, "\x1b[?47l");
	assert_eq!(cursor(&t), (2, 5));
}

#[test]
fn a_full_reset_on_the_alternate_screen_returns_to_the_main_one() {
	let mut t = terminal();
	feed(&mut t, "main\x1b[?47h\x1bc");
	assert!(t.primary_screen.is_none() && t.kept_alternate.is_none());
	assert!(t.saved_cursor.is_none() && t.other_saved_cursor.is_none());
}

#[test]
fn xtrestore_leaving_1049_restores_the_cursor() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[2;5H\x1b[?1049s\x1b[?1049h\x1b[4;1H\x1b[?1049r",
	);
	assert!(t.primary_screen.is_none());
	assert_eq!(cursor(&t), (2, 5));
}
