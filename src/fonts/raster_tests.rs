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
