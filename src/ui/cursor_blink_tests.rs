//! Blink phases, restarts and the idle stop.
use super::*;

fn at(start: Instant, millis: u64) -> Instant {
	start + Duration::from_millis(millis)
}

#[test]
fn a_blinking_cursor_shows_then_hides_each_half_second() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	let phases: Vec<bool> = [0, 499, 500, 999, 1000, 1499, 1500]
		.iter()
		.map(|&ms| blink.shown(at(start, ms), true))
		.collect();
	assert_eq!(phases, [true, true, false, false, true, true, false]);
}

#[test]
fn a_steady_cursor_always_shows() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	assert!((0..40).all(|half| blink.shown(at(start, half * 250), false)));
	assert_eq!(blink.next_change(at(start, 700), false), None);
}

#[test]
fn restarting_shows_the_cursor_at_once() {
	let start = Instant::now();
	let mut blink = CursorBlink::new(start);
	assert!(!blink.shown(at(start, 700), true));
	blink.restart(at(start, 700));
	assert!(blink.shown(at(start, 700), true));
	assert!(blink.shown(at(start, 1199), true));
	assert!(!blink.shown(at(start, 1200), true));
}

#[test]
fn the_next_change_is_the_next_half_second_boundary() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	assert_eq!(blink.next_change(start, true), Some(at(start, 500)));
	assert_eq!(
		blink.next_change(at(start, 499), true),
		Some(at(start, 500))
	);
	assert_eq!(
		blink.next_change(at(start, 500), true),
		Some(at(start, 1000))
	);
	assert_eq!(
		blink.next_change(at(start, 1234), true),
		Some(at(start, 1500))
	);
}

#[test]
fn an_idle_cursor_stops_blinking_shown() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	let idle = start + IDLE;
	assert!(blink.shown(idle, true));
	assert!(blink.shown(idle + HALF, true));
	assert_eq!(blink.next_change(idle, true), None);
	// The last change before it is a whole number of halves in.
	assert_eq!(
		blink.next_change(idle - Duration::from_millis(1), true),
		Some(idle)
	);
	assert_eq!(
		IDLE.as_millis() % (2 * HALF.as_millis()),
		0,
		"it ends on a shown half"
	);
}

#[test]
fn a_clock_before_the_start_counts_as_the_start() {
	let start = Instant::now() + Duration::from_secs(1);
	let blink = CursorBlink::new(start);
	assert!(blink.shown(Instant::now(), true));
	assert_eq!(
		blink.next_change(Instant::now(), true),
		Some(at(start, 500))
	);
}

#[test]
fn only_a_focused_window_without_reduced_motion_blinks() {
	assert!(blinks(true, true, false));
	assert!(!blinks(false, true, false), "not requested");
	assert!(!blinks(true, false, false), "unfocused");
	assert!(!blinks(true, true, true), "reduced motion");
}

fn frame_after(bytes: &str, reduce_motion: bool) -> Frame {
	let mut term = crate::term::Term::new(
		6,
		2,
		crate::theme::Theme::from_kind(crate::theme::ThemeKind::Poop),
		"/".into(),
	);
	term.reduce_motion = reduce_motion;
	crate::parser::Parser::new().advance(&mut term, bytes.as_bytes());
	let mut frame = Frame::default();
	term.snapshot(&mut frame);
	frame
}

#[test]
fn frames_say_whether_the_cursor_blinks() {
	assert!(!frame_after("", false).cursor_blink, "steady by default");
	for blinking in ["\x1b[0 q", "\x1b[1 q", "\x1b[3 q", "\x1b[5 q", "\x1b[?12h"] {
		assert!(frame_after(blinking, false).cursor_blink, "{blinking:?}");
		assert!(
			!frame_after(blinking, true).cursor_blink,
			"{blinking:?} with reduced motion"
		);
	}
	for steady in ["\x1b[2 q", "\x1b[4 q", "\x1b[6 q", "\x1b[1 q\x1b[?12l"] {
		assert!(!frame_after(steady, false).cursor_blink, "{steady:?}");
	}
}

#[test]
fn a_hidden_half_takes_the_cursor_out_of_the_frame() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	let mut frame = frame_after("\x1b[1 qab", false);
	assert_eq!(frame.cursor, Some((2, 0)));
	hide_when_off(&mut frame, &blink, at(start, 100), true);
	assert_eq!(frame.cursor, Some((2, 0)), "shown half");
	hide_when_off(&mut frame, &blink, at(start, 600), true);
	assert_eq!(frame.cursor, None, "hidden half");
}

#[test]
fn unfocused_or_steady_cursors_are_never_taken_out() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	let mut unfocused = frame_after("\x1b[1 q", false);
	hide_when_off(&mut unfocused, &blink, at(start, 600), false);
	assert!(unfocused.cursor.is_some());
	let mut steady = frame_after("\x1b[2 q", false);
	hide_when_off(&mut steady, &blink, at(start, 600), true);
	assert!(steady.cursor.is_some());
	let mut idle = frame_after("\x1b[1 q", false);
	hide_when_off(&mut idle, &blink, start + IDLE + HALF, true);
	assert!(idle.cursor.is_some(), "idle cursors stay shown");
}

#[test]
fn ticks_redraw_when_the_scheduled_change_is_due() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	assert_eq!(blink.tick(None, start, true), (false, Some(at(start, 500))));
	let deadline = Some(at(start, 500));
	assert_eq!(
		blink.tick(deadline, at(start, 499), true),
		(false, Some(at(start, 500)))
	);
	assert_eq!(
		blink.tick(deadline, at(start, 500), true),
		(true, Some(at(start, 1000)))
	);
	assert_eq!(
		blink.tick(deadline, at(start, 730), true),
		(true, Some(at(start, 1000))),
		"late wakes still redraw"
	);
}

#[test]
fn ticks_redraw_once_more_when_blinking_stops() {
	let start = Instant::now();
	let blink = CursorBlink::new(start);
	// The cursor was hidden when focus left: draw it shown, then sleep.
	assert_eq!(
		blink.tick(Some(at(start, 1000)), at(start, 1000), false),
		(true, None)
	);
	assert_eq!(blink.tick(None, at(start, 1100), false), (false, None));
	// Idle: the last change shows the cursor, then nothing more.
	assert_eq!(
		blink.tick(Some(start + IDLE), start + IDLE, true),
		(true, None)
	);
	assert_eq!(blink.tick(None, start + IDLE + HALF, true), (false, None));
}
