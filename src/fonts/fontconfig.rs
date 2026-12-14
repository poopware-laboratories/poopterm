//! Font directories named in fontconfig's configuration (`<dir>` and
//! `<include>` in `fonts.conf`, as fonts-conf(5) describes them), read
//! without fontconfig. Systems such as NixOS keep fonts only in
//! directories listed there, outside every XDG data directory.
use std::{
	collections::HashSet,
	ffi::OsString,
	fs,
	io::Read,
	path::{Path, PathBuf},
};

use crate::config::xdg_base;

/// Where fontconfig looks unless `FONTCONFIG_FILE` names another file.
pub(crate) const DEFAULT_FILE: &str = "/etc/fonts/fonts.conf";
/// Bounds on what is read; real configurations are a few dozen small files.
/// Each file is read once, so includes cannot loop.
pub(crate) const MAX_FILE_SIZE: u64 = 1 << 20;
pub(crate) const MAX_FILES: usize = 256;

/// The directories relative paths and prefixes resolve against.
pub(crate) struct Env<'a> {
	pub home: Option<&'a Path>,
	pub data_home: Option<&'a Path>,
	pub config_home: Option<&'a Path>,
}

/// An element of a configuration file that names a path.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Entry {
	Dir(PathBuf),
	Include(PathBuf),
}

/// The font directories the system's fontconfig configuration names,
/// with `var` reading the environment: `FONTCONFIG_FILE`, and the XDG data
/// and config homes that `prefix="xdg"` paths resolve against.
pub(crate) fn system_dirs(
	home: Option<&Path>,
	var: impl Fn(&str) -> Option<OsString>,
) -> Vec<PathBuf> {
	let data_home = xdg_base(var("XDG_DATA_HOME"), home, ".local/share");
	let config_home = xdg_base(var("XDG_CONFIG_HOME"), home, ".config");
	let env = Env {
		home,
		data_home: data_home.as_deref(),
		config_home: config_home.as_deref(),
	};
	font_dirs(&config_file(var("FONTCONFIG_FILE")), &env)
}

/// The configuration file: `FONTCONFIG_FILE` when it is an absolute path,
/// else [`DEFAULT_FILE`].
pub(crate) fn config_file(value: Option<OsString>) -> PathBuf {
	value
		.map(PathBuf::from)
		.filter(|path| path.is_absolute())
		.unwrap_or_else(|| PathBuf::from(DEFAULT_FILE))
}

/// The font directories `file` and the files it includes name, in order and
/// without repeats. Missing or unreadable files name none.
pub(crate) fn font_dirs(file: &Path, env: &Env) -> Vec<PathBuf> {
	let (mut dirs, mut visited) = (Vec::new(), HashSet::new());
	visit(file, env, &mut dirs, &mut visited);
	dirs
}

/// Reads a configuration file, or each numbered `.conf` file of a
/// directory, following includes depth first.
fn visit(path: &Path, env: &Env, dirs: &mut Vec<PathBuf>, visited: &mut HashSet<PathBuf>) {
	if visited.len() >= MAX_FILES || !visited.insert(path.into()) {
		return;
	}
	if path.is_dir() {
		visited.remove(path);
		for file in conf_files(path) {
			visit(&file, env, dirs, visited);
		}
		return;
	}
	let mut bytes = Vec::new();
	let Ok(_) =
		fs::File::open(path).and_then(|file| file.take(MAX_FILE_SIZE).read_to_end(&mut bytes))
	else {
		return;
	};
	let base = path.parent().unwrap_or(path); // A file always has one.
	for entry in entries(&String::from_utf8_lossy(&bytes), base, env) {
		match entry {
			Entry::Include(path) => visit(&path, env, dirs, visited),
			Entry::Dir(dir) if !dirs.contains(&dir) => dirs.push(dir),
			Entry::Dir(_) => {}
		}
	}
}

/// The files of an included directory fontconfig reads: names starting
/// with an ASCII digit and ending in `.conf`, in byte order.
fn conf_files(dir: &Path) -> Vec<PathBuf> {
	let is_conf =
		|name: &str| name.starts_with(|c: char| c.is_ascii_digit()) && name.ends_with(".conf");
	let mut files: Vec<PathBuf> = fs::read_dir(dir)
		.into_iter()
		.flatten()
		.flatten()
		.map(|entry| entry.path())
		.filter(|path| {
			path
				.file_name()
				.and_then(|name| name.to_str())
				.is_some_and(is_conf)
		})
		.collect();
	files.sort_unstable();
	files
}

/// The `<dir>` and `<include>` elements of one file, resolved: `~` to the
/// home directory, `prefix="xdg"` to the data home (directories) or config
/// home (includes), `prefix="relative"` and relative includes to `base`,
/// the file's directory. Directories relative to the working directory are
/// skipped. Parsing stops at the first malformed construct.
pub(crate) fn entries(xml: &str, base: &Path, env: &Env) -> Vec<Entry> {
	let mut found = Vec::new();
	let mut rest = xml;
	while let Some(start) = rest.find('<') {
		rest = &rest[start..];
		// Declarations, processing instructions and end tags skip as start
		// tags of other elements do.
		let after = if rest.starts_with("<!--") {
			rest.find("-->").map(|at| at + 3)
		} else {
			element(rest, base, env).map(|(entry, len)| {
				found.extend(entry);
				len
			})
		};
		let Some(after) = after else {
			break;
		};
		rest = &rest[after..];
	}
	found
}

/// The element opening `xml` (which starts at `<`) and how many bytes to
/// skip past it: the whole element for `dir` and `include`, else only its
/// start tag. `None` when it is malformed.
fn element(xml: &str, base: &Path, env: &Env) -> Option<(Option<Entry>, usize)> {
	let tag_end = tag_end(xml)?;
	let tag = &xml[1..tag_end];
	let (name, attributes) =
		tag.split_at(tag.find([' ', '\t', '\n', '\r', '/']).unwrap_or(tag.len()));
	if !matches!(name, "dir" | "include") || tag.ends_with('/') {
		return Some((None, tag_end + 1));
	}
	let body = &xml[tag_end + 1..];
	let (text_len, close) = (body.find('<')?, format!("</{name}>"));
	if !body[text_len..].starts_with(&close) {
		return None;
	}
	let text = body[..text_len].trim();
	let text = text
		.replace("&lt;", "<")
		.replace("&gt;", ">")
		.replace("&quot;", "\"")
		.replace("&apos;", "'")
		.replace("&amp;", "&");
	let dir = name == "dir";
	let path = resolve(dir, &text, attribute(attributes, "prefix"), base, env);
	let entry = path.map(if dir { Entry::Dir } else { Entry::Include });
	Some((entry, tag_end + 1 + text_len + close.len()))
}

/// The index of the `>` closing the tag that starts `xml`, skipping quoted
/// attribute values.
fn tag_end(xml: &str) -> Option<usize> {
	let mut quote = None;
	for (at, c) in xml.char_indices().skip(1) {
		match (quote, c) {
			(None, '"' | '\'') => quote = Some(c),
			(Some(open), _) if c == open => quote = None,
			(None, '>') => return Some(at),
			_ => {}
		}
	}
	None
}

/// The value of attribute `key` in a start tag's attribute text.
fn attribute<'a>(mut attributes: &'a str, key: &str) -> Option<&'a str> {
	loop {
		let (name, value) = attributes.split_once('=')?;
		let value = value.trim_start();
		let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
		let (value, rest) = value[1..].split_once(quote)?;
		if name.trim() == key {
			return Some(value);
		}
		attributes = rest;
	}
}

/// The path a `<dir>` (or `<include>`) names, as [`entries`] describes.
fn resolve(dir: bool, text: &str, prefix: Option<&str>, base: &Path, env: &Env) -> Option<PathBuf> {
	match prefix {
		_ if text.is_empty() => None,
		Some("xdg") => Some(if dir { env.data_home } else { env.config_home }?.join(text)),
		Some("relative") => Some(base.join(text)),
		_ if text == "~" => env.home.map(Path::to_path_buf),
		_ if text.starts_with("~/") => Some(env.home?.join(&text[2..])),
		_ if text.starts_with('/') => Some(text.into()),
		_ => (!dir).then(|| base.join(text)),
	}
}
