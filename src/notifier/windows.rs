//! Notifications on Windows: a balloon from a notification-area icon on a
//! hidden message-only window of a thread of its own. The shell reports
//! clicks and dismissals as window messages, which become [`Event`]s; a
//! timer takes the commands queued for the thread.
#![allow(
	unsafe_code,
	reason = "Win32 window, notification-area and message calls"
)]

use std::{ffi::c_void, mem, ptr, sync::mpsc, thread};

use super::Report;
use crate::term::notifications::{Event, Notification, Urgency};

type Handle = *mut c_void;

/// Messages an application defines start here.
const WM_APP: u32 = 0x8000;
/// The notification-area icon's callback message.
const CALLBACK: u32 = WM_APP + 1;
const WM_TIMER: u32 = 0x0113;
const WM_DESTROY: u32 = 0x0002;
/// How often queued commands are taken; a notification a tenth of a second
/// late costs nothing.
const TIMER: usize = 1;
const TICK: u32 = 100;
/// `GWLP_USERDATA`: where a window keeps its state.
const USER_DATA: i32 = -21;
/// `HWND_MESSAGE`: a message-only window, never shown.
const MESSAGE_WINDOW: Handle = -3isize as Handle;
/// `IDI_APPLICATION`: the default application icon.
const APPLICATION_ICON: *const u16 = 32512 as *const u16;
/// `ERROR_CLASS_ALREADY_EXISTS`.
const CLASS_EXISTS: u32 = 1410;

const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x1;
const NIF_ICON: u32 = 0x2;
const NIF_TIP: u32 = 0x4;
const NIF_INFO: u32 = 0x10;
const NIIF_NONE: u32 = 0;
const NIIF_INFO: u32 = 1;
const NIIF_ERROR: u32 = 3;
const NIIF_NOSOUND: u32 = 0x10;
/// `NIN_BALLOONUSERCLICK`: the balloon was clicked (`WM_USER + 5`).
const BALLOON_CLICK: u32 = 0x0405;
/// `NIN_BALLOONTIMEOUT` and `NIN_BALLOONHIDE`.
const BALLOON_GONE: [u32; 2] = [0x0404, 0x0403];

enum Command {
	Show {
		key: u64,
		notification: Box<Notification>,
	},
	Close(u64),
	Quit,
}

/// The notification thread, stopped and joined when the notifier drops.
pub(crate) struct Windows {
	commands: mpsc::Sender<Command>,
	thread: Option<thread::JoinHandle<()>>,
}

impl Windows {
	pub(crate) fn new(report: Report) -> Self {
		let (commands, queue) = mpsc::channel();
		let thread = thread::Builder::new()
			.name("notifications".into())
			.spawn(move || pump(queue, report))
			.ok();
		Self { commands, thread }
	}

	pub(crate) fn show(&self, key: u64, _replaces: Option<u64>, notification: &Notification) {
		let _ = self.commands.send(Command::Show {
			key,
			notification: Box::new(notification.clone()),
		});
	}

	pub(crate) fn close(&self, key: u64) {
		let _ = self.commands.send(Command::Close(key));
	}
}

impl Drop for Windows {
	fn drop(&mut self) {
		let _ = self.commands.send(Command::Quit);
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
	}
}

/// What the window keeps between messages.
struct State {
	report: Report,
	/// The notification-area icons alive, with the key each names.
	shown: Vec<(u32, u64)>,
	commands: mpsc::Receiver<Command>,
	/// The next icon id; ids are reused only after `u32` notifications.
	next_id: u32,
	icon: Handle,
}

/// Creates the hidden window and its icon, then pumps its messages until a
/// `Quit` destroys it.
fn pump(queue: mpsc::Receiver<Command>, report: Report) {
	let class_name = wide("PooptermNotification");
	// SAFETY: asks the module of this executable; it has one.
	let instance = unsafe { GetModuleHandleW(ptr::null()) };
	if instance.is_null() {
		return;
	}
	// SAFETY: all zeroes is a valid class, filled below.
	let mut class: WindowClassW = unsafe { mem::zeroed() };
	class.size = mem::size_of::<WindowClassW>() as u32;
	class.window_proc = Some(window_proc);
	class.instance = instance;
	class.class_name = class_name.as_ptr();
	// SAFETY: the class is filled for this call and the name outlives it.
	if unsafe { RegisterClassW(&class) } == 0 {
		// A second notifier (as tests make) finds the class registered.
		// SAFETY: reads this thread's last error.
		if unsafe { GetLastError() } != CLASS_EXISTS {
			return;
		}
	}
	// SAFETY: every argument is valid for a message-only window.
	let window = unsafe {
		CreateWindowExW(
			0,
			class_name.as_ptr(),
			ptr::null(),
			0,
			0,
			0,
			0,
			0,
			MESSAGE_WINDOW,
			ptr::null_mut(),
			instance,
			ptr::null_mut(),
		)
	};
	if window.is_null() {
		return;
	}
	// SAFETY: loads the shared default icon; nothing is owned.
	let icon = unsafe { LoadIconW(ptr::null_mut(), APPLICATION_ICON) };
	let state = Box::into_raw(Box::new(State {
		report,
		shown: Vec::new(),
		commands: queue,
		next_id: 1,
		icon,
	}));
	// SAFETY: the state lives until it is taken back below, after the window
	// is destroyed; the window is ours.
	unsafe { SetWindowLongPtrW(window, USER_DATA, state as isize) };
	// SAFETY: the window is ours; the timer messages pump the commands.
	unsafe { SetTimer(window, TIMER, TICK, ptr::null_mut()) };
	loop {
		// SAFETY: all zeroes is a valid message, written by the call.
		let mut message: Message = unsafe { mem::zeroed() };
		// SAFETY: reads this thread's queue; the message is read after.
		let got = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
		if got <= 0 {
			break;
		}
		// SAFETY: a message just taken from this thread's queue.
		unsafe { TranslateMessage(&message) };
		// SAFETY: as above.
		unsafe { DispatchMessageW(&message) };
	}
	// SAFETY: takes back the state stored above; the window is gone, so no
	// message can reach it again.
	drop(unsafe { Box::from_raw(state) });
}

// SAFETY: the function is called by the system with messages for windows of
// the class registered above.
unsafe extern "system" fn window_proc(
	window: Handle,
	message: u32,
	wparam: usize,
	lparam: isize,
) -> isize {
	match message {
		CALLBACK => {
			// SAFETY: reads this window's state, stored when it was made.
			let state = unsafe { GetWindowLongPtrW(window, USER_DATA) } as *mut State;
			// SAFETY: the state lives until the window is destroyed.
			let state = unsafe { &mut *state };
			let event = lparam as u32;
			let id = wparam as u32;
			if event == BALLOON_CLICK {
				if let Some(key) = take_balloon(state, window, id) {
					(state.report)(key, Event::Activated(None));
				}
			} else if BALLOON_GONE.contains(&event)
				&& let Some(key) = take_balloon(state, window, id)
			{
				(state.report)(key, Event::Closed);
			}
			0
		}
		WM_TIMER => {
			// SAFETY: reads this window's state, stored when it was made.
			let state = unsafe { GetWindowLongPtrW(window, USER_DATA) } as *mut State;
			// SAFETY: the state lives until the window is destroyed.
			let state = unsafe { &mut *state };
			handle_commands(state, window);
			0
		}
		WM_DESTROY => {
			// SAFETY: ends this thread's message loop; takes no pointers.
			unsafe { PostQuitMessage(0) };
			0
		}
		_ => {
			// SAFETY: the window is ours and the arguments come from the system.
			unsafe { DefWindowProcW(window, message, wparam, lparam) }
		}
	}
}

/// Takes the queued commands, showing and closing balloons; `Quit` ends the
/// window and so the message loop.
fn handle_commands(state: &mut State, window: Handle) {
	while let Ok(command) = state.commands.try_recv() {
		match command {
			Command::Show { key, notification } => {
				let id = state.next_id;
				state.next_id = state.next_id.wrapping_add(1).max(1);
				show_balloon(window, id, &notification, state.icon);
				state.shown.push((id, key));
			}
			Command::Close(key) => {
				if let Some(index) = state.shown.iter().position(|(_, shown)| *shown == key) {
					let (id, _) = state.shown.remove(index);
					delete_icon(window, id);
				}
			}
			Command::Quit => {
				for (id, _) in state.shown.drain(..) {
					delete_icon(window, id);
				}
				// SAFETY: destroys the window this thread made; WM_DESTROY
				// ends the message loop.
				unsafe { DestroyWindow(window) };
				return;
			}
		}
	}
}

/// Removes `id`'s icon and returns the key it named, if it was shown.
fn take_balloon(state: &mut State, window: Handle, id: u32) -> Option<u64> {
	let key = take_shown(&mut state.shown, id)?;
	delete_icon(window, id);
	Some(key)
}

/// Removes `id` from the shown icons, returning the key it named and
/// keeping the others in order.
fn take_shown(shown: &mut Vec<(u32, u64)>, id: u32) -> Option<u64> {
	let index = shown.iter().position(|(shown, _)| *shown == id)?;
	Some(shown.remove(index).1)
}

/// The icon data every call starts from.
fn icon_data(window: Handle, id: u32) -> NotifyIconDataW {
	// SAFETY: all zeroes is a valid structure, filled below.
	let mut data: NotifyIconDataW = unsafe { mem::zeroed() };
	data.size = mem::size_of::<NotifyIconDataW>() as u32;
	data.window = window;
	data.id = id;
	data
}

/// Adds `id`'s icon with `notification` as its balloon.
fn show_balloon(window: Handle, id: u32, notification: &Notification, icon: Handle) {
	let mut data = icon_data(window, id);
	data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_INFO;
	data.callback = CALLBACK;
	data.icon = icon;
	fill(&mut data.tip, "Poopterm");
	fill(&mut data.info_title, &notification.title);
	fill(&mut data.info, &notification.body);
	data.info_flags = info_flags(notification);
	// SAFETY: the data is filled for this call and the window is alive.
	unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

/// The balloon's flags: its urgency, and no sound when it asks for silence.
fn info_flags(notification: &Notification) -> u32 {
	let urgency = match notification.urgency {
		Urgency::Low => NIIF_NONE,
		Urgency::Normal => NIIF_INFO,
		Urgency::Critical => NIIF_ERROR,
	};
	let silent = notification.sound.as_deref() == Some("silent");
	urgency | if silent { NIIF_NOSOUND } else { 0 }
}

/// Removes `id`'s icon, balloon included.
fn delete_icon(window: Handle, id: u32) {
	let data = icon_data(window, id);
	// SAFETY: removes the icon added for this window and id, if any.
	unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

/// Writes `text` into `buffer` as UTF-16, whole characters only, with a
/// terminating NUL, truncating what does not fit.
fn fill(buffer: &mut [u16], text: &str) {
	let mut used = 0;
	for character in text.chars() {
		let mut units = [0u16; 2];
		let encoded = character.encode_utf16(&mut units);
		if used + encoded.len() >= buffer.len() {
			break;
		}
		buffer[used..used + encoded.len()].copy_from_slice(encoded);
		used += encoded.len();
	}
	buffer[used] = 0;
}

/// `text` as a NUL-terminated wide string.
fn wide(text: &str) -> Vec<u16> {
	text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[repr(C)]
struct WindowClassW {
	size: u32,
	style: u32,
	window_proc: Option<unsafe extern "system" fn(Handle, u32, usize, isize) -> isize>,
	class_extra: i32,
	window_extra: i32,
	instance: Handle,
	icon: Handle,
	cursor: Handle,
	background: Handle,
	menu_name: *const u16,
	class_name: *const u16,
}

#[repr(C)]
struct Point {
	x: i32,
	y: i32,
}

#[repr(C)]
struct Message {
	window: Handle,
	message: u32,
	wparam: usize,
	lparam: isize,
	time: u32,
	point: Point,
	private: u32,
}

/// `NOTIFYICONDATAW`, as the Shell API takes it (Vista and later).
#[repr(C)]
struct NotifyIconDataW {
	size: u32,
	window: Handle,
	id: u32,
	flags: u32,
	callback: u32,
	icon: Handle,
	tip: [u16; 128],
	state: u32,
	state_mask: u32,
	info: [u16; 256],
	timeout_or_version: u32,
	info_title: [u16; 64],
	info_flags: u32,
	guid: [u32; 4],
	balloon_icon: Handle,
}

#[link(name = "kernel32")]
unsafe extern "system" {
	fn GetModuleHandleW(name: *const u16) -> Handle;
	fn GetLastError() -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
	fn RegisterClassW(class: *const WindowClassW) -> u16;
	fn CreateWindowExW(
		ex_style: u32,
		class_name: *const u16,
		window_name: *const u16,
		style: u32,
		x: i32,
		y: i32,
		width: i32,
		height: i32,
		parent: Handle,
		menu: Handle,
		instance: Handle,
		parameter: *mut c_void,
	) -> Handle;
	fn DefWindowProcW(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
	fn GetMessageW(message: *mut Message, window: Handle, first: u32, last: u32) -> i32;
	fn TranslateMessage(message: *const Message) -> i32;
	fn DispatchMessageW(message: *const Message) -> isize;
	fn DestroyWindow(window: Handle) -> i32;
	fn PostQuitMessage(code: i32);
	fn SetWindowLongPtrW(window: Handle, index: i32, value: isize) -> isize;
	fn GetWindowLongPtrW(window: Handle, index: i32) -> isize;
	fn SetTimer(window: Handle, id: usize, interval: u32, callback: *mut c_void) -> usize;
	fn LoadIconW(instance: Handle, name: *const u16) -> Handle;
}

#[link(name = "shell32")]
unsafe extern "system" {
	fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::term::notifications::Urgency;

	#[test]
	fn the_notification_data_matches_the_headers_size() {
		// 64-bit NOTIFYICONDATAW, the V4 layout the Shell API checks cbSize
		// against; a field out of place would make every call fail.
		#[cfg(target_pointer_width = "64")]
		assert_eq!(mem::size_of::<NotifyIconDataW>(), 976);
	}

	#[test]
	fn text_is_truncated_whole_characters_only() {
		let mut buffer = [0xFFFFu16; 4];
		// 'a' and the surrogate pair fit; the NUL still ends the buffer.
		fill(&mut buffer, "a😀b");
		assert_eq!(buffer, [b'a' as u16, 0xD83D, 0xDE00, 0]);
		let mut buffer = [0xFFFFu16; 4];
		fill(&mut buffer, "😀b");
		assert_eq!(buffer, [0xD83D, 0xDE00, b'b' as u16, 0]);
		let mut buffer = [0xFFFFu16; 3];
		// The pair needs both units; only one fits with the NUL.
		fill(&mut buffer, "a😀");
		assert_eq!(buffer, [b'a' as u16, 0, 0xFFFF]);
		let mut buffer = [0xFFFFu16; 2];
		fill(&mut buffer, "😀");
		assert_eq!(buffer, [0, 0xFFFF]);
	}

	#[test]
	fn wide_strings_end_with_a_nul() {
		assert_eq!(wide("ab"), [b'a' as u16, b'b' as u16, 0]);
	}

	#[test]
	fn empty_text_is_just_a_nul() {
		let mut buffer = [0xFFFFu16; 4];
		fill(&mut buffer, "");
		assert_eq!(buffer, [0, 0xFFFF, 0xFFFF, 0xFFFF]);
	}

	#[test]
	fn the_icon_data_names_the_window_and_icon_and_starts_blank() {
		let window = 0x1234 as Handle;
		let data = icon_data(window, 7);
		assert_eq!(data.size, mem::size_of::<NotifyIconDataW>() as u32);
		assert_eq!(data.window, window);
		assert_eq!(data.id, 7);
		assert_eq!(data.flags, 0);
		assert_eq!(data.callback, 0);
		assert_eq!(data.tip[0], 0);
		assert_eq!(data.info[0], 0);
	}

	#[test]
	fn the_balloon_flags_follow_urgency_and_silence() {
		let flags = |urgency, sound: Option<&str>| {
			info_flags(&Notification {
				urgency,
				sound: sound.map(str::to_owned),
				..Notification::default()
			})
		};
		assert_eq!(flags(Urgency::Low, None), NIIF_NONE);
		assert_eq!(flags(Urgency::Normal, None), NIIF_INFO);
		assert_eq!(flags(Urgency::Critical, None), NIIF_ERROR);
		assert_eq!(
			flags(Urgency::Normal, Some("silent")),
			NIIF_INFO | NIIF_NOSOUND
		);
		assert_eq!(
			flags(Urgency::Critical, Some("silent")),
			NIIF_ERROR | NIIF_NOSOUND
		);
		assert_eq!(flags(Urgency::Low, Some("error")), NIIF_NONE);
	}

	#[test]
	fn taking_a_shown_icon_keeps_the_others_in_order() {
		let mut shown = vec![(4, 40), (5, 50), (6, 60)];
		assert_eq!(take_shown(&mut shown, 5), Some(50));
		assert_eq!(shown, [(4, 40), (6, 60)]);
		// A balloon already taken (or replaced) reports nothing again.
		assert_eq!(take_shown(&mut shown, 5), None);
		assert_eq!(shown, [(4, 40), (6, 60)]);
		assert_eq!(take_shown(&mut shown, 16), None);
	}

	#[test]
	fn showing_and_closing_do_not_panic() {
		let (send, received) = mpsc::channel();
		let notifier = Windows::new(Box::new(move |key, event| {
			let _ = send.send((key, event));
		}));
		let notification = Notification {
			title: "title".into(),
			body: "body".into(),
			urgency: Urgency::Critical,
			sound: Some("silent".into()),
			..Notification::default()
		};
		notifier.show(1, None, &notification);
		notifier.close(1);
		// Dropping sends Quit and waits for the thread to end.
		drop(notifier);
		// Whatever the desktop did with the balloon, it never reported a
		// stale key after the close.
		assert!(received.try_recv().is_err());
	}
}
