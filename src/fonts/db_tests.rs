//! Tests for the font database: scanning, cache reuse and invalidation,
//! the cache file format, and face matching.
use super::db::*;
use super::sfnt::FaceInfo;
#[cfg(unix)]
use std::time::SystemTime;
use std::{
	fs,
	path::{Path, PathBuf},
	time::Duration,
};

const BUNDLED: &[u8] = include_bytes!("../../assets/font.ttf");

/// An empty directory for one test.
fn scratch(name: &str) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("poopterm-fontdb-{}-{name}", std::process::id()));
	let _ = fs::remove_dir_all(&dir);
	fs::create_dir_all(&dir).unwrap();
	dir
}

/// Sets a directory's mtime, as adding a file a few seconds later would.
/// File timestamps come from a coarse clock, so tests cannot rely on time
/// passing between two writes. Windows cannot open a directory to set its
/// time, so there the clock has to pass instead.
#[cfg(unix)]
fn touch(dir: &Path, seconds: u64) {
	let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds);
	fs::File::open(dir).unwrap().set_modified(time).unwrap();
}

#[cfg(windows)]
fn touch(_dir: &Path, _seconds: u64) {
	// NTFS timestamps move with every write, and their resolution is far
	// finer than this.
	std::thread::sleep(Duration::from_millis(20));
}

#[test]
fn scans_font_files_in_nested_directories() {
	let root = scratch("nested");
	fs::create_dir_all(root.join("a/b")).unwrap();
	fs::write(root.join("a/b/Mono.TTF"), BUNDLED).unwrap();
	fs::write(root.join("a/readme.txt"), "not a font").unwrap();
	fs::write(root.join("broken.otf"), "not a font either").unwrap();
	let (cache, parsed) = refresh(&[root.clone(), root.join("missing")], None);
	assert_eq!(parsed, 2, "both font-named files are read");
	let faces: Vec<_> = cache.faces().collect();
	assert_eq!(faces.len(), 1);
	assert_eq!(faces[0].0, (root.join("a/b/Mono.TTF").as_path(), 0));
	assert_eq!(faces[0].1.family, "DejaVu Sans Mono for Powerline");
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn unchanged_directories_reuse_the_cache_without_reading_fonts() {
	let root = scratch("warm");
	fs::write(root.join("one.ttf"), BUNDLED).unwrap();
	touch(&root, 1);
	let (cache, _) = refresh(std::slice::from_ref(&root), None);
	let (again, parsed) = refresh(std::slice::from_ref(&root), Some(cache.clone()));
	assert_eq!(parsed, 0);
	assert_eq!(again, cache);
	assert!(is_fresh(&cache, std::slice::from_ref(&root)));
	// Other roots make the cache stale even if every directory matches.
	assert!(!is_fresh(&cache, &[root.clone(), root.join("new")]));
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_directories_read_only_new_or_changed_files() {
	let root = scratch("changed");
	fs::create_dir_all(root.join("sub")).unwrap();
	fs::write(root.join("sub/one.ttf"), BUNDLED).unwrap();
	touch(&root.join("sub"), 1);
	let (cache, _) = refresh(std::slice::from_ref(&root), None);

	fs::write(root.join("sub/two.ttf"), BUNDLED).unwrap();
	touch(&root.join("sub"), 2);
	assert!(!is_fresh(&cache, std::slice::from_ref(&root)));
	let (cache, parsed) = refresh(std::slice::from_ref(&root), Some(cache));
	assert_eq!(parsed, 1, "only the new file is read");
	assert_eq!(cache.faces().count(), 2);

	fs::remove_file(root.join("sub/one.ttf")).unwrap();
	touch(&root.join("sub"), 3);
	let (cache, parsed) = refresh(std::slice::from_ref(&root), Some(cache));
	assert_eq!(parsed, 0);
	let paths: Vec<_> = cache
		.faces()
		.map(|((path, _), _)| path.to_owned())
		.collect();
	assert_eq!(paths, [root.join("sub/two.ttf")]);
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_cache_file_round_trips_and_rejects_garbage() {
	let root = scratch("roundtrip");
	fs::write(root.join("one.ttf"), BUNDLED).unwrap();
	let (mut cache, _) = refresh(std::slice::from_ref(&root), None);
	// Names come from untrusted fonts: separators must not break the format.
	cache.files[0].faces[0].family = "Evil\tName\nWith\\Escapes".into();
	let text = encode(&cache);
	assert_eq!(decode(&text), Some(cache));
	assert_eq!(decode(""), None);
	assert_eq!(decode("poopterm-fonts 0\n"), None);
	assert_eq!(
		decode(&text.replace("poopterm-fonts", "something-else")),
		None
	);
	// Truncated or corrupted caches are rejected or partially read, never a panic.
	for len in 0..text.len() {
		if text.is_char_boundary(len) {
			let _ = decode(&text[..len]);
		}
	}
	fs::remove_dir_all(root).unwrap();
}

fn face(family: &str, weight: u16, italic: bool, monospace: bool) -> FaceInfo {
	FaceInfo {
		index: 0,
		family: family.into(),
		style: String::new(),
		full_name: String::new(),
		postscript: String::new(),
		weight,
		italic,
		monospace,
		drawable: true,
		color: false,
		coverage: [(0x20, 0x7e)].into(),
	}
}

fn synthetic(faces: &[FaceInfo]) -> Cache {
	Cache {
		roots: Vec::new(),
		dirs: Vec::new(),
		files: faces
			.iter()
			.enumerate()
			.map(|(i, face)| FontFile {
				path: format!("/fonts/{i}.ttf").into(),
				stamp: Stamp::default(),
				faces: vec![face.clone()],
			})
			.collect(),
	}
}

#[test]
fn a_face_is_named_by_its_file_and_index() {
	let mut face = face("Named", 400, false, true);
	face.full_name = "Named Regular".into();
	let cache = synthetic(&[face]);
	let path = Path::new("/fonts/0.ttf");
	assert_eq!(cache.name(path, 0), Some("Named Regular"));
	assert_eq!(cache.name(path, 1), None);
	assert_eq!(cache.name(Path::new("/fonts/1.ttf"), 0), None);
	// An empty name is not one.
	let mut unnamed = self::face("Unnamed", 400, false, true);
	unnamed.full_name = String::new();
	let cache = synthetic(&[unnamed]);
	assert_eq!(cache.name(Path::new("/fonts/0.ttf"), 0), None);
}

#[test]
fn matching_prefers_the_slant_then_the_nearest_weight() {
	let cache = synthetic(&[
		face("Iosevka", 400, false, true),
		face("Iosevka", 700, false, true),
		face("Iosevka", 400, true, true),
		face("Other", 400, false, true),
	]);
	let path = |found: Option<(&Path, u32)>| found.map(|(path, _)| path.to_owned());
	assert_eq!(
		path(cache.find("iosevka", 400, false)),
		Some("/fonts/0.ttf".into())
	);
	assert_eq!(
		path(cache.find("Iosevka", 800, false)),
		Some("/fonts/1.ttf".into())
	);
	assert_eq!(
		path(cache.find("Iosevka", 700, true)),
		Some("/fonts/2.ttf".into())
	);
	assert_eq!(path(cache.find("Missing", 400, false)), None);
}

#[test]
fn monospace_families_are_listed_once_in_order() {
	let cache = synthetic(&[
		face("Zeta Mono", 400, false, true),
		face("alpha mono", 700, false, true),
		face("Zeta Mono", 700, false, true),
		face("Sans", 400, false, false),
	]);
	assert_eq!(cache.monospace_families(), ["alpha mono", "Zeta Mono"]);
	assert_eq!(cache.faces().count(), 4);
}

#[test]
fn the_cache_keeps_each_faces_coverage_and_outline_flag() {
	let root = scratch("coverage");
	fs::write(root.join("one.ttf"), BUNDLED).unwrap();
	let (mut cache, _) = refresh(std::slice::from_ref(&root), None);
	let face = &cache.files[0].faces[0];
	assert!(face.drawable && face.coverage.len() > 1, "{face:?}");
	let text = encode(&cache);
	assert_eq!(decode(&text), Some(cache.clone()));
	cache.files[0].faces[0].drawable = false;
	cache.files[0].faces[0].coverage = [(0x1f300, 0x1faff)].into();
	let text = encode(&cache);
	assert!(text.contains("\t0\t1f300-1faff\t"), "{text}");
	assert_eq!(decode(&text), Some(cache));
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn caches_written_before_exact_coverage_are_rebuilt() {
	// A version 2 face line has no drawable or color flags, or coverage.
	let old = "poopterm-fonts 2\nF\t1\t2\t/f.ttf\nf\t0\t400\t0\t1\tMono\tRegular\tMono\tMono\nend\n";
	assert_eq!(decode(old), None);
	let current = old.replace("fonts 2", "fonts 7");
	assert_eq!(
		decode(&current),
		None,
		"the old face line is not read either"
	);
	let fixed = current.replace("\t1\tMono\t", "\t1\t1\t0\t20-7e,23f5\tMono\t");
	let cache = decode(&fixed).unwrap();
	assert_eq!(
		*cache.files[0].faces[0].coverage,
		[(0x20, 0x7e), (0x23f5, 0x23f5)]
	);
	assert_eq!(decode(&fixed.replace("20-7e", "7e-20")), None, "bad ranges");
	// Version 4 recorded pages: "0-2" meant U+0000 to U+02FF. Read as code
	// points it would claim three characters, so the cache is rebuilt.
	let pages = fixed
		.replace("fonts 7", "fonts 4")
		.replace("20-7e,23f5", "0-2");
	assert_eq!(decode(&pages), None);
	assert!(
		decode(&pages.replace("fonts 4", "fonts 7")).is_some(),
		"only the header differs"
	);
}

#[test]
fn the_cache_keeps_the_color_flag_apart_from_drawable() {
	let mut cache = synthetic(&[
		face("Emoji", 400, false, false),
		face("Mono", 400, false, true),
	]);
	cache.files[0].faces[0].color = true;
	let text = encode(&cache);
	assert!(text.contains("\t1\t1\t20-7e\tEmoji\t"), "{text}");
	assert!(text.contains("\t1\t0\t=0\tMono\t"), "the same set");
	assert_eq!(decode(&text), Some(cache));
	// Caches from before the color flag are rebuilt, and so are those
	// that recorded sbix faces as neither drawable nor color.
	assert_eq!(decode(&text.replace("fonts 7", "fonts 3")), None);
	assert_eq!(decode(&text.replace("fonts 7", "fonts 5")), None);
	// Version 6 recorded COLR emoji fonts as not color.
	assert_eq!(decode(&text.replace("fonts 7", "fonts 6")), None);
}

#[test]
fn an_empty_cache_is_just_the_header_and_end() {
	let cache = Cache::default();
	let text = encode(&cache);
	assert_eq!(text, "poopterm-fonts 7\nend\n");
	assert_eq!(decode(&text), Some(cache));
}

#[test]
fn malformed_cache_records_are_refused() {
	let good = "poopterm-fonts 7\nF\t1\t2\t/f.ttf\nf\t0\t400\t0\t1\t1\t0\t20-7e\tMono\tRegular\tMono\tMono\nend\n";
	assert!(decode(good).is_some());
	let bad = [
		// An unknown record.
		"poopterm-fonts 7\nX\t1\nend\n",
		// No end marker.
		"poopterm-fonts 7\nF\t1\t2\t/f.ttf\n",
		// A face before its file.
		"poopterm-fonts 7\nf\t0\t400\t0\t1\t1\t0\t20-7e\tMono\tRegular\tMono\tMono\nend\n",
		// A broken escape.
		"poopterm-fonts 7\nR\tbad\\qescape\nend\n",
		// Numbers that are not numbers.
		"poopterm-fonts 7\nD\tnow\t/dir\nend\n",
		"poopterm-fonts 7\nF\t1\t2\t/f.ttf\nf\tx\t400\t0\t1\t1\t0\t20-7e\tMono\tRegular\tMono\tMono\nend\n",
		"poopterm-fonts 7\nF\t1\tx\t/f.ttf\nend\n",
		// Coverage that is not a range list, or refers to nothing yet.
		"poopterm-fonts 7\nF\t1\t2\t/f.ttf\nf\t0\t400\t0\t1\t1\t0\tzz\tMono\tRegular\tMono\tMono\nend\n",
		"poopterm-fonts 7\nF\t1\t2\t/f.ttf\nf\t0\t400\t0\t1\t1\t0\t=0\tMono\tRegular\tMono\tMono\nend\n",
		// One field short.
		"poopterm-fonts 7\nF\t1\t2\t/f.ttf\nf\t0\t400\t0\t1\t1\t0\t20-7e\tMono\tRegular\tMono\nend\n",
	];
	for text in bad {
		assert_eq!(decode(text), None, "{text:?}");
	}
}

#[test]
fn only_font_files_are_scanned_in_a_stable_order() {
	let root = scratch("extensions");
	// A directory named like a font is descended into, not read.
	fs::create_dir(root.join("folder.ttf")).unwrap();
	for name in [
		"b.OTF",
		"d.oTc",
		"a.ttf",
		"c.ttc",
		"e.woff",
		"f.ttf.bak",
		"g",
		"h.woff2",
	] {
		fs::write(root.join(name), BUNDLED).unwrap();
	}
	let (cache, parsed) = refresh(std::slice::from_ref(&root), None);
	assert_eq!(parsed, 4, "the four font extensions, whatever their case");
	let names: Vec<_> = cache
		.files
		.iter()
		.map(|file| file.path.file_name().unwrap().to_str().unwrap())
		.collect();
	assert_eq!(names, ["a.ttf", "b.OTF", "c.ttc", "d.oTc"]);
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_root_that_does_not_exist_yet_is_noticed_when_created() {
	let parent = scratch("appears");
	let root = parent.join("fonts");
	let (cache, parsed) = refresh(std::slice::from_ref(&root), None);
	assert_eq!(parsed, 0);
	assert_eq!(cache.roots, std::slice::from_ref(&root));
	assert_eq!(cache.dirs, [(root.clone(), Stamp::default())]);
	assert!(cache.files.is_empty());
	assert!(is_fresh(&cache, std::slice::from_ref(&root)));
	fs::create_dir_all(&root).unwrap();
	assert!(
		!is_fresh(&cache, std::slice::from_ref(&root)),
		"now it exists"
	);
	let (cache, _) = refresh(std::slice::from_ref(&root), Some(cache));
	assert_ne!(cache.dirs[0].1, Stamp::default());
	fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_saved_cache_is_reused_without_reading_fonts() {
	let root = scratch("saved");
	fs::write(root.join("one.ttf"), BUNDLED).unwrap();
	let dir = scratch("saved-cache");
	let path = dir.join("nested/fonts.db");
	let first = load(std::slice::from_ref(&root), &path);
	assert_eq!(first.faces().count(), 1);
	assert!(path.is_file(), "the cache directory is created");
	assert_eq!(
		decode(&fs::read_to_string(&path).unwrap()),
		Some(first.clone())
	);
	// Rewriting the font's bytes leaves its directory alone, so the next
	// load must come from the cache: a rescan would find no face in zeros.
	fs::write(root.join("one.ttf"), vec![0; BUNDLED.len()]).unwrap();
	assert_eq!(load(std::slice::from_ref(&root), &path), first);
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_corrupt_cache_file_is_ignored_and_replaced() {
	let root = scratch("corrupt");
	fs::write(root.join("one.ttf"), BUNDLED).unwrap();
	let dir = scratch("corrupt-cache");
	let path = dir.join("fonts.db");
	fs::write(&path, "poopterm-fonts 7\nF\tnot-a-number\n").unwrap();
	let cache = load(std::slice::from_ref(&root), &path);
	assert_eq!(cache.faces().count(), 1);
	assert_eq!(decode(&fs::read_to_string(&path).unwrap()), Some(cache));
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_new_font_makes_the_saved_cache_stale() {
	let root = scratch("stale");
	fs::write(root.join("one.ttf"), BUNDLED).unwrap();
	let dir = scratch("stale-cache");
	let path = dir.join("fonts.db");
	assert_eq!(load(std::slice::from_ref(&root), &path).faces().count(), 1);
	fs::write(root.join("two.ttf"), BUNDLED).unwrap();
	touch(&root, 1);
	// NTFS may update a directory's stamp a little after the entry lands.
	let mut faces = load(std::slice::from_ref(&root), &path).faces().count();
	for _ in 0..100 {
		if faces == 2 {
			break;
		}
		std::thread::sleep(Duration::from_millis(20));
		faces = load(std::slice::from_ref(&root), &path).faces().count();
	}
	assert_eq!(faces, 2);
	fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_weight_tie_goes_heavier_for_bold_and_lighter_for_regular() {
	let nearest = |faces: &[FaceInfo], weight| {
		let cache = synthetic(faces);
		cache
			.find("Tie", weight, false)
			.map(|(path, _)| path.to_owned())
	};
	let light = [face("Tie", 300, false, true), face("Tie", 500, false, true)];
	// 400 is as far from each: the lighter for a regular request...
	assert_eq!(nearest(&light, 400), Some("/fonts/0.ttf".into()));
	// ...and an exact match still wins.
	assert_eq!(nearest(&light, 500), Some("/fonts/1.ttf".into()));
	let heavy = [face("Tie", 500, false, true), face("Tie", 700, false, true)];
	// 600 is as far from each: the heavier for a bold request.
	assert_eq!(nearest(&heavy, 600), Some("/fonts/1.ttf".into()));
}

#[test]
fn weights_lists_only_drawable_upright_cuts_lightest_first() {
	let mut undrawable = face("Mono", 500, false, true);
	undrawable.drawable = false;
	let cache = synthetic(&[
		face("Mono", 700, false, true),
		face("Mono", 400, false, true),
		face("Mono", 700, false, true),
		face("Mono", 300, true, true),
		undrawable,
		face("Other", 900, false, true),
	]);
	assert_eq!(cache.weights("Mono"), [400, 700]);
	assert_eq!(cache.weights("mono"), [400, 700]);
	assert_eq!(cache.weights("Missing"), Vec::<u16>::new());
}

#[test]
fn weights_keeps_a_collection_face_once() {
	let mut first = face("Mono", 400, false, true);
	let mut second = face("Mono", 400, false, true);
	first.index = 0;
	second.index = 2;
	let cache = Cache {
		roots: Vec::new(),
		dirs: Vec::new(),
		files: vec![FontFile {
			path: "/fonts/collection.ttc".into(),
			stamp: Stamp::default(),
			faces: vec![first, second],
		}],
	};
	assert_eq!(cache.weights("Mono"), [400]);
}

#[test]
fn styled_matching_returns_only_the_requested_cut() {
	let cache = synthetic(&[
		face("Mono", 400, false, true),
		face("Mono", 500, false, true),
		face("Mono", 700, false, true),
		face("Mono", 400, true, true),
		face("Mono", 700, true, true),
	]);
	let path = |found: Option<(&Path, u32)>| found.map(|(path, _)| path.to_owned());
	assert_eq!(
		path(cache.find_styled("Mono", 700, false)),
		Some("/fonts/2.ttf".into())
	);
	assert_eq!(
		path(cache.find_styled("Mono", 800, false)),
		Some("/fonts/2.ttf".into())
	);
	assert_eq!(
		path(cache.find_styled("Mono", 400, true)),
		Some("/fonts/3.ttf".into())
	);
	assert_eq!(
		path(cache.find_styled("Mono", 700, true)),
		Some("/fonts/4.ttf".into())
	);
	let regular_and_italic = synthetic(&[
		face("Mono", 400, false, true),
		face("Mono", 400, true, true),
	]);
	assert_eq!(
		path(regular_and_italic.find_styled("Mono", 700, false)),
		None
	);
	assert_eq!(
		path(regular_and_italic.find_styled("Mono", 700, true)),
		None
	);
	assert_eq!(
		path(regular_and_italic.find_styled("Mono", 400, true)),
		Some("/fonts/1.ttf".into())
	);
}

#[test]
fn styled_matching_walks_bold_weights_from_600_to_900() {
	let cache = synthetic(&[
		face("Mono", 400, false, true),
		face("Mono", 600, false, true),
		face("Mono", 700, false, true),
		face("Mono", 900, false, true),
	]);
	let path = |weight| {
		cache
			.find_styled("Mono", weight, false)
			.map(|(path, _)| path.to_owned())
	};
	assert_eq!(path(700), Some("/fonts/2.ttf".into()));
	assert_eq!(path(600), Some("/fonts/1.ttf".into()));
	assert_eq!(path(800), Some("/fonts/3.ttf".into()));
	assert_eq!(path(1000), Some("/fonts/3.ttf".into()));
}

#[test]
fn styled_matching_never_takes_a_light_face_for_bold() {
	let cache = synthetic(&[
		face("Mono", 300, false, true),
		face("Mono", 500, false, true),
		face("Mono", 400, true, true),
	]);
	assert_eq!(cache.find_styled("Mono", 700, false), None);
	assert_eq!(cache.find_styled("Mono", 700, true), None);
	assert!(cache.find_styled("Mono", 400, true).is_some());
}

#[test]
fn styled_matching_keeps_the_slant_it_was_asked_for() {
	let cache = synthetic(&[
		face("Mono", 400, false, true),
		face("Mono", 400, true, true),
		face("Mono", 700, true, true),
	]);
	let path = |weight, italic| {
		cache
			.find_styled("Mono", weight, italic)
			.map(|(path, _)| path.to_owned())
	};
	assert_eq!(path(400, false), Some("/fonts/0.ttf".into()));
	assert_eq!(path(400, true), Some("/fonts/1.ttf".into()));
	assert_eq!(path(700, true), Some("/fonts/2.ttf".into()));
	assert_eq!(path(700, false), None);
}

#[test]
fn styled_matching_ignores_a_familys_case_but_not_its_name() {
	let cache = synthetic(&[face("Iosevka", 700, false, true)]);
	assert!(cache.find_styled("iosevka", 700, false).is_some());
	assert!(cache.find_styled("IOSEVKA", 700, false).is_some());
	assert_eq!(cache.find_styled("Iosevka Nerd", 700, false), None);
	assert_eq!(cache.find_styled("Other", 700, false), None);
}

#[test]
fn styled_matching_returns_the_collection_index_of_the_cut() {
	let mut first = face("Mono", 700, false, true);
	let mut second = face("Mono", 400, true, true);
	first.index = 3;
	second.index = 7;
	let cache = Cache {
		roots: Vec::new(),
		dirs: Vec::new(),
		files: vec![FontFile {
			path: "/fonts/collection.ttc".into(),
			stamp: Stamp::default(),
			faces: vec![first, second],
		}],
	};
	assert_eq!(
		cache.find_styled("Mono", 700, false),
		Some((Path::new("/fonts/collection.ttc"), 3))
	);
	assert_eq!(
		cache.find_styled("Mono", 400, true),
		Some((Path::new("/fonts/collection.ttc"), 7))
	);
}

#[test]
fn styled_matching_finds_the_closest_bold_italic_cut() {
	let cache = synthetic(&[
		face("Mono", 400, false, true),
		face("Mono", 700, false, true),
		face("Mono", 400, true, true),
		face("Mono", 800, true, true),
	]);
	assert_eq!(
		cache
			.find_styled("Mono", 700, true)
			.map(|(path, _)| path.to_owned()),
		Some("/fonts/3.ttf".into())
	);
	#[test]
	fn weights_are_sorted_across_files_and_collections() {
		let mut three = face("Mono", 300, false, true);
		let mut nine = face("Mono", 900, false, true);
		three.index = 1;
		nine.index = 0;
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![FontFile {
				path: "/fonts/family.ttc".into(),
				stamp: Stamp::default(),
				faces: vec![nine, three],
			}],
		};
		assert_eq!(cache.weights("Mono"), [300, 900]);
	}

	#[test]
	fn weights_never_take_an_italic_or_a_duplicate() {
		let cache = synthetic(&[
			face("Mono", 700, true, true),
			face("Mono", 700, true, true),
			face("Mono", 400, false, true),
		]);
		assert_eq!(cache.weights("Mono"), [400]);
		assert_eq!(cache.weights("Other"), Vec::<u16>::new());
	}

	#[test]
	fn weights_are_case_insensitive_and_do_not_prefix_match() {
		let cache = synthetic(&[
			face("Mono", 400, false, true),
			face("Mono Nerd", 700, false, true),
		]);
		assert_eq!(cache.weights("mOnO"), [400]);
		assert_eq!(cache.weights("Mono Nerd"), [700]);
		assert_eq!(cache.weights("Mon"), Vec::<u16>::new());
	}
}
