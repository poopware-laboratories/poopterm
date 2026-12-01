//! The `wl_interface` tables of the blur protocols, which libwayland does
//! not export: each request's name and signature, from
//! ext-background-effect-v1.xml and KDE's blur.xml, in opcode order. Laid
//! out as wayland-util.h declares them.
use super::client::Interface;
use std::{
	ffi::{CStr, c_char, c_int},
	ptr,
};

/// `struct wl_message`.
#[repr(C)]
pub(super) struct Message {
	pub name: *const c_char,
	pub signature: *const c_char,
	/// One interface, or null, for each argument.
	pub types: *const *const Interface,
}

/// `struct wl_interface`.
#[repr(C)]
pub(super) struct Definition {
	pub name: *const c_char,
	pub version: c_int,
	pub method_count: c_int,
	pub methods: *const Message,
	pub event_count: c_int,
	pub events: *const Message,
}

/// Every message here takes at most two arguments, none of which
/// libwayland needs an interface for on the client side of a request.
const MOST_ARGUMENTS: usize = 2;

/// A name and signature.
type Listed = (&'static CStr, &'static CStr);

/// The tables of the four interfaces blur uses.
#[derive(Clone, Copy)]
pub(super) struct Interfaces {
	pub ext_manager: *const Interface,
	pub ext_surface: *const Interface,
	pub kde_manager: *const Interface,
	pub kde_blur: *const Interface,
}

/// A version 1 interface of these requests and events, kept for as long as
/// the process runs, as libwayland may read it while any proxy lives.
fn interface(name: &'static CStr, requests: &[Listed], events: &[Listed]) -> *const Interface {
	let types: &[*const Interface] = Box::leak(Box::new([ptr::null(); MOST_ARGUMENTS]));
	let messages = |listed: &[Listed]| {
		let message = |&(name, signature): &Listed| Message {
			name: name.as_ptr(),
			signature: signature.as_ptr(),
			types: types.as_ptr(),
		};
		let messages: Box<[Message]> = listed.iter().map(message).collect();
		let messages: &[Message] = Box::leak(messages);
		(messages.len() as c_int, messages.as_ptr())
	};
	let (method_count, methods) = messages(requests);
	let (event_count, events) = messages(events);
	let definition = Box::leak(Box::new(Definition {
		name: name.as_ptr(),
		version: 1,
		method_count,
		methods,
		event_count,
		events,
	}));
	ptr::from_ref(definition).cast()
}

fn build() -> Interfaces {
	Interfaces {
		ext_manager: interface(
			c"ext_background_effect_manager_v1",
			&[(c"destroy", c""), (c"get_background_effect", c"no")],
			&[(c"capabilities", c"u")],
		),
		ext_surface: interface(
			c"ext_background_effect_surface_v1",
			&[(c"destroy", c""), (c"set_blur_region", c"?o")],
			&[],
		),
		kde_manager: interface(
			c"org_kde_kwin_blur_manager",
			&[(c"create", c"no"), (c"unset", c"o")],
			&[],
		),
		kde_blur: interface(
			c"org_kde_kwin_blur",
			&[(c"commit", c""), (c"set_region", c"?o"), (c"release", c"")],
			&[],
		),
	}
}

/// The tables, built once for each thread that asks.
pub(super) fn interfaces() -> Interfaces {
	thread_local! {
		static INTERFACES: Interfaces = build();
	}
	INTERFACES.with(|interfaces| *interfaces)
}
