//! Asking an X11 compositor to blur what is behind a window: KWin's, and
//! others that follow it, read the `_KDE_NET_WM_BLUR_BEHIND_REGION`
//! property, a list of `x, y, width, height` rectangles of `CARDINAL`s, an
//! empty one meaning the whole window. libxcb and libX11-xcb are opened at
//! run time, on the connection under the window system's Xlib display.
use crate::sys::dl::Library;
use std::{
	ffi::{CStr, c_char, c_int, c_uint, c_void},
	mem::transmute_copy,
	ptr::{self, NonNull},
};

/// The libraries' names on Linux and FreeBSD.
pub(crate) const LIBRARIES: [&CStr; 2] = [c"libxcb.so.1", c"libX11-xcb.so.1"];

const PROPERTY: &CStr = c"_KDE_NET_WM_BLUR_BEHIND_REGION";
/// `XCB_ATOM_CARDINAL`.
const CARDINAL: u32 = 6;
/// `XCB_PROP_MODE_REPLACE`.
const REPLACE: u8 = 0;

/// An `xcb_connection_t`.
type Connection = *mut c_void;

/// `xcb_intern_atom_reply_t`.
#[repr(C)]
pub(super) struct AtomReply {
	response_type: u8,
	pad: u8,
	pub(super) sequence: u16,
	pub(super) length: u32,
	pub(super) atom: u32,
}

type XcbConnection = unsafe extern "C" fn(*mut c_void) -> Connection;
/// Returns an `xcb_intern_atom_cookie_t`, one `unsigned int`.
type InternAtom = unsafe extern "C" fn(Connection, u8, u16, *const c_char) -> c_uint;
type InternAtomReply = unsafe extern "C" fn(Connection, c_uint, *mut *mut c_void) -> *mut AtomReply;
/// The requests return `xcb_void_cookie_t`s, never waited for.
type ChangeProperty =
	unsafe extern "C" fn(Connection, u8, u32, u32, u32, u8, u32, *const c_void) -> c_uint;
type DeleteProperty = unsafe extern "C" fn(Connection, u32, u32) -> c_uint;
type Flush = unsafe extern "C" fn(Connection) -> c_int;

pub(crate) struct Client {
	/// `XGetXCBConnection`, from libX11-xcb.
	connection: XcbConnection,
	intern_atom: InternAtom,
	intern_atom_reply: InternAtomReply,
	change_property: ChangeProperty,
	delete_property: DeleteProperty,
	flush: Flush,
	/// Kept open while their functions are in use.
	_libraries: Vec<Library>,
}

impl Client {
	/// The system's libxcb and libX11-xcb.
	pub(crate) fn load() -> Result<Self, String> {
		let libraries = LIBRARIES
			.into_iter()
			.map(Library::open)
			.collect::<Result<Vec<_>, _>>()?;
		let lookup = |name: &CStr| libraries.iter().find_map(|library| library.symbol(name));
		let client = Self::find(lookup)?;
		Ok(Self {
			_libraries: libraries,
			..client
		})
	}

	/// The client whose symbols `lookup` finds, or the first it lacks.
	pub(crate) fn find(lookup: impl Fn(&CStr) -> Option<NonNull<c_void>>) -> Result<Self, String> {
		let function =
			|name: &CStr| lookup(name).ok_or_else(|| format!("no {} in libxcb", name.to_string_lossy()));
		let connection = function(c"XGetXCBConnection")?;
		let intern_atom = function(c"xcb_intern_atom")?;
		let intern_atom_reply = function(c"xcb_intern_atom_reply")?;
		let change_property = function(c"xcb_change_property")?;
		let delete_property = function(c"xcb_delete_property")?;
		let flush = function(c"xcb_flush")?;
		Ok(Self {
			// SAFETY: Xlib-xcb.h declares `XGetXCBConnection` with this type.
			connection: unsafe { cast::<XcbConnection>(connection) },
			// SAFETY: xproto.h declares `xcb_intern_atom` with this type.
			intern_atom: unsafe { cast::<InternAtom>(intern_atom) },
			// SAFETY: as above, `xcb_intern_atom_reply`.
			intern_atom_reply: unsafe { cast::<InternAtomReply>(intern_atom_reply) },
			// SAFETY: as above, `xcb_change_property`.
			change_property: unsafe { cast::<ChangeProperty>(change_property) },
			// SAFETY: as above, `xcb_delete_property`.
			delete_property: unsafe { cast::<DeleteProperty>(delete_property) },
			// SAFETY: xcb.h declares `xcb_flush` with this type.
			flush: unsafe { cast::<Flush>(flush) },
			_libraries: Vec::new(),
		})
	}
}

/// The function at `address`, as type `F`.
///
/// # Safety
///
/// `address` is a function of type `F`, a function pointer.
unsafe fn cast<F: Copy>(address: NonNull<c_void>) -> F {
	const { assert!(size_of::<F>() == size_of::<NonNull<c_void>>()) };
	// SAFETY: as the caller vouches; the sizes match.
	unsafe { transmute_copy(&address) }
}

/// One window's blur property.
pub(crate) struct Blur {
	client: Client,
	connection: Connection,
	window: u32,
	property: u32,
}

impl Blur {
	/// Blur for `window` of the Xlib `display`, off until [`Self::set`]:
	/// `None` when the connection or the server fails.
	///
	/// # Safety
	///
	/// `display` is a live Xlib `Display` and `window` a window on it, which
	/// outlive this and are used from this thread alone.
	pub(crate) unsafe fn new(client: Client, display: *mut c_void, window: u32) -> Option<Self> {
		// SAFETY: the display is live.
		let connection = unsafe { (client.connection)(display) };
		if connection.is_null() {
			return None;
		}
		let name = PROPERTY.to_bytes();
		// SAFETY: the connection is live, and the name has `len` bytes.
		let cookie =
			unsafe { (client.intern_atom)(connection, 0, name.len() as u16, PROPERTY.as_ptr()) };
		// SAFETY: the cookie is of the request just sent; a null error
		// pointer leaves errors to the event queue.
		let reply = unsafe { (client.intern_atom_reply)(connection, cookie, ptr::null_mut()) };
		let reply = NonNull::new(reply)?;
		// SAFETY: a reply of `xcb_intern_atom_reply_t`'s layout.
		let property = unsafe { reply.as_ref() }.atom;
		// SAFETY: replies come from `malloc`, and this one is read.
		unsafe { libc::free(reply.as_ptr().cast()) };
		(property != 0).then_some(Self {
			client,
			connection,
			window,
			property,
		})
	}

	/// Asks for the whole window to be blurred, or no longer.
	pub(crate) fn set(&mut self, on: bool) {
		let (client, connection) = (&self.client, self.connection);
		let (window, property) = (self.window, self.property);
		if on {
			let none = ptr::null();
			// SAFETY: the connection is live; no data is read for a length
			// of zero.
			unsafe {
				(client.change_property)(connection, REPLACE, window, property, CARDINAL, 32, 0, none)
			};
		} else {
			// SAFETY: the connection is live.
			unsafe { (client.delete_property)(connection, window, property) };
		}
		// SAFETY: the connection is live.
		unsafe { (client.flush)(connection) };
	}
}

#[cfg(test)]
#[path = "blur_real_tests.rs"]
mod real_tests;
