//! The fake compositor's side of background blur: `wl_compositor` regions,
//! `ext-background-effect-v1` and KDE's blur protocol, with their
//! double-buffered state and the rules for destroying their objects. Each
//! request is checked against the signature in the interface tables the
//! client built, which must match the protocol's XML, transcribed here.
use super::{
	client::{Argument, Interface, Proxy},
	fake_tests::{Kind, Wayland},
	protocols::Definition,
};
use std::ffi::CStr;

/// Each request of the objects blur uses: `(kind, name, signature)` in
/// opcode order, from wayland.xml, ext-background-effect-v1.xml and KDE's
/// blur.xml.
fn requests(kind: Kind) -> &'static [(&'static CStr, &'static CStr)] {
	match kind {
		Kind::ExtManager => &[(c"destroy", c""), (c"get_background_effect", c"no")],
		Kind::ExtSurface => &[(c"destroy", c""), (c"set_blur_region", c"?o")],
		Kind::KdeManager => &[(c"create", c"no"), (c"unset", c"o")],
		Kind::KdeBlur => &[(c"commit", c""), (c"set_region", c"?o"), (c"release", c"")],
		_ => &[],
	}
}

/// The interface a global or new object of `kind` has.
fn name_of(kind: Kind) -> &'static CStr {
	match kind {
		Kind::ExtManager => c"ext_background_effect_manager_v1",
		Kind::ExtSurface => c"ext_background_effect_surface_v1",
		Kind::KdeManager => c"org_kde_kwin_blur_manager",
		_ => c"org_kde_kwin_blur",
	}
}

/// Whether request `opcode` of `kind` destroys its proxy.
pub(super) fn destructor(kind: Kind, opcode: u32) -> bool {
	matches!(
		(kind, opcode),
		(Kind::Region | Kind::ExtManager | Kind::ExtSurface, 0) | (Kind::KdeBlur, 2)
	)
}

/// How many arguments request `opcode` of `kind` takes.
pub(super) fn arguments(kind: Kind, opcode: u32) -> usize {
	match (kind, opcode) {
		(Kind::Compositor, 1) | (Kind::ExtSurface, 1) | (Kind::KdeBlur, 1) => 1,
		(Kind::ExtManager, 1) | (Kind::KdeManager, 0) => 2,
		(Kind::KdeManager, 1) => 1,
		(Kind::Region, 1) => 4,
		_ => 0,
	}
}

/// The interface table `interface` points to, if its name is `name`.
fn definition(interface: *const Interface, name: &CStr) -> Option<&'static Definition> {
	// SAFETY: the client passes its own leaked tables for these objects,
	// and the fake's one-byte stand-ins only for core interfaces, which
	// never get here.
	let found = unsafe { interface.cast::<Definition>().as_ref() }?;
	// SAFETY: a table's name is a C string that lives as long as it.
	let called = unsafe { CStr::from_ptr(found.name) };
	(called == name).then_some(found)
}

/// Whether `table` lists exactly the requests of `kind`.
fn matches_the_protocol(table: &Definition, kind: Kind) -> bool {
	let expected = requests(kind);
	table.version == 1
		&& table.method_count as usize == expected.len()
		&& expected
			.iter()
			.enumerate()
			.all(|(index, &(name, signature))| {
				// SAFETY: the table has `method_count` messages, each of C
				// strings living as long as it.
				let message = unsafe { &*table.methods.add(index) };
				// SAFETY: as above.
				let called = unsafe { CStr::from_ptr(message.name) };
				// SAFETY: as above.
				let signed = unsafe { CStr::from_ptr(message.signature) };
				(called, signed) == (name, signature)
			})
}

/// A surface's background effect, as the compositor holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Effect {
	/// The effect object, while one is live.
	pub object: Option<usize>,
	/// What the next commit makes current: `None` changes nothing.
	pub pending: Option<Option<[i32; 4]>>,
	/// The region blurred behind the surface now.
	pub blurred: Option<[i32; 4]>,
}

impl Wayland {
	/// Binds `wanted` for blur, if it is one of its globals.
	pub(super) fn bind_blur(
		&mut self,
		wanted: &CStr,
		new: *const Interface,
		version: u32,
		queue: usize,
	) -> Option<usize> {
		let kind = match wanted.to_bytes() {
			b"wl_compositor" => Kind::Compositor,
			b"ext_background_effect_manager_v1" => Kind::ExtManager,
			b"org_kde_kwin_blur_manager" => Kind::KdeManager,
			_ => {
				self.broke(format!("bound {wanted:?}, which nothing has a use for"));
				return None;
			}
		};
		if kind != Kind::Compositor {
			match definition(new, wanted) {
				Some(table) if matches_the_protocol(table, kind) => {}
				_ => self.broke(format!("bound {wanted:?} with a wrong interface table")),
			}
		}
		let manager = self.make(kind, version, queue);
		if kind == Kind::ExtManager {
			// capabilities, sent when bound.
			let capabilities = self.capabilities;
			self.event(queue, manager, 0, &[capabilities], None);
		}
		Some(manager)
	}

	/// A request on one of blur's objects.
	///
	/// # Safety
	///
	/// `arguments` are those of the request's signature.
	pub(super) unsafe fn blur_request(
		&mut self,
		(id, kind, version, queue): (usize, Kind, u32, usize),
		opcode: u32,
		new: *const Interface,
		arguments: &[Argument],
	) -> Option<usize> {
		// SAFETY: as the caller vouches.
		let object = |index: usize| unsafe { arguments[index].object } as usize;
		match (kind, opcode) {
			(Kind::Compositor, 1) => Some(self.make(Kind::Region, version, queue)),
			(Kind::Region, 0) => None,
			(Kind::Region, 1) => {
				// SAFETY: as the caller vouches: `add` takes four ints.
				let rectangle = [0, 1, 2, 3].map(|index| unsafe { arguments[index].int });
				self.regions.insert(id, rectangle);
				None
			}
			(Kind::ExtManager, 0) => None,
			(Kind::ExtManager, 1) | (Kind::KdeManager, 0) => {
				let made = if kind == Kind::ExtManager {
					Kind::ExtSurface
				} else {
					Kind::KdeBlur
				};
				if !definition(new, name_of(made)).is_some_and(|t| matches_the_protocol(t, made)) {
					self.broke(format!("made a {made:?} with a wrong interface table"));
				}
				self.surface_named(object(1));
				// ext allows one effect object a surface; KDE replaces it.
				if kind == Kind::ExtManager && self.effect.object.is_some() {
					self.broke("background_effect_exists".into());
				}
				let effect = self.make(made, version, queue);
				self.effect.object = Some(effect);
				Some(effect)
			}
			(Kind::KdeManager, 1) => {
				self.surface_named(object(0));
				self.effect.pending = Some(None);
				None
			}
			(Kind::ExtSurface, 1) | (Kind::KdeBlur, 1) => {
				let region = object(0);
				let rectangle = (region != 0).then(|| self.region(region as Proxy));
				if kind == Kind::ExtSurface {
					self.effect.pending = Some(rectangle.flatten());
				} else {
					self.kde_region = rectangle.flatten();
				}
				None
			}
			(Kind::ExtSurface, 0) => {
				self.effect.object = None;
				self.effect.pending = Some(None);
				None
			}
			(Kind::KdeBlur, 0) => {
				self.effect.pending = Some(self.kde_region);
				None
			}
			(Kind::KdeBlur, 2) => {
				self.effect.object = None;
				None
			}
			_ => {
				self.broke(format!("unknown {kind:?} request {opcode}"));
				None
			}
		}
	}

	/// The rectangle of the live region `proxy`.
	fn region(&mut self, proxy: Proxy) -> Option<[i32; 4]> {
		let id = proxy as usize;
		let live = self
			.objects
			.get(&id)
			.is_some_and(|o| o.live && o.kind == Kind::Region);
		if !live {
			self.broke(format!("set a dead or unknown region {id:#x}"));
		}
		self.regions.get(&id).copied()
	}

	fn surface_named(&mut self, id: usize) {
		if !self
			.objects
			.get(&id)
			.is_some_and(|o| o.live && o.kind == Kind::Surface)
		{
			self.broke(format!("not a live surface: {id:#x}"));
		}
	}

	/// `wl_surface.commit` applies the pending effect.
	pub(super) fn apply_effect(&mut self) {
		if let Some(region) = self.effect.pending.take() {
			self.effect.blurred = region;
		}
	}
}
