//! Windows mappings: a real read-only section view of the file, with the
//! same surface as the Unix one.
use super::Mapped;
use std::io;

fn scratch(name: &str, bytes: &[u8]) -> std::path::PathBuf {
	let path = std::env::temp_dir().join(format!("poopterm-mapped-{}-{name}", std::process::id()));
	std::fs::write(&path, bytes).unwrap();
	path
}

#[test]
fn a_mapped_file_reads_back_its_bytes() {
	let path = scratch("font.bin", b"a mapped font file");
	let mapped = Mapped::open(&path).unwrap();
	assert_eq!(&*mapped, b"a mapped font file");
	drop(mapped);
	std::fs::remove_file(path).unwrap();
}

#[test]
fn empty_missing_and_directory_paths_are_refused() {
	let empty = scratch("empty.bin", b"");
	assert_eq!(
		Mapped::open(&empty).err().expect("empty refused").kind(),
		io::ErrorKind::InvalidInput
	);
	let missing = std::env::temp_dir().join("poopterm-mapped-no-such-file.bin");
	assert!(Mapped::open(&missing).is_err());
	assert_eq!(
		Mapped::open(&std::env::temp_dir())
			.err()
			.expect("directory refused")
			.kind(),
		io::ErrorKind::InvalidInput
	);
	std::fs::remove_file(empty).unwrap();
}

#[test]
fn the_view_is_shared_and_keeps_the_file_alive() {
	let path = scratch("shared.bin", b"shared bytes");
	let mapped = Mapped::open(&path).unwrap();
	// A second view of the same file, and the file gone from the directory:
	// the section keeps the bytes alive for both.
	let second = Mapped::open(&path).unwrap();
	std::fs::remove_file(&path).unwrap();
	assert_eq!(&*mapped, b"shared bytes");
	assert_eq!(&*second, b"shared bytes");
	let thread = std::thread::spawn(move || second.len());
	assert_eq!(thread.join().unwrap(), 12);
}

#[test]
fn a_path_outside_ascii_maps_the_same_file() {
	let path = scratch("fonte-é-日本語.bin", b"unicode path");
	let mapped = Mapped::open(&path).unwrap();
	assert_eq!(&*mapped, b"unicode path");
	drop(mapped);
	std::fs::remove_file(path).unwrap();
}

#[test]
fn many_threads_read_the_same_view() {
	let path = scratch("threads.bin", b"0123456789");
	let mapped = std::sync::Arc::new(Mapped::open(&path).unwrap());
	let readers: Vec<_> = (0..4)
		.map(|_| {
			let mapped = std::sync::Arc::clone(&mapped);
			std::thread::spawn(move || mapped.iter().map(|&byte| byte as u32).sum::<u32>())
		})
		.collect();
	for reader in readers {
		assert_eq!(
			reader.join().unwrap(),
			(b'0'..=b'9').map(u32::from).sum::<u32>()
		);
	}
	drop(mapped);
	std::fs::remove_file(path).unwrap();
}

#[test]
fn a_file_bigger_than_a_megabyte_maps_whole() {
	let bytes: Vec<u8> = (0..(1 << 20)).map(|i| (i % 251) as u8).collect();
	let path = scratch("big.bin", &bytes);
	let mapped = Mapped::open(&path).unwrap();
	assert_eq!(mapped.len(), bytes.len());
	assert_eq!(&*mapped, &bytes[..]);
	drop(mapped);
	std::fs::remove_file(path).unwrap();
}

#[test]
fn a_mapping_outlives_its_deleted_directory() {
	let dir = std::env::temp_dir().join(format!("poopterm-mapped-dir-{}", std::process::id()));
	std::fs::create_dir_all(&dir).unwrap();
	let path = dir.join("font.bin");
	std::fs::write(&path, b"kept alive").unwrap();
	let mapped = Mapped::open(&path).unwrap();
	// The view holds the file's section, not its path: both can go.
	std::fs::remove_file(&path).unwrap();
	std::fs::remove_dir(&dir).unwrap();
	assert_eq!(&*mapped, b"kept alive");
}

#[test]
fn a_rename_over_a_mapped_file_keeps_the_old_view() {
	// Package managers replace a font by renaming a new file over it: the
	// mapping keeps reading the old bytes, and the path names the new ones.
	let path = scratch("replaced.bin", b"old font bytes");
	let mapped = Mapped::open(&path).unwrap();
	let replacement = scratch("replacement.bin", b"new font bytes");
	std::fs::rename(&replacement, &path).unwrap();
	assert_eq!(&*mapped, b"old font bytes");
	assert_eq!(std::fs::read(&path).unwrap(), b"new font bytes");
	drop(mapped);
	std::fs::remove_file(path).unwrap();
}

#[test]
fn a_write_through_the_file_is_seen_by_the_view() {
	let path = scratch("shared-write.bin", b"locked bytes");
	let mapped = Mapped::open(&path).unwrap();
	// The mapping keeps no open handle on the file, so the file can still
	// be written; the view shares the page cache and sees the new bytes.
	let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
	std::io::Write::write_all(&mut file, b"changed now!").unwrap();
	drop(file);
	assert_eq!(&*mapped, b"changed now!");
	std::fs::remove_file(path).unwrap();
}

#[test]
fn two_mappings_of_different_files_keep_their_own_bytes() {
	let short = scratch("short.bin", b"short font");
	let long = scratch("long.bin", b"a much longer font file");
	let first = Mapped::open(&short).unwrap();
	let second = Mapped::open(&long).unwrap();
	// Each view has its own file's length, not the other's.
	assert_eq!(
		(first.len(), second.len()),
		(b"short font".len(), b"a much longer font file".len())
	);
	assert_eq!(&*first, b"short font");
	assert_eq!(&*second, b"a much longer font file");
	std::fs::remove_file(short).unwrap();
	std::fs::remove_file(long).unwrap();
}

#[test]
fn a_mapping_keeps_its_length_when_the_file_grows_after_it() {
	let original = b"mapped bytes";
	let path = scratch("grows.bin", original);
	let mapped = Mapped::open(&path).unwrap();
	// Another handle appends: the file on disk is now longer...
	let mut file = std::fs::OpenOptions::new()
		.append(true)
		.open(&path)
		.unwrap();
	std::io::Write::write_all(&mut file, b" written later").unwrap();
	drop(file);
	assert_eq!(
		std::fs::metadata(&path).unwrap().len(),
		(original.len() + b" written later".len()) as u64
	);
	// ...but the section was made at the old size: the view still ends
	// there, with its bytes unchanged.
	assert_eq!(mapped.len(), original.len());
	assert_eq!(&*mapped, original);
	std::fs::remove_file(path).unwrap();
}

#[test]
fn a_mapping_keeps_reading_after_its_directory_is_renamed() {
	let dir = std::env::temp_dir().join(format!("poopterm-mapped-renamed-{}", std::process::id()));
	let moved = std::env::temp_dir().join(format!("poopterm-mapped-moved-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	let _ = std::fs::remove_dir_all(&moved);
	std::fs::create_dir_all(&dir).unwrap();
	let path = dir.join("font.bin");
	std::fs::write(&path, b"kept through a rename").unwrap();
	let mapped = Mapped::open(&path).unwrap();
	// The view names the file itself, not its path: the directory can move.
	std::fs::rename(&dir, &moved).unwrap();
	assert_eq!(&*mapped, b"kept through a rename");
	assert_eq!(
		std::fs::read(moved.join("font.bin")).unwrap(),
		b"kept through a rename"
	);
	std::fs::remove_dir_all(&moved).unwrap();
}
