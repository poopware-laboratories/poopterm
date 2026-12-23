//! Primary DA (`CSI c`) answers with a terminal class and a list of
//! extensions. Programs use what it lists, so every code it claims must
//! work: each has a probe here, and a code without one fails the test.
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(10, 3, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

fn first_row(term: &Term) -> String {
	term.grid[0][..term.cols]
		.iter()
		.map(|cell| cell.ch)
		.collect()
}

/// The extension codes primary DA claims, after the terminal class.
fn claimed() -> (u16, Vec<u16>) {
	let mut term = terminal();
	feed(&mut term, "\x1b[c");
	let reply = String::from_utf8(term.responses.remove(0)).unwrap();
	let list = reply
		.strip_prefix("\x1b[?")
		.and_then(|r| r.strip_suffix('c'))
		.unwrap();
	let mut codes = list.split(';').map(|code| code.parse().unwrap());
	(codes.next().unwrap(), codes.collect())
}

/// Whether the extension `code` works, from bytes in to state out.
fn works(code: u16) -> bool {
	let mut t = terminal();
	match code {
		// Sixel graphics: a one-pixel-column image is placed.
		4 => {
			feed(&mut t, "\x1bPq#1;2;100;0;0#1~~\x1b\\");
			!t.images.is_empty()
		}
		// Selective erase: DECSEL spares what DECSCA protected.
		6 => {
			feed(&mut t, "\x1b[1\"qA\x1b[0\"qB\x1b[1;1H\x1b[?2K");
			first_row(&t).starts_with("A ")
		}
		// Soft character sets: a loaded glyph prints once designated.
		7 => {
			feed(&mut t, "\x1bP1;1;0;5;0;2;16;0{ @~\x1b\\\x1b( @!");
			let soft = crate::term::soft_font::soft_char(1);
			first_row(&t).starts_with(soft) && t.soft_font.is_some()
		}
		// National replacement characters: German maps `[` to `Ä`.
		9 => {
			feed(&mut t, "\x1b[?42h\x1b(K[");
			first_row(&t).starts_with('Ä')
		}
		// DEC technical characters, designated with `>`.
		15 => {
			feed(&mut t, "\x1b(>!");
			first_row(&t).starts_with('⎷')
		}
		// The DEC locator: on, it answers a position request.
		16 => {
			feed(&mut t, "\x1b[1'z\x1b['|");
			t.responses == [b"\x1b[0&w".to_vec()]
		}
		// Horizontal scrolling: SL shifts the screen left.
		21 => {
			feed(&mut t, "AB\x1b[1 @");
			first_row(&t).starts_with('B')
		}
		// ANSI color: SGR 31 changes the foreground.
		22 => {
			let plain = t.fg;
			feed(&mut t, "\x1b[31m");
			t.fg != plain
		}
		// Rectangular editing: DECFRA fills a rectangle.
		28 => {
			feed(&mut t, "\x1b[88;1;1;1;2$x");
			first_row(&t).starts_with("XX ")
		}
		_ => panic!("primary DA claims {code}, which has no probe"),
	}
}

#[test]
fn primary_da_is_a_level_five_terminal() {
	assert_eq!(claimed().0, 65);
}

#[test]
fn every_extension_primary_da_claims_works() {
	let (_, codes) = claimed();
	assert!(!codes.is_empty());
	for code in codes {
		assert!(
			works(code),
			"primary DA claims {code}, but it does not work"
		);
	}
}

#[test]
fn soft_character_sets_are_claimed() {
	assert!(claimed().1.contains(&7));
}

#[test]
fn dec_technical_characters_are_claimed() {
	assert!(claimed().1.contains(&15));
}

#[test]
fn the_dec_locator_is_claimed() {
	assert!(claimed().1.contains(&16));
}

#[test]
fn codes_are_listed_in_ascending_order() {
	let (_, codes) = claimed();
	assert!(codes.windows(2).all(|pair| pair[0] < pair[1]), "{codes:?}");
}

#[test]
fn a_probe_fails_where_its_feature_is_missing() {
	// A probe must be able to fail: without `?42`, `ESC ( K` designates
	// nothing and `[` stays itself.
	let mut t = terminal();
	feed(&mut t, "\x1b(K[");
	assert!(!first_row(&t).starts_with('Ä'), "NRCS needs ?42 first");
}
