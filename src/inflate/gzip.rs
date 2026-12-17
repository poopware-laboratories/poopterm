//! Gzip (RFC 1952) members, as `tar.gz` packages arrive: the header and its
//! optional fields, the DEFLATE data, and the CRC-32 and size that end it,
//! all checked, with output refused past a limit.
//! Member reading serves package downloads, a Unix-only caller; the CRC-32
//! above is also used by kitty graphics and PNG chunks everywhere.
#![cfg_attr(
	all(windows, not(test)),
	expect(dead_code, reason = "only package downloads read gzip members")
)]
use super::Inflater;

/// Tables for the CRC-32 (IEEE 802.3, reflected): table `k` has the CRC of
/// each byte followed by `k` zero bytes.
const TABLES: [[u32; 256]; 8] = {
	let mut tables = [[0; 256]; 8];
	let mut i = 0;
	while i < 8 * 256 {
		let (k, byte) = (i / 256, i % 256);
		// A zero byte is eight zero bits.
		let mut crc = if k == 0 {
			byte as u32
		} else {
			tables[k - 1][byte]
		};
		let mut bit = 0;
		while bit < 8 {
			crc = if crc & 1 == 1 {
				0xedb8_8320 ^ (crc >> 1)
			} else {
				crc >> 1
			};
			bit += 1;
		}
		tables[k][byte] = crc;
		i += 1;
	}
	tables
};

/// The CRC-32 of `data`, as gzip, zip and PNG store it, eight bytes a step.
pub(crate) fn crc32(data: &[u8]) -> u32 {
	let (words, rest) = data.as_chunks::<8>();
	let crc = words.iter().fold(!0u32, |crc, &word| {
		let word = (u64::from_le_bytes(word) ^ u64::from(crc)).to_le_bytes();
		(0..8).fold(0, |sum, i| sum ^ TABLES[7 - i][usize::from(word[i])])
	});
	!rest.iter().fold(crc, |crc, &byte| {
		TABLES[0][usize::from(crc as u8 ^ byte)] ^ (crc >> 8)
	})
}

/// Header flags: a header CRC, an extra field, a name, a comment, and the
/// reserved bits that must be clear.
const FHCRC: u8 = 2;
const FEXTRA: u8 = 4;
const FNAME: u8 = 8;
const FCOMMENT: u8 = 16;
const RESERVED: u8 = 0xe0;

/// Decompresses the gzip member at the start of `data` into at most
/// `limit` bytes, checking its header, CRC-32 and size. Input after the
/// member is ignored.
pub(crate) fn gzip(data: &[u8], limit: usize) -> Option<Vec<u8>> {
	let body = header_end(data)?;
	let mut inflater = Inflater::new(&data[body..], 0, limit);
	inflater.run()?;
	if inflater.len > limit {
		return None;
	}
	let crc = inflater.bits.bytes(4)?;
	let size = inflater.bits.bytes(4)?;
	let out = inflater.finish();
	let checked = crc == crc32(&out).to_le_bytes() && size == (out.len() as u32).to_le_bytes();
	checked.then_some(out)
}

/// Where the DEFLATE data starts after the header at the start of `data`.
fn header_end(data: &[u8]) -> Option<usize> {
	let fixed: &[u8; 10] = data.first_chunk()?;
	if fixed[..3] != [0x1f, 0x8b, 8] || fixed[3] & RESERVED != 0 {
		return None;
	}
	let flags = fixed[3];
	let mut at = 10;
	if flags & FEXTRA != 0 {
		let length = data.get(at..at + 2)?;
		at += 2 + usize::from(u16::from_le_bytes([length[0], length[1]]));
	}
	for field in [FNAME, FCOMMENT] {
		if flags & field != 0 {
			at += data.get(at..)?.iter().position(|&byte| byte == 0)? + 1;
		}
	}
	if flags & FHCRC != 0 {
		let stored = data.get(at..at + 2)?;
		if *stored != (crc32(&data[..at]) as u16).to_le_bytes() {
			return None;
		}
		at += 2;
	}
	(at <= data.len()).then_some(at)
}
