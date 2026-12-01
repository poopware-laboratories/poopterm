//! Blur against the system's libxcb and a running X server: the property
//! on a window of our own, read back with `GetProperty` as a compositor
//! reads it. Skipped without `DISPLAY`, unless `POOPTERM_REQUIRE_X11` is
//! set, as in CI (Xvfb).
use super::{Blur, CARDINAL, Client, Connection};
use crate::sys::dl::Library;
use std::{
	ffi::{CStr, c_char, c_int, c_uint, c_void},
	ptr::{self, NonNull},
};

type OpenDisplay = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type CloseDisplay = unsafe extern "C" fn(*mut c_void) -> c_int;
type GetSetup = unsafe extern "C" fn(Connection) -> *const u8;
type GenerateId = unsafe extern "C" fn(Connection) -> u32;
type CreateWindow = unsafe extern "C" fn(
	Connection,
	u8,
	u32,
	u32,
	i16,
	i16,
	u16,
	u16,
	u16,
	u16,
	u32,
	u32,
	*const u32,
) -> c_uint;
type GetProperty = unsafe extern "C" fn(Connection, u8, u32, u32, u32, u32, u32) -> c_uint;
type GetPropertyReply =
	unsafe extern "C" fn(Connection, c_uint, *mut *mut c_void) -> *mut PropertyReply;

/// `xcb_screen_iterator_t`.
#[repr(C)]
struct Screens {
	data: *const u32,
	rem: c_int,
	index: c_int,
}
type Roots = unsafe extern "C" fn(*const u8) -> Screens;

/// The start of `xcb_get_property_reply_t`.
#[repr(C)]
struct PropertyReply {
	response_type: u8,
	format: u8,
	sequence: u16,
	length: u32,
	kind: u32,
	bytes_after: u32,
	value_len: u32,
}

/// The functions the test needs besides blur's.
struct Extra {
	open: OpenDisplay,
	close: CloseDisplay,
	setup: GetSetup,
	roots: Roots,
	generate_id: GenerateId,
	create_window: CreateWindow,
	get_property: GetProperty,
	get_property_reply: GetPropertyReply,
	_libraries: [Library; 2],
}

fn extra() -> Extra {
	let x11 = Library::open(c"libX11.so.6").expect("libX11");
	let xcb = Library::open(c"libxcb.so.1").expect("libxcb");
	let symbol =
		|library: &Library, name: &CStr| library.symbol(name).unwrap_or_else(|| panic!("{name:?}"));
	// SAFETY: each is the function Xlib.h or xproto.h declares with that
	// type.
	unsafe {
		use std::mem::transmute as cast;
		type Address = NonNull<c_void>;
		Extra {
			open: cast::<Address, OpenDisplay>(symbol(&x11, c"XOpenDisplay")),
			close: cast::<Address, CloseDisplay>(symbol(&x11, c"XCloseDisplay")),
			setup: cast::<Address, GetSetup>(symbol(&xcb, c"xcb_get_setup")),
			roots: cast::<Address, Roots>(symbol(&xcb, c"xcb_setup_roots_iterator")),
			generate_id: cast::<Address, GenerateId>(symbol(&xcb, c"xcb_generate_id")),
			create_window: cast::<Address, CreateWindow>(symbol(&xcb, c"xcb_create_window")),
			get_property: cast::<Address, GetProperty>(symbol(&xcb, c"xcb_get_property")),
			get_property_reply: cast::<Address, GetPropertyReply>(symbol(
				&xcb,
				c"xcb_get_property_reply",
			)),
			_libraries: [x11, xcb],
		}
	}
}

/// The property's type, format and length; all zero when it is not set.
fn property(extra: &Extra, blur: &Blur) -> (u32, u8, u32) {
	// SAFETY: the connection and window are live; any type, from the start.
	let cookie =
		unsafe { (extra.get_property)(blur.connection, 0, blur.window, blur.property, 0, 0, 64) };
	// SAFETY: the cookie is of the request just sent.
	let reply = unsafe { (extra.get_property_reply)(blur.connection, cookie, ptr::null_mut()) };
	let reply = NonNull::new(reply).expect("GetProperty answered");
	// SAFETY: a reply of at least these fields, as xproto.h lays them out.
	let read = unsafe { reply.as_ref() };
	let found = (read.kind, read.format, read.value_len);
	// SAFETY: replies come from `malloc`.
	unsafe { libc::free(reply.as_ptr().cast()) };
	found
}

#[test]
fn a_real_server_holds_the_property_as_set_and_removed() {
	if std::env::var_os("DISPLAY").is_none() {
		let required = std::env::var_os("POOPTERM_REQUIRE_X11").is_some();
		assert!(!required, "POOPTERM_REQUIRE_X11 is set, but DISPLAY is not");
		return;
	}
	let extra = extra();
	// A busy CI server can refuse a connection for a moment (see
	// `real_tests`), so retry for up to two seconds.
	let open = || {
		// SAFETY: a null name opens `DISPLAY`.
		unsafe { (extra.open)(ptr::null()) }
	};
	let mut display = open();
	for _ in 0..20 {
		if !display.is_null() {
			break;
		}
		std::thread::sleep(std::time::Duration::from_millis(100));
		display = open();
	}
	assert!(!display.is_null(), "no X server at DISPLAY");
	let client = Client::load().expect("libxcb");
	// SAFETY: the display was just opened.
	let connection = unsafe { (client.connection)(display) };
	// SAFETY: the connection is live.
	let setup = unsafe { (extra.setup)(connection) };
	// SAFETY: the setup of the live connection.
	let screens = unsafe { (extra.roots)(setup) };
	// SAFETY: a server has a screen, whose first word is its root window.
	let root = unsafe { *screens.data };
	// SAFETY: the connection is live.
	let window = unsafe { (extra.generate_id)(connection) };
	// SAFETY: an unmapped child of the root, of its depth and visual.
	unsafe {
		(extra.create_window)(
			connection,
			0,
			window,
			root,
			0,
			0,
			8,
			8,
			0,
			1,
			0,
			0,
			ptr::null(),
		)
	};
	// SAFETY: the display and window live until the display is closed below.
	let mut blur = unsafe { Blur::new(client, display, window) }.expect("opened");
	assert_eq!(property(&extra, &blur), (0, 0, 0), "nothing yet");
	blur.set(true);
	assert_eq!(property(&extra, &blur), (CARDINAL, 32, 0));
	blur.set(false);
	assert_eq!(property(&extra, &blur), (0, 0, 0));
	blur.set(true);
	assert_eq!(property(&extra, &blur), (CARDINAL, 32, 0), "again");
	drop(blur);
	// SAFETY: nothing uses the display any more.
	unsafe { (extra.close)(display) };
}
