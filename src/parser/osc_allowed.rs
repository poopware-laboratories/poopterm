//! XTQALLOWED, XTQDISALLOWED and XTQALLOWABLE (OSC 60, 61 and 62): the
//! optional, security-sensitive feature categories this terminal allows.
//! Font operations are not implemented, so `allowFontOps` is left out.

use crate::term::Term;

/// Each allowed category and the operations it covers.
const CATEGORIES: [(&str, &[&str]); 6] = [
	("allowColorOps", &["SetColor", "GetColor", "GetAnsiColor"]),
	("allowMouseOps", &["SetMouse", "GetMouse"]),
	("allowPasteControls", &["PasteControls"]),
	("allowTcapOps", &["GetTcap"]),
	("allowTitleOps", &["SetTitle"]),
	(
		"allowWindowOps",
		&["SetWindowSize", "GetWindowSize", "GetCellSize"],
	),
];

impl Term {
	pub(super) fn osc_allowed_ops(&mut self, command: &[u8], args: &[&[u8]]) {
		match command {
			// The query takes no parameters at all.
			b"60" if args.is_empty() => {
				let names: Vec<&str> = CATEGORIES.iter().map(|(name, _)| *name).collect();
				self.allowed_reply("60", &names);
			}
			// Only a category OSC 60 named can be asked about; every one it
			// names is allowed in full, so nothing is disallowed.
			b"61" if args.len() == 1 => {
				if category(args[0]).is_some() {
					self.allowed_reply("61", &[]);
				}
			}
			b"62" if args.len() == 1 => {
				if let Some((_, operations)) = category(args[0]) {
					self.allowed_reply("62", operations);
				}
			}
			_ => {}
		}
	}

	fn allowed_reply(&mut self, command: &str, names: &[&str]) {
		let mut reply = String::from("\x1b]");
		reply.push_str(command);
		reply.push(';');
		reply.push_str(&names.join(","));
		reply.push_str("\x1b\\");
		self.reply(reply.into_bytes());
	}
}

fn category(name: &[u8]) -> Option<(&'static str, &'static [&'static str])> {
	let name = std::str::from_utf8(name).ok()?;
	CATEGORIES
		.iter()
		.find(|(known, _)| *known == name)
		.map(|&(name, operations)| (name, operations))
}
