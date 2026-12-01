//! Tests of the fake compositor's blur rules: each must flag the request
//! that breaks it, so blur's tests passing means blur keeps them.
use super::{
	client::{Argument, Client, DESTROY, Interface, Proxy},
	fake_tests::{DISPLAY, client, install, with},
	protocols::interfaces,
	registry,
};
use std::{ffi::CStr, ptr};

struct World {
	client: Client,
	registry: Proxy,
	compositor: Proxy,
	surface: Proxy,
	_listener: super::events::Listener,
}

const GLOBALS: [(u32, &CStr, u32); 3] = [
	(1, c"wl_compositor", 6),
	(7, c"ext_background_effect_manager_v1", 1),
	(8, c"org_kde_kwin_blur_manager", 1),
];

fn world() -> World {
	install();
	let surface = with(|wayland| {
		wayland.globals = GLOBALS.to_vec();
		wayland.surface(6)
	});
	let client = client();
	let mut listener = super::events::Listener::new();
	// SAFETY: the fake's functions, which read nothing through these.
	let queue = unsafe { (client.create_queue)(DISPLAY) };
	// SAFETY: as above.
	let registry = unsafe { registry::open(&client, DISPLAY, queue, &mut listener) };
	let registry = registry.expect("a registry");
	let compositor = (c"wl_compositor", client.compositor);
	// SAFETY: as above.
	let compositor = unsafe { registry::bind(&client, registry, 1, compositor, 1) };
	World {
		client,
		registry,
		compositor,
		surface,
		_listener: listener,
	}
}

impl World {
	fn bind(&self, name: u32, called: &CStr, interface: *const Interface) -> Proxy {
		// SAFETY: the fake checks what is bound.
		unsafe { registry::bind(&self.client, self.registry, name, (called, interface), 1) }
	}

	fn ext(&self) -> Proxy {
		let table = interfaces().ext_manager;
		self.bind(7, c"ext_background_effect_manager_v1", table)
	}

	fn kde(&self) -> Proxy {
		let table = interfaces().kde_manager;
		self.bind(8, c"org_kde_kwin_blur_manager", table)
	}

	/// Sends request `opcode` making an object of `interface`.
	fn make(
		&self,
		proxy: Proxy,
		opcode: u32,
		interface: *const Interface,
		arguments: &mut [Argument],
	) -> Proxy {
		// SAFETY: the fake reads only the arguments of each signature.
		unsafe { self.client.send(proxy, opcode, interface, arguments) }
	}

	fn effect(&self, manager: Proxy, interface: *const Interface) -> Proxy {
		let object = self.surface;
		let mut arguments = [Argument::NEW, Argument { object }];
		self.make(manager, 1, interface, &mut arguments)
	}

	fn marshal(&self, proxy: Proxy, opcode: u32, flags: u32, arguments: &mut [Argument]) {
		// SAFETY: as in `make`.
		unsafe {
			let version = (self.client.version)(proxy);
			(self.client.marshal)(
				proxy,
				opcode,
				ptr::null(),
				version,
				flags,
				arguments.as_mut_ptr(),
			)
		};
	}
}

/// The rules broken since the last call, one of which must say `words`.
fn flagged(words: &str) {
	let broken = with(|wayland| std::mem::take(&mut wayland.broken));
	assert!(
		broken.iter().any(|rule| rule.contains(words)),
		"{words:?} not in {broken:#?}"
	);
}

fn unbroken() {
	let broken = with(|wayland| wayland.broken.clone());
	assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn a_manager_bound_with_another_interfaces_table_is_flagged() {
	let world = world();
	world.ext();
	world.kde();
	unbroken();
	let wrong = interfaces().kde_manager;
	world.bind(7, c"ext_background_effect_manager_v1", wrong);
	flagged("with a wrong interface table");
}

#[test]
fn an_effect_made_with_another_interfaces_table_is_flagged() {
	let world = world();
	let ext = world.ext();
	world.effect(ext, interfaces().kde_blur);
	flagged("made a ExtSurface with a wrong interface table");
	let object = world.surface;
	let mut arguments = [Argument::NEW, Argument { object }];
	world.make(world.kde(), 0, interfaces().ext_surface, &mut arguments);
	flagged("made a KdeBlur with a wrong interface table");
}

#[test]
fn a_second_ext_effect_for_a_surface_is_the_protocols_error() {
	let world = world();
	let ext = world.ext();
	world.effect(ext, interfaces().ext_surface);
	unbroken();
	world.effect(ext, interfaces().ext_surface);
	flagged("background_effect_exists");
}

#[test]
fn an_effect_for_something_not_a_surface_is_flagged() {
	let world = world();
	let kde = world.kde();
	let object = world.compositor;
	let mut arguments = [Argument::NEW, Argument { object }];
	world.make(kde, 0, interfaces().kde_blur, &mut arguments);
	flagged("not a live surface");
}

#[test]
fn a_destroyed_region_cannot_be_set() {
	let world = world();
	let region = world.make(
		world.compositor,
		1,
		world.client.region,
		&mut [Argument::NEW],
	);
	world.marshal(region, 0, DESTROY, &mut []);
	unbroken();
	let ext = world.ext();
	let effect = world.effect(ext, interfaces().ext_surface);
	world.marshal(effect, 1, 0, &mut [Argument { object: region }]);
	flagged("set a dead or unknown region");
}

#[test]
fn destructors_must_say_so_and_other_requests_must_not() {
	let world = world();
	let ext = world.ext();
	world.marshal(ext, 0, 0, &mut []);
	flagged("destroy flag 0 on ExtManager request 0");
	let object = world.surface;
	let kde = world.kde();
	world.marshal(kde, 1, DESTROY, &mut [Argument { object }]);
	flagged("destroy flag 1 on KdeManager request 1");
}

#[test]
fn objects_with_a_destructor_are_not_dropped_as_bare_proxies() {
	let world = world();
	let ext = world.ext();
	// SAFETY: the fake's own function.
	unsafe { (world.client.destroy_proxy)(ext) };
	flagged("destroy_proxy on a v1 ExtManager");
	let kde = world.kde();
	// SAFETY: as above; KDE's manager has no destructor request.
	unsafe { (world.client.destroy_proxy)(kde) };
	unbroken();
}

#[test]
fn unknown_requests_are_flagged() {
	let world = world();
	let kde = world.kde();
	world.marshal(kde, 5, 0, &mut []);
	flagged("unknown KdeManager request 5");
}
