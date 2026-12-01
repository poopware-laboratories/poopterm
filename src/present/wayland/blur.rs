//! Asking the compositor to blur what is behind a window's `wl_surface`:
//! through `ext-background-effect-v1` where it can blur, else through KDE's
//! blur protocol (`crate::blur::protocol`). Our objects live on our own
//! event queue. Both effects are double-buffered: the surface's next commit,
//! which the renderer makes, shows what [`Blur::set`] asked.
use super::{
	client::{Argument, Client, Proxy, Queue},
	events::Listener,
	protocols::{Interfaces, interfaces},
	registry,
};
use crate::blur::{EXT_MANAGER, KDE_MANAGER, Protocol, REGION, protocol};
use std::ptr;

// Request opcodes, from wayland.xml and the blur protocols' XML.
const CREATE_REGION: u32 = 1;
const DESTROY_REGION: u32 = 0;
const ADD_TO_REGION: u32 = 1;
const EXT_DESTROY_MANAGER: u32 = 0;
const EXT_GET_EFFECT: u32 = 1;
const EXT_DESTROY_EFFECT: u32 = 0;
const EXT_SET_REGION: u32 = 1;
const KDE_CREATE: u32 = 0;
const KDE_UNSET: u32 = 1;
const KDE_COMMIT: u32 = 0;
const KDE_SET_REGION: u32 = 1;
const KDE_RELEASE: u32 = 2;

pub(crate) struct Blur {
	client: Client,
	display: Proxy,
	surface: Proxy,
	queue: Queue,
	compositor: Proxy,
	/// The manager of `protocol`.
	manager: Proxy,
	protocol: Protocol,
	/// The surface's effect object, while blur is asked for.
	effect: Proxy,
	interfaces: Interfaces,
	/// Dropped after `Drop` destroyed every proxy that writes to it.
	listener: Listener,
}

impl Blur {
	/// Blur for `surface` of `display`, off until [`Self::set`]: `None`
	/// when the compositor offers no way to blur.
	///
	/// # Safety
	///
	/// `display` and `surface` are a live `wl_display` and a `wl_surface`
	/// made on it, which outlive this and are used from this thread alone.
	pub(crate) unsafe fn new(client: Client, display: Proxy, surface: Proxy) -> Option<Self> {
		// SAFETY: the display is live.
		let queue = unsafe { (client.create_queue)(display) };
		if queue.is_null() {
			return None;
		}
		let mut blur = Self {
			client,
			display,
			surface,
			queue,
			compositor: ptr::null_mut(),
			manager: ptr::null_mut(),
			protocol: Protocol::Kde,
			effect: ptr::null_mut(),
			interfaces: interfaces(),
			listener: Listener::new(),
		};
		blur.bind().then_some(blur)
	}

	/// Binds the compositor and the manager of the protocol chosen; whether
	/// there is one.
	fn bind(&mut self) -> bool {
		// SAFETY: the display and our queue are live, and the registry is
		// closed below, before the listener drops.
		let opened =
			unsafe { registry::open(&self.client, self.display, self.queue, &mut self.listener) };
		let Some(registry) = opened else {
			return false;
		};
		let bound = self.roundtrip() && self.choose(registry);
		// SAFETY: the registry `open` returned.
		unsafe { registry::close(&self.client, registry, &mut self.listener) };
		bound
	}

	fn choose(&mut self, registry: Proxy) -> bool {
		let globals = self.listener.events().globals.clone();
		let named = |wanted: &[u8]| {
			let found = globals.iter().find(|(_, name, _)| name == wanted);
			found.map(|&(name, ..)| name)
		};
		let Some(compositor) = named(b"wl_compositor") else {
			return false;
		};
		let tables = self.interfaces;
		// SAFETY: the registry is live, each global was offered with this
		// interface, and every version is at least 1.
		let bind = |client: &Client, name, interface| unsafe {
			registry::bind(client, registry, name, interface, 1)
		};
		// The ext manager says what it can do only once bound.
		if let Some(name) = named(EXT_MANAGER) {
			let interface = (c"ext_background_effect_manager_v1", tables.ext_manager);
			self.manager = bind(&self.client, name, interface);
			if self.manager.is_null() {
				return false;
			}
			// SAFETY: the manager is ours, on our queue, destroyed on drop.
			unsafe { self.listener.listen(&self.client, self.manager) };
			self.listener.events().effects = self.manager;
			self.protocol = Protocol::Ext;
			if !self.roundtrip() {
				return false;
			}
		}
		let offered = globals.iter().map(|(_, name, _)| name.as_slice());
		match protocol(offered, self.listener.events().ext_blurs) {
			Some(Protocol::Ext) => {}
			chosen => {
				self.destroy_manager();
				let Some((Protocol::Kde, name)) = chosen.zip(named(KDE_MANAGER)) else {
					return false;
				};
				let interface = (c"org_kde_kwin_blur_manager", tables.kde_manager);
				self.manager = bind(&self.client, name, interface);
				self.protocol = Protocol::Kde;
			}
		}
		let interface = (c"wl_compositor", self.client.compositor);
		self.compositor = bind(&self.client, compositor, interface);
		!self.manager.is_null() && !self.compositor.is_null()
	}

	/// Asks for the whole surface to be blurred, or no longer; shown on the
	/// surface's next commit.
	pub(crate) fn set(&mut self, on: bool) {
		if on != self.effect.is_null() {
			return;
		}
		// What the compositor said since: dropped, but not left to pile up.
		// SAFETY: the display and our queue are live.
		unsafe { (self.client.dispatch_pending)(self.display, self.queue) };
		match on {
			true => self.add(),
			false => self.remove(),
		}
		// SAFETY: the display is live.
		unsafe { (self.client.flush)(self.display) };
	}

	/// Sends request `opcode` on one of our live proxies, or the surface's
	/// effect manager, with the arguments of its signature.
	fn send(&self, proxy: Proxy, opcode: u32, arguments: &mut [Argument]) {
		// SAFETY: every caller passes a live proxy of ours and the
		// arguments of the request's signature, which makes no object.
		unsafe { self.client.send(proxy, opcode, ptr::null(), arguments) };
	}

	/// Sends `proxy`'s destructor request `opcode`.
	fn destroy(&self, proxy: Proxy, opcode: u32) {
		// SAFETY: every caller passes a live proxy of ours and its
		// interface's destructor.
		unsafe { self.client.destroy(proxy, opcode) };
	}

	/// A region of [`REGION`], or null.
	fn region(&self) -> Proxy {
		let client = &self.client;
		let mut new = [Argument::NEW];
		// SAFETY: `wl_compositor` is live; `create_region` takes the new
		// region.
		let region = unsafe { client.send(self.compositor, CREATE_REGION, client.region, &mut new) };
		if !region.is_null() {
			self.send(region, ADD_TO_REGION, &mut REGION.map(Argument::int));
		}
		region
	}

	fn add(&mut self) {
		let region = self.region();
		if region.is_null() {
			return;
		}
		let (opcode, interface) = match self.protocol {
			Protocol::Ext => (EXT_GET_EFFECT, self.interfaces.ext_surface),
			Protocol::Kde => (KDE_CREATE, self.interfaces.kde_blur),
		};
		let surface = Argument {
			object: self.surface,
		};
		let mut arguments = [Argument::NEW, surface];
		// SAFETY: the manager and surface are live; both requests take the
		// new object, of `interface`, and the surface.
		self.effect = unsafe {
			self
				.client
				.send(self.manager, opcode, interface, &mut arguments)
		};
		if !self.effect.is_null() {
			let region = Argument { object: region };
			match self.protocol {
				Protocol::Ext => self.send(self.effect, EXT_SET_REGION, &mut [region]),
				Protocol::Kde => {
					self.send(self.effect, KDE_SET_REGION, &mut [region]);
					self.send(self.effect, KDE_COMMIT, &mut []);
				}
			}
		}
		// Both protocols copy the region as it is set.
		self.destroy(region, DESTROY_REGION);
	}

	fn remove(&mut self) {
		let effect = std::mem::replace(&mut self.effect, ptr::null_mut());
		match self.protocol {
			// Destroying the object removes its effect.
			Protocol::Ext => self.destroy(effect, EXT_DESTROY_EFFECT),
			Protocol::Kde => {
				let object = self.surface;
				self.send(self.manager, KDE_UNSET, &mut [Argument { object }]);
				self.destroy(effect, KDE_RELEASE);
			}
		}
	}

	/// Destroys the manager, if bound: ext's by its request, KDE's, which
	/// has no destructor, by its proxy.
	fn destroy_manager(&mut self) {
		let manager = std::mem::replace(&mut self.manager, ptr::null_mut());
		if manager.is_null() {
			return;
		}
		self.listener.events().effects = ptr::null_mut();
		match self.protocol {
			Protocol::Ext => self.destroy(manager, EXT_DESTROY_MANAGER),
			// SAFETY: the manager is live and ours.
			Protocol::Kde => unsafe { (self.client.destroy_proxy)(manager) },
		}
	}

	/// Sends what is pending and dispatches our queue until the compositor
	/// has answered all of it; whether the connection held.
	fn roundtrip(&self) -> bool {
		// SAFETY: the display and our queue are live.
		unsafe { (self.client.roundtrip)(self.display, self.queue) >= 0 }
	}
}

impl Drop for Blur {
	fn drop(&mut self) {
		self.set(false);
		self.destroy_manager();
		// SAFETY: the display is live.
		unsafe { (self.client.flush)(self.display) };
		// SAFETY: every proxy on the queue is destroyed first, as libwayland
		// requires; `wl_compositor` has no destructor request.
		unsafe {
			if !self.compositor.is_null() {
				(self.client.destroy_proxy)(self.compositor);
			}
			(self.client.destroy_queue)(self.queue);
		}
	}
}
