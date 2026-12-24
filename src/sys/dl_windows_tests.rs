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

#[test]
fn a_name_without_its_extension_resolves_to_the_same_library() {
	let bare = Library::open(c"kernel32").unwrap();
	assert!(bare.symbol(c"LoadLibraryW").is_some());
}

#[test]
fn library_names_are_case_insensitive() {
	let upper = Library::open(c"KERNEL32.DLL").unwrap();
	assert!(upper.symbol(c"LoadLibraryW").is_some());
}

#[test]
fn a_symbol_is_only_found_in_the_library_that_exports_it() {
	let kernel = Library::open(KERNEL32).unwrap();
	let user = Library::open(c"user32.dll").unwrap();
	assert!(user.symbol(c"MessageBoxW").is_some());
	assert!(kernel.symbol(c"MessageBoxW").is_none());
	assert!(user.symbol(c"GetProcAddress").is_none());
	// An empty name is no symbol, not the module's base address.
	assert!(kernel.symbol(c"").is_none());
}

#[test]
fn opening_and_dropping_many_handles_leaves_the_library_usable() {
	for _ in 0..64 {
		let library = Library::open(KERNEL32).unwrap();
		assert!(library.symbol(c"GetProcAddress").is_some());
	}
	// A lost reference count would have unloaded it (or worse) by now.
	let library = Library::open(KERNEL32).unwrap();
	assert!(library.symbol(c"GetProcAddress").is_some());
}

#[test]
fn a_directory_is_an_error_naming_it() {
	let directory = env!("CARGO_MANIFEST_DIR");
	let name = std::ffi::CString::new(directory).unwrap();
	let Err(message) = Library::open(&name) else {
		panic!("opened a directory as a library");
	};
	assert!(message.contains(directory), "{message}");
}

#[test]
fn symbol_names_are_case_sensitive() {
	// The loader matches exports exactly, unlike the library names above.
	let kernel = Library::open(KERNEL32).unwrap();
	assert!(kernel.symbol(c"LoadLibraryW").is_some());
	assert!(kernel.symbol(c"loadlibraryw").is_none());
	assert!(kernel.symbol(c"LOADLIBRARYW").is_none());
}

#[test]
fn a_full_path_opens_the_library() {
	let system = std::env::var_os("SystemRoot").expect("Windows names its directory");
	let path = std::path::PathBuf::from(system)
		.join("System32")
		.join("kernel32.dll");
	let name = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
	let kernel = Library::open(&name).unwrap();
	assert!(kernel.symbol(c"GetProcAddress").is_some());
}

#[test]
fn an_empty_library_name_is_an_error() {
	let Err(message) = Library::open(c"") else {
		panic!("opened the empty name");
	};
	assert!(!message.is_empty(), "the error says why");
}

#[test]
fn the_system_search_opens_a_system_library() {
	let kernel = Library::open_system(KERNEL32).unwrap();
	assert!(kernel.symbol(c"GetProcAddress").is_some());
}

#[test]
fn the_system_search_reports_a_missing_library() {
	let Err(message) = Library::open_system(c"poopterm-no-such-system-library.dll") else {
		panic!("opened a library that does not exist");
	};
	assert!(
		message.contains("poopterm-no-such-system-library"),
		"{message}"
	);
}

#[test]
fn the_system_search_accepts_a_bare_name() {
	let kernel = Library::open_system(c"kernel32").unwrap();
	assert!(kernel.symbol(c"GetProcAddress").is_some());
}

#[test]
fn the_system_search_does_not_resolve_a_relative_path() {
	let name = std::ffi::CString::new(r".\poopterm-no-such-library.dll").unwrap();
	let Err(message) = Library::open_system(&name) else {
		panic!("opened a relative path");
	};
	assert!(message.contains("poopterm-no-such-library"), "{message}");
}

#[test]
fn the_system_search_rejects_a_directory() {
	let directory = env!("CARGO_MANIFEST_DIR");
	let name = std::ffi::CString::new(directory).unwrap();
	let Err(message) = Library::open_system(&name) else {
		panic!("opened a directory as a library");
	};
	assert!(message.contains(directory), "{message}");
}
