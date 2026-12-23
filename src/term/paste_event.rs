//! Kitty paste events (`?5522`): a paste sends the program the MIME types on
//! the clipboard with a one-time password, which lets it read that paste
//! without a second prompt.

use std::{
	hash::{BuildHasher, Hasher},
	sync::Arc,
	time::{Duration, Instant},
};

use crate::graphics::base64;

use super::{
	Term,
	clipboard::{MAX_PASTE_EVENT, PasteGrant, Selection},
};

/// How long a paste's password stays valid.
const PASTE_GRANT_SECS: u64 = 30;
/// Data bytes carried in one OSC 5522 DATA packet.
const CHUNK: usize = 4096;
/// The MIME types a clipboard paste has here.
const TYPES: [&str; 2] = ["text/plain;charset=utf-8", "text/plain"];
/// The type list as it goes on the wire: space separated.
const LIST: &str = "text/plain;charset=utf-8 text/plain";

impl Term {
	/// Announces a paste and stores the text for the read that follows;
	/// `None` when the text is too large for the grant.
	pub(crate) fn begin_paste_event(&mut self, text: &str, selection: Selection) -> Option<Vec<u8>> {
		if text.len() > MAX_PASTE_EVENT {
			return None;
		}
		let data: Arc<[u8]> = Arc::from(text.as_bytes());
		let items: Vec<(String, Arc<[u8]>)> = TYPES
			.iter()
			.map(|mime| ((*mime).to_owned(), data.clone()))
			.collect();
		let token = paste_token();
		self.paste_grant = Some(PasteGrant {
			token: token.clone(),
			selection,
			items,
			expires: Instant::now() + Duration::from_secs(PASTE_GRANT_SECS),
		});
		let location = match selection {
			Selection::Primary => ":loc=primary",
			Selection::Clipboard => "",
		};
		let mut out = String::new();
		out.push_str("\x1b]5522;type=read:status=OK");
		out.push_str(location);
		out.push_str(":pw=");
		out.push_str(&token);
		out.push_str("\x1b\\");
		out.push_str("\x1b]5522;type=read:status=DATA:mime=Lg==");
		out.push_str(":pw=");
		out.push_str(&token);
		out.push(';');
		out.push_str(&base64::encode(LIST.as_bytes(), true));
		out.push_str("\x1b\\");
		out.push_str("\x1b]5522;type=read:status=DONE:pw=");
		out.push_str(&token);
		out.push_str("\x1b\\");
		Some(out.into_bytes())
	}

	/// A kitty clipboard read. A `.` asks only for the type list, which is
	/// not secret; any other type needs the paste's password.
	pub(crate) fn read_paste_event(
		&mut self,
		payload: &[u8],
		location: &[u8],
		password: &[u8],
		id: &str,
	) {
		let Some(decoded) = (!payload.is_empty())
			.then(|| base64::decode(payload))
			.flatten()
		else {
			if !payload.is_empty() {
				return self.clipboard_status("read", "EINVAL", id, None);
			}
			return self.clipboard_status("read", "EPERM", id, None);
		};
		let Some(requested) = std::str::from_utf8(&decoded).ok() else {
			return self.clipboard_status("read", "EINVAL", id, None);
		};
		let wanted: Vec<&str> = requested.split_whitespace().collect();
		if wanted.contains(&".") {
			let list = base64::encode(LIST.as_bytes(), true);
			self.clipboard_status("read", "OK", id, None);
			self.clipboard_status("read", "DATA", id, Some(("Lg==", list.as_str())));
			return self.clipboard_status("read", "DONE", id, None);
		}
		let selection = match location {
			b"primary" => Selection::Primary,
			_ => Selection::Clipboard,
		};
		let valid = self.paste_grant.as_ref().is_some_and(|grant| {
			grant.selection == selection
				&& grant.token.as_bytes() == password
				&& Instant::now() <= grant.expires
		});
		if !valid {
			return self.clipboard_status("read", "EPERM", id, None);
		}
		let grant = self.paste_grant.take().unwrap();
		let available: Vec<&(String, Arc<[u8]>)> = grant
			.items
			.iter()
			.filter(|(mime, _)| wanted.contains(&mime.as_str()))
			.collect();
		if available.is_empty() {
			// Nothing the program asked for is here; keep the grant for a
			// read of a type the paste does have.
			self.paste_grant = Some(grant);
			return self.clipboard_status("read", "EPERM", id, None);
		}
		self.clipboard_status("read", "OK", id, None);
		for (mime, data) in available {
			let encoded_mime = base64::encode(mime.as_bytes(), true);
			for chunk in data.chunks(CHUNK) {
				let encoded = base64::encode(chunk, true);
				self.clipboard_status("read", "DATA", id, Some((&encoded_mime, encoded.as_str())));
			}
		}
		self.clipboard_status("read", "DONE", id, None);
	}

	fn clipboard_status(&mut self, kind: &str, status: &str, id: &str, data: Option<(&str, &str)>) {
		let mut reply = String::from("\x1b]5522;type=");
		reply.push_str(kind);
		reply.push_str(":status=");
		reply.push_str(status);
		if let Some((mime, _)) = data {
			reply.push_str(":mime=");
			reply.push_str(mime);
		}
		if !id.is_empty() {
			reply.push_str(":id=");
			reply.push_str(id);
		}
		if let Some((_, payload)) = data {
			reply.push(';');
			reply.push_str(payload);
		}
		reply.push_str("\x1b\\");
		self.reply(reply.into_bytes());
	}
}

/// A 128-bit password from the operating system's random hasher keys.
fn paste_token() -> String {
	use std::sync::atomic::{AtomicU64, Ordering};
	static COUNTER: AtomicU64 = AtomicU64::new(0);
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |duration| duration.as_nanos());
	let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
	let mut bytes = [0u8; 16];
	for (index, chunk) in bytes.chunks_mut(8).enumerate() {
		let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
		hasher.write_u128(now);
		hasher.write_u64(counter);
		hasher.write_usize(index);
		chunk.copy_from_slice(&hasher.finish().to_le_bytes());
	}
	base64::encode(&bytes, true)
}
