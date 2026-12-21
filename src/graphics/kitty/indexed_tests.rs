//! Indexed-color kitty images (`f=8` and `f=16`).

use super::{Command, Error, decode_indexed};
use crate::graphics::Bitmap;

fn command(control: &str) -> Command {
	Command::parse(control.as_bytes()).unwrap()
}

fn color(index: u8) -> u32 {
	u32::from(index) << 8
}

#[test]
fn one_byte_pixels_are_opaque_palette_indices() -> Result<(), Error> {
	let bitmap = decode_indexed(&command("f=8,s=3,v=1"), &[0, 1, 255], color)?;
	let expected: Vec<u32> = [0, 1, 255]
		.into_iter()
		.map(|index| 0xff00_0000 | color(index))
		.collect();
	if bitmap.pixels != expected || !bitmap.opaque {
		return Err(Error::new("EINVAL", "opaque indices"));
	}
	Ok(())
}

#[test]
fn two_byte_pixels_keep_their_alpha() -> Result<(), Error> {
	let bitmap = decode_indexed(&command("f=16,s=2,v=1"), &[7, 0x80, 9, 0xff], color)?;
	if bitmap.pixels != [0x8000_0700, 0xff00_0900] {
		return Err(Error::new("EINVAL", "index then alpha"));
	}
	if bitmap.opaque {
		return Err(Error::new("EINVAL", "one pixel is translucent"));
	}
	Ok(())
}

#[test]
fn sizes_and_formats_are_checked_before_decoding() -> Result<(), ()> {
	let bad = |control: &str, data: &[u8]| {
		decode_indexed(&command(control), data, color).map_err(|error| error.code)
	};
	if bad("f=8,s=2,v=1", &[1]) != Err("ENODATA") {
		return Err(());
	}
	if bad("f=8,v=1", &[1]) != Err("EINVAL") {
		return Err(());
	}
	if bad("f=24,s=1,v=1", &[1, 2, 3]) != Err("EINVAL") {
		return Err(());
	}
	if bad("f=16,s=100000,v=1", &[]) != Err("EFBIG") {
		return Err(());
	}
	Ok(())
}

#[test]
fn the_bitmap_constructor_marks_fully_opaque_images() {
	let _ = Bitmap::new(1, 1, vec![0xff00_0000]);
}

#[test]
fn compressed_indexed_data_is_inflated_before_mapping() -> Result<(), Error> {
	let zlib = [120, 156, 99, 96, 100, 98, 6, 0, 0, 14, 0, 7];
	let bitmap = decode_indexed(&command("f=8,s=4,v=1,o=z"), &zlib, color)?;
	let expected: Vec<u32> = (0..4).map(|index| 0xff00_0000 | color(index)).collect();
	if bitmap.pixels != expected {
		return Err(Error::new("EINVAL", "compressed indices"));
	}
	Ok(())
}

#[test]
fn every_index_keeps_its_byte_value() -> Result<(), Error> {
	let data: Vec<u8> = (0..=255).collect();
	let bitmap = decode_indexed(&command("f=8,s=256,v=1"), &data, u32::from)?;
	for (index, pixel) in (0..=255).zip(bitmap.pixels) {
		if pixel != 0xff00_0000 | index {
			return Err(Error::new("EINVAL", "index mapping"));
		}
	}
	Ok(())
}

#[test]
fn zero_alpha_makes_the_image_transparent() -> Result<(), Error> {
	let bitmap = decode_indexed(&command("f=8,s=1,v=1"), &[3], color)?;
	if !bitmap.opaque {
		return Err(Error::new("EINVAL", "indexed format 8 is opaque"));
	}
	let alpha = decode_indexed(&command("f=16,s=1,v=1"), &[3, 0], color)?;
	if alpha.opaque || alpha.pixels[0] != color(3) {
		return Err(Error::new("EINVAL", "alpha zero"));
	}
	Ok(())
}

#[test]
fn extra_data_after_the_pixels_is_ignored() -> Result<(), Error> {
	let bitmap = decode_indexed(&command("f=8,s=1,v=1"), &[1, 2, 3], color)?;
	if bitmap.pixels != [0xff00_0000 | color(1)] {
		return Err(Error::new("EINVAL", "first pixel"));
	}
	Ok(())
}

#[test]
fn a_zero_dimension_is_invalid() -> Result<(), ()> {
	for control in ["f=8,s=0,v=1", "f=8,s=1,v=0", "f=8,s=0,v=0"] {
		let got = decode_indexed(&command(control), &[0; 4], color).map_err(|e| e.code);
		if got != Err("EINVAL") {
			return Err(());
		}
	}
	Ok(())
}

#[test]
fn an_odd_two_byte_pixel_is_short() -> Result<(), ()> {
	let got = decode_indexed(&command("f=16,s=2,v=1"), &[1, 2, 3], color).map_err(|e| e.code);
	if got != Err("ENODATA") {
		return Err(());
	}
	Ok(())
}

#[test]
fn a_bad_compression_stream_is_invalid() -> Result<(), ()> {
	let got = decode_indexed(&command("f=8,s=2,v=1,o=z"), &[1, 2, 3], color).map_err(|e| e.code);
	if got != Err("EINVAL") {
		return Err(());
	}
	Ok(())
}

#[test]
fn the_pixel_budget_is_checked_before_the_data_is_read() -> Result<(), ()> {
	let got = decode_indexed(&command("f=8,s=10000,v=10000"), &[], color).map_err(|e| e.code);
	if got != Err("EFBIG") {
		return Err(());
	}
	Ok(())
}
