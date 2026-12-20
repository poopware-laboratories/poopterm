//! Character set tables and the designation and shift state, without a
//! terminal.
use super::*;

fn mapped(set: Charset, ascii: &str) -> String {
	ascii.chars().map(|c| set.map(c, false)).collect()
}

#[test]
fn ascii_maps_to_itself() {
	let all: String = (' '..='~').collect();
	assert_eq!(mapped(Charset::Ascii, &all), all);
}

#[test]
fn the_british_set_differs_only_at_the_number_sign() {
	let all: String = (' '..='~').collect();
	assert_eq!(mapped(Charset::Uk, &all), all.replace('#', "£"));
}

#[test]
fn dec_supplemental_follows_the_vt220_table() {
	assert_eq!(mapped(Charset::DecSupplemental, "!\"#%'"), "¡¢£¥§");
	assert_eq!(mapped(Charset::DecSupplemental, "(W]w}"), "¤ŒŸœÿ");
	assert_eq!(mapped(Charset::DecSupplemental, "@AGQ_`g"), "ÀÁÇÑßàç");
	assert_eq!(mapped(Charset::DecSupplemental, "015<=?"), "°±µ¼½¿");
	// Where Latin-1 has ¤ ¦ ¬ SHY ® ¯ ´ ¸ ¾ Ð Þ ð þ, DEC leaves blanks.
	assert_eq!(
		mapped(Charset::DecSupplemental, "$&,-./48>P^p~"),
		" ".repeat(13)
	);
}

#[test]
fn dec_technical_follows_its_table() {
	assert_eq!(mapped(Charset::DecTechnical, "!\"#/0"), "⎷┌─⎨⎬");
	assert_eq!(mapped(Charset::DecTechnical, "<=>?"), "≤≠≥∫");
	assert_eq!(mapped(Charset::DecTechnical, "@DLOPSVW"), "∴ΔΛ≡ΠΣ√Ω");
	assert_eq!(mapped(Charset::DecTechnical, "`ahjtv"), "¬αηθτƒ");
	assert_eq!(mapped(Charset::DecTechnical, "{|}~"), "←↑→↓");
	// Pieces of the large sigma and empty positions.
	for c in "123456789:;RTUmu".chars() {
		assert_eq!(Charset::DecTechnical.map(c, false), MISSING, "{c:?}");
	}
	assert_eq!(Charset::DecTechnical.map(' ', false), ' ');
}

#[test]
fn latin1_is_the_upper_half_space_included() {
	assert_eq!(mapped(Charset::Latin1, " !A`a~"), "\u{a0}¡Áàáþ");
	assert!(Charset::Latin1.is_wide());
	assert!(!Charset::DecSupplemental.is_wide());
}

#[test]
fn ninety_four_character_sets_keep_space_and_anything_past_ascii() {
	for set in [
		Charset::DecSpecial,
		Charset::Uk,
		Charset::DecSupplemental,
		Charset::DecTechnical,
	] {
		assert_eq!(mapped(set, " é猫\u{7f}"), " é猫\u{7f}", "{set:?}");
	}
	assert_eq!(Charset::Latin1.map('é', false), 'é');
}

#[test]
fn designators_name_the_sets_and_round_trip() {
	for set in [
		Charset::Ascii,
		Charset::DecSpecial,
		Charset::Uk,
		Charset::DecSupplemental,
		Charset::DecTechnical,
		Charset::Latin1,
	] {
		let designator = set.designator().as_bytes();
		let (&last, intermediates) = designator.split_last().unwrap();
		assert_eq!(
			Charset::named(intermediates, last, set.is_wide()),
			Some(set)
		);
	}
	assert_eq!(
		Charset::named(b"", b'<', false),
		Some(Charset::DecSupplemental)
	);
}

#[test]
fn sets_this_terminal_lacks_are_not_named() {
	for (intermediates, last, wide) in [
		(&b"\""[..], b'?', false),
		(b"%", b'6', false),
		(b"", b'4', false),
		(b"", b'B', true),
		(b"", b'0', true),
		(b"", b'A', true),
		(b"%", b'5', true),
	] {
		let named = Charset::named(intermediates, last, wide);
		assert!(
			named.is_none() || named == Some(Charset::Latin1),
			"{intermediates:?} {last}"
		);
	}
	assert_eq!(Charset::named(b"", b'A', true), Some(Charset::Latin1));
}

#[test]
fn designation_picks_the_set_from_its_intermediate() {
	let mut charsets = Charsets::default();
	assert!(charsets.designate(b"(", b'0', None));
	assert!(charsets.designate(b")", b'A', None));
	assert!(charsets.designate(b"*%", b'5', None));
	assert!(charsets.designate(b"+", b'>', None));
	use Charset::*;
	assert_eq!(
		charsets.sets,
		[DecSpecial, Uk, DecSupplemental, DecTechnical]
	);
	assert!(charsets.designate(b"/", b'A', None));
	assert_eq!(charsets.sets[3], Latin1);
}

#[test]
fn g0_has_no_96_character_form_and_unknown_sets_change_nothing() {
	let mut charsets = Charsets::default();
	charsets.designate(b"*", b'0', None);
	assert!(
		charsets.designate(b"*\"", b'?', None),
		"DEC Greek is an SCS, unknown here"
	);
	assert!(
		charsets.designate(b".", b'B', None),
		"Latin-2 is unknown here"
	);
	assert_eq!(charsets.sets[2], Charset::DecSpecial);
	assert!(!charsets.designate(b",", b'A', None), "no G0 for 96 sets");
	assert!(!charsets.designate(b"", b'A', None));
	assert!(!charsets.designate(b"#", b'8', None));
	assert_eq!(charsets.sets[0], Charset::Ascii);
}

#[test]
fn defaults_are_ascii_with_g0_in_gl_and_g2_in_gr() {
	let charsets = Charsets::default();
	assert_eq!(charsets.sets, [Charset::Ascii; 4]);
	assert_eq!(
		(charsets.gl, charsets.gr, charsets.single_shift),
		(0, 2, None)
	);
	assert!(!charsets.translates());
}

#[test]
fn a_single_shift_translates_one_character() {
	let mut charsets = Charsets::default();
	charsets.designate(b"*", b'0', None);
	charsets.single_shift = Some(2);
	assert!(charsets.translates());
	assert_eq!(charsets.translate('q', false), '─');
	assert!(!charsets.translates());
	assert_eq!(charsets.translate('q', false), 'q');
}

#[test]
fn a_single_shift_beats_the_locked_set_once() {
	let mut charsets = Charsets::default();
	charsets.designate(b"(", b'A', None);
	charsets.designate(b"+", b'>', None);
	charsets.single_shift = Some(3);
	assert_eq!(charsets.translate('#', false), '─');
	assert_eq!(charsets.translate('#', false), '£');
	assert!(charsets.translates(), "G0 is still British");
}

#[test]
fn dec_supplemental_is_latin1_everywhere_dec_did_not_change() {
	let changed = "$&(,-./48>PW]^pw}~";
	for c in '!'..='~' {
		if !changed.contains(c) {
			let latin1 = char::from(c as u8 + 0x80);
			assert_eq!(Charset::DecSupplemental.map(c, false), latin1, "{c:?}");
		}
	}
}

#[test]
fn dec_technical_has_a_character_or_the_marker_at_every_position() {
	let mapped: Vec<char> = ('!'..='~')
		.map(|c| Charset::DecTechnical.map(c, false))
		.collect();
	assert_eq!(mapped.len(), 94);
	assert!(
		mapped.iter().all(|c| !c.is_ascii()),
		"no ASCII leaks through"
	);
	let mut defined: Vec<char> = mapped.into_iter().filter(|&c| c != MISSING).collect();
	assert_eq!(defined.len(), 94 - 16);
	defined.sort_unstable();
	defined.dedup();
	assert_eq!(defined.len(), 94 - 16, "no character appears twice");
}

#[test]
fn dec_technical_greek_letters_sit_where_the_table_puts_them() {
	let capitals = [
		('D', 'Δ'),
		('F', 'Φ'),
		('G', 'Γ'),
		('J', 'Θ'),
		('L', 'Λ'),
		('P', 'Π'),
		('Q', 'Ψ'),
		('S', 'Σ'),
		('W', 'Ω'),
		('X', 'Ξ'),
		('Y', 'Υ'),
	];
	let small = [
		('a', 'α'),
		('b', 'β'),
		('c', 'χ'),
		('d', 'δ'),
		('e', 'ε'),
		('f', 'φ'),
		('g', 'γ'),
		('h', 'η'),
		('i', 'ι'),
		('j', 'θ'),
		('k', 'κ'),
		('l', 'λ'),
		('n', 'ν'),
		('p', 'π'),
		('q', 'ψ'),
		('r', 'ρ'),
		('s', 'σ'),
		('t', 'τ'),
		('w', 'ω'),
		('x', 'ξ'),
		('y', 'υ'),
		('z', 'ζ'),
	];
	for (c, greek) in capitals.into_iter().chain(small) {
		assert_eq!(Charset::DecTechnical.map(c, false), greek, "{c:?}");
	}
}

#[test]
fn dec_technical_math_and_box_pieces() {
	let pieces = [
		('$', '⌠'),
		('%', '⌡'),
		('&', '│'),
		('\'', '⎡'),
		('(', '⎣'),
		(')', '⎤'),
		('*', '⎦'),
		('+', '⎛'),
		(',', '⎝'),
		('-', '⎞'),
		('.', '⎠'),
		('A', '∝'),
		('B', '∞'),
		('C', '÷'),
		('E', '∇'),
		('H', '∼'),
		('I', '≃'),
		('K', '×'),
		('M', '⇔'),
		('N', '⇒'),
		('Z', '⊂'),
		('[', '⊃'),
		('\\', '∩'),
		(']', '∪'),
		('^', '∧'),
		('_', '∨'),
		('o', '∂'),
		('v', 'ƒ'),
	];
	for (c, shown) in pieces {
		assert_eq!(Charset::DecTechnical.map(c, false), shown, "{c:?}");
	}
}

#[test]
fn latin1_maps_every_position_to_the_upper_half() {
	for c in ' '..='~' {
		assert_eq!(
			u32::from(Charset::Latin1.map(c, false)),
			u32::from(c) + 0x80,
			"{c:?}"
		);
	}
}

#[test]
fn only_the_known_96_character_set_is_wide() {
	for set in [
		Charset::Ascii,
		Charset::DecSpecial,
		Charset::Uk,
		Charset::DecSupplemental,
		Charset::DecTechnical,
	] {
		assert!(!set.is_wide(), "{set:?}");
	}
}

#[test]
fn single_shifts_survive_locking_shifts() {
	let mut charsets = Charsets::default();
	charsets.designate(b"*", b'0', None);
	charsets.designate(b")", b'>', None);
	charsets.single_shift = Some(2);
	charsets.gl = 1;
	assert_eq!(charsets.translate('q', false), '─');
	assert_eq!(charsets.translate('a', false), 'α');
}

#[test]
fn designating_ascii_into_gl_stops_translating() {
	let mut charsets = Charsets::default();
	charsets.designate(b"(", b'0', None);
	assert!(charsets.translates());
	charsets.designate(b"(", b'B', None);
	assert!(!charsets.translates());
	charsets.designate(b")", b'0', None);
	assert!(!charsets.translates(), "G1 is not in GL");
	charsets.gl = 1;
	assert!(charsets.translates());
}

#[test]
fn intermediates_after_the_set_selector_name_the_set() {
	let mut charsets = Charsets::default();
	assert!(charsets.designate(b"(%", b'5', None));
	assert_eq!(charsets.sets[0], Charset::DecSupplemental);
	assert!(
		charsets.designate(b"(%%", b'5', None),
		"still an SCS, for no known set"
	);
	assert!(
		charsets.designate(b"( ", b'0', None),
		"still an SCS, for no known set"
	);
	assert_eq!(charsets.sets[0], Charset::DecSupplemental);
}

const NATIONAL: [Charset; 9] = [
	Charset::Finnish,
	Charset::French,
	Charset::FrenchCanadian,
	Charset::German,
	Charset::Italian,
	Charset::NorwegianDanish,
	Charset::Spanish,
	Charset::Swedish,
	Charset::Swiss,
];

/// The twelve positions national sets may replace, as one string.
const POSITIONS: &str = "#@[\\]^_`{|}~";

fn national_mapped(set: Charset) -> String {
	POSITIONS.chars().map(|c| set.map(c, true)).collect()
}

#[test]
fn national_sets_follow_the_vt220_tables() {
	for (set, shown) in [
		(Charset::Finnish, "#@ÄÖÅÜ_éäöåü"),
		(Charset::French, "£à°ç§^_`éùè¨"),
		(Charset::FrenchCanadian, "#àâçêî_ôéùèû"),
		(Charset::German, "#§ÄÖÜ^_`äöüß"),
		(Charset::Italian, "£§°çé^_ùàòèì"),
		(Charset::NorwegianDanish, "#ÄÆØÅÜ_äæøåü"),
		(Charset::Spanish, "£§¡Ñ¿^_`°ñç~"),
		(Charset::Swedish, "#ÉÄÖÅÜ_éäöåü"),
		(Charset::Swiss, "ùàéçêîèôäöüû"),
	] {
		assert_eq!(national_mapped(set), shown, "{set:?}");
	}
}

#[test]
fn national_sets_change_only_the_twelve_positions() {
	for set in NATIONAL {
		for c in ' '..='~' {
			if !POSITIONS.contains(c) {
				assert_eq!(set.map(c, true), c, "{set:?} {c:?}");
			}
		}
	}
}

#[test]
fn national_sets_show_ascii_outside_national_mode() {
	for set in NATIONAL {
		let all: String = (' '..='~').collect();
		assert_eq!(
			all.chars().map(|c| set.map(c, false)).collect::<String>(),
			all,
			"{set:?}"
		);
	}
}

#[test]
fn national_mode_changes_no_other_set() {
	for set in [
		Charset::Ascii,
		Charset::DecSpecial,
		Charset::Uk,
		Charset::DecSupplemental,
		Charset::DecTechnical,
		Charset::Latin1,
	] {
		for c in ' '..='~' {
			assert_eq!(set.map(c, true), set.map(c, false), "{set:?} {c:?}");
		}
	}
}

#[test]
fn every_national_final_names_its_set() {
	for (finals, set) in [
		("C5", Charset::Finnish),
		("Rf", Charset::French),
		("Q9", Charset::FrenchCanadian),
		("K", Charset::German),
		("Y", Charset::Italian),
		("`E6", Charset::NorwegianDanish),
		("Z", Charset::Spanish),
		("H7", Charset::Swedish),
		("=", Charset::Swiss),
	] {
		for last in finals.bytes() {
			assert_eq!(
				Charset::named(b"", last, false),
				Some(set),
				"{}",
				last as char
			);
			assert_eq!(
				Charset::named(b"", last, true),
				None,
				"no 96-character {set:?}"
			);
		}
	}
}

#[test]
fn national_designators_round_trip_and_are_94_character_sets() {
	for set in NATIONAL {
		let designator = set.designator().as_bytes();
		let (&last, intermediates) = designator.split_last().unwrap();
		assert_eq!(Charset::named(intermediates, last, false), Some(set));
		assert!(!set.is_wide());
	}
}

#[test]
fn a_single_shift_into_a_national_set_follows_national_mode() {
	let mut charsets = Charsets::default();
	charsets.designate(b"*", b'K', None);
	charsets.single_shift = Some(2);
	assert_eq!(charsets.translate('{', false), '{');
	charsets.single_shift = Some(2);
	assert_eq!(charsets.translate('{', true), 'ä');
	assert_eq!(charsets.translate('{', true), '{', "G0 is still ASCII");
}

/// A loaded soft set named `designator`, of 96 characters when `wide`.
fn soft(designator: &[u8], wide: bool) -> SoftFont {
	let mut load = super::super::soft_font::Loader::new([1, 1, 0, 5, 0, 2, 16, u16::from(wide)])
		.expect("legal parameters");
	load.put(designator);
	load.finish(None).expect("a named set")
}

#[test]
fn a_94_character_soft_set_maps_only_the_ascii_graphics() {
	for national in [false, true] {
		assert_eq!(Charset::Soft94.map('!', national), soft_char(1));
		assert_eq!(Charset::Soft94.map('~', national), soft_char(94));
		assert_eq!(Charset::Soft94.map(' ', national), ' ');
		assert_eq!(Charset::Soft94.map('\u{7f}', national), '\u{7f}');
		assert_eq!(Charset::Soft94.map('é', national), 'é');
	}
}

#[test]
fn a_96_character_soft_set_maps_space_through_delete() {
	assert_eq!(Charset::Soft96.map(' ', false), soft_char(0));
	assert_eq!(Charset::Soft96.map('~', false), soft_char(94));
	assert_eq!(Charset::Soft96.map('\u{7f}', false), soft_char(95));
	assert_eq!(Charset::Soft96.map('\u{80}', false), '\u{80}');
	assert_eq!(Charset::Soft96.map('\u{1f}', false), '\u{1f}');
	assert!(Charset::Soft96.is_wide() && !Charset::Soft94.is_wide());
}

#[test]
fn a_soft_set_takes_over_only_the_built_in_name_of_its_size() {
	let narrow = soft(b"A", false);
	assert_eq!(
		Charset::designated(b"", b'A', false, Some(&narrow)),
		Some(Charset::Soft94)
	);
	assert_eq!(
		Charset::designated(b"", b'A', true, Some(&narrow)),
		Some(Charset::Latin1)
	);
	let wide = soft(b"A", true);
	assert_eq!(
		Charset::designated(b"", b'A', true, Some(&wide)),
		Some(Charset::Soft96)
	);
	assert_eq!(
		Charset::designated(b"", b'A', false, Some(&wide)),
		Some(Charset::Uk)
	);
	assert_eq!(
		Charset::designated(b"", b'A', false, None),
		Some(Charset::Uk)
	);
}

#[test]
fn a_soft_set_name_needs_its_intermediates_too() {
	let font = soft(b"%5", false);
	let named = |intermediates: &[u8]| Charset::designated(intermediates, b'5', false, Some(&font));
	assert_eq!(named(b"%"), Some(Charset::Soft94));
	assert_eq!(named(b""), Some(Charset::Finnish));
	assert_eq!(named(b"\""), None);
}

#[test]
fn every_designating_intermediate_takes_the_soft_set() {
	let (narrow, wide) = (soft(b" @", false), soft(b" @", true));
	for (which, g, font, set) in [
		(b'(', 0, &narrow, Charset::Soft94),
		(b')', 1, &narrow, Charset::Soft94),
		(b'*', 2, &narrow, Charset::Soft94),
		(b'+', 3, &narrow, Charset::Soft94),
		(b'-', 1, &wide, Charset::Soft96),
		(b'.', 2, &wide, Charset::Soft96),
		(b'/', 3, &wide, Charset::Soft96),
	] {
		let mut charsets = Charsets::default();
		assert!(charsets.designate(&[which, b' '], b'@', Some(font)));
		assert_eq!(charsets.sets[g], set, "{}", char::from(which));
	}
}
