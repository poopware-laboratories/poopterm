//! Tests of the blur property against a fake libxcb: the atom interned,
//! the property set on the window to blur all of it, deleted to stop, and
//! what happens when the libraries or the server fail.
use super::blur::{Blur, Client};
use std::{
	cell::RefCell,
	ffi::{CStr, c_char, c_int, c_void},
	ptr::{self, NonNull},
};

pub(crate) const WINDOW: u32 = 0x1234;
const ATOM: u32 = 321;
/// The `Display` and the XCB connection under it; never read through.
pub(crate) const DISPLAY: *mut c_void = ptr::without_provenance_mut(1);
const CONNECTION: *mut c_void = 2 as *mut c_void;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Request {
	Intern(Vec<u8>, u8),
	/// Mode, window, property, type, format and data length.
	Change(u8, u32, u32, u32, u8, u32),
	Delete(u32, u32),
	Flush,
}

#[derive(Default)]
struct Server {
	requests: Vec<Request>,
	/// No connection under the display.
	no_connection: bool,
	/// The atom the server answers with, or no reply.
	atom: Option<u32>,
}

thread_local! {
	static SERVER: RefCell<Server> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut Server) -> R) -> R {
	SERVER.with(|server| f(&mut server.borrow_mut()))
}

fn log(connection: *mut c_void, request: Request) {
	assert_eq!(connection, CONNECTION);
	with(|server| server.requests.push(request));
}

unsafe extern "C" fn connection(display: *mut c_void) -> *mut c_void {
	assert_eq!(display, DISPLAY);
	match with(|server| server.no_connection) {
		true => ptr::null_mut(),
		false => CONNECTION,
	}
}

unsafe extern "C" fn intern(
	c: *mut c_void,
	only_if_exists: u8,
	len: u16,
	name: *const c_char,
) -> u32 {
	// SAFETY: the caller passes `len` bytes of the name.
	let name = unsafe { std::slice::from_raw_parts(name.cast::<u8>(), len.into()) };
	log(c, Request::Intern(name.to_vec(), only_if_exists));
	7
}

unsafe extern "C" fn intern_reply(
	c: *mut c_void,
	sequence: u32,
	error: *mut *mut c_void,
) -> *mut u32 {
	assert_eq!((c, sequence), (CONNECTION, 7));
	assert!(error.is_null(), "errors go to the event queue");
	let Some(atom) = with(|server| server.atom) else {
		return ptr::null_mut();
	};
	// `xcb_intern_atom_reply_t`: three words, the atom last, from `malloc`.
	// SAFETY: `malloc` of twelve bytes, checked and filled.
	unsafe {
		let reply = libc::malloc(12).cast::<u32>();
		assert!(!reply.is_null());
		reply.cast::<[u32; 3]>().write([1, 0, atom]);
		reply
	}
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn change(
	c: *mut c_void,
	mode: u8,
	window: u32,
	property: u32,
	kind: u32,
	format: u8,
	len: u32,
	_data: *const c_void,
) -> u32 {
	log(
		c,
		Request::Change(mode, window, property, kind, format, len),
	);
	0
}

unsafe extern "C" fn delete(c: *mut c_void, window: u32, property: u32) -> u32 {
	log(c, Request::Delete(window, property));
	0
}

unsafe extern "C" fn flush(c: *mut c_void) -> c_int {
	log(c, Request::Flush);
	1
}

/// A client of a fresh fake server, for tests outside this module.
pub(crate) fn fake_client() -> Client {
	with(|server| {
		*server = Server {
			atom: Some(ATOM),
			..Server::default()
		}
	});
	Client::find(lookup).expect("every symbol")
}

/// Each change or removal of the property so far: whether it set it.
pub(crate) fn fake_changes() -> Vec<bool> {
	let changed = |request| match request {
		Request::Change(..) => Some(true),
		Request::Delete(..) => Some(false),
		_ => None,
	};
	sent().into_iter().filter_map(changed).collect()
}

const SYMBOLS: [&CStr; 6] = [
	c"XGetXCBConnection",
	c"xcb_intern_atom",
	c"xcb_intern_atom_reply",
	c"xcb_change_property",
	c"xcb_delete_property",
	c"xcb_flush",
];

fn lookup(name: &CStr) -> Option<NonNull<c_void>> {
	let functions: [*const (); 6] = [
		connection as unsafe extern "C" fn(_) -> _ as _,
		intern as unsafe extern "C" fn(_, _, _, _) -> _ as _,
		intern_reply as unsafe extern "C" fn(_, _, _) -> _ as _,
		change as unsafe extern "C" fn(_, _, _, _, _, _, _, _) -> _ as _,
		delete as unsafe extern "C" fn(_, _, _) -> _ as _,
		flush as unsafe extern "C" fn(_) -> _ as _,
	];
	let found = SYMBOLS.iter().position(|&symbol| symbol == name)?;
	NonNull::new(functions[found].cast_mut().cast())
}

fn open(setup: impl FnOnce(&mut Server)) -> Option<Blur> {
	with(|server| {
		*server = Server {
			atom: Some(ATOM),
			..Server::default()
		};
		setup(server);
	});
	let client = Client::find(lookup).expect("every symbol");
	// SAFETY: the fake reads through neither.
	unsafe { Blur::new(client, DISPLAY, WINDOW) }
}

fn sent() -> Vec<Request> {
	with(|server| std::mem::take(&mut server.requests))
}

/// `PropModeReplace` of `CARDINAL`s, 32 bits each, none of them: KWin
/// blurs the whole window for an empty region.
const SET: Request = Request::Change(0, WINDOW, ATOM, 6, 32, 0);
const DELETE: Request = Request::Delete(WINDOW, ATOM);

#[test]
fn opening_interns_the_property_and_changes_nothing() {
	let blur = open(|_| {}).expect("opened");
	let name = b"_KDE_NET_WM_BLUR_BEHIND_REGION".to_vec();
	assert_eq!(sent(), [Request::Intern(name, 0)]);
	drop(blur);
	assert_eq!(sent(), [], "the window keeps what it has");
}

#[test]
fn blur_is_an_empty_region_on_the_window_and_off_removes_it() {
	let mut blur = open(|_| {}).expect("opened");
	sent();
	blur.set(true);
	assert_eq!(sent(), [SET, Request::Flush]);
	blur.set(false);
	assert_eq!(sent(), [DELETE, Request::Flush]);
	// Setting again is harmless, and sent: the window may have changed.
	blur.set(false);
	assert_eq!(sent(), [DELETE, Request::Flush]);
}

#[test]
fn without_a_connection_or_an_atom_nothing_opens() {
	assert!(open(|server| server.no_connection = true).is_none());
	assert_eq!(sent(), []);
	assert!(open(|server| server.atom = None).is_none());
	assert!(open(|server| server.atom = Some(0)).is_none(), "`None`");
}

#[test]
fn a_library_lacking_any_symbol_is_refused_by_name() {
	for lacking in SYMBOLS {
		let found = Client::find(|name| (name != lacking).then(|| lookup(name)).flatten());
		let name = lacking.to_str().unwrap();
		assert_eq!(found.err(), Some(format!("no {name} in libxcb")));
	}
}

#[test]
fn the_systems_libraries_have_every_symbol_when_installed() {
	let installed = super::blur::LIBRARIES
		.into_iter()
		.all(|library| crate::sys::dl::Library::open(library).is_ok());
	if installed || std::env::var_os("POOPTERM_REQUIRE_X11").is_some() {
		Client::load().expect("every symbol");
	}
}

#[test]
fn each_window_has_its_own_property_set_and_removed() {
	let mut first = open(|_| {}).expect("opened");
	let client = Client::find(lookup).expect("every symbol");
	// SAFETY: the fake reads through neither.
	let mut second = unsafe { Blur::new(client, DISPLAY, WINDOW + 1) }.expect("opened");
	sent();
	first.set(true);
	second.set(false);
	assert_eq!(
		sent(),
		[
			SET,
			Request::Flush,
			Request::Delete(WINDOW + 1, ATOM),
			Request::Flush,
		]
	);
}

#[test]
fn the_atom_the_server_answers_is_the_property_changed() {
	for atom in [1, 400, u32::MAX] {
		let mut blur = open(|server| server.atom = Some(atom)).expect("opened");
		sent();
		blur.set(true);
		blur.set(false);
		let change = Request::Change(0, WINDOW, atom, 6, 32, 0);
		let delete = Request::Delete(WINDOW, atom);
		assert_eq!(sent(), [change, Request::Flush, delete, Request::Flush]);
	}
}

#[test]
fn the_property_is_interned_even_if_no_one_has_asked_for_it_yet() {
	// `only_if_exists` is false: a compositor may start after we do.
	open(|_| {}).expect("opened");
	let [Request::Intern(name, only_if_exists)] = &sent()[..] else {
		panic!("one request");
	};
	assert_eq!(*only_if_exists, 0);
	assert!(!name.contains(&0), "the name's length excludes its end");
}

#[test]
fn only_the_two_libraries_blur_needs_are_opened() {
	assert_eq!(super::blur::LIBRARIES, [c"libxcb.so.1", c"libX11-xcb.so.1"]);
}

#[test]
fn the_reply_is_laid_out_as_xproto_declares_it() {
	use super::blur::AtomReply;
	use std::mem::{offset_of, size_of};
	assert_eq!(size_of::<AtomReply>(), 12);
	assert_eq!(offset_of!(AtomReply, sequence), 2);
	assert_eq!(offset_of!(AtomReply, length), 4);
	assert_eq!(offset_of!(AtomReply, atom), 8);
}
