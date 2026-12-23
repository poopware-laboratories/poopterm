//! The reader thread's loop: moves PTY output into the session's queue.

use std::io::{ErrorKind, Read};

use super::OutputQueue;

/// Bytes asked for per `read(2)`.
pub(crate) const READ_SIZE: usize = 1 << 16;

/// Output is stopped (`^S`): the slave wrote it but the line discipline
/// holds it back.
const STOP: u8 = 0x04;
/// Output started again (`^Q`).
const START: u8 = 0x08;

/// Hands everything `reader` yields to `sink` until end of file or an
/// error. A PTY whose shell exited reports EIO rather than end of file, so
/// errors end the stream too; interrupted reads are retried.
pub(crate) fn drain(mut reader: impl Read, mut sink: impl FnMut(&[u8])) {
	let mut buf = vec![0u8; READ_SIZE];
	loop {
		match reader.read(&mut buf) {
			Err(error) if error.kind() == ErrorKind::Interrupted => continue,
			Ok(0) | Err(_) => break,
			Ok(n) => sink(&buf[..n]),
		}
	}
}

/// Drains `reader` into `queue`, then closes the queue so the parser
/// thread finishes. In packet mode each read starts with a status byte: its
/// `STOP`/`START` bits update `paused` and call `wake`, and the rest is
/// data.
pub(crate) fn forward(
	mut reader: impl Read,
	queue: &OutputQueue,
	packets: bool,
	paused: &std::sync::atomic::AtomicBool,
	mut wake: impl FnMut(),
) {
	if !packets {
		drain(reader, |bytes| queue.push(bytes));
		queue.close();
		return;
	}
	let mut buf = vec![0u8; READ_SIZE];
	loop {
		match reader.read(&mut buf) {
			Err(error) if error.kind() == ErrorKind::Interrupted => continue,
			Ok(0) | Err(_) => break,
			Ok(n) => {
				let (status, data) = buf[..n].split_first().expect("a read is not empty");
				let was = paused.load(std::sync::atomic::Ordering::Relaxed);
				if status & STOP != 0 {
					paused.store(true, std::sync::atomic::Ordering::Relaxed);
				}
				if status & START != 0 {
					paused.store(false, std::sync::atomic::Ordering::Relaxed);
				}
				if paused.load(std::sync::atomic::Ordering::Relaxed) != was {
					wake();
				}
				if !data.is_empty() {
					queue.push(data);
				}
			}
		}
	}
	queue.close();
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::{collections::VecDeque, io};

	/// A reader that hands out scripted results in order, then end of file.
	struct Script(VecDeque<io::Result<Vec<u8>>>);

	impl Read for Script {
		fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
			match self.0.pop_front() {
				None => Ok(0),
				Some(Err(error)) => Err(error),
				Some(Ok(bytes)) => {
					assert!(bytes.len() <= buf.len(), "a read never exceeds the buffer");
					buf[..bytes.len()].copy_from_slice(&bytes);
					Ok(bytes.len())
				}
			}
		}
	}

	fn script(steps: impl IntoIterator<Item = io::Result<&'static [u8]>>) -> Script {
		Script(
			steps
				.into_iter()
				.map(|step| step.map(<[u8]>::to_vec))
				.collect(),
		)
	}

	/// Everything the parser thread would take from `queue`, and whether
	/// the queue then reports itself closed.
	fn drained(queue: &OutputQueue) -> Vec<u8> {
		let (mut all, mut batch) = (Vec::new(), Vec::new());
		while queue.wait_take(&mut batch) {
			all.extend_from_slice(&batch);
		}
		all
	}

	/// A paused flag for a call that does not use packet mode.
	fn paused() -> std::sync::atomic::AtomicBool {
		std::sync::atomic::AtomicBool::new(false)
	}

	#[test]
	fn output_arrives_in_order_and_the_queue_closes_at_the_end() {
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&b"ab"[..]), Ok(b"c"), Ok(b"def")]),
			&queue,
			false,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"abcdef");
	}

	#[test]
	fn an_interrupted_read_is_retried() {
		let queue = OutputQueue::new(1 << 20);
		let interrupted = io::Error::from(ErrorKind::Interrupted);
		forward(
			script([Ok(&b"a"[..]), Err(interrupted), Ok(b"b")]),
			&queue,
			false,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"ab");
	}

	#[test]
	fn an_exited_shell_ends_the_stream() {
		// Linux reports EIO (5 on every Unix we run on) on the master once
		// the last slave closes; any error ends the stream the same way.
		let queue = OutputQueue::new(1 << 20);
		let gone = io::Error::from_raw_os_error(5);
		forward(
			script([Ok(&b"bye"[..]), Err(gone), Ok(b"never")]),
			&queue,
			false,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"bye");
	}

	#[test]
	fn nothing_to_read_still_closes_the_queue() {
		let queue = OutputQueue::new(1 << 20);
		forward(script([]), &queue, false, &paused(), || {});
		assert_eq!(drained(&queue), b"");
	}

	#[test]
	fn reads_ask_for_a_whole_buffer() {
		struct Sizes(Vec<usize>);
		impl Read for Sizes {
			fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
				self.0.push(buf.len());
				Ok(if self.0.len() < 3 { 1 } else { 0 })
			}
		}
		let queue = OutputQueue::new(1 << 20);
		let mut sizes = Sizes(Vec::new());
		forward(&mut sizes, &queue, false, &paused(), || {});
		assert_eq!(sizes.0, [READ_SIZE; 3]);
	}

	#[test]
	fn a_full_queue_waits_for_the_parser_instead_of_dropping_output() {
		// A queue holding 4 bytes at most: the reader must block on it, and
		// every byte still arrives once the parser drains.
		let queue = std::sync::Arc::new(OutputQueue::new(4));
		let data: Vec<u8> = (0..=255).cycle().take(10_000).collect();
		let reader = std::thread::spawn({
			let (queue, data) = (queue.clone(), data.clone());
			move || forward(io::Cursor::new(data), &queue, false, &paused(), || {})
		});
		assert_eq!(drained(&queue), data);
		reader.join().unwrap();
	}

	#[test]
	fn packet_stops_and_starts_update_the_paused_flag() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 1);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::START][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(!paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 2);
	}

	#[test]
	fn repeated_stops_wake_once() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP, super::STOP][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 1);
	}

	#[test]
	fn packet_data_after_a_zero_status_is_passed() {
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[0, b'h', b'i'][..]), Ok(&[0, b'!'][..])]),
			&queue,
			true,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"hi!");
	}

	#[test]
	fn a_packet_status_alone_has_no_output() {
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP][..]), Ok(&[super::START][..])]),
			&queue,
			true,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"");
	}

	#[test]
	fn packet_data_can_look_like_a_status() {
		let queue = OutputQueue::new(1 << 20);
		let paused = std::sync::atomic::AtomicBool::new(false);
		forward(
			script([Ok(&[0, super::START, super::STOP][..])]),
			&queue,
			true,
			&paused,
			|| {},
		);
		assert_eq!(drained(&queue), [super::START, super::STOP]);
		assert!(!paused.load(std::sync::atomic::Ordering::Relaxed));
	}

	#[test]
	fn without_packet_mode_the_first_byte_is_data() {
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP, b'h', b'i'][..])]),
			&queue,
			false,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), [super::STOP, b'h', b'i']);
	}

	#[test]
	fn packet_stop_with_data_pauses_and_passes_the_data() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP, b'x'][..])]),
			&queue,
			true,
			&paused,
			|| {},
		);
		assert!(paused.load(Ordering::Relaxed));
		assert_eq!(drained(&queue), b"x");
	}

	#[test]
	fn packet_flush_status_is_not_a_pause() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(script([Ok(&[0x01][..])]), &queue, true, &paused, || {
			wakes.set(wakes.get() + 1)
		});
		assert!(!paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 0);
		assert_eq!(drained(&queue), b"");
	}

	#[test]
	fn packet_start_and_stop_in_one_status_leaves_output_running() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP | super::START][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(!paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 0, "the state never changed");
	}

	#[test]
	fn an_empty_packet_read_closes_the_queue() {
		let queue = OutputQueue::new(1 << 20);
		forward(script([Ok(&[][..])]), &queue, true, &paused(), || {});
		assert_eq!(drained(&queue), b"");
	}

	#[test]
	fn packet_reads_retry_after_interrupts() {
		let queue = OutputQueue::new(1 << 20);
		let interrupted = io::Error::from(ErrorKind::Interrupted);
		forward(
			script([Ok(&[0, b'a'][..]), Err(interrupted), Ok(&[0, b'b'][..])]),
			&queue,
			true,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"ab");
	}

	#[test]
	fn packet_data_waits_for_the_parser_when_the_queue_is_full() {
		// Three data bytes behind each status against a queue that holds
		// four: the reader must block on the queue and still lose nothing.
		let queue = std::sync::Arc::new(OutputQueue::new(4));
		let data: Vec<u8> = (0..=255).cycle().take(10_000).collect();
		// One read per packet: a status byte and three data bytes.
		let packets = Script(
			data
				.chunks(3)
				.map(|chunk| Ok([&[0u8][..], chunk].concat()))
				.collect(),
		);
		let reader = std::thread::spawn({
			let queue = queue.clone();
			move || forward(packets, &queue, true, &paused(), || {})
		});
		let taken = drained(&queue);
		assert_eq!(taken.len(), data.len(), "bytes lost or doubled");
		assert!(taken == data, "bytes reordered or corrupted");
		reader.join().unwrap();
	}

	#[test]
	fn a_packet_error_ends_the_stream_after_the_data() {
		let queue = OutputQueue::new(1 << 20);
		let gone = io::Error::from_raw_os_error(5);
		forward(
			script([Ok(&[0, b'o', b'k'][..]), Err(gone), Ok(&[0, b'x'][..])]),
			&queue,
			true,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"ok");
	}

	#[test]
	fn a_stop_then_a_start_across_reads_wakes_on_each_change() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP][..]), Ok(&[super::START][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(!paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 2);
	}

	#[test]
	fn a_stop_while_already_paused_wakes_nobody_but_keeps_the_data() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(true);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[super::STOP, b'x'][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 0);
		assert_eq!(drained(&queue), b"x");
	}

	#[test]
	fn end_of_file_ends_the_stream_even_if_the_reader_had_more() {
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&b"seen"[..]), Ok(&b""[..]), Ok(b"after")]),
			&queue,
			false,
			&paused(),
			|| {},
		);
		assert_eq!(drained(&queue), b"seen");
	}

	#[test]
	fn packet_status_bits_other_than_stop_and_start_are_ignored() {
		use std::sync::atomic::{AtomicBool, Ordering};
		let paused = AtomicBool::new(false);
		let wakes = std::cell::Cell::new(0);
		let queue = OutputQueue::new(1 << 20);
		forward(
			script([Ok(&[0x02 | 0x10 | 0x80, b'y'][..])]),
			&queue,
			true,
			&paused,
			|| wakes.set(wakes.get() + 1),
		);
		assert!(!paused.load(Ordering::Relaxed));
		assert_eq!(wakes.get(), 0);
		assert_eq!(drained(&queue), b"y");
	}
}
