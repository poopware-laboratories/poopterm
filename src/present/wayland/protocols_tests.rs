//! Tests of the `wl_interface` tables of the blur protocols, read back as
//! libwayland reads them, against the protocols' XML.
use super::{
	client::Interface,
	protocols::{Definition, Interfaces, Message, interfaces},
};
use std::ffi::{CStr, c_char};

/// A message's name and signature.
type Listed = (&'static str, &'static str);

fn text(pointer: *const c_char) -> &'static str {
	// SAFETY: every string in a table is a literal C string.
	unsafe { CStr::from_ptr(pointer) }.to_str().unwrap()
}

fn definition(interface: *const Interface) -> &'static Definition {
	// SAFETY: the tables are `Definition`s, leaked.
	unsafe { interface.cast::<Definition>().as_ref() }.expect("a table")
}

fn messages(count: i32, first: *const Message) -> Vec<&'static Message> {
	(0..count as usize)
		// SAFETY: a table has as many messages as it counts, leaked.
		.map(|index| unsafe { &*first.add(index) })
		.collect()
}

fn listed(count: i32, first: *const Message) -> Vec<Listed> {
	let message = |message: &Message| (text(message.name), text(message.signature));
	messages(count, first).into_iter().map(message).collect()
}

/// The table of `interface` is version 1 of `name` with these messages.
fn is(interface: *const Interface, name: &str, requests: &[Listed], events: &[Listed]) {
	let table = definition(interface);
	assert_eq!((text(table.name), table.version), (name, 1));
	assert_eq!(
		listed(table.method_count, table.methods),
		requests,
		"{name}"
	);
	assert_eq!(listed(table.event_count, table.events), events, "{name}");
}

#[test]
fn the_ext_manager_gets_effects_and_says_its_capabilities() {
	is(
		interfaces().ext_manager,
		"ext_background_effect_manager_v1",
		&[("destroy", ""), ("get_background_effect", "no")],
		&[("capabilities", "u")],
	);
}

#[test]
fn the_ext_effect_takes_a_region_that_may_be_null() {
	is(
		interfaces().ext_surface,
		"ext_background_effect_surface_v1",
		&[("destroy", ""), ("set_blur_region", "?o")],
		&[],
	);
}

#[test]
fn kdes_manager_creates_and_unsets_blur() {
	is(
		interfaces().kde_manager,
		"org_kde_kwin_blur_manager",
		&[("create", "no"), ("unset", "o")],
		&[],
	);
}

#[test]
fn kdes_blur_commits_sets_a_region_and_releases() {
	is(
		interfaces().kde_blur,
		"org_kde_kwin_blur",
		&[("commit", ""), ("set_region", "?o"), ("release", "")],
		&[],
	);
}

#[test]
fn every_message_has_a_null_type_for_each_of_its_arguments() {
	let Interfaces {
		ext_manager,
		ext_surface,
		kde_manager,
		kde_blur,
	} = interfaces();
	for interface in [ext_manager, ext_surface, kde_manager, kde_blur] {
		let table = definition(interface);
		let mut all = messages(table.method_count, table.methods);
		all.extend(messages(table.event_count, table.events));
		for message in all {
			// `?` marks the argument after it as nullable.
			let arguments = text(message.signature).replace('?', "").len();
			assert!(arguments <= 2, "{}", text(message.name));
			for index in 0..arguments {
				assert!(!message.types.is_null());
				// SAFETY: `types` has an entry for each argument.
				assert!(unsafe { *message.types.add(index) }.is_null());
			}
		}
	}
}

#[test]
fn the_tables_are_built_once_a_thread() {
	let (first, again) = (interfaces(), interfaces());
	assert_eq!(first.ext_manager, again.ext_manager);
	assert_eq!(first.kde_blur, again.kde_blur);
	let other = std::thread::spawn(|| interfaces().ext_manager as usize);
	assert_ne!(other.join().unwrap(), first.ext_manager as usize);
}

#[test]
fn each_interface_has_a_table_of_its_own() {
	let tables = interfaces();
	let all = [
		tables.ext_manager,
		tables.ext_surface,
		tables.kde_manager,
		tables.kde_blur,
	];
	for (index, table) in all.iter().enumerate() {
		assert!(!all[index + 1..].contains(table));
	}
}

#[test]
fn the_tables_are_laid_out_as_wayland_util_declares_them() {
	use std::mem::{offset_of, size_of};
	let pointer = size_of::<usize>();
	assert_eq!(size_of::<Message>(), 3 * pointer);
	assert_eq!(offset_of!(Message, name), 0);
	assert_eq!(offset_of!(Message, signature), pointer);
	assert_eq!(offset_of!(Message, types), 2 * pointer);
	// `const char *name; int version; int method_count;
	// const struct wl_message *methods; int event_count;
	// const struct wl_message *events;`
	assert_eq!(offset_of!(Definition, name), 0);
	assert_eq!(offset_of!(Definition, version), pointer);
	assert_eq!(offset_of!(Definition, method_count), pointer + 4);
	assert_eq!(offset_of!(Definition, methods), pointer + 8);
	assert_eq!(offset_of!(Definition, event_count), 2 * pointer + 8);
	assert_eq!(offset_of!(Definition, events), 3 * pointer + 8);
}
