//! Kitty's SGR-pixel report for the pointer leaving the window: a motion
//! event with bit 8 of the first number set.

use super::keys::Modifiers;

/// The report for the pointer leaving the window at `pixel`; bit 8 says
/// left, bit 5 says motion, and bits 1–4 carry the modifiers.
pub(crate) fn encode_mouse_leave(pixel: (usize, usize), mods: Modifiers) -> Vec<u8> {
	let code = 128
		+ 32
		+ 4 * usize::from(mods.shift)
		+ 8 * usize::from(mods.alt)
		+ 16 * usize::from(mods.ctrl);
	let mut out = b"\x1b[<".to_vec();
	out.extend_from_slice(code.to_string().as_bytes());
	out.push(b';');
	out.extend_from_slice(pixel.0.to_string().as_bytes());
	out.push(b';');
	out.extend_from_slice(pixel.1.to_string().as_bytes());
	out.push(b'M');
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn leaving_is_a_sgr_pixel_motion_with_bit_eight() -> Result<(), &'static str> {
		let none = Modifiers::default();
		if encode_mouse_leave((10, 40), none) != b"\x1b[<160;10;40M" {
			return Err("bit 8 says left, bit 5 motion, no button");
		}
		let mods = Modifiers {
			shift: true,
			alt: true,
			ctrl: true,
			super_key: false,
		};
		if encode_mouse_leave((1, 2), mods) != b"\x1b[<188;1;2M" {
			return Err("the modifiers stay in the low bits");
		}
		Ok(())
	}
}

#[cfg(test)]
mod more_tests {
	use super::*;

	#[test]
	fn each_modifier_has_its_bit() {
		let base = 160;
		for (mods, add) in [
			(
				Modifiers {
					shift: true,
					..Modifiers::default()
				},
				4,
			),
			(
				Modifiers {
					alt: true,
					..Modifiers::default()
				},
				8,
			),
			(
				Modifiers {
					ctrl: true,
					..Modifiers::default()
				},
				16,
			),
			(
				Modifiers {
					super_key: true,
					..Modifiers::default()
				},
				0,
			),
		] {
			let found = encode_mouse_leave((1, 1), mods);
			let text = String::from_utf8(found).unwrap();
			let want = format!("\x1b[<{};1;1M", base + add);
			if text != want {
				panic!("wrong code");
			}
		}
	}

	#[test]
	fn zero_pixels_are_allowed() {
		let found = encode_mouse_leave((0, 0), Modifiers::default());
		let text = String::from_utf8(found).unwrap();
		if text != "\x1b[<160;0;0M" {
			panic!("zero is a coordinate");
		}
	}

	#[test]
	fn large_coordinates_keep_all_their_digits() {
		let found = encode_mouse_leave((123456, 987654), Modifiers::default());
		let text = String::from_utf8(found).unwrap();
		if text != "\x1b[<160;123456;987654M" {
			panic!("no truncation");
		}
	}
}
