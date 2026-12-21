//! The settings portal reader against a fake portal on a private bus: the
//! call it makes, the older `Read` it falls back to, the replies it takes
//! apart, and the fallback layout whenever the desktop cannot say.
use std::{
	sync::mpsc,
	thread,
	time::{Duration, Instant},
};

use crate::{
	dbus::{
		Connection, Sender,
		message::{Kind, Message},
		test_bus::TestBus,
		wire::Value,
	},
	portal::{button_layout, changed_button_layout, reply_text, watch_button_layout},
	ui::window_controls::{ButtonLayout, WindowButton::*},
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";

fn text(text: &str) -> Value {
	Value::Str(text.into())
}

fn variant(value: Value) -> Value {
	Value::Variant(Box::new(value))
}

fn answer(to: &Message, kind: Kind, body: Vec<Value>) -> Message {
	let mut reply = Message::method_call("", "/", "", "");
	(reply.kind, reply.path, reply.interface, reply.member) = (kind, None, None, None);
	if kind == Kind::Error {
		reply.error_name = Some("org.freedesktop.DBus.Error.UnknownMethod".into());
	}
	reply.destination = to.sender.clone();
	reply.reply_serial = Some(to.serial);
	reply.body = body;
	reply
}

/// A portal on `bus` that answers each call with what `respond` returns
/// for it, `None` meaning an error; it hands back the calls it saw.
fn portal(
	bus: &TestBus,
	respond: impl Fn(&Message) -> Option<Option<Value>> + Send + 'static,
) -> mpsc::Receiver<Message> {
	let mut server = Connection::connect(&bus.address, None).unwrap();
	let mut request = Message::method_call(
		"org.freedesktop.DBus",
		"/org/freedesktop/DBus",
		"org.freedesktop.DBus",
		"RequestName",
	);
	request.body = vec![text(PORTAL), Value::U32(0)];
	server.call(request).unwrap();
	let (mut tx, mut rx) = server.split();
	rx.set_timeout(Duration::from_secs(5));
	let (seen_tx, seen) = mpsc::channel();
	thread::spawn(move || {
		while let Ok(message) = rx.receive() {
			if message.kind != Kind::MethodCall {
				continue;
			}
			let reply = match respond(&message) {
				Some(Some(value)) => answer(&message, Kind::Return, vec![value]),
				Some(None) => answer(&message, Kind::Error, Vec::new()),
				// Never answered.
				None => {
					let _ = seen_tx.send(message);
					continue;
				}
			};
			send(&mut tx, reply);
			let _ = seen_tx.send(message);
		}
	});
	seen
}

fn send(tx: &mut Sender, message: Message) {
	tx.send(message).unwrap();
}

fn member(message: &Message) -> &str {
	message.member.as_deref().unwrap_or_default()
}

#[test]
fn read_one_asks_the_portal_for_gnomes_button_layout() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let seen = portal(&bus, |_| {
		Some(Some(variant(text("close,minimize:maximize"))))
	});
	let mut client = Connection::connect(&bus.address, None).unwrap();
	let layout = button_layout(&mut client).unwrap();
	assert_eq!(layout.left, [Close, Minimize]);
	assert_eq!(layout.right, [Maximize]);
	let call = seen.recv_timeout(Duration::from_secs(5)).unwrap();
	assert_eq!(member(&call), "ReadOne");
	assert_eq!(call.destination.as_deref(), Some(PORTAL));
	assert_eq!(
		call.path.as_deref(),
		Some("/org/freedesktop/portal/desktop")
	);
	assert_eq!(
		call.interface.as_deref(),
		Some("org.freedesktop.portal.Settings")
	);
	assert_eq!(
		call.body,
		[
			text("org.gnome.desktop.wm.preferences"),
			text("button-layout")
		]
	);
}

#[test]
fn portals_older_than_read_one_are_asked_with_read() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	// Version 1 portals have only Read, whose reply wraps one more variant.
	let seen = portal(&bus, |call| match member(call) {
		"ReadOne" => Some(None),
		_ => Some(Some(variant(variant(text("appmenu:close"))))),
	});
	let mut client = Connection::connect(&bus.address, None).unwrap();
	let layout = button_layout(&mut client).unwrap();
	assert_eq!((layout.left, layout.right), (vec![], vec![Close]));
	// The portal may note a call after replying to it: wait for each.
	let calls: Vec<_> = (0..2)
		.map(|_| seen.recv_timeout(Duration::from_secs(5)).unwrap())
		.map(|call| member(&call).to_owned())
		.collect();
	assert_eq!(calls, ["ReadOne", "Read"]);
	assert!(seen.try_recv().is_err(), "no third call");
}

#[test]
fn a_portal_without_the_setting_is_an_error() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| Some(None));
	let mut client = Connection::connect(&bus.address, None).unwrap();
	assert!(button_layout(&mut client).is_err());
}

#[test]
fn a_reply_that_is_not_a_string_is_an_error() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| Some(Some(variant(Value::U32(3)))));
	let mut client = Connection::connect(&bus.address, None).unwrap();
	assert!(button_layout(&mut client).is_err());
}

#[test]
fn the_reader_thread_hands_over_the_desktops_layout() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| Some(Some(variant(text(":close")))));
	let (tx, rx) = mpsc::channel();
	watch_button_layout(
		Some(bus.address.clone()),
		Duration::from_secs(5),
		ButtonLayout::for_desktop("KDE"),
		move |layout| tx.send(layout).unwrap(),
	);
	let layout = rx.recv_timeout(Duration::from_secs(5)).unwrap();
	assert_eq!((layout.left, layout.right), (vec![], vec![Close]));
}

#[test]
fn the_reader_thread_falls_back_when_the_portal_cannot_say() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| Some(None));
	let (tx, rx) = mpsc::channel();
	watch_button_layout(
		Some(bus.address.clone()),
		Duration::from_secs(5),
		ButtonLayout::for_desktop("KDE"),
		move |layout| tx.send(layout).unwrap(),
	);
	let layout = rx.recv_timeout(Duration::from_secs(5)).unwrap();
	assert_eq!(layout, ButtonLayout::fallback());
}

#[test]
fn the_reader_thread_falls_back_without_a_bus() {
	let (tx, rx) = mpsc::channel();
	let nowhere = "unix:path=/nonexistent/poopterm/bus".to_owned();
	watch_button_layout(
		Some(nowhere),
		Duration::from_secs(5),
		ButtonLayout::for_desktop("GNOME"),
		move |layout| tx.send(layout).unwrap(),
	);
	let layout = rx.recv_timeout(Duration::from_secs(5)).unwrap();
	assert_eq!(layout, ButtonLayout::parse(":close"));
}

#[test]
fn a_portal_that_never_answers_times_out_into_the_fallback() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| None);
	let (tx, rx) = mpsc::channel();
	let started = Instant::now();
	watch_button_layout(
		Some(bus.address.clone()),
		Duration::from_millis(200),
		ButtonLayout::fallback(),
		move |layout| tx.send(layout).unwrap(),
	);
	let layout = rx.recv_timeout(Duration::from_secs(5)).unwrap();
	assert_eq!(layout, ButtonLayout::fallback());
	assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn replies_hold_the_string_in_at_most_two_variants() {
	assert_eq!(reply_text(&[variant(text("a:b"))]), Some("a:b"));
	assert_eq!(reply_text(&[variant(variant(text("a:b")))]), Some("a:b"));
	assert_eq!(reply_text(&[text("a:b")]), Some("a:b"));
	assert_eq!(reply_text(&[variant(variant(variant(text("a:b"))))]), None);
	assert_eq!(reply_text(&[variant(Value::Bool(true))]), None);
	assert_eq!(reply_text(&[]), None);
	// Only the first value counts.
	assert_eq!(reply_text(&[Value::U32(1), text("a:b")]), None);
}

#[test]
fn a_desktop_that_asks_for_no_buttons_gets_none() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	// An empty button-layout is a choice, not a failure: no fallback.
	let _seen = portal(&bus, |_| Some(Some(variant(text("")))));
	let mut client = Connection::connect(&bus.address, None).unwrap();
	assert_eq!(button_layout(&mut client).unwrap(), ButtonLayout::default());
}

#[test]
fn a_zero_timeout_clears_an_earlier_one() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	// Slow enough that the one-millisecond timeout below would fire.
	let _seen = portal(&bus, |_| {
		thread::sleep(Duration::from_millis(100));
		Some(Some(variant(text("close:"))))
	});
	let mut client = Connection::connect(&bus.address, None).unwrap();
	client.set_timeout(Duration::from_millis(1));
	client.set_timeout(Duration::ZERO);
	let layout = button_layout(&mut client).unwrap();
	assert_eq!(layout.left, [Close]);
}

#[test]
fn only_the_layout_reply_counts_when_other_messages_arrive_first() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	// The portal emits a signal before replying; the reader skips it.
	let mut server = Connection::connect(&bus.address, None).unwrap();
	let mut request = Message::method_call(
		"org.freedesktop.DBus",
		"/org/freedesktop/DBus",
		"org.freedesktop.DBus",
		"RequestName",
	);
	request.body = vec![text(PORTAL), Value::U32(0)];
	server.call(request).unwrap();
	let (mut tx, mut rx) = server.split();
	rx.set_timeout(Duration::from_secs(5));
	thread::spawn(move || {
		let call = rx.receive().unwrap();
		let mut noise = Message::method_call(
			"",
			"/org/freedesktop/portal/desktop",
			"org.freedesktop.portal.Settings",
			"SettingChanged",
		);
		(noise.kind, noise.destination) = (Kind::Signal, call.sender.clone());
		noise.body = vec![
			text("org.gnome.desktop.wm.preferences"),
			text("button-layout"),
			variant(text("close:")),
		];
		send(&mut tx, noise);
		let reply = answer(&call, Kind::Return, vec![variant(text(":minimize,close"))]);
		send(&mut tx, reply);
	});
	let mut client = Connection::connect(&bus.address, None).unwrap();
	let layout = button_layout(&mut client).unwrap();
	assert_eq!((layout.left, layout.right), (vec![], vec![Minimize, Close]));
}

#[test]
fn the_watcher_follows_setting_changed_signals() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| Some(Some(variant(text(":close")))));
	let (tx, rx) = mpsc::channel();
	watch_button_layout(
		Some(bus.address.clone()),
		Duration::from_secs(5),
		ButtonLayout::fallback(),
		move |layout| {
			let _ = tx.send(layout);
		},
	);
	assert_eq!(
		rx.recv_timeout(Duration::from_secs(5)).unwrap(),
		ButtonLayout::parse(":close")
	);
	// The watcher subscribed before its first report, so this signal lands.
	let signaler = Connection::connect(&bus.address, None).unwrap();
	let (mut sender, _) = signaler.split();
	let signal = changed(
		"org.gnome.desktop.wm.preferences",
		"button-layout",
		text("minimize:close"),
	);
	// Another namespace's signal is ignored...
	send(
		&mut sender,
		changed(
			"org.gnome.desktop.interface",
			"button-layout",
			text(":close"),
		),
	);
	// ...and so is another interface's, before the real change.
	let mut unrelated = changed(
		"org.gnome.desktop.wm.preferences",
		"button-layout",
		text("close:"),
	);
	unrelated.interface = Some("org.example.Settings".into());
	send(&mut sender, unrelated);
	send(&mut sender, signal);
	assert_eq!(
		rx.recv_timeout(Duration::from_secs(5)).unwrap(),
		ButtonLayout::parse("minimize:close")
	);
	// A second change follows the first.
	send(
		&mut sender,
		changed(
			"org.gnome.desktop.wm.preferences",
			"button-layout",
			text("close:"),
		),
	);
	assert_eq!(
		rx.recv_timeout(Duration::from_secs(5)).unwrap(),
		ButtonLayout::parse("close:")
	);
}

/// One `SettingChanged` message, as the portal sends it.
fn changed(namespace: &str, key: &str, value: Value) -> Message {
	let mut message = Message::method_call(
		"",
		"/org/freedesktop/portal/desktop",
		"org.freedesktop.portal.Settings",
		"SettingChanged",
	);
	message.kind = Kind::Signal;
	message.destination = None;
	message.body = vec![text(namespace), text(key), variant(value)];
	message
}

#[test]
fn only_the_button_layout_setting_counts() {
	let namespace = "org.gnome.desktop.wm.preferences";
	assert_eq!(
		changed_button_layout(&changed(namespace, "button-layout", text(":close"))),
		Some(ButtonLayout::parse(":close"))
	);
	assert_eq!(
		changed_button_layout(&changed(
			"org.gnome.desktop.interface",
			"button-layout",
			text(":close")
		)),
		None
	);
	assert_eq!(
		changed_button_layout(&changed(namespace, "other", text(":close"))),
		None
	);
	assert_eq!(
		changed_button_layout(&changed(namespace, "button-layout", Value::U32(1))),
		None
	);
}

#[test]
fn a_setting_changed_signal_is_the_only_message_that_counts() {
	let namespace = "org.gnome.desktop.wm.preferences";
	let signal = || changed(namespace, "button-layout", text(":close"));
	assert!(changed_button_layout(&signal()).is_some());
	let mut call = signal();
	call.kind = Kind::MethodCall;
	assert_eq!(changed_button_layout(&call), None);
	let mut other_interface = signal();
	other_interface.interface = Some("org.example.Settings".into());
	assert_eq!(changed_button_layout(&other_interface), None);
	let mut other_path = signal();
	other_path.path = Some("/org/example".into());
	assert_eq!(changed_button_layout(&other_path), None);
	let mut other_member = signal();
	other_member.member = Some("OtherChanged".into());
	assert_eq!(changed_button_layout(&other_member), None);
	let mut no_path = signal();
	no_path.path = None;
	assert_eq!(changed_button_layout(&no_path), None);
	let mut no_member = signal();
	no_member.member = None;
	assert_eq!(changed_button_layout(&no_member), None);
	let mut no_interface = signal();
	no_interface.interface = None;
	assert_eq!(changed_button_layout(&no_interface), None);
}

#[test]
fn a_value_may_be_in_a_second_variant_but_not_a_third() {
	let namespace = "org.gnome.desktop.wm.preferences";
	let nested = changed(namespace, "button-layout", variant(text(":close")));
	assert_eq!(
		changed_button_layout(&nested),
		Some(ButtonLayout::parse(":close"))
	);
	let too_deep = changed(namespace, "button-layout", variant(variant(text(":close"))));
	assert_eq!(changed_button_layout(&too_deep), None);
}

#[test]
fn a_signal_without_a_value_or_with_no_buttons_is_handled() {
	let mut message = changed(
		"org.gnome.desktop.wm.preferences",
		"button-layout",
		text(""),
	);
	assert_eq!(
		changed_button_layout(&message),
		Some(ButtonLayout::default())
	);
	message.body.truncate(2);
	assert_eq!(changed_button_layout(&message), None);
	message.body.clear();
	assert_eq!(changed_button_layout(&message), None);
}

#[test]
fn the_watcher_ends_when_the_bus_goes_away() {
	let Some(bus) = TestBus::start() else {
		return;
	};
	let _seen = portal(&bus, |_| Some(Some(variant(text(":close")))));
	let (tx, rx) = mpsc::channel();
	watch_button_layout(
		Some(bus.address.clone()),
		Duration::from_secs(5),
		ButtonLayout::fallback(),
		move |layout| {
			let _ = tx.send(layout);
		},
	);
	assert_eq!(
		rx.recv_timeout(Duration::from_secs(5)).unwrap(),
		ButtonLayout::parse(":close")
	);
	drop(bus);
	// The bus is gone, so no report follows, and the thread ends on the EOF.
	assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
}
