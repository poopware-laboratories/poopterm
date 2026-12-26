//! Limits on what kitty graphics commands may ask for: chains of relative
//! placements, computed sizes, and how many placements are kept.
use super::kitty_tests::{feed, replies, send, terminal};
use crate::{
	graphics::{MAX_CELLS, kitty::PLACEHOLDER},
	term::{Frame, Term, kitty::MAX_PLACEMENTS},
};

/// The placement ids of image `image`, oldest first.
fn placed(term: &Term, image: u32) -> Vec<u32> {
	let ids = term.images.iter().filter_map(|placement| placement.kitty);
	ids
		.filter(|id| id.image == image)
		.map(|id| id.placement)
		.collect()
}

#[test]
fn a_placement_left_as_its_own_parent_is_not_followed_forever() {
	let mut t = terminal(20, 8);
	send(&mut t, "a=t,i=1,q=2", 1, 1);
	// Two unnamed placements, the second relative to the first; deleting the
	// first leaves one that names itself.
	feed(
		&mut t,
		b"\x1b_Ga=p,i=1,q=2,C=1\x1b\\\x1b_Ga=p,i=1,P=1,H=5,q=2\x1b\\",
	);
	feed(&mut t, b"\x1b_Ga=d,d=p,x=1,y=1\x1b\\");
	feed(&mut t, b"\x1b_Ga=p,i=1,P=1\x1b\\after");
	assert_eq!(replies(&mut t).len(), 1);
	assert_eq!(t.cx, 5, "the text after it is still read");
}

#[test]
fn a_computed_side_is_as_limited_as_one_given() {
	let mut t = terminal(20, 8);
	t.scrollback_limit = 10_000;
	send(&mut t, "a=t,i=1,q=2", 1, 5000);
	send(&mut t, "a=t,i=2,q=2", 5000, 1);
	let cell = t.cell_size();
	for (control, cells) in [
		("i=1,c=1", (1, 2500)),
		("i=1,c=2", (2, MAX_CELLS)),
		("i=1,c=4096", (MAX_CELLS, MAX_CELLS)),
		("i=1,c=4294967295", (MAX_CELLS, MAX_CELLS)),
		("i=2,r=1", (MAX_CELLS, 1)),
		("i=2,r=4096", (MAX_CELLS, MAX_CELLS)),
		("i=1,c=4096,r=4097", (MAX_CELLS, MAX_CELLS)),
	] {
		feed(
			&mut t,
			format!("\x1b_Ga=p,p=1,q=2,C=1,{control}\x1b\\").as_bytes(),
		);
		let placement = t.images.last().unwrap();
		assert_eq!(placement.cells(cell), cells, "{control}");
	}
	// So one short command cannot ask for more line feeds than that.
	feed(&mut t, b"\x1b[8;1H\x1b_Ga=p,i=1,p=1,q=2,c=4096\x1b\\");
	assert_eq!(t.images.last().unwrap().row, 8 - MAX_CELLS as isize);
	assert_eq!(t.scrollback.len(), MAX_CELLS - 1);
}

#[test]
fn a_virtual_placement_has_a_computed_side_as_limited() {
	let mut t = terminal(20, 8);
	send(&mut t, "a=t,i=1,q=2", 1, 5000);
	feed(&mut t, b"\x1b_Ga=p,U=1,i=1,c=4096,q=2\x1b\\");
	feed(&mut t, format!("\x1b[38;5;1m{PLACEHOLDER}").as_bytes());
	let mut frame = Frame::default();
	t.snapshot(&mut frame);
	assert_eq!(frame.placeholders[0].cells, (MAX_CELLS, MAX_CELLS));
}

#[test]
fn the_oldest_placements_go_once_there_are_too_many() {
	let mut t = terminal(20, 8);
	send(&mut t, "a=t,i=1,q=2", 1, 1);
	send(&mut t, "a=T,i=2,p=1,q=2,C=1", 1, 1);
	// Placed right after it, image 2's second placement hangs from the first.
	feed(&mut t, b"\x1b_Ga=p,i=2,p=2,P=2,Q=1,q=2\x1b\\");
	let mut puts = String::new();
	for id in 3..=MAX_PLACEMENTS {
		puts += &format!("\x1b_Ga=p,i=1,p={id},q=2,C=1\x1b\\");
	}
	feed(&mut t, puts.as_bytes());
	assert_eq!(t.images.len(), MAX_PLACEMENTS);
	assert_eq!(placed(&t, 2), [1, 2]);
	// Placing one of them again adds none.
	feed(&mut t, b"\x1b_Ga=p,i=1,p=3,q=2,C=1\x1b\\");
	assert_eq!(placed(&t, 2), [1, 2]);
	// One more is one too many: the oldest goes, and its child with it.
	feed(&mut t, b"\x1b_Ga=p,i=1,p=1,C=1\x1b\\");
	assert_eq!(replies(&mut t), ["\x1b_Gi=1,p=1;OK\x1b\\"]);
	assert_eq!(placed(&t, 2), [0; 0]);
	assert_eq!(placed(&t, 1)[0], 4);
	assert_eq!(*placed(&t, 1).last().unwrap(), 1);
	assert_eq!(t.images.len(), MAX_PLACEMENTS - 1);
}

#[test]
fn sixel_images_do_not_count_against_kitty_placements() {
	let mut t = terminal(20, 8);
	feed(&mut t, b"\x1bPq#0;2;100;0;0#0~\x1b\\");
	send(&mut t, "a=t,i=1,q=2", 1, 1);
	let puts = "\x1b_Ga=p,i=1,q=2,C=1\x1b\\".repeat(MAX_PLACEMENTS + 5);
	feed(&mut t, puts.as_bytes());
	let sixels = t.images.iter().filter(|image| image.kitty.is_none());
	assert_eq!(sixels.count(), 1);
	assert_eq!(placed(&t, 1).len(), MAX_PLACEMENTS);
}

#[test]
fn a_chain_as_deep_as_allowed_can_neither_grow_nor_close() {
	let mut t = terminal(20, 8);
	send(&mut t, "a=T,i=1,p=1,q=2,C=1", 1, 1);
	for id in 2..=9 {
		let parent = id - 1;
		feed(
			&mut t,
			format!("\x1b_Ga=p,i=1,p={id},P=1,Q={parent},q=1\x1b\\").as_bytes(),
		);
	}
	assert_eq!(replies(&mut t), [""; 0], "eight ancestors are fine");
	feed(
		&mut t,
		b"\x1b_Ga=p,i=1,p=10,P=1,Q=9\x1b\\\x1b_Ga=p,i=1,p=1,P=1,Q=9\x1b\\",
	);
	feed(&mut t, b"\x1b_Ga=p,i=1,P=1,Q=9\x1b\\");
	let codes: Vec<String> = replies(&mut t)
		.iter()
		.map(|reply| reply.split([';', ':']).nth(1).unwrap().to_owned())
		.collect();
	assert_eq!(codes, ["ETOODEEP", "ECYCLE", "ETOODEEP"]);
	assert_eq!(placed(&t, 1), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
}

#[test]
fn a_computed_side_follows_the_cell_size_up_to_the_limit() {
	let mut t = terminal(20, 8);
	send(&mut t, "a=t,i=1,q=2", 2, 300);
	feed(&mut t, b"\x1b_Ga=p,i=1,c=10,q=2,C=1\x1b\\");
	let placement = &t.images[0];
	// Ten cells wide, 150 times as high.
	assert_eq!(placement.size((10, 20)), (100, 15_000));
	assert_eq!(placement.cells((10, 20)), (10, 750));
	assert_eq!(placement.size((40, 20)), (400, 60_000));
	assert_eq!(placement.size((200, 20)), (2000, MAX_CELLS * 20));
	assert_eq!(placement.cells((200, 1)), (10, MAX_CELLS));
}
