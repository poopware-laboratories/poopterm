//! Terminal font loading with bundled and system symbol-font fallbacks.
mod cbdt;
#[cfg(test)]
pub(crate) mod cbdt_tests;
mod cff;
mod cmap;
mod color;
mod colr;
#[cfg(test)]
mod colr_tests;
pub(crate) mod coverage;
#[cfg(test)]
mod coverage_tests;
mod data;
#[cfg(test)]
mod data_tests;
pub(crate) mod db;
#[cfg(test)]
mod db_tests;
mod face;
pub(crate) mod fallback;
#[cfg(test)]
pub(crate) mod fallback_tests;
pub(crate) mod features;
mod font;
#[cfg(test)]
mod font_bench;
#[cfg(test)]
mod font_tests;
mod fontconfig;
#[cfg(all(test, unix))]
mod fontconfig_tests;
mod glyf;
mod gsub;
#[cfg(test)]
pub(crate) use gsub::tests as gsub_tests;
mod gsub_context;
mod otl;
#[cfg_attr(
	not(test),
	expect(dead_code, reason = "the GPU outline store reads glyphs next (#21)")
)]
pub(crate) mod quads;
#[cfg(test)]
mod quads_tests;
mod raster;
pub(crate) use raster::{SMALL_TEXT_LIMIT, darken_edges};
mod read;
mod sbix;
#[cfg(test)]
mod sbix_tests;
mod sfnt;
#[cfg(test)]
mod sfnt_tests;
mod symbols;
#[cfg(test)]
mod symbols_tests;

use std::{
	env,
	ffi::OsString,
	path::{Path, PathBuf},
};

pub(crate) use font::{Font, Metrics};

#[cfg(not(windows))]
use crate::config::xdg_base;

#[cfg(test)]
pub(crate) use gsub::tests::font::{
	calt_per_character as ligature_test_calt, font_with as ligature_test_font,
	one_and_two as ligature_test_table,
};

use crate::{
	config::{cache_dir, read_config_value},
	session_store::default_cwd,
};

/// The font that ships inside the binary.
pub(crate) const BUNDLED: &[u8] = include_bytes!("../../assets/font.ttf");

/// A font-related config value, through the same flat parser as the rest.
pub(crate) fn read_font_config_value(key: &str) -> Option<String> {
	read_config_value(key)
}

/// The style a cell asks for: SGR bold and italic, which may come from a
/// real face or be synthesized when the family has no such cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct FontStyle {
	pub bold: bool,
	pub italic: bool,
}

impl FontStyle {
	pub(crate) const REGULAR: Self = Self {
		bold: false,
		italic: false,
	};
	#[cfg(test)]
	pub(crate) const BOLD: Self = Self {
		bold: true,
		italic: false,
	};
	#[cfg(test)]
	pub(crate) const ITALIC: Self = Self {
		bold: false,
		italic: true,
	};
	#[cfg(test)]
	pub(crate) const BOLD_ITALIC: Self = Self {
		bold: true,
		italic: true,
	};

	/// A stable key for caches and the GPU atlas.
	pub(crate) fn bits(self) -> u32 {
		u32::from(self.bold) | u32::from(self.italic) << 1
	}
}

/// The primary family's real cuts, when it has them. A missing cut is
/// synthesized from the regular face instead.
#[derive(Default)]
pub(crate) struct Styles {
	pub bold: Option<Font>,
	pub italic: Option<Font>,
	pub bold_italic: Option<Font>,
}

/// The weight used when the config names none, and when a family has no
/// real cut to choose from.
pub(crate) const DEFAULT_WEIGHT: u16 = 400;

pub(crate) fn load_fonts() -> (Font, Vec<Font>, Styles) {
	let source = font_source(
		env::var("POOPTERM_FONT").ok(),
		read_config_value("font_path"),
		read_config_value("font_family"),
	);
	load_fonts_source(source, configured_weight())
}

/// The fonts for `family`, ignoring `font_path` and `POOPTERM_FONT`: for the
/// Settings preview of a family that is not saved yet. An empty family is
/// the bundled font.
#[cfg(test)]
pub(crate) fn load_fonts_for(family: &str) -> (Font, Vec<Font>, Styles) {
	load_fonts_for_weight(family, DEFAULT_WEIGHT)
}

/// [`load_fonts_for`] with a regular weight: the Settings preview shows the
/// weight being chosen before it is saved.
pub(crate) fn load_fonts_for_weight(family: &str, weight: u16) -> (Font, Vec<Font>, Styles) {
	let family = family.trim();
	load_fonts_source(
		(!family.is_empty()).then(|| FontSource::Family(family.to_owned())),
		weight,
	)
}

/// The regular weight from `font_weight`, or the default when it is absent
/// or not a number in CSS's 1–1000 range.
pub(crate) fn configured_weight() -> u16 {
	parse_weight(read_config_value("font_weight").as_deref())
}

pub(crate) fn parse_weight(value: Option<&str>) -> u16 {
	value
		.and_then(|value| value.trim().parse::<u16>().ok())
		.map_or(DEFAULT_WEIGHT, |weight| weight.clamp(1, 1000))
}

/// The real upright weights `family` has, lightest first, for the Settings
/// page. The bundled font, and a family that is not installed, offer the
/// default weight.
pub(crate) fn weights_for(family: &str) -> Vec<u16> {
	let family = family.trim();
	if family.is_empty() {
		return vec![DEFAULT_WEIGHT];
	}
	let mut weights = system_fonts().weights(family);
	if weights.is_empty() {
		weights.push(DEFAULT_WEIGHT);
	}
	weights
}

fn load_fonts_source(source: Option<FontSource>, weight: u16) -> (Font, Vec<Font>, Styles) {
	let db = system_fonts();
	let primary_name = source.as_ref().map(source_name);
	let family = source.as_ref().and_then(|source| match source {
		FontSource::Family(family) => Some(family.clone()),
		FontSource::File(path) => db.family(path, 0).map(str::to_owned),
	});
	let bundled = || Font::from_bytes(BUNDLED, 0).expect("bundled font is valid");
	let mut styles = Styles::default();
	let (font, mut fallback_fonts) = match source.and_then(|source| locate(source, &db, weight)) {
		Some((path, index)) => match load_font(&path, index) {
			Ok(font) => {
				if let Some(family) = family.as_deref() {
					styles = load_styles_at(family, &db, &path, index, weight);
				}
				// The bundled face is the last resort, and named as such.
				let name = primary_name.unwrap_or_else(|| "Bundled".into());
				(font.named(name), vec![bundled().named("Bundled")])
			}
			Err(error) => {
				crate::warnings::warning!(
					"couldn't load font {}: {error}; using bundled font",
					path.display()
				);
				(bundled().named("Bundled"), Vec::new())
			}
		},
		None => (bundled().named("Bundled"), Vec::new()),
	};

	for (path, index) in symbols::symbol_fonts(&db, 8) {
		let name = db
			.name(&path, index)
			.map(str::to_owned)
			.unwrap_or_else(|| file_name(&path));
		if let Ok(font) = load_font(&path, index) {
			fallback_fonts.push(font.named(name));
		}
	}
	(font, fallback_fonts, styles)
}

/// The primary family's real bold and italic faces, when the database has
/// them: a missing or unreadable cut stays `None`, for the renderer to
/// synthesize.
#[cfg(test)]
fn load_styles(family: &str, db: &db::Cache, path: &Path, index: u32) -> Styles {
	load_styles_at(family, db, path, index, DEFAULT_WEIGHT)
}

/// [`load_styles`] for a chosen regular weight: the bold cut is the next
/// heavier one, so choosing a heavier regular does not make bold the same
/// face.
fn load_styles_at(family: &str, db: &db::Cache, path: &Path, index: u32, weight: u16) -> Styles {
	let bold = if weight < 600 {
		700
	} else {
		weight.saturating_add(100).min(1000)
	};
	let load = |weight, italic| {
		let (style_path, style_index) = db.find_styled(family, weight, italic)?;
		if style_path == path && style_index == index {
			return None;
		}
		let name = db.name(style_path, style_index).map(str::to_owned);
		let font = load_font(style_path, style_index).ok()?;
		Some(match name {
			Some(name) => font.named(name),
			None => font,
		})
	};
	Styles {
		bold: load(bold, false),
		italic: load(weight, true),
		bold_italic: load(bold, true),
	}
}

/// The name shown for a configured font: its family, or its file's name.
fn source_name(source: &FontSource) -> String {
	match source {
		FontSource::Family(family) => family.clone(),
		FontSource::File(path) => file_name(path),
	}
}

/// A path's file stem, or the whole path when it has none.
fn file_name(path: &Path) -> String {
	path
		.file_stem()
		.and_then(|name| name.to_str())
		.map(str::to_owned)
		.unwrap_or_else(|| path.display().to_string())
}

/// Where the terminal font comes from, by precedence: `POOPTERM_FONT`,
/// `font_path`, then `font_family` looked up in the font database.
#[derive(Debug, PartialEq, Eq)]
enum FontSource {
	File(PathBuf),
	Family(String),
}

fn font_source(
	env_font: Option<String>,
	font_path: Option<String>,
	font_family: Option<String>,
) -> Option<FontSource> {
	let set = |value: Option<String>| {
		value
			.map(|text| text.trim().to_owned())
			.filter(|text| !text.is_empty())
	};
	set(env_font)
		.or_else(|| set(font_path))
		.map(|path| {
			FontSource::File(
				path
					.strip_prefix("~/")
					.map_or_else(|| PathBuf::from(&path), |tail| default_cwd().join(tail)),
			)
		})
		.or_else(|| set(font_family).map(FontSource::Family))
}

/// The file and collection index of a font source; a family missing from
/// the database is reported and falls back to the bundled font.
fn locate(source: FontSource, db: &db::Cache, weight: u16) -> Option<(PathBuf, u32)> {
	match source {
		FontSource::File(path) => Some((path, 0)),
		FontSource::Family(family) => {
			let found = db
				.find(&family, weight, false)
				.map(|(path, index)| (path.to_owned(), index));
			if found.is_none() {
				crate::warnings::warning!("no installed font family {family:?}; using bundled font");
			}
			found
		}
	}
}

fn load_font(path: &Path, collection_index: u32) -> Result<Font, String> {
	let bytes = data::read_file(path).map_err(|error| error.to_string())?;
	Font::from_bytes(bytes, collection_index).map_err(|error| error.to_string())
}

/// The file and collection index of the font window chrome is drawn in.
fn ui_font_file(
	db: &db::Cache,
	configured: Option<&str>,
	families: &[&str],
) -> Option<(PathBuf, u32)> {
	let installed = |family: &str| db.find(family, 400, false).is_some();
	let family = crate::ui::ui_font::choose_family(configured, families, installed)?;
	db.find(family, 400, false)
		.map(|(path, index)| (path.to_owned(), index))
}

/// The proportional font window chrome is drawn in: `ui_font_family` when
/// installed, else the platform's usual UI family, else `None`.
pub(crate) fn load_ui_font() -> Option<Font> {
	let families = crate::ui::ui_font::platform_families(cfg!(target_os = "macos"));
	let configured = read_config_value("ui_font_family");
	let (path, index) = ui_font_file(&system_fonts(), configured.as_deref(), families)?;
	load_font(&path, index).ok()
}

/// The installed fonts, from the cache in the platform cache directory.
pub(crate) fn system_fonts() -> db::Cache {
	let home = crate::config::home_dir();
	let fontconfig = fontconfig::system_dirs(home.as_deref(), |name| env::var_os(name));
	let roots = font_roots(
		home.map(Into::into),
		env::var_os("XDG_DATA_HOME"),
		env::var_os("XDG_DATA_DIRS"),
		fontconfig,
	);
	match cache_dir() {
		Some(dir) => db::load(&roots, &dir.join("fonts.db")),
		None => db::refresh(&roots, None).0,
	}
}

#[cfg(windows)]
/// Windows font directories: the system Fonts folder and the per-user one,
/// each only when its base directory is known and not empty (an empty
/// variable would otherwise become a relative root).
fn windows_font_roots(windir: Option<OsString>, local_app_data: Option<OsString>) -> Vec<PathBuf> {
	let absolute = |dir: Option<OsString>| {
		dir
			.filter(|dir| !dir.is_empty())
			.map(PathBuf::from)
			.filter(|dir| dir.is_absolute())
	};
	let mut roots = Vec::new();
	if let Some(windir) = absolute(windir) {
		roots.push(windir.join("Fonts"));
	}
	if let Some(local) = absolute(local_app_data) {
		roots.push(local.join("Microsoft\\Windows\\Fonts"));
	}
	roots
}

/// Font directories: `fonts` in each XDG data directory, then those
/// fontconfig's configuration names, then the macOS and legacy (`~/.fonts`)
/// locations; on Windows, `%WINDIR%\Fonts` and the per-user Fonts folder.
/// A directory inside another one is dropped, since scanning
/// that one covers it.
fn font_roots(
	home: Option<OsString>,
	data_home: Option<OsString>,
	data_dirs: Option<OsString>,
	fontconfig: Vec<PathBuf>,
) -> Vec<PathBuf> {
	#[cfg(windows)]
	{
		let _ = (home, data_home, data_dirs, fontconfig);
		windows_font_roots(env::var_os("WINDIR"), env::var_os("LOCALAPPDATA"))
	}
	#[cfg(not(windows))]
	{
		let home = home.map(PathBuf::from);
		let data_dirs = data_dirs.filter(|dirs| !dirs.is_empty());
		let mut roots: Vec<PathBuf> = env::split_paths(
			data_dirs
				.as_deref()
				.unwrap_or("/usr/local/share:/usr/share".as_ref()),
		)
		.chain(xdg_base(data_home, home.as_deref(), ".local/share"))
		.filter(|dir| dir.is_absolute())
		.map(|dir| dir.join("fonts"))
		.chain(fontconfig)
		.collect();
		roots.extend(["/Library/Fonts", "/System/Library/Fonts"].map(PathBuf::from));
		if let Some(home) = home {
			roots.extend([home.join(".fonts"), home.join("Library/Fonts")]);
		}
		let mut seen = std::collections::HashSet::new();
		roots.retain(|dir| seen.insert(dir.clone()));
		let all = roots.clone();
		roots.retain(|dir| {
			!all
				.iter()
				.any(|other| other != dir && dir.starts_with(other))
		});
		roots
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn font_file_settings_win_over_the_family() {
		let some = |text: &str| Some(text.to_owned());
		let source = |env, path, family| font_source(env, path, family);
		assert_eq!(
			source(some("/env.ttf"), some("/path.ttf"), some("Iosevka")),
			Some(FontSource::File("/env.ttf".into()))
		);
		assert_eq!(
			source(None, some("/path.ttf"), some("Iosevka")),
			Some(FontSource::File("/path.ttf".into()))
		);
		assert_eq!(
			source(None, None, some("  Iosevka  ")),
			Some(FontSource::Family("Iosevka".into()))
		);
		assert_eq!(source(None, some(""), some(" ")), None);
		assert_eq!(source(None, None, None), None);
	}

	#[test]
	fn a_home_relative_font_path_starts_at_home() {
		assert_eq!(
			font_source(Some(" ~/fonts/Mono.ttf ".into()), None, None),
			Some(FontSource::File(default_cwd().join("fonts/Mono.ttf")))
		);
		// font_path expands the same way when the environment names nothing.
		assert_eq!(
			font_source(None, Some("~/Mono.ttf".into()), Some("Iosevka".into())),
			Some(FontSource::File(default_cwd().join("Mono.ttf")))
		);
		// Only a leading "~/" is home; "~" and "~user" are ordinary names.
		for literal in ["~", "~other/x.ttf", "fonts/~x.ttf"] {
			assert_eq!(
				font_source(Some(literal.into()), None, None),
				Some(FontSource::File(literal.into())),
				"{literal}"
			);
		}
	}

	#[test]
	fn a_font_file_is_located_without_the_database() {
		// Whether it exists is only known when it is loaded.
		let path = PathBuf::from("/nowhere/Mono.ttf");
		assert_eq!(
			locate(FontSource::File(path.clone()), &db::Cache::default(), 400),
			Some((path, 0))
		);
	}

	/// Installed faces of `families`, one file each, at 400 unless named
	/// with a weight after a colon, italic when it ends in `i`.
	fn installed(families: &[&str]) -> db::Cache {
		let files = families.iter().map(|name| {
			let (family, style) = name.split_once(':').unwrap_or((name, "400"));
			let weight = style.trim_end_matches('i');
			db::FontFile {
				path: format!("/{name}.ttf").into(),
				stamp: db::Stamp { mtime: 0, size: 1 },
				faces: vec![sfnt::FaceInfo {
					index: 0,
					family: family.into(),
					style: String::new(),
					full_name: String::new(),
					postscript: String::new(),
					weight: weight.parse().unwrap(),
					italic: style.ends_with('i'),
					monospace: false,
					drawable: true,
					color: false,
					coverage: Default::default(),
				}],
			}
		});
		db::Cache {
			files: files.collect(),
			..db::Cache::default()
		}
	}

	#[test]
	fn a_family_is_located_at_the_chosen_weight() {
		let db = installed(&["Mono:400", "Mono:700", "Mono:800"]);
		let locate =
			|weight| locate(FontSource::Family("Mono".into()), &db, weight).map(|(path, _)| path);
		assert_eq!(locate(400), Some("/Mono:400.ttf".into()));
		assert_eq!(locate(700), Some("/Mono:700.ttf".into()));
		assert_eq!(locate(750), Some("/Mono:800.ttf".into()), "ties go heavier");
	}

	#[test]
	fn the_ui_font_is_the_regular_face_of_the_chosen_family() {
		let db = installed(&["Noto Sans:700", "Noto Sans", "DejaVu Sans"]);
		let families = ["Inter", "Noto Sans", "DejaVu Sans"];
		assert_eq!(
			ui_font_file(&db, None, &families),
			Some(("/Noto Sans.ttf".into(), 0))
		);
		assert_eq!(
			ui_font_file(&db, Some("dejavu sans"), &families),
			Some(("/DejaVu Sans.ttf".into(), 0))
		);
		assert_eq!(ui_font_file(&db, Some("Inter"), &["Inter"]), None);
	}

	#[test]
	fn a_blank_configured_ui_family_falls_back_to_the_platform_list() {
		let db = installed(&["DejaVu Sans"]);
		assert_eq!(
			ui_font_file(&db, Some("   "), &["Inter", "DejaVu Sans"]),
			Some(("/DejaVu Sans.ttf".into(), 0))
		);
	}

	#[test]
	fn a_family_without_a_regular_face_still_draws_in_its_closest() {
		let db = installed(&["Inter:700", "Inter:300", "Inter:400i"]);
		assert_eq!(
			ui_font_file(&db, None, &["Inter", "DejaVu Sans"]),
			Some(("/Inter:300.ttf".into(), 0))
		);
		let db = installed(&["Inter:400i", "Inter:500"]);
		assert_eq!(
			ui_font_file(&db, None, &["Inter"]),
			Some(("/Inter:500.ttf".into(), 0))
		);
	}

	#[cfg(windows)]
	#[test]
	fn windows_font_directories_are_the_system_and_user_fonts() {
		assert_eq!(
			windows_font_roots(
				Some(r"C:\Windows".into()),
				Some(r"C:\Users\me\AppData\Local".into())
			),
			[
				PathBuf::from(r"C:\Windows\Fonts"),
				PathBuf::from(r"C:\Users\me\AppData\Local\Microsoft\Windows\Fonts"),
			]
		);
		assert_eq!(
			windows_font_roots(Some(r"D:\Win".into()), None),
			[PathBuf::from(r"D:\Win\Fonts")]
		);
		assert!(windows_font_roots(None, None).is_empty());
	}

	#[cfg(windows)]
	#[test]
	fn windows_font_directories_ignore_empty_environment_values() {
		// An empty variable reads as Some(""), which is no directory:
		// joining to it would make a relative "Fonts" root.
		assert!(windows_font_roots(Some("".into()), Some("".into())).is_empty());
		assert_eq!(
			windows_font_roots(Some(r"C:\Windows".into()), Some("".into())),
			[PathBuf::from(r"C:\Windows\Fonts")]
		);
	}

	#[cfg(windows)]
	#[test]
	fn windows_font_directories_join_without_doubling_a_trailing_separator() {
		assert_eq!(
			windows_font_roots(Some(r"C:\Windows\".into()), Some(r"C:\Local\".into())),
			[
				PathBuf::from(r"C:\Windows\Fonts"),
				PathBuf::from(r"C:\Local\Microsoft\Windows\Fonts"),
			]
		);
	}

	#[cfg(windows)]
	#[test]
	fn the_user_font_directory_stands_alone_without_the_system_one() {
		assert_eq!(
			windows_font_roots(None, Some(r"C:\Users\me\AppData\Local".into())),
			[PathBuf::from(
				r"C:\Users\me\AppData\Local\Microsoft\Windows\Fonts"
			)]
		);
	}

	#[cfg(windows)]
	#[test]
	fn relative_font_directories_are_dropped() {
		// Scanning a relative directory would read fonts from wherever the
		// process happened to start, so only absolute roots count.
		assert!(windows_font_roots(Some("win".into()), Some("local".into())).is_empty());
		assert_eq!(
			windows_font_roots(Some(r"C:\Windows".into()), Some("local".into())),
			[PathBuf::from(r"C:\Windows\Fonts")]
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_relative_system_font_root_is_dropped() {
		assert!(windows_font_roots(Some("relative".into()), None).is_empty());
		assert!(windows_font_roots(None, Some("relative".into())).is_empty());
		assert_eq!(
			windows_font_roots(Some("relative".into()), Some(r"C:\Local".into())),
			[PathBuf::from(r"C:\Local\Microsoft\Windows\Fonts")]
		);
	}

	#[cfg(windows)]
	#[test]
	fn each_windows_font_root_is_optional_on_its_own() {
		assert_eq!(
			windows_font_roots(Some(r"C:\Windows".into()), None),
			[PathBuf::from(r"C:\Windows\Fonts")]
		);
		assert_eq!(
			windows_font_roots(None, Some(r"C:\Local".into())),
			[PathBuf::from(r"C:\Local\Microsoft\Windows\Fonts")]
		);
	}

	#[cfg(windows)]
	#[test]
	fn absolute_font_roots_keep_their_drive_and_order() {
		assert_eq!(
			windows_font_roots(Some(r"D:\Windows".into()), Some(r"E:\Local".into())),
			[
				PathBuf::from(r"D:\Windows\Fonts"),
				PathBuf::from(r"E:\Local\Microsoft\Windows\Fonts"),
			]
		);
	}

	#[cfg(windows)]
	#[test]
	fn windows_font_directories_ignore_the_xdg_roots() {
		let given = font_roots(
			Some(r"C:\Users\me".into()),
			Some(r"C:\data".into()),
			Some(r"C:\data2".into()),
			vec![PathBuf::from(r"C:\fontconfig")],
		);
		assert_eq!(given, font_roots(None, None, None, Vec::new()));
	}

	#[cfg(windows)]
	#[test]
	fn the_real_system_fonts_are_found() {
		let roots = font_roots(None, None, None, Vec::new());
		assert!(
			roots.iter().any(|dir| dir.is_dir()),
			"none of {roots:?} exists"
		);
	}

	#[cfg(windows)]
	#[test]
	fn the_real_font_roots_are_the_environment_font_directories() {
		assert_eq!(
			font_roots(None, None, None, Vec::new()),
			windows_font_roots(std::env::var_os("WINDIR"), std::env::var_os("LOCALAPPDATA"))
		);
	}

	#[cfg(unix)]
	#[test]
	fn font_directories_follow_xdg_data_variables() {
		let roots = font_roots(
			Some("/h".into()),
			Some("/data".into()),
			Some("/a:relative::/usr/share".into()),
			Vec::new(),
		);
		for dir in ["/a/fonts", "/usr/share/fonts", "/data/fonts", "/h/.fonts"] {
			assert!(roots.contains(&PathBuf::from(dir)), "{dir} in {roots:?}");
		}
		assert!(!roots.iter().any(|dir| dir.is_relative()), "{roots:?}");
		assert_eq!(
			roots.len(),
			roots
				.iter()
				.collect::<std::collections::BTreeSet<_>>()
				.len()
		);
		let defaults = font_roots(Some("/h".into()), None, None, Vec::new());
		for dir in [
			"/usr/share/fonts",
			"/usr/local/share/fonts",
			"/h/.local/share/fonts",
		] {
			assert!(
				defaults.contains(&PathBuf::from(dir)),
				"{dir} in {defaults:?}"
			);
		}
	}

	#[cfg(unix)]
	#[test]
	fn fontconfig_directories_follow_the_xdg_ones_without_repeats() {
		let fontconfig = [
			"/nix/store/abc-inter",
			"/usr/share/fonts",
			"/h/.fonts",
			"/nix/store/def-noto",
		]
		.map(PathBuf::from)
		.to_vec();
		let roots = font_roots(
			Some("/h".into()),
			None,
			Some("/usr/share".into()),
			fontconfig,
		);
		let at = |dir: &str| roots.iter().position(|root| root == Path::new(dir));
		assert_eq!(at("/usr/share/fonts"), Some(0), "{roots:?}");
		assert_eq!(at("/h/.local/share/fonts"), Some(1), "{roots:?}");
		assert_eq!(at("/nix/store/abc-inter"), Some(2), "{roots:?}");
		assert_eq!(at("/h/.fonts"), Some(3), "{roots:?}");
		assert_eq!(at("/nix/store/def-noto"), Some(4), "{roots:?}");
		let count = |dir: &str| roots.iter().filter(|root| *root == Path::new(dir)).count();
		assert_eq!((count("/usr/share/fonts"), count("/h/.fonts")), (1, 1));
	}

	#[cfg(unix)]
	#[test]
	fn directories_inside_another_root_are_not_scanned_twice() {
		let fontconfig = [
			"/usr/share/fonts/truetype",
			"/usr/share/fonts-extra",
			"/h/.fonts/nerd",
		]
		.map(PathBuf::from)
		.to_vec();
		let roots = font_roots(
			Some("/h".into()),
			None,
			Some("/usr/share".into()),
			fontconfig,
		);
		let has = |dir: &str| roots.contains(&PathBuf::from(dir));
		assert!(!has("/usr/share/fonts/truetype"), "{roots:?}");
		assert!(!has("/h/.fonts/nerd"), "{roots:?}");
		// A trailing slash names the same directory.
		let slashed = vec![PathBuf::from("/usr/share/fonts/"), "/opt/fonts/".into()];
		let slashed = font_roots(None, None, Some("/usr/share".into()), slashed);
		assert_eq!(
			slashed[..2],
			[PathBuf::from("/usr/share/fonts"), "/opt/fonts".into()]
		);
		// A shared name prefix is not nesting.
		assert!(has("/usr/share/fonts-extra"), "{roots:?}");
		assert!(has("/usr/share/fonts") && has("/h/.fonts"), "{roots:?}");
	}
}

#[cfg(test)]
mod naming_tests {
	use super::*;

	#[test]
	fn a_configured_file_is_named_by_its_stem_and_a_family_by_its_name() {
		let file = FontSource::File(PathBuf::from("/fonts/JetBrainsMono-Regular.ttf"));
		assert_eq!(source_name(&file), "JetBrainsMono-Regular");
		assert_eq!(
			source_name(&FontSource::Family("Iosevka".into())),
			"Iosevka"
		);
	}

	#[test]
	fn a_path_without_a_file_stem_is_its_own_name() {
		assert_eq!(file_name(Path::new("/")), "/");
		assert_eq!(file_name(Path::new(".")), ".");
		assert_eq!(file_name(Path::new("/fonts/.hidden")), ".hidden");
		assert_eq!(file_name(Path::new("font.ttf")), "font");
		assert_eq!(file_name(Path::new("no-extension")), "no-extension");
	}

	#[cfg(windows)]
	#[test]
	fn windows_font_paths_are_named_by_their_file_stem() {
		assert_eq!(
			file_name(Path::new(r"C:\Windows\Fonts\consola.ttf")),
			"consola"
		);
		assert_eq!(
			source_name(&FontSource::File(
				r"C:\Users\me\fonts\JetBrainsMono-Regular.ttf".into()
			)),
			"JetBrainsMono-Regular"
		);
	}
}

#[cfg(test)]
mod style_tests {
	use super::*;
	use crate::fonts::{
		db::{Cache, FontFile, Stamp},
		sfnt::FaceInfo,
	};
	use std::{fs, path::PathBuf};

	fn scratch(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("poopterm-styles-{}-{name}", std::process::id()));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn face(index: u32, name: &str, weight: u16, italic: bool) -> FaceInfo {
		FaceInfo {
			index,
			family: "Mono".into(),
			style: String::new(),
			full_name: name.into(),
			postscript: String::new(),
			weight,
			italic,
			monospace: true,
			drawable: true,
			color: false,
			coverage: [(0x20, 0x7e)].into(),
		}
	}

	fn file(path: &Path, faces: Vec<FaceInfo>) -> FontFile {
		fs::write(path, BUNDLED).unwrap();
		FontFile {
			path: path.into(),
			stamp: Stamp::default(),
			faces,
		}
	}

	#[test]
	fn style_bits_are_stable_and_unique() {
		let styles = [
			FontStyle::REGULAR,
			FontStyle::BOLD,
			FontStyle::ITALIC,
			FontStyle::BOLD_ITALIC,
		];
		let mut bits: Vec<u32> = styles.iter().map(|style| style.bits()).collect();
		bits.sort_unstable();
		bits.dedup();
		assert_eq!(bits, [0, 1, 2, 3]);
		assert_eq!(FontStyle::BOLD.bits(), 1);
		assert_eq!(FontStyle::ITALIC.bits(), 2);
		assert_eq!(FontStyle::BOLD_ITALIC.bits(), 3);
		assert_eq!(FontStyle::default(), FontStyle::REGULAR);
	}

	#[test]
	fn style_faces_are_loaded_by_their_database_name() {
		let dir = scratch("named");
		let regular = dir.join("regular.ttf");
		let bold = dir.join("bold.ttf");
		let italic = dir.join("italic.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 400, false)]),
				file(&bold, vec![face(0, "Mono Bold", 700, false)]),
				file(&italic, vec![face(0, "Mono Italic", 400, true)]),
			],
		};
		let styles = load_styles("Mono", &cache, &regular, 0);
		assert_eq!(styles.bold.unwrap().name(), Some("Mono Bold"));
		assert_eq!(styles.italic.unwrap().name(), Some("Mono Italic"));
		assert!(styles.bold_italic.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn a_family_without_cuts_loads_no_style_faces() {
		let dir = scratch("regular");
		let regular = dir.join("regular.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![file(&regular, vec![face(0, "Mono Regular", 400, false)])],
		};
		let styles = load_styles("Mono", &cache, &regular, 0);
		assert!(styles.bold.is_none() && styles.italic.is_none() && styles.bold_italic.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn a_bold_italic_cut_is_loaded_when_the_family_has_one() {
		let dir = scratch("bold-italic");
		let regular = dir.join("regular.ttf");
		let bold_italic = dir.join("bold-italic.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 400, false)]),
				file(&bold_italic, vec![face(0, "Mono Bold Italic", 700, true)]),
			],
		};
		let styles = load_styles("Mono", &cache, &regular, 0);
		assert_eq!(styles.bold_italic.unwrap().name(), Some("Mono Bold Italic"));
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn a_family_with_only_bold_or_only_italic_stays_partial() {
		let dir = scratch("partial");
		let regular = dir.join("regular.ttf");
		let bold = dir.join("bold.ttf");
		let italic = dir.join("italic.ttf");
		let bold_cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 400, false)]),
				file(&bold, vec![face(0, "Mono Bold", 700, false)]),
			],
		};
		let styles = load_styles("Mono", &bold_cache, &regular, 0);
		assert!(styles.bold.is_some() && styles.italic.is_none() && styles.bold_italic.is_none());
		let italic_cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 400, false)]),
				file(&italic, vec![face(0, "Mono Italic", 400, true)]),
			],
		};
		let styles = load_styles("Mono", &italic_cache, &regular, 0);
		assert!(styles.bold.is_none() && styles.italic.is_some() && styles.bold_italic.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn a_heavier_regular_makes_bold_the_next_cut_up() {
		let dir = scratch("weights");
		let regular = dir.join("regular.ttf");
		let mid = dir.join("mid.ttf");
		let heavy = dir.join("heavy.ttf");
		let italic = dir.join("italic.ttf");
		let bold_italic = dir.join("bold-italic.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 400, false)]),
				file(&mid, vec![face(0, "Mono Medium", 700, false)]),
				file(&heavy, vec![face(0, "Mono Heavy", 800, false)]),
				file(&italic, vec![face(0, "Mono Italic", 700, true)]),
				file(&bold_italic, vec![face(0, "Mono Heavy Italic", 800, true)]),
			],
		};
		let styles = load_styles_at("Mono", &cache, &mid, 0, 700);
		assert_eq!(styles.bold.unwrap().name(), Some("Mono Heavy"));
		assert_eq!(styles.italic.unwrap().name(), Some("Mono Italic"));
		assert_eq!(
			styles.bold_italic.unwrap().name(),
			Some("Mono Heavy Italic")
		);
		// At the heaviest weight there is no next cut: bold is synthesized.
		let styles = load_styles_at("Mono", &cache, &heavy, 0, 800);
		assert!(styles.bold.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn configured_weights_are_css_range_or_the_default() {
		assert_eq!(parse_weight(None), DEFAULT_WEIGHT);
		assert_eq!(parse_weight(Some(" 700 ")), 700);
		assert_eq!(parse_weight(Some("1")), 1);
		assert_eq!(parse_weight(Some("1000")), 1000);
		assert_eq!(parse_weight(Some("0")), 1);
		assert_eq!(parse_weight(Some("2000")), 1000);
		assert_eq!(parse_weight(Some("bold")), DEFAULT_WEIGHT);
		assert_eq!(parse_weight(Some("")), DEFAULT_WEIGHT);
	}

	#[test]
	fn the_bundled_font_offers_its_default_weight() {
		assert_eq!(weights_for(""), [DEFAULT_WEIGHT]);
		assert_eq!(weights_for("  "), [DEFAULT_WEIGHT]);
	}

	#[test]
	fn an_unreadable_style_face_is_left_to_the_synth() {
		let dir = scratch("unreadable");
		let regular = dir.join("regular.ttf");
		let bold = dir.join("bold.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 400, false)]),
				FontFile {
					path: bold.clone(),
					stamp: Stamp::default(),
					faces: vec![face(0, "Mono Bold", 700, false)],
				},
			],
		};
		fs::write(&bold, b"not a font").unwrap();
		let styles = load_styles("Mono", &cache, &regular, 0);
		assert!(styles.bold.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn a_style_face_in_another_collection_index_is_loaded() {
		let dir = scratch("collection");
		let collection = dir.join("family.ttc");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![FontFile {
				path: collection.clone(),
				stamp: Stamp::default(),
				faces: vec![
					face(0, "Mono Regular", 400, false),
					face(2, "Mono Bold", 700, false),
				],
			}],
		};
		fs::write(&collection, BUNDLED).unwrap();
		let styles = load_styles("Mono", &cache, &collection, 0);
		assert_eq!(styles.bold.unwrap().name(), Some("Mono Bold"));
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn a_style_face_that_is_the_regular_face_is_not_loaded_again() {
		let dir = scratch("same");
		let regular = dir.join("regular.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![file(&regular, vec![face(0, "Mono Regular", 700, true)])],
		};
		let styles = load_styles("Mono", &cache, &regular, 0);
		assert!(styles.bold.is_none() && styles.bold_italic.is_none());
		fs::remove_dir_all(dir).unwrap();
	}
	#[test]
	fn a_weighted_family_preview_without_the_family_uses_bundled() {
		let (font, _fallbacks, styles) = load_fonts_for_weight("No Such Weight Family", 700);
		assert_eq!(font.name(), Some("Bundled"));
		assert!(styles.bold.is_none() && styles.italic.is_none() && styles.bold_italic.is_none());
	}

	#[test]
	fn a_missing_family_offers_the_default_weight() {
		assert_eq!(weights_for("No Such Weight Family"), [DEFAULT_WEIGHT]);
	}

	#[test]
	fn weight_parsing_rejects_negative_and_blank_values() {
		for value in [None, Some(""), Some("   "), Some("-1"), Some("heavy")] {
			assert_eq!(parse_weight(value), DEFAULT_WEIGHT, "{value:?}");
		}
	}

	#[test]
	fn a_weight_below_six_hundred_asks_for_a_real_bold_cut() {
		let dir = scratch("light-styles");
		let regular = dir.join("regular.ttf");
		let bold = dir.join("bold.ttf");
		let italic = dir.join("italic.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&regular, vec![face(0, "Mono Regular", 300, false)]),
				file(&bold, vec![face(0, "Mono Bold", 700, false)]),
				file(&italic, vec![face(0, "Mono Italic", 300, true)]),
			],
		};
		let styles = load_styles_at("Mono", &cache, &regular, 0, 300);
		assert_eq!(styles.bold.unwrap().name(), Some("Mono Bold"));
		assert_eq!(styles.italic.unwrap().name(), Some("Mono Italic"));
		assert!(styles.bold_italic.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn the_heaviest_cut_has_no_bolder_style_face() {
		let dir = scratch("heaviest");
		let regular = dir.join("black.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![file(&regular, vec![face(0, "Mono Black", 900, false)])],
		};
		let styles = load_styles_at("Mono", &cache, &regular, 0, 900);
		assert!(styles.bold.is_none());
		fs::remove_dir_all(dir).unwrap();
	}

	#[test]
	fn bold_italic_at_a_chosen_weight_uses_the_bold_cut_too() {
		let dir = scratch("weight-bi");
		let heavy = dir.join("heavy.ttf");
		let heavy_italic = dir.join("heavy-italic.ttf");
		let cache = Cache {
			roots: Vec::new(),
			dirs: Vec::new(),
			files: vec![
				file(&heavy, vec![face(0, "Mono Heavy", 700, false)]),
				file(&heavy_italic, vec![face(0, "Mono Heavy Italic", 800, true)]),
			],
		};
		let styles = load_styles_at("Mono", &cache, &heavy, 0, 700);
		assert_eq!(
			styles.bold_italic.unwrap().name(),
			Some("Mono Heavy Italic")
		);
		fs::remove_dir_all(dir).unwrap();
	}
}
