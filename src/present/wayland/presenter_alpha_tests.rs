//! Tests of the Wayland presenter showing a translucent window: ARGB8888
//! buffers, which every compositor offers, holding the frame premultiplied,
//! only once asked, and XRGB8888 copied as is otherwise.
use super::{
	fake_tests::{ARGB8888, DISPLAY, XRGB8888, client, install, with},
	presenter::{Presented, Presenter},
};
use crate::render::translucency::{mark, premultiplied};

const SIZE: [u32; 2] = [4, 3];

/// A presenter on a fresh compositor offering `formats`.
fn presenter(formats: &[u32]) -> Presenter {
	install();
	let surface = with(|wayland| {
		wayland.formats = formats.to_vec();
		wayland.surface(6)
	});
	// SAFETY: the fake's display and surface live as long as the thread.
	unsafe { Presenter::new(client(), DISPLAY, surface, SIZE) }.expect("a presenter")
}

/// A frame of opaque and translucent pixels told apart by their colors.
fn frame(number: u32) -> Vec<u32> {
	(0..SIZE[0] * SIZE[1])
		.map(|index| match index % 3 {
			0 => number << 16 | index,
			1 => mark(0x80_4020 + index, 0x99),
			_ => mark(number << 8 | index, 0),
		})
		.collect()
}

fn premultiplied_frame(number: u32) -> Vec<u32> {
	frame(number).into_iter().map(premultiplied).collect()
}

fn rules_kept() {
	let broken = with(|wayland| wayland.broken.clone());
	assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn a_presenter_shows_xrgb_frames_as_they_are_until_asked_for_alpha() {
	let mut presenter = presenter(&[ARGB8888, XRGB8888]);
	assert!(!presenter.translucent());
	presenter.present(&frame(1), SIZE, None).unwrap();
	let commit = with(|wayland| wayland.commits.last().cloned().unwrap());
	assert_eq!(commit.format, XRGB8888);
	assert_eq!(commit.pixels, frame(1));
	drop(presenter);
	rules_kept();
}

#[test]
fn asked_for_alpha_a_presenter_shows_argb_frames_premultiplied() {
	let mut presenter = presenter(&[ARGB8888, XRGB8888]);
	assert!(presenter.show_alpha());
	assert!(presenter.translucent());
	assert_eq!(
		presenter.present(&frame(1), SIZE, None),
		Ok(Presented::Shown)
	);
	let commit = with(|wayland| wayland.commits.last().cloned().unwrap());
	assert_eq!(commit.format, ARGB8888);
	assert_eq!(commit.pixels, premultiplied_frame(1));
	// Opaque pixels have full alpha; translucent ones less, clear none.
	assert_eq!(commit.pixels[0], 0xff00_0000 | 1 << 16);
	assert_eq!(commit.pixels[1] >> 24, 0x99);
	assert_eq!(commit.pixels[2], 0);
	drop(presenter);
	rules_kept();
}

#[test]
fn a_compositor_without_argb_keeps_the_presenter_opaque() {
	let mut presenter = presenter(&[XRGB8888]);
	assert!(!presenter.show_alpha());
	assert!(!presenter.translucent());
	presenter.present(&frame(1), SIZE, None).unwrap();
	let commit = with(|wayland| wayland.commits.last().cloned().unwrap());
	assert_eq!(commit.format, XRGB8888);
	drop(presenter);
	rules_kept();
}

#[test]
fn only_the_rows_copied_are_premultiplied_into_a_reused_buffer() {
	let mut presenter = presenter(&[ARGB8888, XRGB8888]);
	presenter.show_alpha();
	presenter.present(&frame(1), SIZE, None).unwrap();
	let first = with(|wayland| wayland.commits.last().unwrap().buffer);
	with(|wayland| wayland.release_all());
	presenter.present(&frame(2), SIZE, Some(&[(1, 2)])).unwrap();
	let commit = with(|wayland| wayland.commits.last().cloned().unwrap());
	assert_eq!(commit.buffer, first);
	let (new, old) = (premultiplied_frame(2), premultiplied_frame(1));
	assert_eq!(commit.pixels[..4], old[..4]);
	assert_eq!(commit.pixels[4..8], new[4..8]);
	assert_eq!(commit.pixels[8..], old[8..]);
	rules_kept();
}

#[test]
fn asking_for_alpha_after_frames_remakes_the_buffers_whole() {
	let mut presenter = presenter(&[ARGB8888, XRGB8888]);
	presenter.present(&frame(1), SIZE, None).unwrap();
	let xrgb = with(|wayland| wayland.commits.last().unwrap().buffer);
	with(|wayland| wayland.release_all());
	assert!(presenter.show_alpha());
	// Only a row changed, but the new buffer is filled whole.
	presenter.present(&frame(2), SIZE, Some(&[(0, 1)])).unwrap();
	let commit = with(|wayland| wayland.commits.last().cloned().unwrap());
	assert_ne!(commit.buffer, xrgb);
	assert_eq!(commit.format, ARGB8888);
	assert_eq!(commit.pixels, premultiplied_frame(2));
	assert!(
		!with(|wayland| wayland.objects[&xrgb].live),
		"the XRGB buffer is gone"
	);
	// Asking again changes nothing.
	assert!(presenter.show_alpha());
	with(|wayland| wayland.release_all());
	presenter.present(&frame(3), SIZE, None).unwrap();
	assert_eq!(
		with(|wayland| wayland.commits.last().unwrap().buffer),
		commit.buffer
	);
	drop(presenter);
	rules_kept();
}
