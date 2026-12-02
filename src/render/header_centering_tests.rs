//! Pixel tests that header text and icons sit on the middle of their
//! boxes by their visible ink: capitals for titles, the mark for icons.
use super::{
	header::{HeaderButton, HeaderTab, Icon, Rect, TabShape, body, close_rect},
	header_tests::{COLORS, Drawn, WIDTH, button, draw, header},
	label::Label,
};

fn tab(title: &str, close: Option<bool>) -> HeaderTab<'_> {
	HeaderTab {
		x: 10,
		width: 200,
		label: Label {
			title,
			status: None,
			colors: (COLORS.fg, COLORS.dim),
		},
		fill: None,
		badge: None,
		shape: TabShape::Floating,
		panes: None,
		progress: None,
		close,
		active: false,
	}
}

/// The bounds of the pixels in `rect` that show: white ink at about
/// `optical::SEEN` coverage or more over the bar.
fn ink(drawn: &Drawn, (x, y, w, h): Rect) -> Rect {
	let lit = |column, row| {
		let pixel = drawn.at(column, row);
		pixel != COLORS.separator && (pixel & 0xff) > (COLORS.bar & 0xff) + 0x1c
	};
	let points: Vec<_> = (y..y + h)
		.flat_map(|row| (x..x + w).map(move |column| (column, row)))
		.filter(|&(column, row)| lit(column, row))
		.collect();
	assert!(!points.is_empty(), "no ink in {:?}", (x, y, w, h));
	let span = |values: Vec<usize>| (*values.iter().min().unwrap(), *values.iter().max().unwrap());
	let (left, right) = span(points.iter().map(|p| p.0).collect());
	let (top, bottom) = span(points.iter().map(|p| p.1).collect());
	(left, top, right - left + 1, bottom - top + 1)
}

/// The rows free above and below `ink` inside the band `(y, height)`.
fn margins((_, top, _, height): Rect, (y, band): (usize, usize)) -> (usize, usize) {
	(top - y, (y + band) - (top + height))
}

/// Whether the margins differ by at most the one odd row, which goes below.
fn centered((above, below): (usize, usize)) -> bool {
	below == above || below == above + 1
}

#[test]
fn title_capitals_sit_on_the_middle_of_the_tab_body() {
	for scale in [1, 2] {
		let drawn = draw(&header(scale, vec![tab("HH", None)], Vec::new()));
		let (_, y, _, height) = body(10, 200, (4, 44 * scale), scale);
		let found = ink(&drawn, (10, y, 150, height));
		let margins = margins(found, (y, height));
		assert!(centered(margins), "{margins:?} at {scale}x");
	}
}

#[test]
fn titles_with_and_without_descenders_share_their_capitals_rows() {
	for scale in [1, 2] {
		let (_, y, _, height) = body(10, 200, (4, 44 * scale), scale);
		let caps = ink(
			&draw(&header(scale, vec![tab("HH", None)], Vec::new())),
			(10, y, 150, height),
		);
		let mixed = ink(
			&draw(&header(scale, vec![tab("Hgyp", None)], Vec::new())),
			(10, y, 150, height),
		);
		assert_eq!(mixed.1, caps.1, "the same cap line at {scale}x");
		assert!(mixed.3 > caps.3, "descenders reach below the baseline");
	}
}

#[test]
fn lowercase_titles_keep_the_baseline_of_capitals() {
	let (_, y, _, height) = body(10, 200, (4, 44), 1);
	let caps = ink(
		&draw(&header(1, vec![tab("HH", None)], Vec::new())),
		(10, y, 150, height),
	);
	let lower = ink(
		&draw(&header(1, vec![tab("xxx", None)], Vec::new())),
		(10, y, 150, height),
	);
	assert_eq!(lower.1 + lower.3, caps.1 + caps.3, "same bottom row");
	assert!(lower.1 > caps.1, "x is shorter than H");
}

#[test]
fn the_close_cross_sits_on_the_middle_of_its_button() {
	for scale in [1, 2] {
		let rect = close_rect(10, 200, (4, 44 * scale), scale);
		let drawn = draw(&header(scale, vec![tab("", Some(false))], Vec::new()));
		let found = ink(&drawn, rect);
		let rows = margins(found, (rect.1, rect.3));
		let columns = margins((0, found.0, 0, found.2), (rect.0, rect.2));
		assert!(centered(rows), "rows {rows:?} at {scale}x");
		assert!(
			columns.0.abs_diff(columns.1) <= 1,
			"columns {columns:?} at {scale}x"
		);
	}
}

#[test]
fn arrow_marks_sit_on_the_middle_of_their_button() {
	for icon in [Icon::Left, Icon::Right] {
		let drawn = draw(&header(1, Vec::new(), vec![button(icon, false, true)]));
		let (x, y, w, h) = button(icon, false, true).rect;
		let found = ink(&drawn, (x, y, w, h));
		let rows = margins(found, (y, h));
		assert!(centered(rows), "{icon:?} rows {rows:?}");
		let columns = margins((0, found.0, 0, found.2), (x, w));
		assert!(
			columns.0.abs_diff(columns.1) <= 1,
			"{icon:?} columns {columns:?}"
		);
	}
}

#[test]
fn text_stays_inside_the_image_when_the_band_is_tiny() {
	// A 2-pixel header leaves no room: the title is clamped, never placed
	// above the first row, and drawing does not panic.
	let mut small = header(1, vec![tab("HH", None)], Vec::new());
	(small.y, small.height) = (0, 2);
	let drawn = draw(&small);
	assert!(
		(0..WIDTH).all(|x| drawn.at(x, 99) == 0),
		"nothing at the bottom"
	);
}

/// The doubled middle row of `ink`, so odd heights stay exact.
fn ink_middle((_, top, _, height): Rect) -> usize {
	2 * top + height
}

#[test]
fn the_plus_mark_and_title_capitals_share_one_center_row() {
	for scale in [1, 2] {
		let bounds = (4, 36 * scale);
		let (x, y, w, h) = body(260, 26 * scale, bounds, scale);
		let plus = HeaderButton {
			rect: (x, y, w, h),
			..button(Icon::Plus, false, true)
		};
		let mut bar = header(scale, vec![tab("HH", None)], vec![plus]);
		(bar.y, bar.height) = bounds;
		let drawn = draw(&bar);
		let (_, ty, _, th) = body(10, 200, bounds, scale);
		let caps = ink(&drawn, (10, ty, 150, th));
		let mark = ink(&drawn, (x, y, w, h));
		let (caps, mark) = (ink_middle(caps), ink_middle(mark));
		assert!(
			caps.abs_diff(mark) <= 1,
			"caps {caps} mark {mark} at {scale}x"
		);
	}
}
