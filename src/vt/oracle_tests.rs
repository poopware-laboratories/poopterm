//! Differential oracle shared by the vt tests and the fuzz target:
//! records events from this parser and from vte and compares them.
use crate::vt::{Handler, Params, Parser, Text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
	Print(String),
	Execute(u8),
	Csi(Vec<Vec<u16>>, Vec<u8>, bool, u8),
	Esc(Vec<u8>, bool, u8),
	Osc(Vec<Vec<u8>>, bool),
	Hook(Vec<Vec<u16>>, Vec<u8>, bool, u8),
	Put(Vec<u8>),
	Unhook,
	Apc(Vec<u8>, bool),
}

/// Records events, merging adjacent text and payload so that how either
/// parser splits them does not matter.
#[derive(Default)]
pub(crate) struct Recorder {
	pub(crate) events: Vec<Event>,
	apc: Option<Vec<u8>>,
}

impl Recorder {
	fn text(&mut self, text: &str) {
		if let Some(Event::Print(last)) = self.events.last_mut() {
			last.push_str(text);
		} else {
			self.events.push(Event::Print(text.to_owned()));
		}
	}

	fn payload(&mut self, bytes: &[u8]) {
		if let Some(Event::Put(last)) = self.events.last_mut() {
			last.extend_from_slice(bytes);
		} else {
			self.events.push(Event::Put(bytes.to_vec()));
		}
	}

	/// Events vte also reports: everything but APC strings.
	fn without_apc(&self) -> Vec<Event> {
		let mut recorder = Recorder::default();
		for event in &self.events {
			match event {
				Event::Apc(..) => {}
				Event::Print(text) => recorder.text(text),
				Event::Put(bytes) => recorder.payload(bytes),
				other => recorder.events.push(other.clone()),
			}
		}
		recorder.events
	}
}

fn groups(params: impl Iterator<Item = impl AsRef<[u16]>>) -> Vec<Vec<u16>> {
	params.map(|group| group.as_ref().to_vec()).collect()
}

impl vte::Perform for Recorder {
	fn print(&mut self, c: char) {
		self.text(c.encode_utf8(&mut [0; 4]));
	}
	fn execute(&mut self, byte: u8) {
		self.events.push(Event::Execute(byte));
	}
	fn hook(&mut self, params: &vte::Params, intermediates: &[u8], ignore: bool, action: char) {
		let event = Event::Hook(
			groups(params.iter()),
			intermediates.to_vec(),
			ignore,
			action as u8,
		);
		self.events.push(event);
	}
	fn put(&mut self, byte: u8) {
		self.payload(&[byte]);
	}
	fn unhook(&mut self) {
		self.events.push(Event::Unhook);
	}
	fn osc_dispatch(&mut self, params: &[&[u8]], bell: bool) {
		self.events.push(Event::Osc(
			params.iter().map(|p| p.to_vec()).collect(),
			bell,
		));
	}
	fn csi_dispatch(
		&mut self,
		params: &vte::Params,
		intermediates: &[u8],
		ignore: bool,
		action: char,
	) {
		let event = Event::Csi(
			groups(params.iter()),
			intermediates.to_vec(),
			ignore,
			action as u8,
		);
		self.events.push(event);
	}
	fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
		self
			.events
			.push(Event::Esc(intermediates.to_vec(), ignore, byte));
	}
}

impl Handler for Recorder {
	fn print_ascii(&mut self, text: &[u8]) {
		assert!(
			text.iter().all(|byte| (0x20..0x7f).contains(byte)),
			"{text:?}"
		);
		self.text(std::str::from_utf8(text).unwrap());
	}
	fn print(&mut self, text: Text<'_>) {
		let text = std::str::from_utf8(text.as_bytes()).expect("printed text is UTF-8");
		assert!(!text.is_empty());
		assert!(
			!text
				.chars()
				.any(|c| c < ' ' || ('\u{80}'..='\u{9f}').contains(&c)),
			"{text:?}"
		);
		self.text(text);
	}
	fn execute(&mut self, byte: u8) {
		self.events.push(Event::Execute(byte));
	}
	fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: u8) {
		self.events.push(Event::Csi(
			groups(params.iter()),
			intermediates.to_vec(),
			ignore,
			action,
		));
	}
	fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
		self
			.events
			.push(Event::Esc(intermediates.to_vec(), ignore, byte));
	}
	fn osc_dispatch(&mut self, params: &[&[u8]], bell: bool) {
		self.events.push(Event::Osc(
			params.iter().map(|p| p.to_vec()).collect(),
			bell,
		));
	}
	fn hook(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: u8) {
		self.events.push(Event::Hook(
			groups(params.iter()),
			intermediates.to_vec(),
			ignore,
			action,
		));
	}
	fn put(&mut self, bytes: &[u8]) {
		assert!(!bytes.is_empty());
		self.payload(bytes);
	}
	fn unhook(&mut self) {
		self.events.push(Event::Unhook);
	}
	fn apc_start(&mut self) {
		assert!(self.apc.replace(Vec::new()).is_none(), "nested APC");
	}
	fn apc_put(&mut self, bytes: &[u8]) {
		self
			.apc
			.as_mut()
			.expect("APC started")
			.extend_from_slice(bytes);
	}
	fn apc_end(&mut self, complete: bool) {
		let apc = self.apc.take().expect("APC started");
		self.events.push(Event::Apc(apc, complete));
	}
}

pub(crate) fn reference(stream: &[u8]) -> Vec<Event> {
	let mut recorder = Recorder::default();
	vte::Parser::new().advance(&mut recorder, stream);
	recorder.events
}

/// Feeds `stream` in reads that end at `splits`.
pub(crate) fn ours(stream: &[u8], splits: &[usize]) -> Recorder {
	let mut recorder = Recorder::default();
	let mut parser = Parser::new();
	let mut start = 0;
	for &end in splits.iter().chain([&stream.len()]) {
		parser.advance(&mut recorder, &stream[start..end]);
		start = end;
	}
	recorder
}

fn agrees(stream: &[u8], splits: &[usize]) -> bool {
	ours(stream, splits).without_apc() == reference(stream)
}

/// Panics with the smallest stream (removing bytes one at a time) that still
/// disagrees, read whole or byte by byte as `bytewise` says.
pub(crate) fn check_with(stream: &[u8], splits: &[usize], bytewise: bool) {
	if agrees(stream, splits) {
		return;
	}
	let all = |len: usize| {
		if bytewise {
			(1..len).collect()
		} else {
			Vec::new()
		}
	};
	let mut stream = stream.to_vec();
	if bytewise || splits.is_empty() {
		let mut index = 0;
		while index < stream.len() {
			let mut smaller = stream.clone();
			smaller.remove(index);
			if !agrees(&smaller, &all(smaller.len())) {
				stream = smaller;
			} else {
				index += 1;
			}
		}
	}
	let splits = if bytewise || splits.is_empty() {
		all(stream.len())
	} else {
		splits.to_vec()
	};
	let actual = ours(&stream, &splits).without_apc();
	let expected = reference(&stream);
	panic!(
		"stream {:?}\nsplits {splits:?}\nours {actual:#?}\nvte  {expected:#?}",
		String::from_utf8_lossy(&stream).escape_debug().to_string() + &format!(" {stream:x?}")
	);
}

pub(crate) fn check(stream: &[u8], splits: &[usize]) {
	check_with(stream, splits, false);
}
