//! Tests of opening a registry on a queue of our own, binding its globals
//! and closing it, against the fake libwayland.
use super::{
	client::{Client, Proxy, Queue},
	events::Listener,
	fake_tests::{DISPLAY, Kind, client, install, with},
	registry,
};

struct Setup {
	client: Client,
	queue: Queue,
	listener: Listener,
}

fn setup() -> Setup {
	install();
	let client = client();
	// SAFETY: the fake's own function.
	let queue = unsafe { (client.create_queue)(DISPLAY) };
	Setup {
		client,
		queue,
		listener: Listener::new(),
	}
}

impl Setup {
	fn open(&mut self) -> Option<Proxy> {
		// SAFETY: the fake's display and queue; each test closes what opens.
		unsafe { registry::open(&self.client, DISPLAY, self.queue, &mut self.listener) }
	}

	fn roundtrip(&self) {
		// SAFETY: the fake's own function, on the queue it made.
		assert!(unsafe { (self.client.roundtrip)(DISPLAY, self.queue) } >= 0);
	}

	fn close(&mut self, registry: Proxy) {
		// SAFETY: the registry `open` returned.
		unsafe { registry::close(&self.client, registry, &mut self.listener) };
	}
}

/// The kinds of the live proxies, each with the queue it is on.
fn live() -> Vec<(Kind, usize)> {
	with(|wayland| {
		let live = wayland.objects.values().filter(|object| object.live);
		live.map(|object| (object.kind, object.queue)).collect()
	})
}

fn rules_kept() {
	let broken = with(|wayland| wayland.broken.clone());
	assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn opening_makes_only_a_registry_on_our_queue_and_hears_its_globals() {
	let mut setup = setup();
	let registry = setup.open().expect("a registry");
	assert_eq!(live(), [(Kind::Registry, setup.queue as usize)]);
	assert_eq!(setup.listener.events().registry, registry);
	assert!(setup.listener.events().globals.is_empty(), "not yet");
	setup.roundtrip();
	let names: Vec<_> = (setup.listener.events().globals.iter())
		.map(|(_, name, _)| name.clone())
		.collect();
	assert_eq!(names, [&b"wl_compositor"[..], b"wl_shm", b"xdg_wm_base"]);
	setup.close(registry);
	rules_kept();
}

#[test]
fn closing_destroys_the_registry_and_forgets_it() {
	let mut setup = setup();
	let registry = setup.open().expect("a registry");
	setup.close(registry);
	assert_eq!(live(), []);
	assert!(setup.listener.events().registry.is_null());
	rules_kept();
}

#[test]
fn a_global_is_bound_on_our_queue_at_the_version_asked() {
	let mut setup = setup();
	let registry = setup.open().expect("a registry");
	setup.roundtrip();
	let shm = (c"wl_shm", setup.client.shm);
	// SAFETY: the fake offers `wl_shm` as global 2 at version 2.
	let bound = unsafe { registry::bind(&setup.client, registry, 2, shm, 1) };
	assert!(!bound.is_null());
	let object = with(|wayland| {
		let object = &wayland.objects[&(bound as usize)];
		(object.kind, object.queue, object.version)
	});
	assert_eq!(object, (Kind::Shm, setup.queue as usize, 1));
	setup.close(registry);
	rules_kept();
}

#[test]
fn a_wrapper_libwayland_cannot_make_opens_nothing() {
	for refused in [Kind::Wrapper, Kind::Registry] {
		let mut setup = setup();
		with(|wayland| wayland.refuse.push((Kind::Wrapper, 0)));
		if refused == Kind::Registry {
			with(|wayland| wayland.refuse = vec![(Kind::Wrapper, 1)]);
		}
		assert_eq!(setup.open(), None, "{refused:?}");
		assert_eq!(live(), [], "{refused:?}: the wrapper goes too");
		assert!(setup.listener.events().registry.is_null());
	}
}
