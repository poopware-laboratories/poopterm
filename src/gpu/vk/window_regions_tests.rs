//! Tests of the regions a GPU window names as it presents: only on a
//! device made with `VK_KHR_incremental_present`, never on a swapchain's
//! first image, and only when the attempt before was shown. A pen's bands
//! say what changed since the last frame drawn, which the screen saw only
//! if that frame was presented.
use super::{
	driver_tests::{Driver, with},
	present_driver_tests::OUT_OF_DATE,
	present_regions::RectLayer,
	renderer_tests::glyph,
	window::{Drawn, GpuWindow},
	window_tests::{SIZE, close, open, pen, showing},
};
use crate::render::pen::{Ink, Pen};

fn incremental() -> Driver {
	let mut driver = showing();
	driver.device_extensions = vec!["VK_KHR_incremental_present"];
	driver
}

/// Draws a frame `size` large whose pen says `changed` pixel rows changed.
fn draw_changed(
	window: &mut GpuWindow,
	size: [u32; 2],
	changed: Option<Vec<(usize, usize)>>,
) -> Drawn {
	let mut pen = pen(size);
	pen.changed = changed;
	window.draw(&mut pen, size).unwrap()
}

/// The regions each present named so far.
fn named() -> Vec<Vec<RectLayer>> {
	with(|driver| driver.present_regions.clone())
}

fn band(y: i32, height: u32) -> RectLayer {
	RectLayer {
		offset: [0, y],
		extent: [SIZE[0], height],
		layer: 0,
	}
}

#[test]
fn a_device_offering_it_is_made_with_it() {
	let window = open(incremental(), false).unwrap();
	let made = with(|driver| driver.made.last().unwrap().extensions.clone());
	assert_eq!(made, ["VK_KHR_swapchain", "VK_KHR_incremental_present"]);
	close(window);
}

#[test]
fn after_the_first_image_presents_name_what_changed() {
	let mut window = open(incremental(), false).unwrap();
	// The swapchain's first image is new whole, whatever the pen says.
	draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	draw_changed(&mut window, SIZE, Some(vec![(0, 4), (20, 30)]));
	// Unknown changes name nothing: the whole image.
	draw_changed(&mut window, SIZE, None);
	assert_eq!(named(), [vec![], vec![band(0, 4), band(20, 10)], vec![]]);
	close(window);
}

#[test]
fn a_device_without_it_presents_whole_images() {
	let mut window = open(showing(), false).unwrap();
	for _ in 0..3 {
		draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	}
	assert_eq!(named(), [vec![], vec![], vec![]]);
	let made = with(|driver| driver.made.last().unwrap().extensions.clone());
	assert_eq!(made, ["VK_KHR_swapchain"]);
	close(window);
}

#[test]
fn a_remade_swapchain_starts_whole_again() {
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	draw_changed(&mut window, [64, 48], Some(vec![(0, 4)]));
	let after = draw_changed(&mut window, [64, 48], Some(vec![(0, 4)]));
	assert_eq!(after, Drawn::Shown);
	let wide = RectLayer {
		offset: [0, 0],
		extent: [64, 4],
		layer: 0,
	};
	assert_eq!(named(), [vec![], vec![], vec![wide]]);
	close(window);
}

#[test]
fn bands_are_cut_to_the_image_the_window_now_is() {
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	draw_changed(&mut window, SIZE, Some(vec![(25, 99), (500, 600)]));
	assert_eq!(named()[1], [band(25, SIZE[1] - 25)]);
	close(window);
}

#[test]
fn a_frame_drawn_again_after_out_of_date_is_whole() {
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	with(|driver| driver.present_answers = vec![OUT_OF_DATE]);
	let drawn = draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	assert_eq!(drawn, Drawn::Again);
	// The retry knows nothing of the changes, nor does the new swapchain.
	draw_changed(&mut window, SIZE, None);
	draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	assert_eq!(
		named(),
		[vec![], vec![band(0, 4)], vec![], vec![band(0, 4)]]
	);
	close(window);
}

#[test]
fn a_skipped_frame_makes_the_next_present_whole() {
	// Minimized: the skipped frame's changes never reached the screen, and
	// the next frame's bands follow the skipped one, not the image shown.
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	assert_eq!(
		draw_changed(&mut window, [0, 0], Some(vec![(0, 4)])),
		Drawn::Skipped
	);
	draw_changed(&mut window, SIZE, Some(vec![(4, 8)]));
	draw_changed(&mut window, SIZE, Some(vec![(8, 12)]));
	assert_eq!(named(), [vec![], vec![], vec![band(8, 4)]]);
	close(window);
}

#[test]
fn a_frame_drawn_again_after_no_image_came_free_is_whole() {
	use super::present_driver_tests::TIMEOUT;
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	with(|driver| driver.acquire_answers = vec![TIMEOUT]);
	let drawn = draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	assert_eq!(drawn, Drawn::Again);
	// The retry has no bands: the pen gave them to the failed attempt.
	let mut pen = pen(SIZE);
	assert_eq!(window.draw(&mut pen, SIZE).unwrap(), Drawn::Shown);
	assert_eq!(named(), [vec![], vec![]]);
	close(window);
}

#[test]
fn a_suboptimal_present_starts_the_remade_swapchain_whole() {
	use super::present_driver_tests::SUBOPTIMAL;
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	with(|driver| driver.present_answers = vec![SUBOPTIMAL]);
	// Shown, and named, but the swapchain is remade before the next.
	draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	draw_changed(&mut window, SIZE, Some(vec![(0, 4)]));
	draw_changed(&mut window, SIZE, Some(vec![(8, 12)]));
	assert_eq!(
		named(),
		[vec![], vec![band(0, 4)], vec![], vec![band(8, 4)]]
	);
	let made = with(|driver| driver.swapchains.len());
	assert_eq!(made, 2);
	close(window);
}

#[test]
fn the_pen_gives_its_bands_up_with_each_frame() {
	let mut window = open(incremental(), false).unwrap();
	let mut pen = pen(SIZE);
	pen.changed = Some(vec![(0, 4)]);
	window.draw(&mut pen, SIZE).unwrap();
	assert_eq!(pen.changed, None);
	close(window);
}

/// One attempt that ends without presenting, then frames whose pens name
/// bands since the attempt before, as the app's canvas does.
fn after_a_frame_not_shown(lose: impl FnOnce(&mut GpuWindow) -> Drawn) -> Vec<Vec<RectLayer>> {
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	assert_eq!(lose(&mut window), Drawn::Again);
	draw_changed(&mut window, SIZE, Some(vec![(4, 8)]));
	draw_changed(&mut window, SIZE, Some(vec![(8, 12)]));
	let named = named();
	close(window);
	named
}

#[test]
fn a_retry_after_no_image_came_free_presents_whole_whatever_its_bands() {
	use super::present_driver_tests::TIMEOUT;
	let named = after_a_frame_not_shown(|window| {
		with(|driver| driver.acquire_answers = vec![TIMEOUT]);
		draw_changed(window, SIZE, Some(vec![(0, 4)]))
	});
	// Rows 0..4 changed in the lost attempt: only a whole image shows them.
	assert_eq!(named, [vec![], vec![], vec![band(8, 4)]]);
}

#[test]
fn a_retry_after_an_out_of_date_acquire_presents_whole_whatever_its_bands() {
	let named = after_a_frame_not_shown(|window| {
		with(|driver| driver.acquire_answers = vec![OUT_OF_DATE]);
		draw_changed(window, SIZE, Some(vec![(0, 4)]))
	});
	assert_eq!(named, [vec![], vec![], vec![band(8, 4)]]);
}

#[test]
fn a_retry_after_an_out_of_date_present_presents_whole_whatever_its_bands() {
	let named = after_a_frame_not_shown(|window| {
		with(|driver| driver.present_answers = vec![OUT_OF_DATE]);
		draw_changed(window, SIZE, Some(vec![(0, 4)]))
	});
	// The refused present named its bands; the screen never showed them.
	assert_eq!(named, [vec![], vec![band(0, 4)], vec![], vec![band(8, 4)]]);
}

#[test]
fn a_retry_after_the_atlas_grew_presents_whole_whatever_its_bands() {
	let named = after_a_frame_not_shown(|window| {
		let mut pen = pen(SIZE);
		pen.changed = Some(vec![(0, 4)]);
		// A glyph wider than an atlas page: grown, and the frame drawn again.
		let wide = (100, 10);
		pen.glyph(
			&glyph(wide.0, wide.1, false),
			Ink::Drawn('a', wide),
			(0, 0),
			(0, 0, 40, 30),
			false,
			0,
		);
		window.draw(&mut pen, SIZE).unwrap()
	});
	assert_eq!(named, [vec![], vec![], vec![band(8, 4)]]);
}

#[test]
fn a_failed_attempt_makes_the_next_present_whole() {
	use super::present_driver_tests::SURFACE_LOST;
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	with(|driver| driver.acquire_answers = vec![SURFACE_LOST]);
	let mut pen = pen(SIZE);
	pen.changed = Some(vec![(0, 4)]);
	assert!(window.draw(&mut pen, SIZE).is_err());
	draw_changed(&mut window, SIZE, Some(vec![(4, 8)]));
	assert_eq!(named(), [vec![], vec![]]);
	close(window);
}

#[test]
fn shown_frames_in_a_row_keep_naming_their_bands() {
	let mut window = open(incremental(), false).unwrap();
	draw_changed(&mut window, SIZE, None);
	for y in [0, 4, 8] {
		draw_changed(&mut window, SIZE, Some(vec![(y, y + 4)]));
	}
	assert_eq!(
		named(),
		[vec![], vec![band(0, 4)], vec![band(4, 4)], vec![band(8, 4)]]
	);
	close(window);
}
