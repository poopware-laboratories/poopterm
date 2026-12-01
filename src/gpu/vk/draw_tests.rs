//! Tests of drawing quads against the fake driver of `driver_tests`: the
//! set updated with the quads and the atlas, the barriers, the rendering
//! and the draw, the draws refused, a set used once a submission, and what
//! is held until the GPU is done.
use super::{
	buffer::Buffer,
	buffer_tests::{INTEL, device},
	call::Error,
	choose::{Device as Described, GRAPHICS, Kind},
	commands::Commands,
	descriptors::{QuadSet, TextureSet},
	device::Device,
	draw::Draw,
	driver_tests::{Driver, family, finish, install, with, with_devices},
	image::{Format, Image},
	memory::{MemoryType, Usage},
	pipeline::QuadPipeline,
	recording::{Layout, Region},
	timeline::Timeline,
	version::api_version,
};
use std::{num::NonZeroUsize, ops::Range, rc::Rc};

/// `VK_BUFFER_USAGE_TRANSFER_SRC_BIT` and `_DST_BIT`, which image usage
/// shares; `VK_IMAGE_USAGE_SAMPLED_BIT` and `_COLOR_ATTACHMENT_BIT`; and
/// `VK_BUFFER_USAGE_STORAGE_BUFFER_BIT`.
const TRANSFER_SRC: u32 = 1;
const TRANSFER_DST: u32 = 2;
const SAMPLED: u32 = 4;
const COLOR_ATTACHMENT: u32 = 0x10;
const STORAGE: u32 = 0x20;

/// What the tests draw with, on a fake device: room for three quads, an
/// atlas of two pages, and a 16×8 target.
pub(super) struct Scene {
	pub timeline: Rc<Timeline>,
	pub set: Rc<QuadSet>,
	pub quads: Rc<Buffer>,
	pub atlas: Rc<Image>,
	pub target: Rc<Image>,
	/// Runs of 0 to 4 quads, all with one image.
	pub runs: [Vec<(Range<u32>, Rc<TextureSet>)>; 5],
}

/// A texture set of `pipeline` for an image 2 pixels square.
pub(super) fn texture(pipeline: &Rc<QuadPipeline>) -> Rc<TextureSet> {
	let image = image(
		&pipeline.device,
		Format::Bgra,
		[2, 2, 1],
		SAMPLED | TRANSFER_DST,
	);
	Rc::new(TextureSet::new(pipeline, &image).unwrap())
}

fn quads(device: &Rc<Device>, bytes: usize, usage: u32) -> Rc<Buffer> {
	let size = NonZeroUsize::new(bytes).unwrap();
	Rc::new(Buffer::new(device, size, usage, Usage::Upload).unwrap())
}

fn image(device: &Rc<Device>, format: Format, size: [u32; 3], usage: u32) -> Rc<Image> {
	Rc::new(Image::new(device, format, size, usage).unwrap())
}

pub(super) fn scene() -> (Commands, Scene) {
	scene_on(&device(&INTEL, |_| {}))
}

fn scene_on(device: &Rc<Device>) -> (Commands, Scene) {
	let timeline = Rc::new(Timeline::new(device).unwrap());
	let pipeline = Rc::new(QuadPipeline::new(device, Format::Bgra).unwrap());
	let commands = Commands::new(&timeline).unwrap();
	let mut scene = Scene {
		runs: Default::default(),
		timeline,
		set: Rc::new(QuadSet::new(&pipeline).unwrap()),
		quads: quads(device, 3 * 48, STORAGE),
		atlas: image(device, Format::Bgra, [8, 8, 2], SAMPLED | TRANSFER_DST),
		target: image(
			device,
			Format::Bgra,
			[16, 8, 1],
			COLOR_ATTACHMENT | TRANSFER_SRC,
		),
	};
	// Made last, so the rest keep their handles.
	let texture = texture(&pipeline);
	scene.runs = [0, 1, 2, 3, 4].map(|count| match count {
		0 => Vec::new(),
		count => vec![(0..count, texture.clone())],
	});
	(commands, scene)
}

impl Scene {
	/// A draw of `count` quads with the scene's set, atlas, image and
	/// target.
	pub(super) fn draw(&self, count: usize) -> Draw<'_> {
		Draw {
			set: &self.set,
			quads: &self.quads,
			runs: &self.runs[count],
			atlas: &self.atlas,
			target: &self.target,
			clear: false,
		}
	}
}

/// What was recorded from the first write of the quad set on, the image
/// set being written once made.
pub(super) fn drawn(driver: &Driver) -> Vec<&str> {
	let recorded = driver.recorded.iter().map(String::as_str);
	let from = recorded
		.clone()
		.position(|call| call.starts_with("write 0x660001 "));
	recorded.skip(from.unwrap_or(usize::MAX)).collect()
}

#[test]
fn a_draw_points_the_set_at_the_quads_and_atlas_and_renders_over_the_target() {
	let (mut commands, scene) = scene();
	let mut recording = commands.record().unwrap();
	assert_eq!(recording.draw(scene.draw(3)), Ok(()));
	recording.submit().unwrap();
	assert_eq!(scene.atlas.layout.get(), Layout::ShaderReadOnly);
	assert_eq!(scene.target.layout.get(), Layout::ColorAttachment);
	drop((commands, scene));
	let driver = finish();
	// The whole buffer, the atlas's view read by shaders; the atlas and the
	// image made readable and the target writable; loaded, so quads go over
	// what is there; the target's size pushed for the vertex shader; the
	// image's set bound for its run.
	let expected = [
		"write 0x660001 binding 0: 0xb00001 range 0xffffffffffffffff",
		"write 0x660001 binding 1: 0xf00001 layout 0x5",
		"barrier 0xa00001 0 to 5",
		"barrier 0xa00003 0 to 5",
		"barrier 0xa00002 0 to 2",
		"begin rendering 0xf00002 at 0,0 size 16x8 load 0",
		"bind pipeline 0x640001",
		"viewport 0,0 size 16x8",
		"scissor 0,0 size 16x8",
		"bind set 0x660001",
		"push [16.0, 8.0]",
		"bind image set 0x660002",
		"draw 6 vertices of 3 instances from 0",
		"end rendering",
		"end 0x7c0001",
	];
	assert_eq!(drawn(&driver)[..expected.len()], expected);
}

#[test]
fn a_translucent_draw_clears_the_target_before_its_quads() {
	let (mut commands, scene) = scene();
	let mut recording = commands.record().unwrap();
	let draw = Draw {
		clear: true,
		..scene.draw(3)
	};
	assert_eq!(recording.draw(draw), Ok(()));
	recording.submit().unwrap();
	drop((commands, scene));
	let driver = finish();
	// Cleared, not loaded: the background is drawn again over nothing.
	let begun: Vec<_> = (drawn(&driver).into_iter())
		.filter(|call| call.starts_with("begin rendering"))
		.collect();
	assert_eq!(begun, ["begin rendering 0xf00002 at 0,0 size 16x8 load 1"]);
}

#[test]
fn a_drawn_target_reads_back_after_the_draw_and_layouts_carry_over() {
	let (mut commands, scene) = scene();
	let device = scene.target.device.clone();
	let readback = Rc::new(
		Buffer::new(
			&device,
			NonZeroUsize::new(512).unwrap(),
			TRANSFER_DST,
			Usage::Readback,
		)
		.unwrap(),
	);
	let whole = Region {
		layer: 0,
		at: [0, 0],
		size: [16, 8],
	};
	let mut recording = commands.record().unwrap();
	recording.draw(scene.draw(1)).unwrap();
	recording
		.download(&scene.target, whole, &readback, 0)
		.unwrap();
	recording.submit().unwrap();
	assert_eq!(scene.target.layout.get(), Layout::TransferSrc);
	// The next submission draws again from where the first left both.
	commands.finish().unwrap();
	let mut recording = commands.record().unwrap();
	recording.draw(scene.draw(1)).unwrap();
	recording.submit().unwrap();
	drop((commands, readback, device, scene));
	let driver = finish();
	let barriers: Vec<_> = (driver.recorded.iter())
		.filter(|call| call.starts_with("barrier 0xa"))
		.collect();
	assert_eq!(
		barriers,
		[
			"barrier 0xa00001 0 to 5",
			"barrier 0xa00003 0 to 5",
			"barrier 0xa00002 0 to 2",
			"barrier 0xa00002 2 to 6",
			"barrier 0xa00001 5 to 5",
			"barrier 0xa00003 5 to 5",
			"barrier 0xa00002 6 to 2",
		]
	);
}

#[test]
fn draws_that_break_a_rule_are_refused_and_record_and_hold_nothing() {
	let (mut commands, scene) = scene();
	let device = scene.target.device.clone();
	let unstored = quads(&device, 3 * 48, TRANSFER_SRC);
	let unsampled = image(&device, Format::Bgra, [8, 8, 2], COLOR_ATTACHMENT);
	let unattached = image(&device, Format::Bgra, [16, 8, 1], SAMPLED);
	let rgba = image(&device, Format::Rgba, [16, 8, 1], COLOR_ATTACHMENT);
	let layered = image(&device, Format::Bgra, [16, 8, 2], COLOR_ATTACHMENT);
	let both = image(
		&device,
		Format::Bgra,
		[16, 8, 1],
		COLOR_ATTACHMENT | SAMPLED,
	);
	// An image of another pipeline's set layout, and the target as an image.
	let rgba_pipeline = Rc::new(QuadPipeline::new(&device, Format::Rgba).unwrap());
	let foreign = [(0..1, texture(&rgba_pipeline))];
	let shown_target = [(
		0..1,
		Rc::new(TextureSet::new(&scene.set.pipeline, &both).unwrap()),
	)];
	let mut recording = commands.record().unwrap();
	let cases = [
		// The quads: drawn past the buffer's end, or not made for storage.
		scene.draw(4),
		Draw {
			quads: &unstored,
			..scene.draw(1)
		},
		// The atlas, unsampled; the target, not an attachment, of another
		// format than the pipeline draws, or of two layers.
		Draw {
			atlas: &unsampled,
			..scene.draw(1)
		},
		Draw {
			target: &unattached,
			..scene.draw(1)
		},
		Draw {
			target: &rgba,
			..scene.draw(1)
		},
		Draw {
			target: &layered,
			..scene.draw(1)
		},
		// One image as both atlas and target.
		Draw {
			atlas: &both,
			target: &both,
			..scene.draw(1)
		},
		// An image of another pipeline's, or the target shown as an image.
		Draw {
			runs: &foreign,
			..scene.draw(1)
		},
		Draw {
			target: &both,
			runs: &shown_target,
			..scene.draw(1)
		},
	];
	for (case, draw) in cases.into_iter().enumerate() {
		assert_eq!(recording.draw(draw), Err(Error::Draw), "case {case}");
	}
	assert_eq!(recording.sets.len(), 0);
	// Exactly as many quads as the buffer holds are drawn.
	assert_eq!(recording.draw(scene.draw(3)), Ok(()));
	drop((recording, foreign, shown_target, rgba_pipeline));
	let images = [&unsampled, &unattached, &rgba, &layered, &both].map(Rc::strong_count);
	assert_eq!((Rc::strong_count(&unstored), images), (1, [1; 5]));
	drop((
		commands, scene, device, unstored, unsampled, unattached, rgba, layered, both,
	));
	let driver = finish();
	let writes = driver
		.recorded
		.iter()
		.filter(|call| call.starts_with("write"))
		.count();
	let barriers = driver
		.recorded
		.iter()
		.filter(|call| call.starts_with("barrier"))
		.count();
	// The three image sets, written once made, then the one draw's set;
	// the atlas, the image and the target made ready for it.
	assert_eq!((writes, barriers), (5, 3));
}

#[test]
fn draws_between_devices_are_refused() {
	// Two devices of one fake driver: the scene on one, each part of a
	// draw in turn on the other.
	let mut driver = with_devices(&[Described {
		name: "two".into(),
		kind: Kind::Integrated,
		api: api_version(1, 3),
		families: vec![family(GRAPHICS, 1)],
		swapchain: true,
	}]);
	driver.memory = INTEL.map(|flags| MemoryType { flags, heap: 0 }).to_vec();
	let instance = Rc::new(install(driver).create_instance(c"poopterm").unwrap());
	let physical = instance.physical_devices().unwrap()[0];
	let here = Rc::new(Device::new(instance.clone(), physical, 0).unwrap());
	let elsewhere = Rc::new(Device::new(instance, physical, 0).unwrap());
	let (mut commands, scene) = scene_on(&here);
	let (theirs, there) = scene_on(&elsewhere);
	let mut recording = commands.record().unwrap();
	let cases = [
		Draw {
			set: &there.set,
			..scene.draw(1)
		},
		Draw {
			quads: &there.quads,
			..scene.draw(1)
		},
		Draw {
			atlas: &there.atlas,
			..scene.draw(1)
		},
		Draw {
			target: &there.target,
			..scene.draw(1)
		},
		Draw {
			runs: &there.runs[1],
			..scene.draw(1)
		},
	];
	for (case, draw) in cases.into_iter().enumerate() {
		assert_eq!(recording.draw(draw), Err(Error::Draw), "case {case}");
	}
	drop(recording);
	drop((commands, theirs, scene, there, here, elsewhere));
	let driver = finish();
	// Only each scene's image set was written, once made.
	let writes = (driver.recorded.iter()).filter(|call| call.starts_with("write"));
	assert_eq!(writes.count(), 2);
}

#[test]
fn a_set_draws_once_a_recording_and_again_only_once_the_gpu_is_done() {
	let (mut commands, scene) = scene();
	let mut others = Commands::new(&scene.timeline).unwrap();
	let mut recording = commands.record().unwrap();
	recording.draw(scene.draw(1)).unwrap();
	// Updating the set again would change what the first draw reads.
	assert_eq!(recording.draw(scene.draw(1)), Err(Error::Busy));
	let value = recording.submit().unwrap();
	let mut recording = others.record().unwrap();
	assert_eq!(recording.draw(scene.draw(1)), Err(Error::Busy));
	with(|driver| driver.counters[0] = value);
	assert_eq!(recording.draw(scene.draw(1)), Ok(()));
	recording.submit().unwrap();
	drop((commands, others, scene));
	let driver = finish();
	let draws = driver
		.recorded
		.iter()
		.filter(|call| call.starts_with("draw"))
		.count();
	assert_eq!(draws, 2);
}

#[test]
fn a_set_dropped_with_its_recording_unsubmitted_is_free_again() {
	let (mut commands, scene) = scene();
	let mut recording = commands.record().unwrap();
	recording.draw(scene.draw(1)).unwrap();
	drop(recording);
	let mut recording = commands.record().unwrap();
	assert_eq!(recording.draw(scene.draw(1)), Ok(()));
	recording.submit().unwrap();
	drop((commands, scene));
	finish();
}

#[test]
fn what_a_draw_uses_is_held_until_the_gpu_is_done_with_it() {
	let (mut commands, scene) = scene();
	let mut recording = commands.record().unwrap();
	recording.draw(scene.draw(1)).unwrap();
	recording.submit().unwrap();
	let counts = || {
		let images = [&scene.atlas, &scene.target].map(Rc::strong_count);
		(
			Rc::strong_count(&scene.set),
			Rc::strong_count(&scene.quads),
			images,
		)
	};
	assert_eq!(counts(), (2, 2, [2, 2]));
	// Recording again waits for the GPU, then lets go.
	commands.record().unwrap();
	assert_eq!(counts(), (1, 1, [1, 1]));
	drop((commands, scene));
	finish();
}

#[test]
fn a_device_missing_a_draw_function_is_not_made() {
	let names = [
		c"vkUpdateDescriptorSets",
		c"vkCmdBeginRendering",
		c"vkCmdEndRendering",
		c"vkCmdBindPipeline",
		c"vkCmdSetViewport",
		c"vkCmdSetScissor",
		c"vkCmdBindDescriptorSets",
		c"vkCmdPushConstants",
		c"vkCmdDraw",
	];
	for name in names {
		let mut driver = with_devices(&[Described {
			name: "lacking".into(),
			kind: Kind::Integrated,
			api: api_version(1, 3),
			families: vec![family(GRAPHICS, 1)],
			swapchain: true,
		}]);
		driver.lacks.push(name);
		let instance = Rc::new(install(driver).create_instance(c"poopterm").unwrap());
		let physical = instance.physical_devices().unwrap()[0];
		let made = Device::new(instance, physical, 0);
		assert_eq!(made.err(), Some(Error::Missing(name)));
		assert_eq!(finish().destroyed_devices.len(), 1, "{name:?}");
	}
}

#[test]
fn the_target_is_of_the_format_its_pipeline_draws() {
	let (mut commands, scene) = scene();
	let device = scene.target.device.clone();
	let pipeline = Rc::new(QuadPipeline::new(&device, Format::Rgba).unwrap());
	let set = Rc::new(QuadSet::new(&pipeline).unwrap());
	let rgba = image(&device, Format::Rgba, [16, 8, 1], COLOR_ATTACHMENT);
	let runs = [(0..1, texture(&pipeline))];
	let mut recording = commands.record().unwrap();
	let draw = Draw {
		set: &set,
		runs: &runs,
		..scene.draw(1)
	};
	assert_eq!(recording.draw(draw), Err(Error::Draw));
	assert_eq!(
		recording.draw(Draw {
			target: &rgba,
			..draw
		}),
		Ok(())
	);
	recording.submit().unwrap();
	drop((commands, scene, device, runs, pipeline, set, rgba));
	finish();
}
