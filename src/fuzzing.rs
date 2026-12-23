//! Hidden facade over the emulation core for the `cargo-fuzz` targets in
//! `fuzz/`. Compiled only with the `fuzzing` feature, which only the fuzz
//! crate turns on, so the shipped binary and its dependency list do not
//! carry it.
//!
//! Everything here is a test: each function checks what must hold for any
//! input and returns nothing, so the targets stay one line each and a
//! failure names the bytes that caused it. The entry points cover every
//! parser of untrusted input: the tokenizer against vte, the same tokenizer
//! against its x86-64-v3 copy, the terminal model, inflate against
//! `miniz_oxide`, and the image decoders within their limits.

use crate::{
	gif,
	graphics::Bitmap,
	inflate::{zlib, zlib_start},
	parser::Parser,
	png,
	sixel::Transfer,
	term::{Frame, Term},
	theme::{Theme, ThemeKind},
	vt::oracle_tests,
};

/// A terminal of the size a caller asks for, with cheap cells and history.
fn terminal(cols: usize, rows: usize) -> Term {
	let mut term = Term::new(cols, rows, Theme::from_kind(ThemeKind::Poop), "/".into());
	(term.cell_width, term.cell_height) = (8, 16);
	term.scrollback_limit = 64;
	term
}

/// What must hold after any read: the cursor is on the screen, every row is
/// whole, and the frame the renderer takes has the grid's size.
fn invariants(term: &mut Term, at: usize) {
	assert!(
		term.cx <= term.cols && term.cy < term.rows,
		"at {at}: cursor {},{} in {}x{}",
		term.cx,
		term.cy,
		term.cols,
		term.rows
	);
	for row in 0..term.scrollback.len() + term.rows {
		let cells = term
			.row_cells(row)
			.unwrap_or_else(|| panic!("at {at}: row {row} missing"));
		assert!(
			cells.len() >= term.cols || row < term.scrollback.len(),
			"at {at}: row {row} short"
		);
	}
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	assert_eq!((frame.cols, frame.rows), (term.cols, term.rows), "at {at}");
	for row in 0..frame.rows {
		assert_eq!(frame.row(row).len(), frame.cols, "at {at}: row {row}");
	}
}

/// Feeds `data` to one terminal whole and to another one byte at a time,
/// resizing both as bytes arrive, and checks the invariants as it goes. The
/// two reads exercise the promise that sequences split across reads are
/// completed rather than lost.
pub fn terminal_stream(data: &[u8]) {
	let cols = 1 + usize::from(data.first().copied().unwrap_or(80)) % 120;
	let rows = 1 + usize::from(data.get(1).copied().unwrap_or(24)) % 40;
	let stream = data.get(2..).unwrap_or_default();
	let mut whole = terminal(cols, rows);
	Parser::new().advance(&mut whole, stream);
	invariants(&mut whole, 0);
	let mut split = terminal(cols, rows);
	let mut parser = Parser::new();
	for (index, byte) in stream.iter().enumerate() {
		parser.advance(&mut split, std::slice::from_ref(byte));
		if index % 97 == 0 {
			let cols = 1 + usize::from(*byte) % 120;
			let rows = 1 + usize::from(*byte / 3) % 40;
			split.resize(cols, rows);
		}
		if index % 16 == 0 {
			invariants(&mut split, index);
			split.responses.clear();
		}
	}
	invariants(&mut split, stream.len());
}

/// Wraps `data` in each kind of string a program can send, so a target
/// reaches OSC, DCS, APC and Sixel payloads that random streams would form
/// only by accident.
pub fn string_streams(data: &[u8]) {
	const WRAPPERS: [(&[u8], &[u8]); 6] = [
		(b"\x1b]", b"\x07"),
		(b"\x1b]", b"\x1b\\"),
		(b"\x1bP", b"\x1b\\"),
		(b"\x1b_", b"\x1b\\"),
		(b"\x1bP0;0;0q", b"\x1b\\"),
		(b"\x1b_G", b"\x1b\\"),
	];
	for (open, close) in WRAPPERS {
		let mut term = terminal(80, 24);
		let mut parser = Parser::new();
		parser.advance(&mut term, open);
		parser.advance(&mut term, data);
		parser.advance(&mut term, close);
		invariants(&mut term, 0);
	}
}

/// The vte differential check the tests run, on arbitrary bytes.
pub fn tokenizer_matches_vte(data: &[u8]) {
	oracle_tests::check(data, &[]);
	if data.len() <= 64 {
		let splits: Vec<usize> = (1..data.len()).collect();
		oracle_tests::check(data, &splits);
	}
}

/// The x86-64-v3 tokenizer copy and the baseline copy must leave identical
/// terminals. Does nothing on a CPU without the features.
pub fn dispatch_matches(data: &[u8]) {
	let Some(cpu) = crate::cpu::V3::detect() else {
		return;
	};
	let cols = 1 + usize::from(data.first().copied().unwrap_or(40)) % 80;
	let stream = data.get(1..).unwrap_or_default();
	let mut baseline = terminal(cols, 12);
	let mut v3 = terminal(cols, 12);
	let (mut baseline_parser, mut v3_parser) = (Parser::new(), Parser::new());
	for read in stream.chunks(7) {
		baseline_parser.0.advance_with(&mut baseline, read);
		crate::cpu::run!(cpu, v3_parser.0.advance_with(&mut v3, read));
	}
	assert_eq!(state(&v3), state(&baseline), "{stream:?}");
}

/// Everything a stream can change that the variants must agree on: cursor,
/// cells, modes, charsets, replies and title.
type State = (
	(usize, usize, bool, Option<char>),
	Vec<u128>,
	(bool, crate::term::Charsets),
	Vec<Vec<u8>>,
	String,
);

fn state(term: &Term) -> State {
	let history = term.scrollback.iter();
	let screen = term.grid.iter().map(Vec::as_slice);
	let rows = history.chain(screen);
	(
		(term.cx, term.cy, term.wrap_pending, term.last_printed),
		rows
			.flat_map(|row| row.iter().map(|cell| cell.bits()))
			.collect(),
		(term.insert_mode, term.charsets),
		term.responses.clone(),
		term.title.clone(),
	)
}

/// Our inflate and `miniz_oxide` must agree on a stream's body, and ours
/// must refuse anything `miniz_oxide` refuses. `miniz_oxide` does not check
/// the zlib checksum and ignores input after it, so it accepts streams we
/// correctly refuse; comparing the body through `zlib_start` keeps that
/// oracle limitation from hiding a real difference.
pub fn inflate_matches(data: &[u8]) {
	const LIMIT: usize = 1 << 22;
	let oracle = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, LIMIT).ok();
	match oracle {
		Some(body) => {
			assert_eq!(
				zlib_start(data, body.len()),
				Some(body.clone()),
				"{data:02x?}"
			);
			// A damaged checksum may make the real decoder refuse; when it
			// accepts, it must produce the same bytes.
			if let Some(ours) = zlib(data, 64, LIMIT) {
				assert_eq!(ours, body, "{data:02x?}");
			}
		}
		None => assert!(
			zlib(data, 64, LIMIT).is_none(),
			"we accepted what miniz_oxide refused: {data:02x?}"
		),
	}
}

/// Every decoded image keeps its pixel buffer consistent with its size and
/// within the decoder's limits.
fn bitmap_invariants(bitmap: &Bitmap, max_pixels: usize) {
	assert_eq!(
		bitmap.pixels.len(),
		bitmap.width * bitmap.height,
		"{}x{} lacks its pixels",
		bitmap.width,
		bitmap.height
	);
	assert!(
		bitmap.pixels.len() <= max_pixels,
		"{}x{} is past the limit",
		bitmap.width,
		bitmap.height
	);
}

/// Our PNG decoder on arbitrary bytes: no panic, bounded output.
pub fn png_stream(data: &[u8]) {
	const MAX_PIXELS: usize = 1 << 20;
	if let Ok(image) = png::decode(data, 4096, MAX_PIXELS) {
		assert_eq!(image.pixels.len(), image.width * image.height);
		assert!(
			image.pixels.len() <= MAX_PIXELS,
			"{}x{} is past the limit",
			image.width,
			image.height
		);
	}
}

/// Our GIF decoder on arbitrary bytes: no panic, bounded output.
pub fn gif_stream(data: &[u8]) {
	const MAX_PIXELS: usize = 1 << 20;
	let limits = gif::Limits {
		max_side: 4096,
		max_pixels: MAX_PIXELS,
		max_frames: 64,
	};
	if let Ok(gif) = gif::decode(data, limits) {
		assert!(gif.width <= 4096 && gif.height <= 4096);
		assert!(gif.width * gif.height <= MAX_PIXELS);
		assert!(gif.frames.len() <= limits.max_frames);
		for frame in &gif.frames {
			assert_eq!(frame.pixels.len(), gif.width * gif.height);
		}
	}
}

/// Our Sixel decoder on arbitrary bytes: no panic, bounded output.
pub fn sixel_stream(data: &[u8]) {
	let mut transfer = Transfer::new(0, 0);
	transfer.extend(data);
	if let Some(bitmap) = transfer.finish(0, 0x00ff_ffff) {
		bitmap_invariants(&bitmap, 16 * 1024 * 1024);
	}
}

/// The D-Bus wire decoder on arbitrary bytes: no panic, and no more values
/// than the input could hold.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn dbus_message(data: &[u8]) {
	if let Ok(message) = crate::dbus::message::Message::decode(data) {
		assert!(
			message.body.len() <= data.len(),
			"more body values than bytes"
		);
	}
}

/// macOS, Windows and other targets without a D-Bus client (see `src/dbus`)
/// keep a no-op; the fuzz workflow runs on Linux.
#[cfg(not(all(unix, not(target_os = "macos"))))]
pub fn dbus_message(_data: &[u8]) {}

/// Our font parser and rasterizer on arbitrary bytes: no panic, and every
/// bitmap keeps its pixel buffer consistent with its size.
pub fn font(data: &[u8]) {
	use crate::fonts::Font;
	let Ok(font) = Font::from_bytes(data.to_vec(), 0) else {
		return;
	};
	for ch in ['A', 'é', '漢', '🙂', '\u{0}'] {
		for px in [4.0, 12.0, 64.0] {
			let (metrics, coverage) = font.rasterize(ch, px);
			assert_eq!(
				coverage.len(),
				metrics.width * metrics.height,
				"rasterize {ch:?} at {px}"
			);
			if let Some((metrics, pixels)) = font.rasterize_color(ch, px) {
				assert_eq!(
					pixels.len(),
					metrics.width * metrics.height,
					"color {ch:?} at {px}"
				);
			}
		}
	}
}
