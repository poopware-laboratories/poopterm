//! Replies to a program that does not read its input: at most
//! `MAX_PENDING_REPLIES` bytes of them wait to be written, the rest are
//! dropped, while what the user types and pastes always gets through.
use super::writer::{MAX_PENDING_REPLIES, PtyWriter};
use std::{
	io::{self, Read, Write},
	sync::{Arc, Condvar, Mutex, mpsc},
	thread,
	time::{Duration, Instant},
};

/// Everything written through `writer` into a pipe that is read only once
/// `writes` has run, with nothing read until then.
fn delivered(writes: impl FnOnce(&PtyWriter)) -> Vec<u8> {
	let (mut reader, sink) = std::io::pipe().unwrap();
	let writer = PtyWriter::spawn(Box::new(sink));
	writes(&writer);
	drop(writer);
	let mut out = Vec::new();
	reader.read_to_end(&mut out).unwrap();
	out
}

/// A device attributes reply, as a program flooding queries gets.
const REPLY: &[u8] = b"\x1b[?62;22c";

#[test]
fn replies_waiting_past_the_bound_are_dropped() {
	// Far more replies than fit, while nothing reads.
	let count = 4 * MAX_PENDING_REPLIES / REPLY.len();
	let out = delivered(|writer| (0..count).for_each(|_| writer.reply(REPLY)));
	assert!(
		out.len() < 2 * MAX_PENDING_REPLIES,
		"{} bytes delivered",
		out.len()
	);
	assert!(
		out.len() >= MAX_PENDING_REPLIES / 2,
		"most of the bound still arrives"
	);
	assert!(
		out.chunks(REPLY.len()).all(|reply| reply == REPLY),
		"whole replies only"
	);
}

#[test]
fn what_the_user_types_is_never_dropped() {
	let typed: Vec<u8> = (0..3 * MAX_PENDING_REPLIES)
		.map(|i| b'a' + (i % 26) as u8)
		.collect();
	let out = delivered(|writer| {
		(0..2 * MAX_PENDING_REPLIES / REPLY.len()).for_each(|_| writer.reply(REPLY));
		writer.write(&typed);
		writer.write(b"\r");
	});
	assert!(
		out.ends_with(&[&typed[..], b"\r"].concat()),
		"typed input arrives whole, last"
	);
}

/// Reads `reader` on a thread, handing on what arrives.
fn reading(mut reader: std::io::PipeReader) -> mpsc::Receiver<Vec<u8>> {
	let (send, received) = mpsc::channel();
	thread::spawn(move || {
		let mut buf = vec![0; 1 << 16];
		while let Ok(n @ 1..) = reader.read(&mut buf) {
			if send.send(buf[..n].to_vec()).is_err() {
				return;
			}
		}
	});
	received
}

/// What arrives on `received` until `last` ends it, or nothing more comes
/// for half a second.
fn until(received: &mpsc::Receiver<Vec<u8>>, last: &[u8]) -> Vec<u8> {
	let mut seen = Vec::new();
	while let Ok(bytes) = received.recv_timeout(Duration::from_millis(500)) {
		seen.extend(bytes);
		if seen.ends_with(last) {
			break;
		}
	}
	seen
}

#[test]
fn replies_go_through_again_once_the_program_reads() {
	let (reader, sink) = std::io::pipe().unwrap();
	let writer = PtyWriter::spawn(Box::new(sink));
	let received = reading(reader);
	// Twice: flood past the bound while the reader is behind, let it catch
	// up, then a reply of the same size must still fit.
	for round in 0..2 {
		for _ in 0..4 * MAX_PENDING_REPLIES / REPLY.len() {
			writer.reply(REPLY);
		}
		let start = Instant::now();
		while received.recv_timeout(Duration::from_millis(200)).is_ok() {
			assert!(
				start.elapsed() < Duration::from_secs(10),
				"round {round}: still draining"
			);
		}
		writer.reply(b"\x1b[?1;2c!");
		let late = until(&received, b"\x1b[?1;2c!");
		assert!(
			late.ends_with(b"\x1b[?1;2c!"),
			"round {round}: the budget came back"
		);
	}
}

#[test]
fn a_program_that_reads_gets_every_reply() {
	let (mut reader, sink) = std::io::pipe().unwrap();
	let writer = PtyWriter::spawn(Box::new(sink));
	let reading = thread::spawn(move || {
		let mut out = Vec::new();
		reader.read_to_end(&mut out).unwrap();
		out
	});
	// Spread out, as replies to an interactive program are.
	let count = 2000;
	for _ in 0..count {
		writer.reply(REPLY);
	}
	drop(writer);
	let out = reading.join().unwrap();
	assert_eq!(
		out.len(),
		count * REPLY.len(),
		"fewer than the bound: none dropped"
	);
}

#[test]
fn writes_and_replies_keep_the_order_they_were_queued() {
	let (mut reader, sink) = std::io::pipe().unwrap();
	let writer = PtyWriter::spawn(Box::new(sink));
	writer.write(b"one");
	writer.reply(b"two");
	writer.write(b"three");
	drop(writer);
	let mut out = Vec::new();
	reader.read_to_end(&mut out).unwrap();
	assert_eq!(out, b"onetwothree");
}

/// A sink that takes at most `most` bytes per call, as a pipe does when it
/// is nearly full.
struct Trickle {
	data: Arc<Mutex<Vec<u8>>>,
	most: usize,
}

impl Write for Trickle {
	fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
		let taken = bytes.len().min(self.most);
		self.data.lock().unwrap().extend_from_slice(&bytes[..taken]);
		Ok(taken)
	}

	fn flush(&mut self) -> io::Result<()> {
		Ok(())
	}
}

/// Waits up to ten seconds for `data` to hold at least `len` bytes.
fn wait_for(data: &Arc<Mutex<Vec<u8>>>, len: usize) {
	let deadline = Instant::now() + Duration::from_secs(10);
	loop {
		let held = data.lock().unwrap().len();
		if held >= len {
			return;
		}
		assert!(Instant::now() < deadline, "only {held} of {len} bytes");
		thread::sleep(Duration::from_millis(5));
	}
}

#[test]
fn a_sink_that_takes_a_few_bytes_at_a_time_still_gets_everything() {
	let data = Arc::new(Mutex::new(Vec::new()));
	let writer = PtyWriter::spawn(Box::new(Trickle {
		data: data.clone(),
		most: 3,
	}));
	let payload: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
	writer.write(&payload);
	drop(writer);
	wait_for(&data, payload.len());
	assert_eq!(*data.lock().unwrap(), payload);
}

/// A sink that takes nothing until `gate` opens, as a program that never
/// reads its input does.
struct Gated {
	gate: Arc<(Mutex<bool>, Condvar)>,
	data: Arc<Mutex<Vec<u8>>>,
}

impl Write for Gated {
	fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
		let (open, wake) = &*self.gate;
		let mut open = open.lock().unwrap();
		while !*open {
			open = wake.wait(open).unwrap();
		}
		self.data.lock().unwrap().extend_from_slice(bytes);
		Ok(bytes.len())
	}

	fn flush(&mut self) -> io::Result<()> {
		Ok(())
	}
}

#[test]
fn the_reply_bound_is_exact_and_typed_input_queues_past_it() {
	const CHUNK: usize = 1024;
	let gate = Arc::new((Mutex::new(false), Condvar::new()));
	let data = Arc::new(Mutex::new(Vec::new()));
	let writer = PtyWriter::spawn(Box::new(Gated {
		gate: gate.clone(),
		data: data.clone(),
	}));
	let reply = vec![b'r'; CHUNK];
	// Exactly the bound: the writer thread is stuck in the sink, so nothing
	// is written and the whole budget stays pending.
	for _ in 0..MAX_PENDING_REPLIES / CHUNK {
		writer.reply(&reply);
	}
	// One reply more is dropped whole rather than growing the queue.
	writer.reply(&reply);
	// Typed input is never dropped, even with the reply budget full.
	let start = Instant::now();
	writer.write(b"typed");
	assert!(
		start.elapsed() < Duration::from_millis(100),
		"typed input waited for the shell"
	);
	{
		let (open, wake) = &*gate;
		*open.lock().unwrap() = true;
		wake.notify_all();
	}
	drop(writer);
	wait_for(&data, MAX_PENDING_REPLIES + b"typed".len());
	let out = data.lock().unwrap();
	assert_eq!(
		out.len(),
		MAX_PENDING_REPLIES + b"typed".len(),
		"the reply past the bound was written"
	);
	assert!(out[..MAX_PENDING_REPLIES].iter().all(|&byte| byte == b'r'));
	assert_eq!(&out[MAX_PENDING_REPLIES..], b"typed");
}

#[test]
fn a_reply_that_crosses_the_bound_is_dropped_whole_and_one_that_fits_is_kept() {
	const CHUNK: usize = 1024;
	let gate = Arc::new((Mutex::new(false), Condvar::new()));
	let data = Arc::new(Mutex::new(Vec::new()));
	let writer = PtyWriter::spawn(Box::new(Gated {
		gate: gate.clone(),
		data: data.clone(),
	}));
	let reply = vec![b'r'; CHUNK];
	// One chunk short of the bound; the writer thread is stuck in the sink,
	// so every reply stays pending.
	for _ in 0..MAX_PENDING_REPLIES / CHUNK - 1 {
		writer.reply(&reply);
	}
	// One byte more than the budget left: dropped whole, not cut short.
	writer.reply(&[b'o'; CHUNK + 1]);
	// Exactly what is left still fits.
	writer.reply(&reply);
	// And now the budget is spent.
	writer.reply(&reply);
	{
		let (open, wake) = &*gate;
		*open.lock().unwrap() = true;
		wake.notify_all();
	}
	drop(writer);
	wait_for(&data, MAX_PENDING_REPLIES);
	let out = data.lock().unwrap();
	assert_eq!(out.len(), MAX_PENDING_REPLIES);
	assert!(out.iter().all(|&byte| byte == b'r'), "a partial reply");
}

#[test]
fn empty_writes_and_replies_send_nothing() {
	let out = delivered(|writer| {
		writer.write(b"");
		writer.reply(b"");
		writer.write(b"x");
	});
	assert_eq!(out, b"x");
}

#[test]
fn clones_share_one_queue_and_keep_their_sends_in_order() {
	let (mut reader, sink) = std::io::pipe().unwrap();
	let writer = PtyWriter::spawn(Box::new(sink));
	let other = writer.clone();
	writer.write(b"one");
	other.reply(b"two");
	writer.write(b"three");
	drop(writer);
	drop(other);
	let mut out = Vec::new();
	reader.read_to_end(&mut out).unwrap();
	assert_eq!(out, b"onetwothree");
}

/// A sink that refuses everything, as a shell that has exited does.
struct Refusing;

impl Write for Refusing {
	fn write(&mut self, _: &[u8]) -> io::Result<usize> {
		Err(io::Error::from(io::ErrorKind::BrokenPipe))
	}

	fn flush(&mut self) -> io::Result<()> {
		Ok(())
	}
}

#[test]
fn calls_after_the_sink_failed_return_instead_of_panicking() {
	let writer = PtyWriter::spawn(Box::new(Refusing));
	let start = Instant::now();
	for _ in 0..100 {
		writer.write(b"typed");
		writer.reply(REPLY);
	}
	assert!(start.elapsed() < Duration::from_secs(1), "a call waited");
}
