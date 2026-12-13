//! Our PNG decoder on damaged, truncated, hostile and unusual files: it
//! refuses what is broken without panicking, bounds what it allocates,
//! and agrees with the `image` crate where the specification leaves room.
use super::{
	Image, decode,
	tests::{FORMATS, Spec, chunk, oracle, random, write},
};
use crate::bench::corpus::Rng;

const BIG: usize = 1 << 20;

fn small(rng: &mut Rng, format: (u8, u8)) -> Vec<u8> {
	write(&random(rng, format, (5, 4), false))
}

/// The chunks of `png` after its signature, as (kind, body).
fn chunks(png: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
	let mut rest = &png[8..];
	let mut out = Vec::new();
	while rest.len() >= 12 {
		let length = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
		out.push((rest[4..8].try_into().unwrap(), rest[8..8 + length].to_vec()));
		rest = &rest[12 + length..];
	}
	out
}

/// A PNG of `parts` after the signature.
fn assemble(parts: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
	let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
	for (kind, body) in parts {
		out.extend(chunk(kind, body));
	}
	out
}

#[test]
fn sizes_past_the_limits_are_refused_before_any_image_is_made() {
	let mut rng = Rng::new(2);
	let png = write(&random(&mut rng, (6, 8), (40, 30), false));
	assert!(decode(&png, 40, 1200).is_ok(), "exactly at the limits");
	assert_eq!(decode(&png, 39, BIG), Err("image too large"));
	assert_eq!(decode(&png, BIG, 1199), Err("image too large"));
	// A header claiming 2^31 - 1 a side with almost no data costs nothing.
	let mut parts = chunks(&png);
	parts[0].1[..8].copy_from_slice(&[0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
	assert_eq!(
		decode(&assemble(&parts), 1 << 14, 1 << 26),
		Err("image too large")
	);
	parts[0].1[..4].copy_from_slice(&0x8000_0000u32.to_be_bytes());
	assert_eq!(decode(&assemble(&parts), BIG, BIG), Err("bad size"));
}

#[test]
fn headers_the_specification_forbids_are_refused() {
	let mut rng = Rng::new(3);
	let png = small(&mut rng, (2, 8));
	let with = |at: usize, value: u8| {
		let mut parts = chunks(&png);
		parts[0].1[at] = value;
		decode(&assemble(&parts), BIG, BIG)
	};
	for (at, value, why) in [
		(8, 4, "RGB of 4 bits"),
		(8, 12, "12 bits"),
		(9, 1, "color type 1"),
		(9, 7, "color type 7"),
		(10, 1, "compression method 1"),
		(11, 1, "filter method 1"),
		(12, 2, "interlace method 2"),
	] {
		assert!(with(at, value).is_err(), "{why}");
	}
	let mut parts = chunks(&png);
	parts[0].1[..4].copy_from_slice(&[0; 4]);
	assert_eq!(
		decode(&assemble(&parts), BIG, BIG),
		Err("bad size"),
		"no width"
	);
	let mut parts = chunks(&png);
	parts[0].1.pop();
	assert_eq!(
		decode(&assemble(&parts), BIG, BIG),
		Err("bad IHDR"),
		"short IHDR"
	);
}

#[test]
fn chunks_out_of_place_or_missing_are_refused() {
	let mut rng = Rng::new(4);
	let png = small(&mut rng, (3, 8));
	let parts = chunks(&png);
	let mut swapped = parts.clone();
	swapped.swap(0, 1);
	assert_eq!(
		decode(&assemble(&swapped), BIG, BIG),
		Err("IHDR is not first")
	);
	let no_palette: Vec<_> = parts
		.iter()
		.filter(|(k, _)| k != b"PLTE")
		.cloned()
		.collect();
	assert_eq!(decode(&assemble(&no_palette), BIG, BIG), Err("no palette"));
	let no_data: Vec<_> = parts
		.iter()
		.filter(|(k, _)| k != b"IDAT")
		.cloned()
		.collect();
	assert_eq!(decode(&assemble(&no_data), BIG, BIG), Err("no image data"));
	let no_end: Vec<_> = parts
		.iter()
		.filter(|(k, _)| k != b"IEND")
		.cloned()
		.collect();
	assert_eq!(decode(&assemble(&no_end), BIG, BIG), Err("truncated"));
	let mut critical = parts.clone();
	critical.insert(1, (*b"ABCD", vec![1, 2]));
	assert_eq!(
		decode(&assemble(&critical), BIG, BIG),
		Err("unknown or repeated critical chunk")
	);
	assert!(decode(b"GIF89a", BIG, BIG).is_err());
	assert!(decode(&[], BIG, BIG).is_err());
}

#[test]
fn ancillary_chunks_split_data_and_bytes_after_the_end_change_nothing() {
	let mut rng = Rng::new(5);
	for format in FORMATS {
		let png = small(&mut rng, format);
		let expected = decode(&png, BIG, BIG).unwrap();
		let mut parts = chunks(&png);
		// Gamma, text and a private chunk, all ancillary.
		parts.insert(1, (*b"gAMA", 45455u32.to_be_bytes().to_vec()));
		parts.insert(1, (*b"tEXt", b"Comment\0hi".to_vec()));
		parts.insert(1, (*b"prIv", vec![9; 7]));
		// The image data split into one-byte IDATs.
		let at = parts.iter().position(|(k, _)| k == b"IDAT").unwrap();
		let data = parts.remove(at).1;
		for (i, byte) in data.iter().enumerate() {
			parts.insert(at + i, (*b"IDAT", vec![*byte]));
		}
		let mut file = assemble(&parts);
		file.extend(b"trailing garbage");
		assert_eq!(decode(&file, BIG, BIG), Ok(expected.clone()), "{format:?}");
		assert_eq!(oracle(&file), Some(expected), "{format:?}, the oracle");
	}
}

#[test]
fn too_little_or_bad_image_data_is_refused() {
	let mut rng = Rng::new(6);
	let png = small(&mut rng, (6, 8));
	let mut parts = chunks(&png);
	let at = parts.iter().position(|(k, _)| k == b"IDAT").unwrap();
	// A valid zlib stream of one row too few.
	let short = miniz_oxide::deflate::compress_to_vec_zlib(&[0; 4 * (1 + 5 * 4) - 1], 6);
	parts[at].1 = short;
	assert_eq!(decode(&assemble(&parts), BIG, BIG), Err("bad image data"));
	parts[at].1 = vec![0x78, 0x9c, 0xff, 0xff];
	assert_eq!(decode(&assemble(&parts), BIG, BIG), Err("bad image data"));
	// More data than the image needs is ignored, as the oracle does.
	let long = miniz_oxide::deflate::compress_to_vec_zlib(&[0; 4 * (1 + 5 * 4) + 100], 6);
	parts[at].1 = long;
	let file = assemble(&parts);
	assert_eq!(decode(&file, BIG, BIG).map(|i| i.pixels), Ok(vec![0; 20]));
	assert_eq!(oracle(&file).map(|i| i.pixels), Some(vec![0; 20]));
}

#[test]
fn palette_indices_past_the_palette_agree_with_the_oracle() {
	// Two entries but index 3 used: the spec calls it an error; what we do
	// must match the image crate, which callers saw so far.
	let spec = Spec {
		width: 2,
		height: 1,
		depth: 2,
		color: 3,
		interlaced: false,
		palette: vec![[10, 20, 30], [40, 50, 60]],
		transparency: None,
		passes: vec![vec![(0, vec![0b0011_0000])]],
	};
	let png = write(&spec);
	assert_eq!(decode(&png, BIG, BIG).ok(), oracle(&png));
}

#[test]
fn a_transparency_chunk_of_the_wrong_size_is_as_the_oracle_reads_it() {
	let mut rng = Rng::new(8);
	for (format, trns) in [
		((0, 8), vec![0, 1, 2]),
		((2, 8), vec![0, 1]),
		((3, 4), vec![7; 20]),
	] {
		let mut spec = random(&mut rng, format, (4, 3), false);
		spec.transparency = Some(trns);
		let png = write(&spec);
		assert_eq!(decode(&png, BIG, BIG).ok(), oracle(&png), "{format:?}");
	}
}

/// Both decoders' answers to `file` are the same: these pixels, or none.
fn agrees(file: &[u8], what: &str) -> Option<Image> {
	let ours = decode(file, BIG, BIG).ok();
	assert_eq!(ours, oracle(file), "{what}");
	ours
}

#[test]
fn files_cut_anywhere_are_read_as_the_image_crate_reads_them() {
	let mut rng = Rng::new(11);
	for format in FORMATS {
		for interlaced in [false, true] {
			let png = write(&random(&mut rng, format, (5, 4), interlaced));
			let whole = decode(&png, BIG, BIG).unwrap();
			// IEND takes the last 12 bytes: its type says the data is over.
			let over = png.len() - 4;
			for len in 0..png.len() {
				let cut = agrees(&png[..len], &format!("{format:?} cut at {len}"));
				assert_eq!(
					cut,
					(len >= over).then(|| whole.clone()),
					"{format:?} {len}"
				);
			}
		}
	}
}

#[test]
fn damaged_files_are_read_as_the_image_crate_reads_them() {
	let mut rng = Rng::new(12);
	let (mut read, mut refused) = (0, 0);
	for round in 0..3000 {
		let mut png = small(&mut rng, FORMATS[round % FORMATS.len()]);
		for _ in 0..1 + rng.below(3) {
			let at = rng.below(png.len());
			png[at] ^= 1 << rng.below(8);
		}
		match agrees(&png, &format!("round {round}")) {
			Some(_) => read += 1,
			None => refused += 1,
		}
	}
	assert!(
		read > 100 && refused > 1000,
		"{read} read, {refused} refused"
	);
}

#[test]
fn damage_under_a_right_crc_is_read_as_the_image_crate_reads_it() {
	// The CRCs are made after the damage, so it reaches the header, the
	// palette, the transparency and the zlib stream.
	let mut rng = Rng::new(13);
	let (mut read, mut refused) = (0, 0);
	for round in 0..3000 {
		let format = FORMATS[round % FORMATS.len()];
		let mut parts = chunks(&small(&mut rng, format));
		let at = rng.below(parts.len() - 1);
		let (kind, body) = &mut parts[at];
		let cut = rng.below(3) == 0;
		if cut {
			body.truncate(rng.below(body.len()));
		} else {
			// The size stays small: the oracle has no limits here.
			let from = if kind == b"IHDR" { 8 } else { 0 };
			let byte = from + rng.below(body.len() - from);
			body[byte] ^= 1 << rng.below(8);
		}
		let (kind, what) = (
			*kind,
			format!("round {round}: {format:?} {kind:?} {body:?}"),
		);
		let broken_palette = kind == *b"PLTE" && body.len() % 3 != 0;
		let file = assemble(&parts);
		let ours = decode(&file, BIG, BIG);
		match &ours {
			// The oracle panics on these.
			Err(why) if broken_palette => assert_eq!(*why, "bad palette", "{what}"),
			// It also guesses at data cut before the stream's end code, and
			// compares bits of a transparent color that the format lacks.
			Err(_) if cut && kind == *b"IDAT" => {}
			Ok(_) if kind == *b"tRNS" && format.1 < 8 => {}
			// Damage after the last pixel: the oracle may refuse it.
			Ok(image) if kind == *b"IDAT" => {
				assert!(
					oracle(&file).is_none_or(|theirs| theirs == *image),
					"{what}"
				);
			}
			_ => assert_eq!(ours.clone().ok(), oracle(&file), "{what}"),
		}
		match ours {
			Ok(_) => read += 1,
			Err(_) => refused += 1,
		}
	}
	assert!(
		read > 500 && refused > 500,
		"{read} read, {refused} refused"
	);
}

#[test]
fn the_ancillary_bit_decides_not_the_letter() {
	// `tRNS` with one bit flipped is `4RNS`: no letter, but ancillary still.
	let mut rng = Rng::new(19);
	let png = small(&mut rng, (2, 8));
	let mut parts = chunks(&png);
	parts.retain(|(kind, _)| kind != b"tRNS");
	let whole = decode(&assemble(&parts), BIG, BIG).ok();
	for first in 0..=255u8 {
		let mut more = parts.clone();
		more.insert(1, ([first, b'R', b'N', b'X'], vec![1, 2, 3]));
		let read = decode(&assemble(&more), BIG, BIG).ok();
		assert_eq!(
			read,
			whole.clone().filter(|_| first & 0x20 != 0),
			"{first:#x}"
		);
	}
}

/// `png` with the last CRC byte of its first `kind` chunk changed.
fn with_bad_crc(png: &[u8], kind: &[u8; 4]) -> Vec<u8> {
	let mut file = png.to_vec();
	let at = file.windows(4).position(|window| window == kind).unwrap();
	let length = u32::from_be_bytes(file[at - 4..at].try_into().unwrap()) as usize;
	file[at + 4 + length + 3] ^= 1;
	file
}

#[test]
fn only_critical_chunks_need_a_right_crc() {
	let mut rng = Rng::new(14);
	let mut spec = random(&mut rng, (3, 4), (6, 5), false);
	spec.transparency = Some(vec![0; spec.palette.len()]);
	let mut parts = chunks(&write(&spec));
	parts.insert(1, (*b"tEXt", b"Comment\0hi".to_vec()));
	let png = assemble(&parts);
	let whole = agrees(&png, "undamaged").unwrap();
	for kind in [b"IHDR", b"PLTE", b"IDAT"] {
		let file = with_bad_crc(&png, kind);
		assert_eq!(decode(&file, BIG, BIG), Err("bad chunk CRC"), "{kind:?}");
		assert_eq!(oracle(&file), None);
	}
	// Text is skipped either way, and nothing after the data matters.
	for kind in [b"tEXt", b"IEND"] {
		assert_eq!(
			agrees(&with_bad_crc(&png, kind), "harmless"),
			Some(whole.clone())
		);
	}
	// Transparency that cannot be trusted is left out: all is opaque.
	let opaque = agrees(&with_bad_crc(&png, b"tRNS"), "tRNS").unwrap();
	assert!(whole.pixels.iter().all(|pixel| pixel >> 24 == 0));
	assert!(opaque.pixels.iter().all(|pixel| pixel >> 24 == 0xff));
}

#[test]
fn the_zlib_checksum_may_be_wrong_or_missing() {
	// Each IDAT's CRC already covers the data.
	let mut rng = Rng::new(15);
	for format in FORMATS {
		let png = small(&mut rng, format);
		let whole = decode(&png, BIG, BIG).ok();
		let parts = chunks(&png);
		let at = parts.iter().position(|(kind, _)| kind == b"IDAT").unwrap();
		let size = parts[at].1.len();
		let mut wrong = parts.clone();
		wrong[at].1[size - 1] ^= 0x55;
		assert_eq!(agrees(&assemble(&wrong), "wrong"), whole, "{format:?}");
		for missing in 1..=4 {
			let mut short = parts.clone();
			short[at].1.truncate(size - missing);
			assert_eq!(
				agrees(&assemble(&short), "short"),
				whole,
				"{format:?} {missing}"
			);
		}
	}
}

#[test]
fn data_past_the_image_is_never_decompressed() {
	let mut rng = Rng::new(16);
	let png = small(&mut rng, (6, 8));
	let whole = decode(&png, BIG, BIG).ok();
	let mut parts = chunks(&png);
	let at = parts.iter().position(|(kind, _)| kind == b"IDAT").unwrap();
	let mut raw = miniz_oxide::inflate::decompress_to_vec_zlib(&parts[at].1).unwrap();
	// Sixteen megabytes of zeros after a five by four image.
	raw.resize(1 << 24, 0);
	parts[at].1 = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
	assert_eq!(decode(&assemble(&parts), BIG, BIG).ok(), whole);
}

#[test]
fn chunks_after_the_data_change_nothing() {
	let mut rng = Rng::new(17);
	let mut spec = random(&mut rng, (3, 2), (7, 3), false);
	spec.transparency = None;
	let png = write(&spec);
	let whole = decode(&png, BIG, BIG).ok();
	let parts = chunks(&png);
	for (kind, body) in [
		(*b"PLTE", vec![9; 12]),
		(*b"tRNS", vec![0; 1]),
		(*b"tEXt", b"a\0b".to_vec()),
	] {
		let mut after = parts.clone();
		after.insert(parts.len() - 1, (kind, body));
		assert_eq!(agrees(&assemble(&after), "after"), whole, "{kind:?}");
	}
	// Data goes on only in the chunks right after it.
	let at = parts.iter().position(|(kind, _)| kind == b"IDAT").unwrap();
	let mut apart = parts.clone();
	let rest = apart[at].1.split_off(4);
	apart.insert(at + 1, (*b"tEXt", b"a\0b".to_vec()));
	apart.insert(at + 2, (*b"IDAT", rest));
	assert_eq!(decode(&assemble(&apart), BIG, BIG), Err("bad image data"));
}

#[test]
fn palettes_come_once_and_hold_whole_colors() {
	let mut rng = Rng::new(18);
	let mut spec = random(&mut rng, (3, 8), (4, 4), false);
	spec.transparency = None;
	let parts = chunks(&write(&spec));
	let mut twice = parts.clone();
	twice.insert(1, parts[1].clone());
	assert_eq!(
		decode(&assemble(&twice), BIG, BIG),
		Err("unknown or repeated critical chunk")
	);
	agrees(&assemble(&twice), "two palettes");
	for size in [0, 1, 2, 4, 769, 771] {
		let mut bad = parts.clone();
		bad[1].1 = vec![7; size];
		assert_eq!(
			decode(&assemble(&bad), BIG, BIG),
			Err("bad palette"),
			"{size}"
		);
	}
	let mut full = parts.clone();
	full[1].1 = vec![7; 768];
	assert!(agrees(&assemble(&full), "256 colors").is_some());
}
