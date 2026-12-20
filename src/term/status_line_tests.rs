//! The DEC host-writable status line: DECSSDT (`CSI Ps $ ~`) picks its
//! type and DECSASD (`CSI Ps $ }`) sends output to it or back to the main
//! display. Inside, only column movement and line editing work; modes,
//! renditions and queries act as usual, and screen editing is ignored.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn row(term: &Term, y: usize) -> String {
	let text: String = term.grid[y].iter().map(|cell| cell.ch).collect();
	text.trim_end().to_owned()
}

fn replies(term: &mut Term) -> Vec<String> {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8_lossy(&reply).into_owned())
		.collect()
}

/// A terminal writing to its host-writable status line.
fn writing_status() -> Term {
	let mut t = terminal();
	feed(&mut t, "\x1b[2$~\x1b[1$}");
	t
}

/// The status line after `text` is written to it.
fn status_after(text: &str) -> String {
	let mut t = writing_status();
	feed(&mut t, text);
	t.status_line.text()
}

#[test]
fn output_goes_to_the_status_line_and_back_to_the_screen() {
	let mut t = writing_status();
	feed(&mut t, "status\x1b[0$}main");
	assert_eq!(t.status_line.text(), "status");
	assert_eq!(row(&t, 0), "main");
	assert_eq!((t.cx, t.cy), (4, 0));
}

#[test]
fn the_status_line_starts_empty_and_inactive() {
	let mut t = terminal();
	feed(&mut t, "abc");
	assert_eq!(t.status_line.text(), "");
	assert!(!t.status_line.active());
	assert_eq!(row(&t, 0), "abc");
}

#[test]
fn only_a_host_writable_line_can_be_selected() {
	for kind in ["", "\x1b[0$~", "\x1b[1$~"] {
		let mut t = terminal();
		feed(&mut t, &format!("{kind}\x1b[1$}}abc"));
		assert_eq!(row(&t, 0), "abc", "after {kind:?}");
		assert_eq!(t.status_line.text(), "", "after {kind:?}");
	}
}

#[test]
fn decrqss_reports_the_type_and_the_active_display() {
	let mut t = terminal();
	feed(&mut t, "\x1bP$q$~\x1b\\\x1bP$q$}\x1b\\");
	assert_eq!(replies(&mut t), ["\x1bP1$r0$~\x1b\\", "\x1bP1$r0$}\x1b\\"]);
	feed(&mut t, "\x1b[1$~\x1bP$q$~\x1b\\");
	assert_eq!(replies(&mut t), ["\x1bP1$r1$~\x1b\\"]);
	feed(&mut t, "\x1b[2$~\x1b[1$}\x1bP$q$~\x1b\\\x1bP$q$}\x1b\\");
	assert_eq!(replies(&mut t), ["\x1bP1$r2$~\x1b\\", "\x1bP1$r1$}\x1b\\"]);
}

#[test]
fn missing_parameters_mean_zero() {
	let mut t = writing_status();
	feed(&mut t, "a\x1b[$}b");
	assert_eq!(
		(t.status_line.text(), row(&t, 0)),
		("a".to_owned(), "b".to_owned())
	);
	feed(&mut t, "\x1b[$~\x1bP$q$~\x1b\\");
	assert_eq!(replies(&mut t), ["\x1bP1$r0$~\x1b\\"]);
}

#[test]
fn out_of_range_values_change_nothing() {
	let mut t = writing_status();
	feed(&mut t, "\x1b[3$~\x1b[2$}\x1b[65535$~a");
	assert_eq!(t.status_line.text(), "a");
	assert_eq!(row(&t, 0), "");
	feed(&mut t, "\x1bP$q$~\x1b\\\x1bP$q$}\x1b\\");
	assert_eq!(replies(&mut t), ["\x1bP1$r2$~\x1b\\", "\x1bP1$r1$}\x1b\\"]);
}

#[test]
fn levels_below_the_vt320_ignore_both_sequences() {
	let mut t = terminal();
	feed(&mut t, "\x1b[62\"p\x1b[2$~\x1b[1$}abc");
	assert_eq!(row(&t, 0), "abc");
	assert_eq!(t.status_line.kind(), 0);
}

#[test]
fn cursor_positioning_moves_only_the_column() {
	let mut t = terminal();
	feed(&mut t, "\x1b[3;5H\x1b[2$~\x1b[1$}abcdef\x1b[4;2Hx\x1b[;9fy");
	assert_eq!(t.status_line.text(), "axcdef  y");
	assert_eq!((t.cx, t.cy), (4, 2));
	assert_eq!(row(&t, 2), "");
}

#[test]
fn horizontal_moves_stay_on_the_status_line() {
	assert_eq!(status_after("abcdef\x1b[3G1\x1b[2C2\x1b[3D3"), "ab13e2");
	assert_eq!(status_after("abcdef\x1b[2`1\x1b[2a2\x1b[j3"), "a1cd3f");
	assert_eq!(
		status_after("ab\x1b[99C\x1b[Dz\x1b[99Dy"),
		format!("yb{}z", " ".repeat(16))
	);
	assert_eq!(status_after("\x1b[0G1\x1b[0C2\x1b[0D3"), "1 3");
}

#[test]
fn line_erases_clear_parts_of_the_status_line() {
	assert_eq!(status_after("abcdef\x1b[4G\x1b[K"), "abc");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[1K"), "  cdef");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[2K"), "");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[3X"), "a   ef");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[X"), "a cdef");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[9K"), "abcdef");
}

#[test]
fn characters_are_inserted_and_deleted_within_the_line() {
	assert_eq!(status_after("abcdef\x1b[2G\x1b[2@"), "a  bcdef");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[2P"), "adef");
	assert_eq!(status_after("abcdef\x1b[2G\x1b[@\x1b[99P"), "a");
	assert_eq!(
		status_after("abcdefghijklmnopqrst\x1b[G\x1b[@"),
		" abcdefghijklmnopqrs"
	);
}

#[test]
fn carriage_return_backspace_and_tab_move_on_the_line_and_line_feeds_are_ignored() {
	let mut t = writing_status();
	feed(&mut t, "abc\rX\x08\x08Y\tZ\n\x0b\x0cW");
	assert_eq!(t.status_line.text(), "Ybc     ZW");
	assert_eq!((t.cx, t.cy), (0, 0));
	assert_eq!(row(&t, 1), "");
}

#[test]
fn tabs_follow_the_shared_tab_stops() {
	let mut t = terminal();
	feed(
		&mut t,
		"\x1b[3g\x1b[1;4H\x1bH\x1b[1;1H\x1b[2$~\x1b[1$}\ta\t\tb",
	);
	assert_eq!(t.status_line.text(), format!("   a{}b", " ".repeat(15)));
}

#[test]
fn the_bell_still_rings() {
	let mut t = writing_status();
	feed(&mut t, "\x07");
	assert!(t.bell);
}

#[test]
fn text_stops_at_the_last_column() {
	assert_eq!(
		status_after("abcdefghijklmnopqrstuvwxy"),
		"abcdefghijklmnopqrsy"
	);
}

#[test]
fn wide_characters_take_two_columns() {
	assert_eq!(status_after("a中b"), "a中b");
	assert_eq!(status_after("中b\rx"), "x b");
	assert_eq!(status_after("a中b\x1b[3Gx"), "a xb");
	assert_eq!(status_after("\x1b[20G中"), "");
	assert_eq!(status_after("中\x1b[G\x1b[P"), "");
}

#[test]
fn combining_marks_join_the_previous_character() {
	assert_eq!(status_after("e\u{301}x"), "e\u{301}x");
}

#[test]
fn a_character_keeps_as_many_marks_as_a_grid_cell() {
	let max = crate::term::extras::MAX_MARKS;
	let marks = "\u{301}".repeat(max);
	assert_eq!(status_after(&format!("e{marks}x")), format!("e{marks}x"));
	assert_eq!(
		status_after(&format!("e{marks}\u{302}x")),
		format!("e{marks}x")
	);
}

#[test]
fn a_mark_with_nothing_printed_before_it_is_dropped() {
	assert_eq!(status_after("ab\r\u{301}x"), "xb");
}

#[test]
fn control_characters_never_reach_the_text() {
	let mut t = writing_status();
	feed(&mut t, "a\x00\x05\x7fb");
	assert_eq!(t.status_line.text(), "ab");
}

#[test]
fn character_sets_apply_to_the_status_line() {
	assert_eq!(status_after("\x1b(0qx\x1b(Bq"), "─│q");
	assert_eq!(status_after("\x1b)0a\x0eq\x0fq"), "a─q");
}

#[test]
fn insert_mode_shifts_the_status_line_right() {
	assert_eq!(status_after("abc\x1b[G\x1b[4hx\x1b[4ly"), "xybc");
}

#[test]
fn renditions_and_modes_still_change_while_writing_status() {
	let mut t = writing_status();
	feed(&mut t, "\x1b[1m\x1b[?7l\x1b[4h\x1b[0$}");
	assert!(t.bold);
	assert!(!t.auto_wrap);
	assert!(t.insert_mode);
}

#[test]
fn queries_are_answered_while_writing_status() {
	let mut t = writing_status();
	feed(&mut t, "\x1b[c\x1b[?7$p");
	assert_eq!(
		replies(&mut t),
		["\x1b[?65;4;6;7;9;15;16;21;22;28c", "\x1b[?7;1$y"]
	);
}

#[test]
fn screen_editing_is_ignored_while_writing_status() {
	let mut t = terminal();
	feed(&mut t, "keep\r\nthis\x1b[2;3H\x1b[2$~\x1b[1$}");
	feed(
		&mut t,
		"\x1b[2J\x1b[J\x1b[5;5r\x1b[A\x1b[B\x1b[E\x1b[F\x1b[3d\x1b[L\x1b[M\x1b[S\x1b[T",
	);
	feed(
		&mut t,
		"\x1bD\x1bE\x1bM\x1b7\x1b8\x1b#8\x1b[s\x1b[u\x1b[?J\x1b[?K",
	);
	feed(
		&mut t,
		"\x1b[1;1;2;2$z\x1b[88;1;1;2;2$x\x1b['}\x1b[ A\x1b[3;1;4;2;1;1;1$v",
	);
	feed(&mut t, "\x1b[0$}");
	assert_eq!(
		(row(&t, 0), row(&t, 1)),
		("keep".to_owned(), "this".to_owned())
	);
	assert_eq!((t.cx, t.cy), (2, 1));
	assert_eq!((t.scroll_top, t.scroll_bottom), (0, 3));
	assert_eq!(t.status_line.text(), "");
}

#[test]
fn vt52_mode_cannot_be_entered_from_the_status_line() {
	let mut t = writing_status();
	feed(&mut t, "\x1b[?2la");
	assert!(!t.vt52.on);
	assert_eq!(t.status_line.text(), "a");
}

#[test]
fn osc_sequences_still_work_while_writing_status() {
	let mut t = writing_status();
	feed(&mut t, "\x1b]2;title\x07a");
	assert_eq!(t.title, "title");
	assert_eq!(t.status_line.text(), "a");
}

#[test]
fn a_soft_reset_returns_to_the_main_display_and_keeps_the_type() {
	let mut t = writing_status();
	feed(&mut t, "a\x1b[!pb");
	assert_eq!(
		(t.status_line.text(), row(&t, 0)),
		("a".to_owned(), "b".to_owned())
	);
	assert_eq!(t.status_line.kind(), 2);
}

#[test]
fn selecting_a_conformance_level_returns_to_the_main_display() {
	let mut t = writing_status();
	feed(&mut t, "a\x1b[64;1\"pb");
	assert_eq!(
		(t.status_line.text(), row(&t, 0)),
		("a".to_owned(), "b".to_owned())
	);
}

#[test]
fn a_full_reset_erases_and_leaves_the_status_line() {
	let mut t = writing_status();
	feed(&mut t, "a\x1bcb");
	assert_eq!(
		(t.status_line.text(), row(&t, 0)),
		("".to_owned(), "b".to_owned())
	);
	assert_eq!(t.status_line.kind(), 0);
}

#[test]
fn changing_the_type_clears_and_leaves_the_status_line() {
	for kind in ["\x1b[0$~", "\x1b[1$~"] {
		let mut t = writing_status();
		feed(&mut t, &format!("abc{kind}x"));
		assert_eq!(t.status_line.text(), "", "after {kind:?}");
		assert_eq!(row(&t, 0), "x", "after {kind:?}");
		feed(&mut t, "\x1b[2$~\x1b[1$}y");
		assert_eq!(t.status_line.text(), "y", "after {kind:?}");
	}
}

#[test]
fn selecting_the_same_type_again_keeps_the_text() {
	let mut t = writing_status();
	feed(&mut t, "abc\x1b[2$~d");
	assert_eq!(t.status_line.text(), "abcd");
}

#[test]
fn resizing_cuts_the_status_line_to_the_new_width() {
	let mut t = writing_status();
	feed(&mut t, "abcdefgh");
	t.resize(4, 4);
	assert_eq!(t.status_line.text(), "abcd");
	feed(&mut t, "x");
	assert_eq!(t.status_line.text(), "abcx");
	t.resize(10, 4);
	feed(&mut t, "\x1b[10Gy");
	assert_eq!(t.status_line.text(), "abcx     y");
}

#[test]
fn a_wide_character_cut_in_half_by_a_resize_is_dropped() {
	let mut t = writing_status();
	feed(&mut t, "abc中");
	t.resize(4, 4);
	assert_eq!(t.status_line.text(), "abc");
}

#[test]
fn the_status_line_survives_the_alternate_screen() {
	let mut t = writing_status();
	feed(&mut t, "a\x1b[0$}\x1b[?1049hb\x1b[?1049l");
	assert_eq!(t.status_line.text(), "a");
}
