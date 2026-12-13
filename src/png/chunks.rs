//! A PNG's chunks: the signature, `IHDR`, `PLTE`, `tRNS`, the `IDAT`s
//! joined, each checked against its CRC.
use super::Error;
use crate::inflate::gzip::crc32;

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// What `IHDR` says of the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Header {
	pub width: usize,
	pub height: usize,
	pub depth: u8,
	/// 0 gray, 2 RGB, 3 palette, 4 gray and alpha, 6 RGBA.
	pub color: u8,
	pub interlaced: bool,
}

impl Header {
	/// Samples per pixel.
	pub(crate) fn channels(self) -> usize {
		match self.color {
			2 => 3,
			4 => 2,
			6 => 4,
			_ => 1,
		}
	}

	/// Bytes the filters treat as one pixel: at least one.
	pub(crate) fn bytes_per_pixel(self) -> usize {
		(self.channels() * usize::from(self.depth)).div_ceil(8)
	}

	/// Bytes in a row of `width` pixels, without its filter byte; `None`
	/// for an empty pass.
	pub(crate) fn row_bytes(self, width: usize) -> Option<usize> {
		(width > 0).then(|| (width * self.channels() * usize::from(self.depth)).div_ceil(8))
	}
}

/// The chunks that matter for decoding.
pub(crate) struct Png {
	pub header: Header,
	/// `PLTE` as RGB triples.
	pub palette: Vec<[u8; 3]>,
	/// `tRNS`: alphas for palette entries, or the transparent gray or RGB.
	pub transparency: Option<Vec<u8>>,
	/// The `IDAT` chunks joined.
	pub data: Vec<u8>,
}

/// Reads the chunks of `data` up to the one after its `IDAT`s, checking
/// them. Like the `image` crate, it forgives what does not change the
/// pixels: ancillary chunks with a bad CRC are skipped, and nothing after
/// the image data is checked.
pub(crate) fn read(data: &[u8]) -> Result<Png, Error> {
	let mut rest = data.strip_prefix(SIGNATURE).ok_or("not a PNG")?;
	let mut header = None;
	let (mut palette, mut transparency, mut image) = (Vec::new(), None, Vec::new());
	loop {
		let (&length, after) = rest.split_first_chunk().ok_or("truncated")?;
		let kind: &[u8; 4] = after.first_chunk().ok_or("truncated")?;
		if !image.is_empty() && kind != b"IDAT" {
			break;
		}
		// The CRC covers the type and the body.
		let checked = 4 + u32::from_be_bytes(length) as usize;
		let (checked, after) = after.split_at_checked(checked).ok_or("truncated")?;
		let (&crc, after) = after.split_first_chunk().ok_or("truncated")?;
		rest = after;
		let body = &checked[4..];
		// The bit that makes a letter lower case marks ancillary chunks.
		let ancillary = kind[0] & 0x20 != 0;
		if crc32(checked) != u32::from_be_bytes(crc) {
			if ancillary {
				continue;
			}
			return Err("bad chunk CRC");
		}
		match kind {
			b"IHDR" if header.is_none() => header = Some(parse_header(body)?),
			_ if header.is_none() => return Err("IHDR is not first"),
			b"PLTE" if palette.is_empty() => {
				if body.is_empty() || body.len() % 3 != 0 || body.len() > 768 {
					return Err("bad palette");
				}
				palette = body.as_chunks().0.to_vec();
			}
			b"tRNS" => transparency = Some(body.to_vec()),
			b"IDAT" => image.extend_from_slice(body),
			b"IEND" => return Err("no image data"),
			_ if ancillary => {}
			_ => return Err("unknown or repeated critical chunk"),
		}
	}
	let header = header.ok_or("no IHDR")?;
	if header.color == 3 && palette.is_empty() {
		return Err("no palette");
	}
	// More alphas than palette entries break the spec: ignored as a whole.
	transparency.take_if(|alphas| header.color == 3 && alphas.len() > palette.len());
	Ok(Png {
		header,
		palette,
		transparency,
		data: image,
	})
}

fn parse_header(body: &[u8]) -> Result<Header, Error> {
	let (&width, rest) = body.split_first_chunk().ok_or("bad IHDR")?;
	let (&height, rest) = rest.split_first_chunk().ok_or("bad IHDR")?;
	let &[depth, color, 0, 0, interlace @ 0..=1] = rest else {
		return Err("bad IHDR");
	};
	let (width, height) = (u32::from_be_bytes(width), u32::from_be_bytes(height));
	let sizes = 1..1 << 31;
	if !sizes.contains(&width) || !sizes.contains(&height) {
		return Err("bad size");
	}
	let depths: &[u8] = match color {
		0 => &[1, 2, 4, 8, 16],
		3 => &[1, 2, 4, 8],
		2 | 4 | 6 => &[8, 16],
		_ => return Err("bad color type"),
	};
	if !depths.contains(&depth) {
		return Err("bad bit depth");
	}
	Ok(Header {
		width: width as usize,
		height: height as usize,
		depth,
		color,
		interlaced: interlace == 1,
	})
}
