//! The blinking cursor (DECSCUSR 0, 1, 3, 5 and DECSET 12): shown and
//! hidden in turn while the window has focus, shown again by typing or
//! output, and left shown once the terminal has been idle a while so it
//! does not wake the machine forever.
use std::time::{Duration, Instant};

use crate::term::Frame;

/// How long the cursor is shown, then hidden, in each blink.
pub(crate) const HALF: Duration = Duration::from_millis(500);
/// Idle time after which the cursor stops blinking, shown.
pub(crate) const IDLE: Duration = Duration::from_secs(15);

/// When the cursor started its current run of blinks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CursorBlink {
	since: Instant,
}

impl CursorBlink {
	pub(crate) fn new(now: Instant) -> Self {
		Self { since: now }
	}

	/// Typing or output: the cursor shows at once and blinks from there.
	pub(crate) fn restart(&mut self, now: Instant) {
		self.since = now;
	}

	/// Whether the cursor shows at `now`; a cursor that does not blink
	/// always does.
	pub(crate) fn shown(&self, now: Instant, blinking: bool) -> bool {
		let elapsed = now.saturating_duration_since(self.since);
		!blinking || elapsed >= IDLE || (elapsed.as_millis() / HALF.as_millis()) % 2 == 0
	}

	/// When the cursor next shows or hides, if it blinks at all; after
	/// [`IDLE`] it stays shown and nothing changes.
	pub(crate) fn next_change(&self, now: Instant, blinking: bool) -> Option<Instant> {
		let elapsed = now.saturating_duration_since(self.since);
		if !blinking || elapsed >= IDLE {
			return None;
		}
		let halves = elapsed.as_millis() / HALF.as_millis() + 1;
		Some(self.since + HALF * u32::try_from(halves).ok()?)
	}
}

impl CursorBlink {
	/// At `now`, with `deadline` the change last scheduled: whether that
	/// change is due (draw again), and when to wake for the next one.
	pub(crate) fn tick(
		&self,
		deadline: Option<Instant>,
		now: Instant,
		blinking: bool,
	) -> (bool, Option<Instant>) {
		let due = deadline.is_some_and(|deadline| now >= deadline);
		(due, self.next_change(now, blinking))
	}
}

/// Whether the cursor blinks: the program asked for it, the window has
/// focus, and the user has not asked for less motion.
pub(crate) fn blinks(requested: bool, focused: bool, reduce_motion: bool) -> bool {
	requested && focused && !reduce_motion
}

/// Takes the cursor out of `frame` while a blink hides it.
pub(crate) fn hide_when_off(frame: &mut Frame, blink: &CursorBlink, now: Instant, focused: bool) {
	if !blink.shown(now, blinks(frame.cursor_blink, focused, false)) {
		frame.cursor = None;
	}
}

#[cfg(test)]
#[path = "cursor_blink_tests.rs"]
mod tests;
