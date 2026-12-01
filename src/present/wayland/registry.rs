//! A compositor's registry on a queue of our own, and binding its globals.
use super::{
	client::{Argument, Client, Interface, Proxy, Queue},
	events::Listener,
};
use std::ffi::CStr;

// Request opcodes, from wayland.xml.
const GET_REGISTRY: u32 = 1;
const BIND: u32 = 0;

/// A registry on `queue`, its globals recorded in `listener` as the queue
/// is dispatched: `None` when libwayland cannot make one.
///
/// # Safety
///
/// The display and the queue made on it are live and used from this thread
/// alone, and the registry is closed with [`close`] before the listener
/// drops.
pub(super) unsafe fn open(
	client: &Client,
	display: Proxy,
	queue: Queue,
	listener: &mut Listener,
) -> Option<Proxy> {
	// SAFETY: the display is live. The wrapper sends from our queue
	// without moving the display off the window system's, and goes once
	// it made the registry, which stays on our queue.
	let registry = unsafe {
		let wrapper = (client.create_wrapper)(display);
		if wrapper.is_null() {
			return None;
		}
		(client.set_queue)(wrapper, queue);
		let registry = client.send(wrapper, GET_REGISTRY, client.registry, &mut [Argument::NEW]);
		(client.destroy_wrapper)(wrapper);
		registry
	};
	if registry.is_null() {
		return None;
	}
	// SAFETY: the registry is ours, on our queue, as the caller closes it.
	unsafe { listener.listen(client, registry) };
	listener.events().registry = registry;
	Some(registry)
}

/// Binds global `name` as `interface`, called `called`, at `version`: the
/// new proxy, on the registry's queue, or null.
///
/// # Safety
///
/// The registry is live, the compositor offered the global with this
/// interface at `version` or later, and `interface` is its table.
pub(super) unsafe fn bind(
	client: &Client,
	registry: Proxy,
	name: u32,
	(called, interface): (&CStr, *const Interface),
	version: u32,
) -> Proxy {
	let uint = Argument::uint;
	let called = Argument {
		string: called.as_ptr(),
	};
	let mut arguments = [uint(name), called, uint(version), Argument::NEW];
	// SAFETY: the registry is live; the arguments match `bind`'s signature,
	// and the version is also the new object's.
	unsafe {
		(client.marshal)(
			registry,
			BIND,
			interface,
			version,
			0,
			arguments.as_mut_ptr(),
		)
	}
}

/// Destroys the registry, which has no destructor request, and forgets it.
///
/// # Safety
///
/// `registry` is the one [`open`] returned, still live.
pub(super) unsafe fn close(client: &Client, registry: Proxy, listener: &mut Listener) {
	// SAFETY: as the caller vouches.
	unsafe { (client.destroy_proxy)(registry) };
	listener.events().registry = std::ptr::null_mut();
}
