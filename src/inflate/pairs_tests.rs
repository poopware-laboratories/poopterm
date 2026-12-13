//! Tests of decoding two literals per lookup: the paired table against
//! decoding the same bits one code at a time, and streams around the limits
//! of the fast loop against `miniz_oxide`.
use super::{
	LOOKUPS,
	huffman::{BASE, END, INVALID, KIND, LITERAL, Table, extra, length, literals_are_common, pair},
	huffman_tests::{canonical, complete},
	literal_or_length,
	tests::{LIMIT, Writer, agrees, dynamic, dynamic_block, miniz},
	zlib,
};
use crate::bench::corpus::Rng;

const SIZE: usize = 2048;
const PRIMARY: u32 = 11;

/// The table for these lengths, as it is built and with its literals paired.
fn tables(lengths: &[u8]) -> (Table<SIZE>, Table<SIZE>) {
	let (mut single, mut paired) = (Table::new(), Table::new());
	assert!(single.build(lengths, literal_or_length).is_some());
	assert!(paired.build(lengths, literal_or_length).is_some());
	paired.pair_literals();
	(single, paired)
}

/// Checks every entry of the paired primary table against decoding the same
/// bits with the single one, and returns how many entries hold two bytes.
fn check_pairs(lengths: &[u8]) -> usize {
	let (single, paired) = tables(lengths);
	let mut pairs = 0;
	for bits in 0..SIZE as u64 {
		let (first, entry) = (single.first(bits), paired.first(bits));
		let second = single.first(bits >> length(first));
		let used = length(first) + length(second);
		// The second code counts only if the index holds all of its bits.
		if first & KIND == LITERAL && second & KIND == LITERAL && used <= PRIMARY {
			assert_eq!(entry & KIND, LITERAL, "{bits:011b}");
			assert_eq!((extra(entry), length(entry)), (2, used), "{bits:011b}");
			assert_eq!(
				pair(entry),
				[pair(first)[0], pair(second)[0]],
				"{bits:011b}"
			);
			pairs += 1;
		} else {
			assert_eq!(entry, first, "{bits:011b}");
		}
	}
	pairs
}

#[test]
fn pairs_hold_what_two_lookups_decode() {
	let mut rng = Rng::new(71);
	let (mut some, mut none) = (0, 0);
	for _ in 0..300 {
		let codes = 2 + rng.below(284);
		match check_pairs(&complete(&mut rng, 286, codes)) {
			0 => none += 1,
			_ => some += 1,
		}
	}
	assert!(some > 100, "{some} codes with pairs, {none} without");
}

#[test]
fn pairs_fill_the_index_but_never_pass_it() {
	// Literals 0 and 1 have codes of `short` and `long` bits, as part of a
	// code of every length up to 15.
	let mut lengths = [0u8; 257];
	for (symbol, length) in lengths.iter_mut().take(15).enumerate() {
		*length = symbol as u8 + 1;
	}
	lengths[256] = 15;
	let (_, paired) = tables(&lengths);
	let sent = |symbol: u32| (1u64 << symbol) - 1;
	for first in 0..PRIMARY {
		for second in 0..PRIMARY {
			let entry = paired.first(sent(first) | sent(second) << (first + 1));
			let bits = first + 1 + second + 1;
			if bits <= PRIMARY {
				assert_eq!((extra(entry), length(entry)), (2, bits), "{first} {second}");
				assert_eq!(pair(entry), [first as u8, second as u8]);
			} else {
				assert_eq!(
					(extra(entry), length(entry)),
					(1, first + 1),
					"{first} {second}"
				);
				assert_eq!(pair(entry), [first as u8, 0]);
			}
		}
	}
}

#[test]
fn only_literals_are_paired() {
	// 'a' has one bit; the end, a length and 'b' share the rest.
	let mut lengths = [0u8; 258];
	lengths[usize::from(b'a')] = 1;
	lengths[usize::from(b'b')] = 2;
	lengths[256] = 3;
	lengths[257] = 3;
	let (single, paired) = tables(&lengths);
	let (a, b, end, match_3) = (0b0, 0b01, 0b011, 0b111);
	assert_eq!(pair(paired.first(a | a << 1)), *b"aa");
	assert_eq!(pair(paired.first(a | b << 1)), *b"ab");
	assert_eq!(pair(paired.first(b | a << 2)), *b"ba");
	// A literal before another kind stays alone, and so does the other kind
	// before a literal.
	for other in [end, match_3] {
		assert_eq!(paired.first(a | other << 1), single.first(a));
		assert_eq!(extra(paired.first(a | other << 1)), 1);
		assert_eq!(paired.first(other), single.first(other));
	}
	assert_eq!(paired.first(end) & KIND, END);
	assert_eq!(paired.first(match_3) & KIND, BASE);
	assert_eq!(paired.first(match_3) >> 16, 3);
}

#[test]
fn unassigned_codes_are_not_paired() {
	// One code only: its sibling is invalid, alone or after the literal.
	let mut lengths = [0u8; 257];
	lengths[7] = 1;
	let (_, paired) = tables(&lengths);
	assert_eq!(paired.first(0b1) & KIND, INVALID);
	assert_eq!(pair(paired.first(0b10)), [7, 0]);
	assert_eq!(extra(paired.first(0b10)), 1);
	assert_eq!((pair(paired.first(0)), extra(paired.first(0))), ([7, 7], 2));
	assert_eq!(check_pairs(&lengths), SIZE / 4);
}

/// The symbol and code length that each 15 bits of input start with, found
/// without a lookup table.
fn brute_force(lengths: &[u8]) -> Vec<Option<(usize, u32)>> {
	let mut symbols = vec![None; 1 << 15];
	for (symbol, code) in canonical(lengths).into_iter().enumerate() {
		let Some(code) = code else { continue };
		let length = u32::from(lengths[symbol]);
		let sent = (code.reverse_bits() >> (32 - length)) as usize;
		for slot in symbols[sent..].iter_mut().step_by(1 << length) {
			assert_eq!(*slot, None, "no code starts another");
			*slot = Some((symbol, length));
		}
	}
	symbols
}

/// Checks a table of `SIZE` entries decodes any input like `brute_force`.
fn check_table<const SIZE: usize>(table: &mut Table<SIZE>, lengths: &[u8]) {
	assert!(
		table
			.build(lengths, |symbol| (symbol as u32) << 16)
			.is_some()
	);
	for (bits, expected) in brute_force(lengths).into_iter().enumerate() {
		let entry = table.entry(bits as u64);
		let decoded = (entry & KIND != INVALID).then(|| ((entry >> 16) as usize, length(entry)));
		assert_eq!(decoded, expected, "{bits:015b} in {lengths:?}");
	}
}

#[test]
fn tables_of_every_size_decode_any_input() {
	let mut rng = Rng::new(72);
	let (mut large, mut middle, mut small) = (
		Table::<2048>::new(),
		Table::<256>::new(),
		Table::<128>::new(),
	);
	for _ in 0..40 {
		// Tables are reused, as they are from block to block.
		let codes = 2 + rng.below(285);
		check_table(&mut large, &complete(&mut rng, 286, codes));
		let codes = 2 + rng.below(29);
		check_table(&mut middle, &complete(&mut rng, 30, codes));
		check_table(&mut small, &complete(&mut rng, 19, 19));
	}
	// A code alone, for each length.
	for bits in 1..=15 {
		check_table(&mut large, &[0, 0, bits]);
		check_table(&mut middle, &[0, bits]);
		check_table(&mut small, &[bits]);
	}
}

#[test]
fn literals_are_common_from_an_eighth_of_the_code() {
	let share = |lengths: &[u8]| {
		let mut all = [0u8; 256];
		all[256 - lengths.len()..].copy_from_slice(lengths);
		literals_are_common(&all)
	};
	assert!(!share(&[]));
	assert!(share(&[1]));
	assert!(share(&[3]));
	assert!(!share(&[4]));
	assert!(share(&[4, 4]));
	assert!(!share(&[4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]));
	assert!(share(&[4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15]));
	// All 256 literals at 11 bits are an eighth; at 12 bits, half of that.
	assert!(share(&[11; 256]));
	assert!(!share(&[12; 256]));
}

/// Checks `stream` decodes to `data` with all the room up front, with none,
/// and in the reference, and is refused with room for one byte less.
fn decodes(stream: &[u8], data: &[u8]) {
	assert_eq!(miniz(stream, LIMIT).as_deref(), Some(data), "reference");
	assert_eq!(zlib(stream, data.len(), data.len()).as_deref(), Some(data));
	assert_eq!(zlib(stream, 0, data.len()).as_deref(), Some(data));
	if let Some(limit) = data.len().checked_sub(1) {
		assert_eq!(zlib(stream, limit, limit), None, "past the limit");
		assert_eq!(zlib(stream, 0, limit), None, "past the limit, growing");
	}
}

/// Writes `symbol` in the code of these lengths.
fn put(writer: &mut Writer, lengths: &[u8], symbol: usize) {
	let code = canonical(lengths)[symbol].unwrap();
	writer.code(code, lengths[symbol].into());
}

/// Lengths of a code where 'a' has one bit, 'b' eleven, 'c' twelve, and the
/// end of the block and the longest match with extra bits fifteen.
fn uneven() -> Vec<u8> {
	let mut lengths = vec![0u8; 285];
	lengths[usize::from(b'a')] = 1;
	// Bytes nobody sends take the lengths in between.
	for bits in 2..=10 {
		lengths[usize::from(bits)] = bits;
	}
	lengths[usize::from(b'b')] = 11;
	lengths[usize::from(b'c')] = 12;
	lengths[13] = 13;
	lengths[14] = 14;
	lengths[256] = 15;
	lengths[284] = 15;
	lengths
}

#[test]
fn matches_decode_after_any_run_of_literals() {
	// After each run comes a match that takes 48 bits, the most there are: a
	// code of 15 and 5 extra bits, then a distance of 15 and 13 extra bits.
	let lengths = uneven();
	let mut distances: Vec<u8> = (1..=15).chain([0; 15]).collect();
	distances[29] = 15;
	for run in 0..=4 * LOOKUPS {
		for byte in *b"abc" {
			let (mut writer, mut data) = (Writer::default(), vec![b'a'; 32_768]);
			dynamic(&mut writer, &lengths, &distances);
			for _ in 0..data.len() {
				writer.code(0, 1);
			}
			for _ in 0..20 {
				for _ in 0..run {
					put(&mut writer, &lengths, byte.into());
				}
				data.extend(vec![byte; run]);
				// Length 227 + 30, distance 24577 + 8191: the most of each.
				put(&mut writer, &lengths, 284);
				writer.bits(30, 5);
				put(&mut writer, &distances, 29);
				writer.bits(8191, 13);
				for _ in 0..257 {
					data.push(data[data.len() - 32_768]);
				}
			}
			put(&mut writer, &lengths, 256);
			decodes(&writer.zlib(&data), &data);
		}
	}
}

#[test]
fn pairs_before_a_match_fit_wherever_the_room_ends() {
	// The fast loop starts a refill with no more room than it checks for;
	// three pairs and the longest match must fit in it.
	let mut lengths = uneven();
	lengths.push(0);
	lengths.swap(284, 285);
	let mut writer = Writer::default();
	dynamic(&mut writer, &lengths, &[1]);
	let mut data = Vec::new();
	for _ in 0..4 {
		let run = 2 * (LOOKUPS - 1);
		for _ in 0..run {
			put(&mut writer, &lengths, b'a'.into());
		}
		// Length 258 from distance 1.
		put(&mut writer, &lengths, 285);
		writer.code(0, 1);
		data.extend(vec![b'a'; run + 258]);
	}
	put(&mut writer, &lengths, 256);
	let stream = writer.zlib(&data);
	decodes(&stream, &data);
	for expected in 0..data.len() {
		assert_eq!(
			zlib(&stream, expected, LIMIT).as_ref(),
			Some(&data),
			"{expected}"
		);
	}
}

#[test]
fn blocks_end_after_any_number_of_literals() {
	// The output ends at each place in a pair and in the lookups of a refill,
	// in the fast loop and in the one that takes over near the end.
	let lengths = uneven();
	let mut rng = Rng::new(73);
	for size in (0..40).chain(270..320) {
		let data: Vec<u8> = (0..size).map(|_| *rng.pick(b"aaaaabc")).collect();
		let mut writer = Writer::default();
		dynamic(&mut writer, &lengths, &[1]);
		for &byte in &data {
			put(&mut writer, &lengths, byte.into());
		}
		put(&mut writer, &lengths, 256);
		decodes(&writer.zlib(&data), &data);
	}
}

#[test]
fn literals_cut_short_are_refused() {
	// Zero bits past the input would decode as the pair "aa".
	let lengths = uneven();
	let mut writer = Writer::default();
	dynamic(&mut writer, &lengths, &[1]);
	let data = [b'a'; 400];
	for _ in data {
		writer.code(0, 1);
	}
	put(&mut writer, &lengths, 256);
	let stream = writer.zlib(&data);
	assert_eq!(agrees(&stream, LIMIT).as_deref(), Some(&data[..]));
	for end in 0..stream.len() {
		assert_eq!(agrees(&stream[..end], LIMIT), None, "{end} bytes");
		assert_eq!(zlib(&stream[..end], data.len(), LIMIT), None, "{end} bytes");
	}
}

#[test]
fn blocks_with_and_without_pairs_follow_each_other() {
	// Literals fill half of one code, and a 64th of the other.
	let common = uneven();
	let mut rare = vec![0u8; 262];
	rare[256..].copy_from_slice(&[2, 1, 3, 4, 5, 6]);
	rare[usize::from(b'a')] = 7;
	rare[usize::from(b'b')] = 7;
	assert!(literals_are_common(&common[..256]) && !literals_are_common(&rare[..256]));
	let mut rng = Rng::new(74);
	let (mut writer, mut data) = (Writer::default(), Vec::new());
	for block in 0..20 {
		let lengths = if block % 2 == 0 { &common } else { &rare };
		dynamic_block(&mut writer, block == 19, lengths, &[1]);
		for _ in 0..200 {
			let byte = *rng.pick(b"ab");
			put(&mut writer, lengths, byte.into());
			data.push(byte);
		}
		put(&mut writer, lengths, 256);
	}
	decodes(&writer.zlib(&data), &data);
}

/// The zlib stream inside a PNG of `side`×`side` RGBA pixels like those of
/// the `kitty-png` workload: an XOR pattern the encoder sends mostly as
/// literals.
pub(super) fn png_stream(side: u32) -> Vec<u8> {
	use image::{ExtendedColorType::Rgba8, ImageEncoder, codecs::png::PngEncoder};
	let pixels: Vec<u8> = (0..side * side)
		.flat_map(|i| {
			let (x, y) = (i % side, i / side);
			[
				(x * 255 / side) as u8,
				(y * 255 / side) as u8,
				(x ^ y) as u8,
				255,
			]
		})
		.collect();
	let mut png = Vec::new();
	PngEncoder::new(&mut png)
		.write_image(&pixels, side, side, Rgba8)
		.unwrap();
	// Chunks follow the signature: a length, a name, the data and a CRC.
	let (mut stream, mut rest) = (Vec::new(), &png[8..]);
	while let Some((length, chunk)) = rest.split_first_chunk() {
		let end = 4 + u32::from_be_bytes(*length) as usize;
		if chunk.starts_with(b"IDAT") {
			stream.extend_from_slice(&chunk[4..end]);
		}
		rest = &chunk[end + 4..];
	}
	stream
}

#[test]
fn png_streams_decode_like_the_reference() {
	for side in [1, 2, 7, 32, 100, 256] {
		let stream = png_stream(side);
		// A filter byte, then four bytes a pixel, for each row.
		let size = (side * (1 + 4 * side)) as usize;
		let data = agrees(&stream, LIMIT).unwrap();
		assert_eq!(data.len(), size, "{side}");
		assert_eq!(zlib(&stream, size, size), Some(data), "{side}");
		assert_eq!(zlib(&stream, 0, size - 1), None, "{side}");
	}
}
