//! Desktop settings read from the XDG settings portal: the window buttons
//! GNOME and the desktops that follow it choose, and on which side.
use std::{io, thread, time::Duration};

use crate::{
	dbus::{
		Connection,
		message::{Kind, Message},
		wire::Value,
	},
	ui::window_controls::ButtonLayout,
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";

fn read(member: &str) -> Message {
	let mut call = Message::method_call(PORTAL, PATH, SETTINGS, member);
	call.body = ["org.gnome.desktop.wm.preferences", "button-layout"]
		.map(|text| Value::Str(text.into()))
		.to_vec();
	call
}

/// The string a reply carries: in a variant, which `Read` wraps in one more.
pub(crate) fn reply_text(body: &[Value]) -> Option<&str> {
	let mut value = body.first()?;
	for _ in 0..2 {
		if let Value::Variant(inner) = value {
			value = inner;
		}
	}
	value.as_str()
}

/// The desktop's button layout, asked with `ReadOne`, or with `Read` on
/// portals older than its version 2.
pub(crate) fn button_layout(connection: &mut Connection) -> io::Result<ButtonLayout> {
	let reply = connection
		.call(read("ReadOne"))
		.or_else(|_| connection.call(read("Read")))?;
	let text = reply_text(&reply.body).ok_or_else(|| io::Error::other("not a string"))?;
	Ok(ButtonLayout::parse(text))
}

/// The match rule for the portal's `SettingChanged` signal.
const CHANGED: &str = "type='signal',interface='org.freedesktop.portal.Settings',\
	member='SettingChanged',path='/org/freedesktop/portal/desktop'";

/// Whether `message` is the portal's `SettingChanged` signal. The match
/// rule should have filtered everything else; this keeps a bus that does
/// not (or a future peer-to-peer one) from being trusted.
fn is_setting_changed(message: &Message) -> bool {
	message.kind == Kind::Signal
		&& message.path.as_deref() == Some(PATH)
		&& message.interface.as_deref() == Some(SETTINGS)
		&& message.member.as_deref() == Some("SettingChanged")
}

/// The button layout a `SettingChanged` message carries, if it is that
/// setting's signal: `(namespace, key, variant value)`.
pub(crate) fn changed_button_layout(message: &Message) -> Option<ButtonLayout> {
	if !is_setting_changed(message) {
		return None;
	}
	let namespace = message.body.first()?.as_str()?;
	let key = message.body.get(1)?.as_str()?;
	if namespace != "org.gnome.desktop.wm.preferences" || key != "button-layout" {
		return None;
	}
	reply_text(message.body.get(2..)?).map(ButtonLayout::parse)
}

/// Reads the layout from the bus at `address` (the session bus when
/// `None`) on its own thread, so a portal slow to start never holds up the
/// window, then follows `SettingChanged` and hands `report` every layout
/// the desktop chooses. The first report is the fallback when the desktop
/// cannot say within `timeout`. The thread ends when the bus does.
pub(crate) fn watch_button_layout(
	address: Option<String>,
	timeout: Duration,
	fallback: ButtonLayout,
	report: impl Fn(ButtonLayout) + Send + 'static,
) {
	let watch = move || {
		let mut connection = match match address {
			Some(address) => Connection::connect(&address, None),
			None => Connection::session(),
		} {
			Ok(connection) => connection,
			Err(_) => {
				report(fallback);
				return Ok(());
			}
		};
		connection.set_timeout(timeout);
		let layout = button_layout(&mut connection).unwrap_or(fallback);
		// Subscribe before reporting, so a change that comes right after the
		// first report cannot be missed.
		if connection.add_match(CHANGED).is_err() {
			report(layout);
			return Ok(());
		}
		connection.set_timeout(Duration::ZERO);
		report(layout);
		let (_, mut receiver) = connection.split();
		while let Ok(message) = receiver.receive() {
			if let Some(layout) = changed_button_layout(&message) {
				report(layout);
			}
		}
		Ok::<(), io::Error>(())
	};
	let spawned = thread::Builder::new()
		.name("desktop settings".into())
		.spawn(watch);
	if let Err(error) = spawned {
		crate::warnings::warning!("could not follow the desktop's window buttons: {error}");
	}
}
