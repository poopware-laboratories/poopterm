//! Differential tests: the parser must produce the same events as vte 0.15
//! for any byte stream, however it is split into reads.
use super::Parser;
use super::oracle_tests::{Event, Recorder, check, check_with, ours};
use crate::bench::corpus::Rng;

/// Pieces that exercise every state and transition, joined at random.
fn fragment(rng: &mut Rng, out: &mut Vec<u8>) {
	const PIECES: &[&[u8]] = &[
		b"hello world ",
		b"\x1b[?9h",
		b"\x1b[?69h\x1b[2;5s",
		b"\x1b[2'}\x1b6\x1b[ @",
		b"\x1b[?1005;1015h",
		b"\x1b[?1015$p",
		b"\x1b[",
		b"\x1b]",
		b"\x1bP",
		b"\x1b_",
		b"\x1bX",
		b"\x1b^",
		b"\x1b\\",
		b"\x1b(B",
		b"\x1b#8",
		b"\x1b !#M",
		b"\x1b7",
		b"\x1b[38:2::10:20:30m",
		b"\x1b[?2026h",
		b"\x1b[>4;2m",
		b"\x1b[>0;1t\x1b]2;6869\x1b\\\x1b[>T",
		b"\x1b[ q",
		b"\x1b[1;31#{\x1b[#}",
		b"\x1b[1\"q\x1b[?2J\x1b[?1K",
		b"\x1bV\x1bW\x1b[2J\x1b[K\x1b[3X",
		b"\x1b[1;2;3$|",
		b"\x1b[88;1;2;3;4$x\x1b[$z\x1b[2;2${\x1b[1;1;2;2;1;3;3;1$v\x1b[2*x",
		b"\x1b[1;1;2;3;1;4;22$r\x1b[2;2;3;3;0$t",
		b"\x1b[1;1;2;3#|\x1b[#|",
		b"\x1b*0\x1b+>\x1b(%5\x1b-A\x1bn\x1bo\x1b~\x1b}\x1b|\x1bN\x1bO",
		b"\x1b[?$p",
		b"\x1b[=13;2u\x1b[>9u\x1b[<2u\x1b[?u",
		b"\x1b[7;1;2;3;4;5*y\x1b[*y\x1b[65535*y",
		b"\x1b[2;1'z\x1b[1;3'{\x1b['|\x1b[1;2;3;4'w\x1b[0'z",
		b"\x1b]0;title\x07",
		b"\x1b]8;;http://x\x1b\\",
		b"\x1b]52;c;aGk=\x1b\\",
		b"\x1bP0;1;0q#0;2;0;0;0!10~-\x1b\\",
		b"\x1bP$q\"p\x1b\\",
		b"\x1b_Ga=T,f=32;AAAA\x1b\\",
		b"\xc3\xa9",
		b"\xe2\x94\x80",
		b"\xf0\x9f\x98\x80",
		b"\xe7\x8c\xab",
		b"\xc2\x85",
		b"\xc2\x9b",
		b"\xed\xa0\x80",
		b"\xc0\xaf",
		b"\xf4\x90\x80\x80",
		// The edges of each encoded length, of C1 and of the surrogates.
		b"\xc2\x9f",
		b"\xc2\xa0",
		b"\xdf\xbf",
		b"\xe0\xa0\x80",
		b"\xed\x9f\xbf",
		b"\xee\x80\x80",
		b"\xef\xbf\xbf",
		b"\xf0\x90\x80\x80",
		b"\xf4\x8f\xbf\xbf",
	];
	const BYTES: &[u8] = &[
		0x00, 0x07, 0x08, 0x0a, 0x0d, 0x18, 0x1a, 0x1b, 0x1c, 0x1f, b' ', b'0', b'9', b':', b';', b'<',
		b'?', b'!', b'$', b'@', b'm', b'~', b'\\', 0x7f, 0x80, 0x90, 0x9b, 0x9c, 0x9d, 0xa0, 0xbf,
		0xc2, 0xe2, 0xf0, 0xf5, 0xff,
	];
	match rng.below(10) {
		0..=4 => out.extend_from_slice(rng.pick(PIECES)),
		5..=7 => out.push(*rng.pick(BYTES)),
		8 => out.extend((0..rng.below(40)).map(|_| b'0' + rng.below(10) as u8)),
		_ => {
			// Long parameter lists overflow the parameter storage.
			for _ in 0..rng.below(40) {
				out.extend_from_slice(rng.pick(&[&b"1;"[..], b"22:", b"333", b";", b":"]));
			}
		}
	}
}

#[test]
fn matches_vte_on_random_streams_split_at_random() {
	let mut rng = Rng::new(0x5eed);
	for _ in 0..20_000 {
		let mut stream = Vec::new();
		for _ in 0..1 + rng.below(24) {
			fragment(&mut rng, &mut stream);
		}
		let mut splits: Vec<usize> = (0..rng.below(4))
			.map(|_| rng.below(stream.len() + 1))
			.collect();
		splits.sort_unstable();
		check(&stream, &[]);
		check(&stream, &splits);
	}
}

#[test]
fn matches_vte_when_every_byte_is_a_separate_read() {
	let mut rng = Rng::new(7);
	for _ in 0..2_000 {
		let mut stream = Vec::new();
		for _ in 0..1 + rng.below(12) {
			fragment(&mut rng, &mut stream);
		}
		let splits: Vec<usize> = (1..stream.len()).collect();
		check_with(&stream, &splits, true);
	}
}

#[test]
fn matches_vte_on_long_runs_across_vector_boundaries() {
	let mut stream = Vec::new();
	for len in [31, 32, 33, 63, 64, 65, 200] {
		stream.extend(std::iter::repeat_n(b'a', len));
		stream.extend_from_slice("é猫".as_bytes());
		stream.extend(std::iter::repeat_n(b'b', len));
		stream.extend_from_slice(b"\x1b]2;");
		stream.extend(std::iter::repeat_n(b't', len));
		stream.extend_from_slice(b"\x07\x1bPq");
		stream.extend(std::iter::repeat_n(b'~', len));
		stream.extend_from_slice(b"\x1b\\");
	}
	check(&stream, &[]);
	check(&stream, &[1, 33, 100, 500]);
}

/// Long Unicode runs take the SIMD validation path; a defect anywhere in
/// them must fall back to the same events as vte.
#[test]
fn matches_vte_with_defects_anywhere_in_long_unicode_runs() {
	let run = "Größe ελληνικά кириллица 日本語 😀 ".repeat(3);
	let defects: [&[u8]; 9] = [
		b"\xc2\x85",
		b"\xc2\x9b",
		b"\xed\xa0\x80",
		b"\xc0\xaf",
		b"\xf4\x90\x80\x80",
		b"\xe2\x94",
		b"\xff",
		b"\x80",
		b"\x1b[31m",
	];
	for defect in defects {
		for at in (0..=run.len()).filter(|&at| run.is_char_boundary(at)) {
			let mut stream = run.as_bytes()[..at].to_vec();
			stream.extend_from_slice(defect);
			stream.extend_from_slice(&run.as_bytes()[at..]);
			check(&stream, &[]);
			check(&stream, &[at, at + 1]);
			// A read ending inside the defect, then everything else.
			check(&stream, &[at + defect.len() / 2]);
		}
	}
}

#[test]
fn a_character_cut_by_a_read_inside_a_long_run_prints_once() {
	let run = "αβγδ€😀".repeat(12);
	for split in 0..=run.len() {
		let recorder = ours(run.as_bytes(), &[split]);
		check(run.as_bytes(), &[split]);
		let printed: String = recorder
			.events
			.iter()
			.filter_map(|event| match event {
				Event::Print(text) => Some(text.as_str()),
				_ => None,
			})
			.collect();
		assert_eq!(printed, run, "split at {split}");
	}
}

/// Text and controls in the order the parser reported them.
fn printed_and_executed(recorder: &Recorder) -> (String, Vec<u8>) {
	let (mut text, mut controls) = (String::new(), Vec::new());
	for event in &recorder.events {
		match event {
			Event::Print(printed) => text.push_str(printed),
			Event::Execute(byte) => controls.push(*byte),
			other => panic!("unexpected {other:?}"),
		}
	}
	(text, controls)
}

#[test]
fn every_encoded_c1_control_executes_at_every_block_edge() {
	let run = "日本語 ελληνικά ".repeat(6);
	let edges = (0..=run.len()).filter(|&at| run.is_char_boundary(at) && at % 32 < 4);
	for at in edges {
		for control in 0x80..=0x9fu32 {
			let encoded = char::from_u32(control).unwrap().to_string();
			let stream = [&run[..at], &encoded, &run[at..]].concat();
			check(stream.as_bytes(), &[]);
			let (text, controls) = printed_and_executed(&ours(stream.as_bytes(), &[]));
			assert_eq!(text, run, "U+{control:04X} at {at}");
			assert_eq!(controls, [control as u8]);
		}
	}
}

#[test]
fn every_printable_scalar_survives_reads_of_any_size() {
	let text: String = (0x20..=0x10ffff)
		.filter_map(char::from_u32)
		.filter(|ch| !('\u{7f}'..='\u{9f}').contains(ch))
		.collect();
	for read in [4093, 65_536] {
		let splits: Vec<_> = (read..text.len()).step_by(read).collect();
		let (printed, controls) = printed_and_executed(&ours(text.as_bytes(), &splits));
		assert!(printed == text, "reads of {read}");
		assert!(controls.is_empty());
	}
}

#[test]
fn a_defect_after_a_long_valid_prefix_prints_one_replacement() {
	let prefix = "日本語".repeat(20);
	for (defect, expected) in [
		(&b"\xff"[..], "\u{fffd}"),
		(b"\xed\xa0\xa0", "\u{fffd}\u{fffd}\u{fffd}"),
		(b"\xe6\x97", "\u{fffd}"),
		(b"\xf0\x9f\x98", "\u{fffd}"),
	] {
		let stream = [prefix.as_bytes(), defect, b"a"].concat();
		check(&stream, &[]);
		let (text, controls) = printed_and_executed(&ours(&stream, &[]));
		assert_eq!(text, format!("{prefix}{expected}a"), "{defect:x?}");
		assert!(controls.is_empty());
	}
}

#[test]
fn delivers_apc_strings_in_pieces() {
	let stream = b"a\x1b_Gi=1;AAAA\x1b\\b\x1b_x\x18c";
	for split in 0..stream.len() {
		let events = ours(stream, &[split]).events;
		assert_eq!(
			events,
			[
				Event::Print("a".into()),
				Event::Apc(b"Gi=1;AAAA".to_vec(), true),
				Event::Esc(vec![], false, b'\\'),
				Event::Print("b".into()),
				Event::Apc(b"x".to_vec(), false),
				Event::Execute(0x18),
				Event::Print("c".into()),
			],
			"split at {split}"
		);
	}
}

#[test]
fn oversized_osc_strings_are_dropped() {
	let mut stream = b"\x1b]0;".to_vec();
	stream.resize(super::MAX_OSC_BYTES + 10, b'x');
	stream.extend_from_slice(b"\x07\x1b]0;ok\x07");
	let events = ours(&stream, &[4096]).events;
	assert_eq!(
		events,
		[Event::Osc(vec![b"0".to_vec(), b"ok".to_vec()], true)]
	);
}

/// The x86-64-v3 variant must report exactly the baseline's events,
/// APC strings included, however the stream is split.
#[cfg(target_arch = "x86_64")]
#[test]
fn the_v3_variant_reports_the_same_events_as_the_baseline() {
	let Some(cpu) = crate::cpu::V3::detect() else {
		return;
	};
	let mut rng = Rng::new(0x3);
	for _ in 0..5_000 {
		let mut stream = Vec::new();
		for _ in 0..1 + rng.below(24) {
			fragment(&mut rng, &mut stream);
		}
		let mut cuts: Vec<usize> = (0..rng.below(4))
			.map(|_| rng.below(stream.len() + 1))
			.collect();
		cuts.sort_unstable();
		cuts.push(stream.len());
		let (mut baseline, mut v3) = (Recorder::default(), Recorder::default());
		let (mut baseline_parser, mut v3_parser) = (Parser::default(), Parser::default());
		let mut start = 0;
		for &end in &cuts {
			baseline_parser.advance_with(&mut baseline, &stream[start..end]);
			crate::cpu::run!(cpu, v3_parser.advance_with(&mut v3, &stream[start..end]));
			start = end;
		}
		assert_eq!(v3.events, baseline.events, "cut at {cuts:?}: {stream:?}");
	}
}

/// Runs the fuzzer's seed corpus through the same differential check, so
/// the dev-only target and its seeds cannot rot unnoticed (see `fuzz/`).
#[test]
fn fuzz_seed_corpus_matches_vte() {
	let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fuzz/corpus/tokenizer");
	let entries = std::fs::read_dir(dir).expect("fuzz seed corpus directory exists");
	let mut seeds = 0;
	for entry in entries.flatten() {
		seeds += 1;
		let stream = std::fs::read(entry.path()).expect("seed file is readable");
		check(&stream, &[]);
		if stream.len() <= 64 {
			let splits: Vec<usize> = (1..stream.len()).collect();
			check(&stream, &splits);
		}
	}
	assert!(seeds > 0, "fuzz seed corpus is present and non-empty");
}

mod malformed;
