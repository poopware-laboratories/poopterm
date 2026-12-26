//! Pixel equivalence and timing for highlight damage, including scrolling.
use super::{Canvas, DrawKey, Plan};
use crate::{
	parser::Parser,
	render::{
		glyphs::FontSet,
		grid::{GridView, draw_grid},
		painter::Painter,
	},
	term::{Frame, Term},
	theme::{Theme, ThemeKind},
	ui::selection::{CellPoint, Selection},
};

const KEY: DrawKey = DrawKey {
	session: 1,
	focused: true,
	selection: None,
	search_match: None,
	overlay: false,
};

fn fonts() -> FontSet {
	FontSet::new(
		crate::fonts::Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap(),
		Vec::new(),
	)
}

fn draw(
	pixels: &mut [u32],
	fonts: &mut FontSet,
	frame: &Frame,
	key: DrawKey,
	rows: Option<&[bool]>,
) {
	let bg = Theme::from_kind(ThemeKind::Poop).bg;
	let width = frame.cols * 10;
	let height = frame.rows * 20;
	let mut painter = Painter::new(pixels, width, height);
	for row in 0..frame.rows {
		if rows.is_none_or(|rows| rows[row]) {
			painter.rect(0, row * 20, width, 20, bg);
		}
	}
	let view = GridView {
		frame,
		origin: (0, 0),
		cell: (10, 20),
		px: 16.0,
		ascent: 15,
		scale: 1,
		default_bg: bg,
		link_color: 0x123456,
		selection_colors: (0x111111, 0xffffff),
		match_colors: (0, 0xffff00),
		selection: key.selection,
		search_match: key.search_match,
		focused: key.focused,
		padding: None,
		dim: None,
	};
	draw_grid(&mut painter, fonts, &view, rows);
}

fn update(canvas: &mut Canvas, fonts: &mut FontSet, frame: &mut Frame, key: DrawKey) {
	let width = frame.cols * 10;
	let height = frame.rows * 20;
	let plan = canvas.plan(frame, key, (width, height), true);
	let rows = match &plan {
		Plan::Full => None,
		Plan::Partial(damage) => {
			if damage.scroll > 0 {
				canvas.pixels.copy_within(damage.scroll * 20 * width.., 0);
			}
			Some(damage.rows.as_slice())
		}
		Plan::Panes(_) => unreachable!("one grid plans no panes"),
	};
	draw(&mut canvas.pixels, fonts, frame, key, rows);
	canvas.remember(frame, key);
}

#[test]
fn highlight_damage_and_scrolling_match_a_full_redraw_pixel_for_pixel() {
	let mut term = Term::new(12, 5, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let range = |row, col| {
		Some(Selection {
			start: CellPoint { row, col: 0 },
			end: CellPoint { row, col },
			block: false,
		})
	};
	for (input, selection, search_match) in [
		("abc猫e\u{301}\r\ndef\r\nghi", None, None),
		("", range(1, 2), None),
		("", range(1, 4), None),
		("\r\nnew\r\nlast\r\nscroll", range(1, 4), range(4, 3)),
		("", None, range(2, 4)),
		("", None, None),
		("\x1b[H\x1b[K猫", range(2, 2), None),
	] {
		parser.advance(&mut term, input.as_bytes());
		let key = DrawKey {
			selection,
			search_match,
			..KEY
		};
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; frame.cols * 10 * frame.rows * 20];
		draw(&mut expected, &mut fonts, &frame, key, None);
		update(&mut canvas, &mut fonts, &mut frame, key);
		assert_eq!(canvas.pixels, expected, "input {input:?}, key {key:?}");
	}
}

/// A kitty command placing a `width`×`height` image whose pixels vary in
/// color and alpha, at the cursor and without moving it.
fn image(control: &str, width: usize, height: usize) -> String {
	let pixels: Vec<u8> = (0..width * height)
		.flat_map(|i| [(i * 7) as u8, (i * 3) as u8, 90, (i * 13 % 256) as u8])
		.collect();
	let payload = String::from_utf8(crate::bench::images::base64(&pixels)).unwrap();
	format!("\x1b_Ga=T,f=32,s={width},v={height},C=1,q=2,{control};{payload}\x1b\\")
}

#[test]
fn images_match_a_full_redraw_pixel_for_pixel() {
	let mut term = Term::new(12, 6, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let steps = [
		"\x1b[44mblue bg\x1b[0m\r\nplain text\r\n\x1b[41mred\x1b[0m".to_owned(),
		format!("\x1b[H{}", image("i=1,p=1,z=-1", 25, 50)),
		format!("\x1b[2;3H{}", image("i=2,z=-1073741825,X=3,Y=4", 30, 30)),
		format!("\x1b[3;6H{}", image("i=3,z=2,c=3,r=2", 8, 8)),
		"\x1b[1;2Hxy\x1b[3;1H\x1b[42mgreen\x1b[0m".to_owned(),
		"\x1b[5;5H\x1b_Ga=p,i=1,p=1,C=1,q=2\x1b\\".to_owned(),
		"\x1b[6;1Hbottom".to_owned(),
		"\x1b_Ga=d,d=i,i=3\x1b\\".to_owned(),
		// An animation frame of image 1, then showing it.
		format!(
			"\x1b_Ga=f,i=1,f=24,x=2,y=3,s=2,v=2,q=2;{}\x1b\\",
			String::from_utf8(crate::bench::images::base64(&[200; 12])).unwrap()
		),
		"\x1b_Ga=a,i=1,c=2,q=2\x1b\\".to_owned(),
		"\r\n\r\nscrolled".to_owned(),
		"\x1b[2J".to_owned(),
		// Unicode placeholders: text showing a virtual placement, then the
		// image changing under unchanged text, then the placement going.
		format!("\x1b[H{}", image("i=4,U=1,c=3,r=2", 20, 30)),
		"\x1b[38;5;4m\u{10EEEE}\u{305}\u{10EEEE}\u{10EEEE}\r\n\u{10EEEE}\u{30d}\u{10EEEE}\x1b[m"
			.to_owned(),
		image("i=4,U=1,c=3,r=2", 10, 10),
		"\x1b_Ga=d,d=i,i=4\x1b\\".to_owned(),
	];
	for input in &steps {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; frame.cols * 10 * frame.rows * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "input {input:?}");
	}
}

#[test]
fn emoji_joined_across_cells_match_a_full_redraw_pixel_for_pixel() {
	// The first cell draws the glyph of both: a change to the second cell
	// must draw the first again, and a broken pair must draw both alone.
	let mut term = Term::new(6, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let joining = crate::render::cell_joins::tests::draw::joining_font();
	let mut fonts = FontSet::new(
		crate::fonts::Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap(),
		vec![joining],
	);
	let mut canvas = Canvas::new();
	for input in [
		"\u{1f1e6}",
		"\u{1f1e7}x",
		"\r\n\u{1f44d}",
		"\u{1f3fd}",
		"\x1b[1;2H\u{1f1e6}",
		"\x1b[2;3H\x1b[K",
	] {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; frame.cols * 10 * frame.rows * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "input {input:?}");
	}
	let toned = crate::render::glyphs::clusters::tests::RED;
	let flag = crate::render::glyphs::clusters::tests::GREEN;
	for (color, what) in [(flag, "the flag"), (toned, "the toned thumb")] {
		assert!(
			!canvas.pixels.contains(&(color & 0xff_ffff)),
			"{what} was undone"
		);
	}
}

#[test]
fn emoji_sequences_arriving_in_pieces_match_a_full_redraw_pixel_for_pixel() {
	// Each read leaves a cluster unfinished: the cell must be drawn again
	// when the rest of its sequence attaches to it.
	let mut term = Term::new(6, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let emoji = crate::render::glyphs::clusters::tests::emoji_font();
	let mut fonts = FontSet::new(
		crate::fonts::Font::from_bytes(crate::fonts::BUNDLED, 0).unwrap(),
		vec![emoji],
	);
	let mut canvas = Canvas::new();
	for input in [
		"a1",
		"\u{fe0f}",
		"\u{20e3}b",
		"\r\n\u{2764}\u{fe0f}",
		"\u{200d}",
		"\u{1f525}",
		"\r\n\u{1f525}\u{e0067}",
		"\u{e007f}x",
		"\x1b[1;2H2",
		"\x1b[2;1H\x1b[K",
	] {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; frame.cols * 10 * frame.rows * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "input {input:?}");
	}
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	let green = crate::render::glyphs::clusters::tests::GREEN & 0xff_ffff;
	assert!(
		!canvas.pixels.contains(&green),
		"the keycap was overwritten by the 2"
	);
}

#[test]
fn negative_z_images_cover_backgrounds_unless_far_below_and_never_text() {
	let mut fonts = fonts();
	let mut pixel = |control: &str, text: &str| {
		let mut term = Term::new(4, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
		let opaque = vec![255u8; 10 * 20 * 3];
		let payload = String::from_utf8(crate::bench::images::base64(&opaque)).unwrap();
		let input = format!(
			"\x1b[?25l\x1b[44m{text}\x1b[0m\x1b[H\x1b_Ga=T,f=24,s=10,v=20,C=1,q=2,{control};{payload}\x1b\\"
		);
		Parser::new().advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut pixels = vec![0; 4 * 10 * 2 * 20];
		draw(&mut pixels, &mut fonts, &frame, KEY, None);
		pixels
	};
	let blue = Theme::from_kind(ThemeKind::Poop).palette[4];
	// A blank cell with a blue background: the image is over it at z=-1 and
	// under it below INT32_MIN/2.
	assert_eq!(pixel("z=-1", " ")[0], 0xffffff);
	assert_eq!(pixel("z=-1073741825", " ")[0], blue);
	assert_eq!(pixel("z=0", " ")[0], 0xffffff);
	// Text stays on top of negative z, and is covered at z >= 0.
	let glyph = |pixels: Vec<u32>| {
		(0..20)
			.flat_map(|y| (0..10).map(move |x| y * 40 + x))
			.filter(|&i| pixels[i] != 0xffffff)
			.count()
	};
	assert!(glyph(pixel("z=-1", "█")) > 0);
	assert_eq!(glyph(pixel("z=1", "█")), 0);
}

#[test]
fn placeholders_show_the_image_fitted_and_centered_in_their_cells() {
	let mut term = Term::new(4, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	// A 40×20 image, red on the left and blue on the right, fitted into 2×2
	// cells (20×40 pixels): 20×10, centered vertically at y = 15.
	let pixels: Vec<u8> = (0..40 * 20)
		.flat_map(|i| {
			if i % 40 < 20 {
				[255, 0, 0]
			} else {
				[0, 0, 255]
			}
		})
		.collect();
	let payload = String::from_utf8(crate::bench::images::base64(&pixels)).unwrap();
	let input = format!(
		"\x1b[?25l\x1b_Ga=T,U=1,i=1,f=24,s=40,v=20,c=2,r=2,q=2;{payload}\x1b\\\
		 \x1b[31m\u{10EEEE}\u{10EEEE}\r\n\u{10EEEE}\u{30d}\u{10EEEE}x"
	);
	Parser::new().advance(&mut term, input.as_bytes());
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	let bg = Theme::from_kind(ThemeKind::Poop).bg;
	let mut pixels = vec![0; 4 * 10 * 2 * 20];
	draw(&mut pixels, &mut fonts(), &frame, KEY, None);
	let at = |x: usize, y: usize| pixels[y * 40 + x];
	assert_eq!([at(5, 5), at(15, 5), at(5, 14), at(5, 30)], [bg; 4]);
	assert_eq!([at(5, 15), at(9, 24)], [0xff0000; 2]);
	assert_eq!([at(10, 15), at(19, 24)], [0x0000ff; 2]);
	// No glyph is drawn for the placeholder character itself.
	assert!((0..20).all(|y| (0..20).all(|x| [bg, 0xff0000, 0x0000ff].contains(&at(x, y)))));
}

/// Transmits a 40×20 image, red on the left and blue on the right, as image 1.
fn red_and_blue() -> String {
	let pixels: Vec<u8> = (0..40 * 20)
		.flat_map(|i| [[255, 0, 0], [0, 0, 255]][i % 40 / 20])
		.collect();
	let payload = String::from_utf8(crate::bench::images::base64(&pixels)).unwrap();
	format!("\x1b[?25l\x1b_Ga=t,i=1,f=24,s=40,v=20,q=2;{payload}\x1b\\")
}

#[test]
fn placeholders_show_only_the_source_rectangle_of_their_placement() {
	// The last ten red columns and the first ten blue ones, over 2×1 cells.
	let input = format!(
		"{}\x1b_Ga=p,U=1,i=1,x=10,w=20,c=2,r=1,q=2\x1b\\\x1b[31m\u{10EEEE}\u{10EEEE}",
		red_and_blue()
	);
	let (_, pixels) = drawn(4, 2, &input);
	let at = |x: usize, y: usize| pixels[y * 40 + x];
	assert_eq!([at(0, 0), at(9, 19)], [0xff0000; 2]);
	assert_eq!([at(10, 0), at(19, 19)], [0x0000ff; 2]);
	assert!(!inked(&pixels, 40, (20, 0, 20, 40)));
}

#[test]
fn placeholders_keep_their_image_in_reverse_video() {
	let theme = Theme::from_kind(ThemeKind::Poop);
	// Fitted into 2×2 cells the image is 20×10, with ten rows free above it.
	let shown = format!(
		"{}\x1b_Ga=p,U=1,i=1,c=2,r=2,q=2\x1b\\\x1b[31m\u{10EEEE}\u{10EEEE}\r\n\u{10EEEE}\u{30d}\u{10EEEE}",
		red_and_blue()
	);
	for (mode, around) in [("", theme.bg), ("\x1b[?5h", theme.fg)] {
		let (_, pixels) = drawn(4, 2, &format!("{shown}{mode}"));
		let at = |x: usize, y: usize| pixels[y * 40 + x];
		assert_eq!([at(5, 15), at(15, 15)], [0xff0000, 0x0000ff], "{mode:?}");
		assert_eq!([at(5, 5), at(15, 30), at(25, 5)], [around; 3], "{mode:?}");
	}
}

#[test]
fn placeholders_naming_another_placement_redraw_partially_as_a_full_redraw_would() {
	let mut term = Term::new(6, 3, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let named = |id: u8| format!("\x1b[H\x1b[31;58;5;{id}m\u{10EEEE}\u{10EEEE}\x1b[m");
	let steps = [
		red_and_blue(),
		"\x1b_Ga=p,U=1,i=1,p=1,x=0,w=20,c=2,r=1,q=2\x1b\\".to_owned(),
		"\x1b_Ga=p,U=1,i=1,p=2,x=20,w=20,c=2,r=1,q=2\x1b\\".to_owned(),
		named(1),
		named(2),
		// The placement changes under the text that names it.
		"\x1b_Ga=p,U=1,i=1,p=2,x=10,w=20,c=2,r=1,q=2\x1b\\".to_owned(),
		"\x1b_Ga=d,d=i,i=1,p=2\x1b\\".to_owned(),
		named(1),
	];
	for input in &steps {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; 6 * 10 * 3 * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "after {input:?}");
	}
	// Placement 1 shows the red half again.
	assert_eq!(canvas.pixels[5], 0xff0000);
}

#[test]
fn program_cursor_and_selection_colors_are_drawn_and_redraw_the_grid() {
	let mut term = Term::new(4, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let key = DrawKey {
		selection: Some(Selection {
			start: CellPoint { row: 1, col: 0 },
			end: CellPoint { row: 1, col: 1 },
			block: false,
		}),
		..KEY
	};
	for input in [
		"",
		// Block cursor at (0, 0); selection on row 1.
		"\x1b]12;#ff0000\x07\x1b]17;#00ff00\x07",
		"\x1b]21;selection_background=;selection_foreground=\x07",
	] {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; 4 * 10 * 2 * 20];
		draw(&mut expected, &mut fonts, &frame, key, None);
		update(&mut canvas, &mut fonts, &mut frame, key);
		assert!(canvas.pixels == expected, "input {input:?}");
	}
	let mut frame = Frame::default();
	parser.advance(&mut term, b"\x1b]21;selection_background=#00ff00\x07");
	term.snapshot(&mut frame);
	let mut pixels = vec![0; 4 * 10 * 2 * 20];
	draw(&mut pixels, &mut fonts, &frame, key, None);
	assert_eq!(pixels[0], 0xff0000, "cursor");
	assert_eq!(pixels[20 * 40], 0x00ff00, "selection background");
}

#[test]
fn reverse_screen_paints_blanks_in_the_foreground_and_redraws_fully() {
	let mut term = Term::new(4, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let theme = Theme::from_kind(ThemeKind::Poop);
	for (input, corner) in [
		("ab\x1b[?25l", theme.bg),
		("\x1b[?5h", theme.fg),
		("\x1b[2;3Hc", theme.fg),
		("\x1b[?5l", theme.bg),
	] {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; 4 * 10 * 2 * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "input {input:?}");
		assert_eq!(expected[4 * 10 * 2 * 20 - 1], corner, "input {input:?}");
	}
}

#[test]
#[ignore = "rendering benchmark; run explicitly in release mode"]
fn highlight_rendering_throughput() {
	let mut term = Term::new(100, 30, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, "hello 猫 e\u{301}\r\n".repeat(30).as_bytes());
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	let mut fonts = fonts();
	for full in [true, false] {
		let mut canvas = Canvas::new();
		let start = std::time::Instant::now();
		for index in 0..300 {
			let row = index % 30 + frame.first_row;
			let key = DrawKey {
				selection: Some(Selection {
					start: CellPoint { row, col: 1 },
					end: CellPoint { row, col: 5 },
					block: false,
				}),
				..KEY
			};
			if full {
				canvas.invalidate();
			}
			update(&mut canvas, &mut fonts, &mut frame.clone(), key);
		}
		println!(
			"highlight full={full}: {:?} for 300 frames",
			start.elapsed()
		);
	}
}

#[cfg(test)]
mod block_selection {
	use super::*;

	fn select(start: (usize, usize), end: (usize, usize), block: bool) -> DrawKey {
		let point = |(row, col)| CellPoint { row, col };
		DrawKey {
			selection: Some(Selection {
				start: point(start),
				end: point(end),
				block,
			}),
			..KEY
		}
	}

	/// The selection background is drawn exactly in the cells `selected`
	/// says, on a 6x4 grid of 10x20 cells with an empty theme background.
	fn assert_highlight(key: DrawKey, selected: impl Fn(usize, usize) -> bool) {
		let term = Term::new(6, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut pixels = vec![0; 6 * 10 * 4 * 20];
		draw(&mut pixels, &mut fonts(), &frame, key, None);
		for row in 0..4 {
			for col in 0..6 {
				let pixel = pixels[(row * 20 + 10) * 60 + col * 10 + 5];
				let highlighted = pixel == 0xffffff;
				assert_eq!(
					highlighted,
					selected(row, col),
					"cell ({row}, {col}): {pixel:06x}"
				);
			}
		}
	}

	#[test]
	fn a_block_highlights_only_its_rectangle() {
		assert_highlight(select((1, 4), (2, 2), true), |row, col| {
			(1..=2).contains(&row) && (2..=4).contains(&col)
		});
	}

	#[test]
	fn the_same_drag_without_alt_highlights_the_text_between() {
		assert_highlight(select((1, 4), (2, 2), false), |row, col| {
			(row == 1 && col >= 4) || (row == 2 && col <= 2)
		});
	}

	#[test]
	fn switching_between_block_and_linear_redraws_like_a_full_frame() {
		let mut term = Term::new(8, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
		Parser::new().advance(&mut term, b"one two\r\nthree\r\nfour five\r\nsix");
		let mut fonts = fonts();
		let mut canvas = Canvas::new();
		for key in [
			KEY,
			select((0, 5), (2, 1), true),
			select((0, 5), (2, 1), false),
			select((0, 5), (3, 6), true),
			select((1, 2), (1, 2), true),
			KEY,
		] {
			let mut frame = Frame::default();
			term.snapshot(&mut frame);
			let mut expected = vec![0; 8 * 10 * 4 * 20];
			draw(&mut expected, &mut fonts, &frame, key, None);
			update(&mut canvas, &mut fonts, &mut frame, key);
			assert!(canvas.pixels == expected, "key {key:?}");
		}
	}
}

#[test]
fn concealing_and_revealing_text_matches_a_full_redraw_pixel_for_pixel() {
	let mut term = Term::new(6, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let selected = Some(Selection {
		start: CellPoint { row: 0, col: 1 },
		end: CellPoint { row: 0, col: 2 },
		block: false,
	});
	for (input, selection) in [
		("\x1b[8;4;31mabc\x1b[m\x1b[H", None),
		("", selected),
		("\x1b[1;1;1;3;28$r", selected),
		("\x1b[1;1;1;2;8$t", None),
		("\x1b[1;1;1;3;0$r", None),
	] {
		parser.advance(&mut term, input.as_bytes());
		let key = DrawKey { selection, ..KEY };
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; 6 * 10 * 2 * 20];
		draw(&mut expected, &mut fonts, &frame, key, None);
		update(&mut canvas, &mut fonts, &mut frame, key);
		assert!(canvas.pixels == expected, "input {input:?}");
	}
}

#[test]
fn a_blinking_cursor_redraws_partially_as_a_full_redraw_would() {
	let mut term = Term::new(6, 2, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, b"\x1b[1 qab\r\ncd");
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	let start = std::time::Instant::now();
	let blink = crate::ui::cursor_blink::CursorBlink::new(start);
	for millis in [0, 600, 1100, 1600, 2000] {
		let now = start + std::time::Duration::from_millis(millis);
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		crate::ui::cursor_blink::hide_when_off(&mut frame, &blink, now, true);
		assert_eq!(
			frame.cursor.is_some(),
			(millis / 500) % 2 == 0,
			"{millis} ms"
		);
		let mut expected = vec![0; 6 * 10 * 2 * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "{millis} ms");
	}
}

/// The frame after `input`, drawn whole into a fresh buffer.
fn drawn(cols: usize, rows: usize, input: &str) -> (Frame, Vec<u32>) {
	let mut term = Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, input.as_bytes());
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	let mut pixels = vec![0; cols * 10 * rows * 20];
	draw(&mut pixels, &mut fonts(), &frame, KEY, None);
	(frame, pixels)
}

/// Whether any pixel of the box `x`, `y`, `w` by `h` differs from the
/// default background, in a buffer `width` pixels wide.
fn inked(pixels: &[u32], width: usize, (x, y, w, h): (usize, usize, usize, usize)) -> bool {
	let bg = Theme::from_kind(ThemeKind::Poop).bg;
	(y..y + h).any(|row| pixels[row * width + x..][..w].iter().any(|&px| px != bg))
}

#[test]
fn double_size_rows_redraw_partially_as_a_full_redraw_would() {
	let mut term = Term::new(8, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	for input in [
		"abc\r\nBig\r\nBig\r\nxyz",
		"\x1b[1;1H\x1b#6",
		"\x1b[2;1H\x1b#3\x1b[3;1H\x1b#4",
		"\x1b[41m\x1b[1;2HQ\x1b[m",
		"\x1b[1;1H\x1b#5",
		"\x1b[4;1H\n",
		"\x1b[2J",
	] {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; 8 * 10 * 4 * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "after {input:?}");
	}
}

#[test]
fn soft_character_sets_redraw_partially_as_a_full_redraw_would() {
	let mut term = Term::new(8, 4, Theme::from_kind(ThemeKind::Poop), "/".into());
	let mut parser = Parser::new();
	let mut fonts = fonts();
	let mut canvas = Canvas::new();
	for input in [
		"ab\r\n\x1b( @!!\x1b(B\r\n\x1b#3\x1b( @!\"",
		// Glyphs arrive for characters already on screen, then change.
		"\x1bP1;1;0;5;0;2;16;0{ @~~~~~/~~~~~/~~~~~\x1b\\",
		"\x1bP1;1;0;5;0;2;16;0{ @NNNNN/wwwww\x1b\\",
		"\x1bP1;2;1;5;0;2;16;0{ @~\x1b\\",
		"\x1b[!p\x1b[4;1H\x1b( @!\"",
		"\x1bP1;1;0;6;0;2;16;0{ @NNNNN\x1b\\",
		"\x1bc",
	] {
		parser.advance(&mut term, input.as_bytes());
		let mut frame = Frame::default();
		term.snapshot(&mut frame);
		let mut expected = vec![0; 8 * 10 * 4 * 20];
		draw(&mut expected, &mut fonts, &frame, KEY, None);
		update(&mut canvas, &mut fonts, &mut frame, KEY);
		assert!(canvas.pixels == expected, "after {input:?}");
	}
}

#[test]
fn a_double_width_row_gives_each_character_two_cells() {
	let (_, pixels) = drawn(8, 1, "\x1b[?25l\x1b#6\x1b[41mA\x1b[mB");
	let width = 80;
	// A's red background covers its two cells, and B starts after them.
	let bg = pixels[19 * width];
	assert!(
		(0..20).all(|x| pixels[19 * width + x] == bg),
		"two cells of red"
	);
	assert_ne!(
		pixels[19 * width + 20],
		bg,
		"B's cell has the default background"
	);
	assert!(
		inked(&pixels, width, (20, 0, 20, 20)),
		"B is drawn in cells 2 and 3"
	);
	assert!(
		!inked(&pixels, width, (40, 0, 40, 20)),
		"the second half stays empty"
	);
}

#[test]
fn a_double_width_glyph_is_centered_in_its_wide_cell() {
	let (_, pixels) = drawn(8, 1, "\x1b#6I");
	let width = 80;
	let columns: Vec<usize> = (0..20)
		.filter(|&x| (0..20).any(|y| pixels[y * width + x] != Theme::from_kind(ThemeKind::Poop).bg))
		.collect();
	let (first, last) = (columns[0], *columns.last().unwrap());
	assert!(
		first >= 5 && last <= 14,
		"ink from {first} to {last} sits in the middle"
	);
}

#[test]
fn decdhl_halves_show_the_top_and_bottom_of_a_tall_glyph() {
	let (_, pixels) = drawn(8, 2, "\x1b#3E\r\n\x1b#4E");
	let width = 80;
	// The top half's ink runs down to its bottom edge, and the bottom
	// half's starts at its top edge: one glyph across both rows.
	assert!(
		inked(&pixels, width, (0, 19, 20, 1)),
		"top half reaches its last line"
	);
	assert!(
		inked(&pixels, width, (0, 20, 20, 1)),
		"bottom half starts at its first line"
	);
	// The glyph is twice as wide as a normal E: it reaches past one cell.
	assert!(inked(&pixels, width, (10, 0, 10, 40)));
	let (_, single) = drawn(8, 2, "E");
	assert!(
		!inked(&single, width, (0, 19, 10, 2)),
		"a normal E stays inside its row"
	);
}

#[test]
fn the_cursor_on_a_double_row_is_two_cells_wide() {
	let (frame, pixels) = drawn(8, 1, "\x1b#6ab");
	assert_eq!(frame.cursor, Some((2, 0)));
	let width = 80;
	// The focused block cursor fills cells 4 and 5 of the screen.
	let cursor = pixels[10 * width + 40];
	assert!((40..60).all(|x| pixels[10 * width + x] == cursor));
	assert_ne!(pixels[10 * width + 60], cursor);
}

#[test]
fn the_cursor_past_a_double_rows_half_shows_at_its_end() {
	let (frame, _) = drawn(8, 1, "\x1b#6\x1b[1;7H");
	assert_eq!(frame.cursor, Some((3, 0)));
}

#[test]
fn a_selection_on_a_double_row_covers_both_cells_of_each_character() {
	let mut term = Term::new(8, 1, Theme::from_kind(ThemeKind::Poop), "/".into());
	Parser::new().advance(&mut term, b"\x1b[?25l\x1b#6abc");
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	let selection = Some(Selection {
		start: CellPoint {
			row: frame.first_row,
			col: 1,
		},
		end: CellPoint {
			row: frame.first_row,
			col: 1,
		},
		block: false,
	});
	let mut pixels = vec![0; 80 * 20];
	draw(
		&mut pixels,
		&mut fonts(),
		&frame,
		DrawKey { selection, ..KEY },
		None,
	);
	// Column 1 is the second character: screen cells 2 and 3.
	let selected = pixels[80 + 20];
	assert!((20..40).all(|x| pixels[80 + x] == selected));
	assert_ne!(pixels[80 + 19], selected, "a is not selected");
	assert_ne!(pixels[80 + 40], selected, "c is not selected");
}

#[test]
fn a_wide_character_on_a_double_width_row_spans_four_cells() {
	let (_, pixels) = drawn(8, 1, "\x1b[?25l\x1b#6\x1b[42m猫\x1b[mx");
	let width = 80;
	let green = pixels[19 * width];
	assert!(
		(0..40).all(|x| pixels[19 * width + x] == green),
		"four cells of green"
	);
	assert_ne!(pixels[19 * width + 40], green);
	assert!(
		inked(&pixels, width, (40, 0, 20, 20)),
		"x follows in cells 5 and 6"
	);
}

#[test]
fn decdhl_backgrounds_fill_two_cells_on_both_halves() {
	let (_, pixels) = drawn(
		8,
		2,
		"\x1b[?25l\x1b#3\x1b[44m \x1b[m\r\n\x1b#4\x1b[44m \x1b[m",
	);
	let width = 80;
	let blue = pixels[0];
	for y in [0, 19, 20, 39] {
		assert!((0..20).all(|x| pixels[y * width + x] == blue), "row {y}");
		assert_ne!(pixels[y * width + 20], blue, "row {y} ends after two cells");
	}
}

#[test]
fn the_halves_of_a_decdhl_pair_line_up_into_one_glyph() {
	// The bottom row of the top half and the top row of the bottom half
	// hold the two sides of one cut: their ink starts and ends together.
	let (_, pixels) = drawn(8, 2, "\x1b[?25l\x1b#3H\r\n\x1b#4H");
	let width = 80;
	let bg = Theme::from_kind(ThemeKind::Poop).bg;
	let ink = |y: usize| -> Vec<usize> { (0..20).filter(|&x| pixels[y * width + x] != bg).collect() };
	let (above, below) = (ink(19), ink(20));
	assert!(!above.is_empty() && !below.is_empty());
	assert_eq!(above.first(), below.first());
	assert_eq!(above.last(), below.last());
}
