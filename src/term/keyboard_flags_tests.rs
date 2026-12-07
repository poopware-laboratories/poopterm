//! The kitty keyboard protocol's progressive enhancement flags: set with
//! `CSI = flags ; mode u`, pushed with `CSI > flags u`, popped with
//! `CSI < n u` and queried with `CSI ? u`, one stack per screen.
use super::keyboard_flags::{KeyboardFlags, MAX_KEYBOARD_STACK};
use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 5, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn send(term: &mut Term, bytes: &str) {
	Parser::new().advance(term, bytes.as_bytes());
}

/// The flags the program last set, every defined bit, supported or not.
fn flags(term: &Term) -> u8 {
	term.keyboard_flags.current()
}

fn replies(term: &mut Term) -> String {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

#[test]
fn flags_start_off_and_the_query_says_so() {
	let mut t = terminal();
	assert_eq!(flags(&t), 0);
	assert!(!t.keyboard_flags.disambiguate());
	send(&mut t, "\x1b[?u");
	assert_eq!(replies(&mut t), "\x1b[?0u");
}

#[test]
fn set_replaces_adds_or_removes_bits_by_mode() {
	let mut t = terminal();
	send(&mut t, "\x1b[=13u");
	assert_eq!(flags(&t), 13, "mode 1 is the default: replace");
	send(&mut t, "\x1b[=2;2u");
	assert_eq!(flags(&t), 15, "mode 2 sets the bits given");
	send(&mut t, "\x1b[=5;3u");
	assert_eq!(flags(&t), 10, "mode 3 resets the bits given");
	send(&mut t, "\x1b[=17;1u");
	assert_eq!(flags(&t), 17, "mode 1 resets the bits not given");
	send(&mut t, "\x1b[=0u");
	assert_eq!(flags(&t), 0, "CSI = 0 u clears every flag");
	send(&mut t, "\x1b[=u");
	assert_eq!(flags(&t), 0, "missing flags are zero");
}

#[test]
fn unknown_modes_and_undefined_bits_change_nothing() {
	let mut t = terminal();
	send(&mut t, "\x1b[=9u");
	send(&mut t, "\x1b[=31;4u\x1b[=31;99u");
	assert_eq!(flags(&t), 9, "modes past 3 are ignored");
	send(&mut t, "\x1b[=255u");
	assert_eq!(flags(&t), 31, "bits past 16 are not defined");
	send(&mut t, "\x1b[=99999999u");
	assert_eq!(flags(&t), 31, "huge values keep only the defined bits");
	assert_eq!(replies(&mut t), "", "setting never replies");
}

#[test]
fn the_query_reports_only_the_flags_keys_are_encoded_with() {
	// Disambiguation is supported; a program asking for more learns that
	// the rest is not, as the protocol's detection expects.
	let mut t = terminal();
	send(&mut t, "\x1b[=31u\x1b[?u");
	assert_eq!(replies(&mut t), "\x1b[?1u");
	send(&mut t, "\x1b[=30u\x1b[?u");
	assert_eq!(replies(&mut t), "\x1b[?0u");
	assert!(!t.keyboard_flags.disambiguate());
	send(&mut t, "\x1b[=1u\x1b[?u");
	assert_eq!(replies(&mut t), "\x1b[?1u");
	assert!(t.keyboard_flags.disambiguate());
}

#[test]
fn push_saves_the_flags_and_pop_brings_them_back() {
	let mut t = terminal();
	send(&mut t, "\x1b[=1u\x1b[>9u");
	assert_eq!(flags(&t), 9);
	send(&mut t, "\x1b[>u");
	assert_eq!(flags(&t), 0, "pushed flags default to zero");
	send(&mut t, "\x1b[<u");
	assert_eq!(flags(&t), 9, "pop defaults to one entry");
	send(&mut t, "\x1b[<1u");
	assert_eq!(
		flags(&t),
		0,
		"emptying the stack resets even flags set before it"
	);
}

#[test]
fn set_changes_only_the_top_of_the_stack() {
	let mut t = terminal();
	send(&mut t, "\x1b[>1u\x1b[=8;2u");
	assert_eq!(flags(&t), 9);
	send(&mut t, "\x1b[<u");
	assert_eq!(flags(&t), 0, "the flags before the push");
}

#[test]
fn popping_several_entries_or_more_than_there_are_resets_every_flag() {
	let mut t = terminal();
	send(&mut t, "\x1b[>1u\x1b[>2u\x1b[>4u");
	send(&mut t, "\x1b[<2u");
	assert_eq!(flags(&t), 1);
	send(&mut t, "\x1b[>8u\x1b[<9u");
	assert_eq!(flags(&t), 0);
	send(&mut t, "\x1b[<u");
	assert_eq!(flags(&t), 0, "popping an empty stack leaves the flags off");
	// Set without a push, then a pop that empties the stack: all reset.
	send(&mut t, "\x1b[=1u\x1b[<u");
	assert_eq!(flags(&t), 0);
	// 0 cannot be told from a missing count: one entry, as the default.
	send(&mut t, "\x1b[>1u\x1b[>2u\x1b[<0u");
	assert_eq!(flags(&t), 1);
}

#[test]
fn a_full_stack_forgets_its_oldest_entry() {
	let mut t = terminal();
	// Push flags 1, 2, …; each push saves the flags before it.
	for n in 1..=MAX_KEYBOARD_STACK + 2 {
		send(&mut t, &format!("\x1b[>{}u", n % 32));
	}
	assert_eq!(t.keyboard_flags.depth(), MAX_KEYBOARD_STACK);
	let mut seen = vec![flags(&t)];
	for _ in 0..MAX_KEYBOARD_STACK {
		send(&mut t, "\x1b[<u");
		seen.push(flags(&t));
	}
	// The newest survive; the oldest (0, then 1 and 2) were evicted, so the
	// last pop empties the stack and resets every flag.
	let expected: Vec<u8> = (3..=MAX_KEYBOARD_STACK + 2)
		.rev()
		.map(|n| (n % 32) as u8)
		.collect();
	assert_eq!(seen[..MAX_KEYBOARD_STACK], expected[..]);
	assert_eq!(seen[MAX_KEYBOARD_STACK], 0);
}

#[test]
fn a_flood_of_pushes_stays_bounded() {
	let mut t = terminal();
	send(&mut t, &"\x1b[>1u".repeat(100_000));
	assert_eq!(t.keyboard_flags.depth(), MAX_KEYBOARD_STACK);
	assert_eq!(flags(&t), 1);
}

#[test]
fn each_screen_keeps_its_own_flags_and_stack() {
	let mut t = terminal();
	send(&mut t, "\x1b[>1u");
	send(&mut t, "\x1b[?1049h");
	assert_eq!(flags(&t), 0, "the alternate screen starts with its own");
	send(&mut t, "\x1b[>9u\x1b[>8u\x1b[?u");
	assert_eq!(replies(&mut t), "\x1b[?0u");
	send(&mut t, "\x1b[?1049l");
	assert_eq!(flags(&t), 1, "the main screen's flags are back");
	send(&mut t, "\x1b[<u");
	assert_eq!(flags(&t), 0, "and its stack: one entry, now popped");
	send(&mut t, "\x1b[?1049h");
	assert_eq!(flags(&t), 8, "the alternate screen's are kept too");
	send(&mut t, "\x1b[<u");
	assert_eq!(flags(&t), 9);
	send(&mut t, "\x1b[?47l\x1b[?47h\x1b[?1047l");
	assert_eq!(flags(&t), 0, "every alternate screen mode switches them");
}

#[test]
fn switching_to_the_screen_already_shown_keeps_the_flags() {
	let mut t = terminal();
	send(&mut t, "\x1b[=1u\x1b[?1049l");
	assert_eq!(flags(&t), 1);
	send(&mut t, "\x1b[?1049h\x1b[=8u\x1b[?1049h");
	assert_eq!(flags(&t), 8);
}

#[test]
fn a_full_reset_clears_both_screens_flags() {
	let mut t = terminal();
	send(&mut t, "\x1b[>1u\x1b[?1049h\x1b[>1u\x1bc");
	assert_eq!(flags(&t), 0);
	assert_eq!(t.keyboard_flags.depth(), 0);
	send(&mut t, "\x1b[?1049h");
	assert_eq!((flags(&t), t.keyboard_flags.depth()), (0, 0));
}

#[test]
fn sequences_split_across_reads_still_apply() {
	let mut t = terminal();
	let mut parser = Parser::new();
	for piece in ["\x1b[", "=", "1", ";", "2", "u", "\x1b[?", "u"] {
		parser.advance(&mut t, piece.as_bytes());
	}
	assert_eq!(flags(&t), 1);
	assert_eq!(replies(&mut t), "\x1b[?1u");
}

#[test]
fn other_intermediates_and_extra_parameters_do_not_touch_the_flags() {
	let mut t = terminal();
	send(&mut t, "\x1b[=1u");
	// `CSI u` restores the cursor (SCORC); `CSI ? 5 u` is no query.
	send(&mut t, "\x1b[u\x1b[$u\x1b[ u");
	assert_eq!(flags(&t), 1);
	send(&mut t, "\x1b[?5u");
	assert_eq!(replies(&mut t), "");
}

#[test]
fn the_flags_type_works_on_its_own() {
	let mut k = KeyboardFlags::default();
	k.set(3, 1);
	k.push(4);
	k.set(16, 2);
	assert_eq!((k.current(), k.depth()), (20, 1));
	k.push(5);
	k.pop(0);
	assert_eq!((k.current(), k.depth()), (5, 2), "zero entries pop none");
	k.pop(1);
	assert_eq!((k.current(), k.depth()), (20, 1));
	k.pop(1);
	assert_eq!(
		(k.current(), k.depth()),
		(0, 0),
		"emptying the stack resets"
	);
	k.set(7, 0);
	assert_eq!(k.current(), 0, "mode 0 is no mode here; the parser maps it");
}

#[test]
fn mode_zero_is_the_default_mode_replace() {
	// The tokenizer cannot tell 0 from a missing mode, so both replace.
	let mut t = terminal();
	send(&mut t, "\x1b[=12u\x1b[=5;0u");
	assert_eq!(flags(&t), 5);
	send(&mut t, "\x1b[=2;u");
	assert_eq!(flags(&t), 2, "an empty mode is mode 1 too");
}

#[test]
fn the_query_with_a_zero_parameter_is_still_the_query() {
	let mut t = terminal();
	send(&mut t, "\x1b[=1u\x1b[?0u");
	assert_eq!(replies(&mut t), "\x1b[?1u");
	send(&mut t, "\x1b[?1u\x1b[?0;2u");
	assert_eq!(replies(&mut t), "", "parameters make it something else");
}

#[test]
fn the_reply_uses_eight_bit_controls_after_s8c1t() {
	let mut t = terminal();
	send(&mut t, "\x1b G\x1b[=1u\x1b[?u");
	assert_eq!(t.responses, [b"\xc2\x9b?1u".to_vec()]);
}

#[test]
fn each_query_gets_its_own_reply_in_order() {
	let mut t = terminal();
	send(&mut t, "\x1b[?u\x1b[>1u\x1b[?u\x1b[<u\x1b[?u");
	assert_eq!(t.responses.len(), 3);
	assert_eq!(replies(&mut t), "\x1b[?0u\x1b[?1u\x1b[?0u");
}

#[test]
fn pushes_keep_only_the_defined_bits() {
	let mut t = terminal();
	send(&mut t, "\x1b[>65535u");
	assert_eq!(flags(&t), 31);
	send(&mut t, "\x1b[>32u");
	assert_eq!(flags(&t), 0, "bit 32 is not a flag");
	send(&mut t, "\x1b[<u");
	assert_eq!(flags(&t), 31);
}

#[test]
fn a_huge_pop_count_empties_the_stack_without_overflowing() {
	let mut k = KeyboardFlags::default();
	k.push(1);
	k.push(2);
	k.pop(u32::MAX);
	assert_eq!((k.current(), k.depth()), (0, 0));
	let mut t = terminal();
	send(&mut t, "\x1b[>1u\x1b[<65535u");
	assert_eq!((flags(&t), t.keyboard_flags.depth()), (0, 0));
}

#[test]
fn eviction_drops_the_oldest_saved_flags_first() {
	let mut k = KeyboardFlags::default();
	for flags in 0..MAX_KEYBOARD_STACK as u32 {
		k.push(flags);
	}
	assert_eq!(
		k.depth(),
		MAX_KEYBOARD_STACK,
		"full: the first push saved 0"
	);
	k.push(31);
	assert_eq!(k.depth(), MAX_KEYBOARD_STACK);
	k.pop(1);
	assert_eq!(k.current(), (MAX_KEYBOARD_STACK - 1) as u8);
	// The bottom entry is now what the second push saved, not the first.
	k.pop(MAX_KEYBOARD_STACK as u32 - 2);
	assert_eq!((k.current(), k.depth()), (1, 1));
}

#[test]
fn the_flags_on_the_alternate_screen_do_not_leak_when_a_program_dies_there() {
	// A program pushes on entering and is killed before it pops: the shell
	// back on the main screen gets plain keys.
	let mut t = terminal();
	send(&mut t, "\x1b[?1049h\x1b[>1u\x1b[?1049l");
	assert!(!t.keyboard_flags.disambiguate());
	send(&mut t, "\x1b[?u");
	assert_eq!(replies(&mut t), "\x1b[?0u");
}

#[test]
fn the_screens_swap_their_flags_with_every_alternate_screen_mode() {
	for (enter, leave) in [
		("47", "47"),
		("1047", "1047"),
		("1049", "1049"),
		("47", "1049"),
	] {
		let mut t = terminal();
		send(&mut t, "\x1b[=1u");
		send(&mut t, &format!("\x1b[?{enter}h\x1b[=8u"));
		assert_eq!(flags(&t), 8, "entering with {enter}");
		send(&mut t, &format!("\x1b[?{leave}l"));
		assert_eq!(flags(&t), 1, "leaving with {leave}");
	}
}
