//! Shared libraries opened at run time on Windows: symbols, handles, errors.
use super::*;

/// A system library every Windows process here has loaded.
const KERNEL32: &CStr = c"kernel32.dll";

#[test]
fn kernel32_has_its_functions_and_not_made_up_ones() {
	let kernel = Library::open(KERNEL32).unwrap();
	assert!(kernel.symbol(c"LoadLibraryW").is_some());
	assert!(kernel.symbol(c"poopterm_no_such_function").is_none());
}

#[test]
fn a_symbol_is_found_at_the_same_address_each_time() {
	let kernel = Library::open(KERNEL32).unwrap();
	assert_eq!(
		kernel.symbol(c"LoadLibraryW"),
		kernel.symbol(c"LoadLibraryW")
	);
	assert_ne!(
		kernel.symbol(c"LoadLibraryW"),
		kernel.symbol(c"GetProcAddress")
	);
}

#[test]
fn closing_one_handle_leaves_another_to_the_same_library_open() {
	let first = Library::open(KERNEL32).unwrap();
	let second = Library::open(KERNEL32).unwrap();
	let address = first.symbol(c"LoadLibraryW");
	drop(first);
	assert_eq!(second.symbol(c"LoadLibraryW"), address);
}

#[test]
fn each_failure_reports_its_own_library_not_an_earlier_one() {
	let Err(first) = Library::open(c"libpoopterm-first-missing.dll") else {
		panic!("opened a library that does not exist");
	};
	let Err(second) = Library::open(c"libpoopterm-second-missing.dll") else {
		panic!("opened a library that does not exist");
	};
	assert!(first.contains("first-missing"), "{first}");
	assert!(second.contains("second-missing"), "{second}");
	assert!(!second.contains("first-missing"), "{second}");
}

#[test]
fn a_file_that_is_not_a_library_is_an_error_naming_it() {
	let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
	let name = std::ffi::CString::new(path).unwrap();
	let Err(message) = Library::open(&name) else {
		panic!("opened Cargo.toml as a library");
	};
	assert!(message.contains("Cargo.toml"), "{message}");
}

#[test]
fn the_vulkan_loader_is_named_in_its_error_when_missing() {
	// Where no Vulkan loader is installed this must fail naming it; where
	// one is, it opens and exports its entry point.
	match Library::open(c"vulkan-1.dll") {
		Ok(library) => assert!(library.symbol(c"vkGetInstanceProcAddr").is_some()),
		Err(message) => assert!(message.contains("vulkan-1.dll"), "{message}"),
	}
}
