//! Tests of shearing an outline for synthetic italic: every kind of segment
//! moves horizontally by its height, and the bounds follow the curves.
use super::{ITALIC_SLOPE, Path, Segment, Sink};

fn segments(path: &Path) -> Vec<String> {
	path
		.0
		.iter()
		.map(|segment| match segment {
			Segment::Move(x, y) => format!("M {x} {y}"),
			Segment::Line(x, y) => format!("L {x} {y}"),
			Segment::Quad(x1, y1, x, y) => format!("Q {x1} {y1} {x} {y}"),
			Segment::Curve(x1, y1, x2, y2, x, y) => {
				format!("C {x1} {y1} {x2} {y2} {x} {y}")
			}
			Segment::Close => "Z".into(),
		})
		.collect()
}

fn sample() -> Path {
	let mut path = Path::default();
	path.move_to(10.0, 20.0);
	path.line_to(30.0, 40.0);
	path.quad_to(50.0, 60.0, 70.0, 80.0);
	path.curve_to(90.0, 100.0, 110.0, 120.0, 130.0, 140.0);
	path.close();
	path
}

#[test]
fn shearing_moves_every_x_by_its_height_and_keeps_y() {
	let mut path = sample();
	path.italic(0.5);
	assert_eq!(
		segments(&path),
		[
			"M 20 20",
			"L 50 40",
			"Q 80 60 110 80",
			"C 140 100 170 120 200 140",
			"Z",
		]
	);
}

#[test]
fn a_negative_slope_and_zero_leave_y_alone_too() {
	let mut back = sample();
	back.italic(-0.25);
	let expected = [
		"M 5 20".to_owned(),
		"L 20 40".to_owned(),
		"Q 35 60 50 80".to_owned(),
		"C 65 100 80 120 95 140".to_owned(),
		"Z".to_owned(),
	];
	assert_eq!(segments(&back), expected);
	let mut still = sample();
	still.italic(0.0);
	assert_eq!(segments(&still), segments(&sample()));
}

#[test]
fn the_bounds_follow_a_sheared_curve_rather_than_its_control_points() {
	let mut path = Path::default();
	path.move_to(0.0, 0.0);
	// A quadratic with an extreme above its endpoints, leaning right.
	path.quad_to(50.0, 100.0, 100.0, 100.0);
	let bounds = path.bounds().unwrap();
	path.italic(ITALIC_SLOPE);
	let sheared = path.bounds().unwrap();
	assert_eq!(sheared.y_min, bounds.y_min);
	assert_eq!(sheared.y_max, bounds.y_max);
	assert!(sheared.x_max > bounds.x_max);
	assert!(sheared.x_min <= bounds.x_min);
}

#[test]
fn an_empty_path_has_no_bounds_and_shears_to_nothing() {
	let mut path = Path::default();
	assert!(path.bounds().is_none());
	path.italic(ITALIC_SLOPE);
	assert!(path.bounds().is_none());
	assert!(segments(&path).is_empty());
}

#[test]
fn a_single_point_contour_still_draws_nothing_after_shearing() {
	let mut path = Path::default();
	path.move_to(5.0, 10.0);
	path.line_to(5.0, 10.0);
	path.close();
	assert!(path.bounds().is_none());
	path.italic(ITALIC_SLOPE);
	assert!(path.bounds().is_none());
}

#[test]
fn random_control_points_are_sheared_exactly() {
	struct Random(u64);
	impl Random {
		fn next(&mut self) -> u64 {
			self.0 ^= self.0 << 13;
			self.0 ^= self.0 >> 7;
			self.0 ^= self.0 << 17;
			self.0
		}
		fn coordinate(&mut self) -> f32 {
			(self.next() % 20_001) as f32 / 100.0 - 100.0
		}
	}
	let mut random = Random(0x1a2b_3c4d_0000_0001);
	for case in 0..500 {
		let mut path = Path::default();
		let mut expected = Path::default();
		path.move_to(random.coordinate(), random.coordinate());
		expected.move_to(0.0, 0.0);
		let slope = (random.next() % 2001) as f32 / 1000.0 - 1.0;
		for _ in 0..3 {
			let (x, y) = (random.coordinate(), random.coordinate());
			path.line_to(x, y);
			expected.line_to(x + y * slope, y);
		}
		let (x1, y1, x, y) = (
			random.coordinate(),
			random.coordinate(),
			random.coordinate(),
			random.coordinate(),
		);
		path.quad_to(x1, y1, x, y);
		expected.quad_to(x1 + y1 * slope, y1, x + y * slope, y);
		path.italic(slope);
		let moved = segments(&path);
		let wanted = segments(&expected);
		// The first move's coordinates were not recorded by `expected`.
		for (moved, wanted) in moved.iter().zip(wanted.iter()).skip(1) {
			assert_eq!(moved, wanted, "case {case}, slope {slope}");
		}
	}
}

#[test]
fn small_text_contrast_darkens_midtones_without_touching_the_ends() {
	use super::contrast;
	assert_eq!(contrast(0), 0);
	assert_eq!(contrast(255), 255);
	for value in 1..255 {
		assert!(contrast(value) >= value, "{value}");
	}
	assert!(contrast(128) > 128);
	assert!(contrast(64) > 64);
	assert!(contrast(192) > 192);
}

#[test]
fn small_text_contrast_is_monotonic() {
	use super::contrast;
	for value in 1..=255 {
		assert!(contrast(value) >= contrast(value - 1), "{value}");
	}
}

#[test]
fn small_text_contrast_darkens_only_coverage_bytes() {
	use super::darken_edges;
	let mut coverage = [0, 1, 64, 128, 192, 254, 255];
	let original = coverage;
	darken_edges(&mut coverage);
	assert_eq!(coverage[0], original[0]);
	assert_eq!(coverage[6], original[6]);
	assert!(
		coverage[1..6]
			.iter()
			.zip(&original[1..6])
			.all(|(a, b)| a >= b)
	);
	assert!(
		coverage[1..6]
			.iter()
			.zip(&original[1..6])
			.any(|(a, b)| a > b)
	);
}

#[test]
fn small_text_contrast_is_symmetric_around_the_midpoint() {
	use super::contrast;
	for value in 0..=127u8 {
		let low = u32::from(contrast(value)) - u32::from(value);
		let high = u32::from(contrast(255 - value)) - u32::from(255 - value);
		assert_eq!(low, high, "{value} and {}", 255 - value);
	}
}

#[test]
fn darkening_twice_never_lightens_and_settles() {
	use super::{contrast, darken_edges};
	let mut once = [0, 1, 32, 64, 128, 192, 254, 255];
	let original = once;
	darken_edges(&mut once);
	assert!(once.iter().zip(&original).all(|(new, old)| new >= old));
	let mut twice = once;
	darken_edges(&mut twice);
	assert_eq!(twice, once.map(contrast));
	assert_eq!(twice[0], 0);
	assert_eq!(twice[7], 255);
}

#[test]
fn small_text_contrast_leaves_the_outermost_values_exact() {
	use super::contrast;
	for value in [0, 1, 2, 253, 254, 255] {
		assert_eq!(contrast(value), value);
	}
}
