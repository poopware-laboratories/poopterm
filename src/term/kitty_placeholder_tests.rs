//! Kitty Unicode placeholders on screen: which virtual placement a cell
//! names with its colors, and what it shows of the image.
use super::kitty_tests::{feed, replies, send, terminal};
use crate::{
	graphics::{Extent, PlaceholderCell, Rect, kitty::PLACEHOLDER},
	term::{Frame, Term},
};

fn shown(term: &Term) -> Frame {
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	frame
}

fn placeholders(term: &Term) -> Vec<PlaceholderCell> {
	shown(term).placeholders
}

/// Prints one placeholder after `sgr` in the top left corner: the size in
/// cells of the placement it shows.
fn size_shown(term: &mut Term, sgr: &str) -> Option<(usize, usize)> {
	feed(
		term,
		format!("\x1b[H\x1b[{sgr}m{PLACEHOLDER}\x1b[m").as_bytes(),
	);
	placeholders(term).first().map(|cell| cell.cells)
}

/// Image 5 with virtual placements 1 (1×1), 2 (2×1) and 0x10203 (3×1).
fn three_placements() -> Term {
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=5,q=2", 10, 20);
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=1,c=1,r=1,q=2\x1b\\");
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=2,c=2,r=1,q=2\x1b\\");
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=66051,c=3,r=1,q=2\x1b\\");
	assert_eq!(replies(&mut t), [""; 0]);
	t
}

#[test]
fn the_underline_color_names_the_placement() {
	let mut t = three_placements();
	assert_eq!(size_shown(&mut t, "38;5;5;58;5;1"), Some((1, 1)));
	assert_eq!(size_shown(&mut t, "38;5;5;58;5;2"), Some((2, 1)));
	assert_eq!(size_shown(&mut t, "38;5;5;58;2;1;2;3"), Some((3, 1)));
	assert_eq!(size_shown(&mut t, "38;5;5;58:2::1:2:3"), Some((3, 1)));
	assert_eq!(size_shown(&mut t, "38;2;0;0;5;58;2;0;0;2"), Some((2, 1)));
	// Without one, or with 0, any placement will do: the newest.
	for any in [
		"38;5;5",
		"38;5;5;58;5;0",
		"38;5;5;58;5;1;59",
		"38;5;5;58;2;0;0;0",
	] {
		assert_eq!(size_shown(&mut t, any), Some((3, 1)), "{any}");
	}
	// A placement the image does not have shows nothing.
	assert_eq!(size_shown(&mut t, "38;5;5;58;5;9"), None);
	assert_eq!(size_shown(&mut t, "38;5;6;58;5;1"), None);
}

#[test]
fn a_palette_or_theme_color_does_not_change_the_placement() {
	let mut t = three_placements();
	feed(&mut t, b"\x1b]4;1;rgb:12/34/56;2;rgb:00/00/01\x1b\\");
	assert_eq!(size_shown(&mut t, "38;5;5;58;5;1"), Some((1, 1)));
	assert_eq!(size_shown(&mut t, "38;5;5;58;5;2"), Some((2, 1)));
	// The text after it is underlined in the color itself.
	feed(&mut t, b"\x1b[H\x1b[4;58;5;1mx");
	let frame = shown(&t);
	assert_eq!(frame.underline_color(&frame.row(0)[0]), Some(0x12_3456));
}

#[test]
fn the_placement_id_survives_saved_cursors_and_pushed_styles() {
	let mut t = three_placements();
	let saves = [
		("\x1b7", "\x1b8"),
		("\x1b[#{", "\x1b[#}"),
		("\x1b[?1048h", "\x1b[?1048l"),
	];
	for (save, restore) in saves {
		feed(
			&mut t,
			format!("\x1b[H\x1b[38;5;5;58;5;1m{save}\x1b[m{restore}").as_bytes(),
		);
		feed(&mut t, format!("{PLACEHOLDER}\x1b[m").as_bytes());
		assert_eq!(placeholders(&t)[0].cells, (1, 1), "{save:?}");
	}
}

#[test]
fn diacritics_are_inherited_only_within_one_placement() {
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=5,q=2", 40, 20);
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=1,c=4,r=1,q=2\x1b\\");
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=2,c=4,r=1,q=2\x1b\\");
	// Two cells of placement 1, then two of placement 2, all but bare.
	let text =
		format!("\x1b[38;5;5;58;5;1m{PLACEHOLDER}{PLACEHOLDER}\x1b[58;5;2m{PLACEHOLDER}{PLACEHOLDER}");
	feed(&mut t, text.as_bytes());
	let slots: Vec<_> = placeholders(&t).iter().map(|cell| cell.slot).collect();
	assert_eq!(slots, [(0, 0), (0, 1), (0, 0), (0, 1)]);
}

#[test]
fn images_stay_in_reverse_video() {
	let mut t = three_placements();
	assert_eq!(size_shown(&mut t, "38;5;5;58;5;2"), Some((2, 1)));
	feed(&mut t, b"\x1b[2;1H\x1b[31;42mx\x1b[m\x1b[?5h");
	let frame = shown(&t);
	assert_eq!(frame.placeholders.len(), 1);
	// Where the image is transparent, the reversed background shows.
	assert_eq!(frame.row(0)[0].bg, t.default_fg);
	let text = &frame.row(1)[0];
	assert_eq!((text.fg, text.bg), (t.palette[2], t.palette[1]));
	feed(&mut t, b"\x1b[?5l");
	let frame = shown(&t);
	assert_eq!(frame.placeholders.len(), 1);
	assert_eq!(frame.row(0)[0].bg, t.default_bg);
}

#[test]
fn a_virtual_placement_shows_only_its_source_rectangle() {
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=5,q=2", 40, 40);
	feed(
		&mut t,
		b"\x1b_Ga=p,U=1,i=5,x=10,y=20,w=20,h=10,c=2,r=2,q=2\x1b\\",
	);
	feed(&mut t, format!("\x1b[38;5;5m{PLACEHOLDER}").as_bytes());
	let cell = placeholders(&t).remove(0);
	let placement = cell.placement((10, 20));
	let source = Rect {
		x: 10,
		y: 20,
		width: 20,
		height: 10,
	};
	assert_eq!(placement.source, source);
	// 20×10 pixels fit 20×40 as they are, centered.
	assert_eq!(
		placement.extent,
		Extent::Pixels {
			width: 20,
			height: 10
		}
	);
	assert_eq!(placement.offset, (0, 15));
	// Another part of the image is drawn anew, though nothing else changed.
	feed(
		&mut t,
		b"\x1b_Ga=p,U=1,i=5,x=0,y=20,w=20,h=10,c=2,r=2,q=2\x1b\\",
	);
	let other = placeholders(&t).remove(0);
	assert!(!cell.same(&other) && other.same(&other.clone()));
}

#[test]
fn a_virtual_placement_covers_the_cells_asked_for_whatever_its_offset() {
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=5,q=2", 40, 40);
	for (control, cells) in [
		("c=2,r=2,X=5,Y=5", (2, 2)),
		("c=3", (3, 2)),
		("r=1", (2, 1)),
		("", (4, 2)),
		("w=11,h=21", (2, 2)),
	] {
		feed(
			&mut t,
			format!("\x1b_Ga=p,U=1,i=5,q=2,{control}\x1b\\").as_bytes(),
		);
		assert_eq!(size_shown(&mut t, "38;5;5"), Some(cells), "{control}");
	}
}

#[test]
fn an_image_id_that_equals_a_theme_color_survives_a_theme_change() {
	let mut t = terminal(20, 10);
	let id = t.default_fg;
	send(&mut t, &format!("a=T,U=1,i={id},q=2"), 10, 20);
	let [_, r, g, b] = id.to_be_bytes();
	feed(
		&mut t,
		format!("\x1b[38;2;{r};{g};{b}m{PLACEHOLDER}x").as_bytes(),
	);
	assert_eq!(placeholders(&t).len(), 1);
	feed(&mut t, b"\x1b]10;rgb:12/34/56\x1b\\");
	let frame = shown(&t);
	assert_eq!(frame.placeholders.len(), 1);
	assert_eq!(frame.row(0)[1].fg, 0x12_3456, "text takes the new color");
}

#[test]
fn a_repeated_placeholder_continues_the_same_placement() {
	let mut t = terminal(20, 10);
	send(&mut t, "a=t,i=5,q=2", 30, 20);
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=1,c=3,r=1,q=2\x1b\\");
	feed(&mut t, b"\x1b_Ga=p,U=1,i=5,p=2,c=1,r=1,q=2\x1b\\");
	// REP prints the last character again, in the current colors.
	feed(
		&mut t,
		format!("\x1b[38;5;5;58;5;1m{PLACEHOLDER}\x1b[2b").as_bytes(),
	);
	let slots: Vec<_> = placeholders(&t)
		.iter()
		.map(|cell| (cell.slot, cell.cells))
		.collect();
	assert_eq!(
		slots,
		[((0, 0), (3, 1)), ((0, 1), (3, 1)), ((0, 2), (3, 1))]
	);
}
