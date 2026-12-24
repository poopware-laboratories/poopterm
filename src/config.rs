//! Small, flat configuration format. Unknown keys and comments survive saves.
use std::{
	env,
	ffi::OsString,
	fs, io,
	path::{Path, PathBuf},
};

use crate::theme::ThemeKind;
use crate::ui::{
	decorations::DecorationPreference,
	font_size::{FontSize, SETTINGS_MAX, SETTINGS_MIN},
	frame::WindowFrame,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RendererPreference {
	#[default]
	Auto,
	Software,
	Gpu,
}

impl RendererPreference {
	/// The preference `name` names, as `config.toml` writes it.
	pub(crate) fn named(name: &str) -> Option<Self> {
		match name {
			"auto" => Some(Self::Auto),
			"software" => Some(Self::Software),
			"gpu" => Some(Self::Gpu),
			_ => None,
		}
	}

	/// The preference's name in `config.toml`, which [`Self::named`] reads.
	pub(crate) const fn name(self) -> &'static str {
		match self {
			Self::Auto => "auto",
			Self::Software => "software",
			Self::Gpu => "gpu",
		}
	}

	fn parse(value: Option<String>) -> Self {
		value.as_deref().and_then(Self::named).unwrap_or_default()
	}
}

#[derive(Clone, Copy)]
pub struct Preferences {
	pub(crate) font_size: FontSize,
	pub scrollback_lines: usize,
	pub restore_sessions: bool,
	pub opacity: usize,
	/// Blur what is behind a translucent window.
	pub blur: bool,
	pub show_tabs: bool,
	pub vertical_tabs: bool,
	pub compact_tabs: bool,
	pub show_new_tab_button: bool,
	pub show_settings_button: bool,
	pub show_bottom_bar: bool,
	/// Space between the grid and the window edge, in logical pixels.
	pub padding: usize,
	/// Hold animations still (kitty graphics) instead of playing them.
	pub reduce_motion: bool,
	pub(crate) renderer: RendererPreference,
	/// Who draws the title bar on Linux and FreeBSD.
	#[cfg_attr(
		all(target_os = "ios", not(test)),
		expect(dead_code, reason = "iOS draws no title bar")
	)]
	#[cfg_attr(
		windows,
		allow(
			dead_code,
			reason = "window decoration policy is Linux/FreeBSD-specific"
		)
	)]
	pub(crate) decorations: DecorationPreference,
	/// Whether the window keeps its frame or is just a square.
	pub(crate) window_frame: WindowFrame,
	/// How the chrome is drawn: flat, bevelled or minimal.
	pub(crate) chrome_style: crate::ui::bevel::Look,
	/// Whether the phone UI shows: key bar, on-screen keyboard on a tap.
	pub(crate) touch_ui: crate::ui::touch_ui::TouchUi,
	/// Whether DECRQCRA is answered: on, off, or on the alternate screen only.
	pub(crate) screen_checksums: crate::term::checksums::ScreenChecksums,
}

impl Default for Preferences {
	fn default() -> Self {
		Self {
			font_size: FontSize::points(18),
			scrollback_lines: 5000,
			restore_sessions: true,
			opacity: 100,
			blur: false,
			show_tabs: true,
			vertical_tabs: false,
			compact_tabs: false,
			show_new_tab_button: true,
			show_settings_button: true,
			show_bottom_bar: true,
			padding: 8,
			reduce_motion: false,
			renderer: RendererPreference::Auto,
			decorations: DecorationPreference::Auto,
			window_frame: WindowFrame::Normal,
			chrome_style: crate::ui::bevel::Look::Flat,
			touch_ui: crate::ui::touch_ui::TouchUi::Auto,
			screen_checksums: crate::term::checksums::ScreenChecksums::DEFAULT,
		}
	}
}

impl Preferences {
	pub fn parse(text: &str) -> Self {
		let defaults = Self::default();
		Self {
			font_size: value(text, "font_size")
				.and_then(|s| FontSize::parse(&s))
				.unwrap_or(defaults.font_size)
				.clamp(SETTINGS_MIN, SETTINGS_MAX),
			scrollback_lines: value(text, "scrollback_lines")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.scrollback_lines)
				.min(100_000),
			restore_sessions: value(text, "restore_sessions")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.restore_sessions),
			opacity: value(text, "opacity")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.opacity)
				.clamp(60, 100),
			blur: value(text, "blur")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.blur),
			show_tabs: value(text, "show_tabs")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.show_tabs),
			vertical_tabs: value(text, "vertical_tabs")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.vertical_tabs),
			compact_tabs: value(text, "compact_tabs")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.compact_tabs),
			show_new_tab_button: value(text, "show_new_tab_button")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.show_new_tab_button),
			show_settings_button: value(text, "show_settings_button")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.show_settings_button),
			show_bottom_bar: value(text, "show_bottom_bar")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.show_bottom_bar),
			padding: value(text, "padding")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.padding)
				.min(32),
			reduce_motion: value(text, "reduce_motion")
				.and_then(|s| s.parse().ok())
				.unwrap_or(defaults.reduce_motion),
			renderer: RendererPreference::parse(value(text, "renderer")),
			decorations: DecorationPreference::parse(value(text, "decorations")),
			window_frame: WindowFrame::parse(value(text, "window_frame")),
			chrome_style: value(text, "chrome_style")
				.as_deref()
				.and_then(crate::ui::bevel::Look::named)
				.unwrap_or_default(),
			touch_ui: value(text, "touch_ui")
				.as_deref()
				.and_then(crate::ui::touch_ui::TouchUi::named)
				.unwrap_or_default(),
			screen_checksums: value(text, "screen_checksums")
				.as_deref()
				.and_then(crate::term::checksums::ScreenChecksums::named)
				.unwrap_or(defaults.screen_checksums),
		}
	}
	pub fn load() -> Self {
		Self::parse(&fs::read_to_string(config_path()).unwrap_or_default())
	}
}

pub fn value(text: &str, key: &str) -> Option<String> {
	text
		.lines()
		.filter_map(|line| {
			let (name, raw) = line.split_once('=')?;
			if name.trim() != key {
				return None;
			}
			let raw = raw.trim();
			if let Some(quoted) = raw.strip_prefix('"') {
				let mut value = String::new();
				let mut chars = quoted.chars();
				while let Some(ch) = chars.next() {
					match ch {
						'"' => return Some(value),
						'\\' => match chars.next()? {
							'"' => value.push('"'),
							'\\' => value.push('\\'),
							'n' => value.push('\n'),
							'r' => value.push('\r'),
							't' => value.push('\t'),
							other => {
								value.push('\\');
								value.push(other);
							}
						},
						other => value.push(other),
					}
				}
				None
			} else {
				Some(raw.split('#').next()?.trim().to_owned())
			}
		})
		.next_back()
}

pub fn updated(text: &str, values: &[(&str, String)]) -> String {
	let mut lines: Vec<String> = text
		.lines()
		.filter(|line| {
			line
				.split_once('=')
				.is_none_or(|(key, _)| !values.iter().any(|(name, _)| key.trim() == *name))
		})
		.map(str::to_owned)
		.collect();
	// Releases before 0.4 prepended this header on every save; keep one.
	const OLD_HEADER: &str = "# Poopterm configuration";
	let mut seen_header = false;
	lines.retain(|line| line != OLD_HEADER || !std::mem::replace(&mut seen_header, true));
	for (key, value) in values {
		lines.push(format!("{key} = {value}"));
	}
	format!("{}\n", lines.join("\n"))
}

pub fn save(path: &Path, values: &[(&str, String)]) -> io::Result<()> {
	if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
		fs::create_dir_all(parent).map_err(|error| at_path("create directory", parent, error))?;
	}
	let previous = match fs::read_to_string(path) {
		Ok(text) => text,
		Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
		Err(error) => return Err(at_path("read", path, error)),
	};
	let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
	fs::write(&temporary, updated(&previous, values))
		.map_err(|error| at_path("write temporary file", &temporary, error))?;
	fs::rename(&temporary, path).map_err(|error| at_path("replace", path, error))
}

fn at_path(operation: &str, path: &Path, error: io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("could not {operation} {}: {error}", path.display()),
	)
}

/// Config file location: `$POOPTERM_CONFIG`, then the platform config
/// directory, then `./poopterm/config.toml` as a last resort.
pub fn config_path() -> PathBuf {
	let override_path = env::var_os("POOPTERM_CONFIG").map(PathBuf::from);
	let home = home_dir();
	if let Some(path) = config_override(override_path, home.as_deref(), cfg!(target_os = "ios")) {
		return path;
	}
	if cfg!(target_os = "ios") {
		return home
			.map(|home| ios_config_path(&home))
			.unwrap_or_else(|| PathBuf::from("./poopterm/config.toml"));
	}
	config_dir()
		.unwrap_or_else(|| PathBuf::from("./poopterm"))
		.join("config.toml")
}

fn ios_support_dir(home: &Path) -> PathBuf {
	home.join("Library/Application Support")
}

fn ios_config_path(home: &Path) -> PathBuf {
	ios_support_dir(home).join("Poopterm/config.toml")
}

#[cfg_attr(
	all(windows, not(test)),
	allow(dead_code, reason = "only the in-process device uses this on Unix")
)]
fn ios_user_dir(home: &Path, xdg: Option<PathBuf>) -> PathBuf {
	xdg
		.map(|path| path.join("poopterm"))
		.unwrap_or_else(|| ios_support_dir(home).join("Poopterm"))
}

/// Per-user configuration directory.
fn config_dir() -> Option<PathBuf> {
	#[cfg(windows)]
	{
		windows_dir(
			"APPDATA",
			"poopterm",
			crate::sys::known_folder::roaming_app_data,
			|name| env::var_os(name),
		)
	}
	#[cfg(not(windows))]
	user_dir("XDG_CONFIG_HOME", ".config")
}

/// Per-user data directory for generated files: `$XDG_DATA_HOME/poopterm`
/// (default `~/.local/share/poopterm`), or the app's `Library/Application Support/Poopterm`
/// directory on Apple mobile platforms and macOS.
pub fn data_dir() -> Option<PathBuf> {
	#[cfg(windows)]
	{
		windows_dir(
			"LOCALAPPDATA",
			"poopterm",
			crate::sys::known_folder::local_app_data,
			|name| env::var_os(name),
		)
	}
	#[cfg(not(windows))]
	user_dir("XDG_DATA_HOME", ".local/share")
}

/// Per-user state that is not worth backing up, such as open tabs.
pub fn state_dir() -> Option<PathBuf> {
	#[cfg(windows)]
	{
		windows_dir(
			"LOCALAPPDATA",
			"poopterm-state",
			crate::sys::known_folder::local_app_data,
			|name| env::var_os(name),
		)
	}
	#[cfg(not(windows))]
	user_dir("XDG_STATE_HOME", ".local/state")
}

/// Regenerable files such as the font database.
pub fn cache_dir() -> Option<PathBuf> {
	#[cfg(windows)]
	{
		windows_dir(
			"LOCALAPPDATA",
			"poopterm-cache",
			crate::sys::known_folder::local_app_data,
			|name| env::var_os(name),
		)
	}
	#[cfg(not(windows))]
	user_dir("XDG_CACHE_HOME", ".cache")
}

/// The writable home directory for this process. iOS gets it from Foundation
/// because the environment's `HOME` is not a reliable sandbox path there.
pub(crate) fn home_dir() -> Option<PathBuf> {
	let environment = env::var_os("HOME").map(PathBuf::from);
	#[cfg(target_os = "ios")]
	let sandbox = crate::ios_paths::home_dir();
	#[cfg(not(target_os = "ios"))]
	let sandbox = None;
	preferred_home(environment, sandbox, cfg!(target_os = "ios"))
}

/// The directory a shell calls `~`. On iOS that is the app's Documents
/// folder, made when missing: the one place the Files app shows and the
/// user's files live, and the sandbox lets the app write. Elsewhere it is
/// the home directory.
#[cfg_attr(
	all(windows, not(test)),
	allow(dead_code, reason = "only the in-process device uses this on Unix")
)]
pub(crate) fn shell_home() -> Option<PathBuf> {
	let home = home_dir()?;
	let shell = shell_home_of(&home, cfg!(target_os = "ios"));
	if shell != home {
		let _ = std::fs::create_dir_all(&shell);
	}
	Some(shell)
}

#[cfg_attr(
	all(windows, not(test)),
	allow(dead_code, reason = "only the in-process device uses this on Unix")
)]
pub(crate) fn shell_home_of(home: &Path, ios: bool) -> PathBuf {
	if ios {
		home.join("Documents")
	} else {
		home.to_path_buf()
	}
}

pub(crate) fn preferred_home(
	environment: Option<PathBuf>,
	sandbox: Option<PathBuf>,
	ios: bool,
) -> Option<PathBuf> {
	if ios {
		sandbox.or(environment)
	} else {
		environment
	}
}

/// The known folder `known` names, else `%<variable>%`, each with `leaf`
/// appended. Data, state and cache get different leaves (`poopterm`,
/// `poopterm-state`, `poopterm-cache`): one shared directory would let
/// clearing the cache wipe the session state with it.
#[cfg(any(windows, test))]
fn windows_dir(
	variable: &str,
	leaf: &str,
	known: fn() -> Option<PathBuf>,
	lookup: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
	let base = known()
		.filter(|base| !base.as_os_str().is_empty() && base.is_absolute())
		.or_else(|| {
			lookup(variable)
				.map(PathBuf::from)
				.filter(|base| !base.as_os_str().is_empty() && base.is_absolute())
		})?;
	Some(base.join(leaf))
}

/// `poopterm` inside an XDG base directory. On macOS, an unset variable
/// means Application Support instead of `default`; iOS always uses its sandboxed
/// Application Support directory unless a sandbox-local XDG path is set.
#[cfg(not(windows))]
fn user_dir(variable: &str, default: &str) -> Option<PathBuf> {
	let home = home_dir();
	if cfg!(target_os = "ios") {
		let home = home?;
		let xdg = env::var_os(variable)
			.map(PathBuf::from)
			.and_then(|path| sandbox_path(&home, &path));
		return Some(ios_user_dir(&home, xdg));
	}
	let default = if cfg!(target_os = "macos") {
		"Library/Application Support"
	} else {
		default
	};
	Some(xdg_base(env::var_os(variable), home.as_deref(), default)?.join("poopterm"))
}

fn config_override(value: Option<PathBuf>, home: Option<&Path>, ios: bool) -> Option<PathBuf> {
	let path = value?;
	if ios {
		sandbox_path(home?, &path)
	} else {
		Some(path)
	}
}

fn sandbox_path(home: &Path, path: &Path) -> Option<PathBuf> {
	(path.is_absolute()
		&& path.starts_with(home)
		&& !path
			.components()
			.any(|component| component == std::path::Component::ParentDir))
	.then(|| path.to_owned())
}

/// An XDG base directory: `value` if absolute (the spec says to ignore empty
/// and relative values), else `default` under `home`.
#[cfg_attr(
	windows,
	allow(dead_code, reason = "used by Unix font root resolution")
)]
pub(crate) fn xdg_base(
	value: Option<OsString>,
	home: Option<&Path>,
	default: &str,
) -> Option<PathBuf> {
	value
		.map(PathBuf::from)
		.filter(|path| path.is_absolute())
		.or_else(|| Some(home?.join(default)))
}

pub fn read_config_value(key: &str) -> Option<String> {
	value(&fs::read_to_string(config_path()).ok()?, key)
}

pub fn save_config_theme(kind: ThemeKind) -> io::Result<()> {
	save(&config_path(), &[("theme", format!("\"{}\"", kind.name()))])
}

pub fn quote_config_string(value: &str) -> String {
	let escaped = value
		.replace('\\', "\\\\")
		.replace('"', "\\\"")
		.replace('\n', "\\n")
		.replace('\r', "\\r")
		.replace('\t', "\\t");
	format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_shell_calls_documents_home_on_ios_and_the_home_elsewhere() {
		let home = Path::new("/var/mobile/Containers/Data/Application/ABC");
		assert_eq!(shell_home_of(home, true), home.join("Documents"));
		assert_eq!(shell_home_of(home, false), home);
		assert!(
			!shell_home_of(home, true).starts_with(home.join("Library")),
			"not where settings and packages are kept"
		);
	}

	#[cfg(not(target_os = "ios"))]
	#[test]
	fn off_ios_the_shell_home_is_the_home_and_nothing_is_made() {
		assert_eq!(shell_home(), home_dir());
	}

	#[test]
	fn ios_prefers_foundations_container_home_over_environment_home() {
		assert_eq!(
			preferred_home(
				Some(PathBuf::from("/var/mobile")),
				Some(PathBuf::from("/sandbox/app")),
				true,
			),
			Some(PathBuf::from("/sandbox/app"))
		);
	}

	#[test]
	fn ios_uses_environment_home_only_when_foundation_has_none() {
		assert_eq!(
			preferred_home(Some(PathBuf::from("/sandbox")), None, true),
			Some(PathBuf::from("/sandbox"))
		);
		assert_eq!(preferred_home(None, None, true), None);
	}

	#[test]
	fn desktop_keeps_using_the_home_environment() {
		assert_eq!(
			preferred_home(
				Some(PathBuf::from("/home/user")),
				Some(PathBuf::from("/sandbox")),
				false,
			),
			Some(PathBuf::from("/home/user"))
		);
	}

	#[test]
	fn off_ios_the_config_override_is_used_exactly_as_given() {
		let path = PathBuf::from("/custom/config.toml");
		assert_eq!(
			config_override(Some(path.clone()), Some(Path::new("/home/me")), false),
			Some(path)
		);
		assert_eq!(
			config_override(None, Some(Path::new("/home/me")), false),
			None
		);
	}

	#[cfg(unix)]
	#[test]
	fn ios_only_uses_config_overrides_inside_its_container() {
		let home = Path::new("/sandbox/app");
		assert_eq!(
			config_override(Some(home.join("config.toml")), Some(home), true),
			Some(home.join("config.toml"))
		);
		for path in [
			PathBuf::from("/var/mobile/config.toml"),
			PathBuf::from("relative.toml"),
			home.join("../other/config.toml"),
		] {
			assert_eq!(config_override(Some(path), Some(home), true), None);
		}
	}

	#[cfg(unix)]
	#[test]
	fn ios_only_uses_xdg_directories_inside_its_container() {
		let home = Path::new("/sandbox/app");
		assert_eq!(
			sandbox_path(home, Path::new("/sandbox/app/custom")),
			Some(PathBuf::from("/sandbox/app/custom"))
		);
		for path in [
			Path::new("/var/mobile/.config"),
			Path::new("relative"),
			Path::new("/sandbox/app/../other"),
		] {
			assert_eq!(sandbox_path(home, path), None, "{path:?}");
		}
	}

	#[test]
	fn ios_defaults_to_the_container_application_support_directory() {
		let home = Path::new("/sandbox/app");
		assert_eq!(
			ios_config_path(home),
			PathBuf::from("/sandbox/app/Library/Application Support/Poopterm/config.toml")
		);
		assert_eq!(
			ios_user_dir(home, None),
			PathBuf::from("/sandbox/app/Library/Application Support/Poopterm")
		);
		assert_eq!(
			ios_user_dir(home, Some(PathBuf::from("/sandbox/app/custom"))),
			PathBuf::from("/sandbox/app/custom/poopterm")
		);
	}

	#[test]
	fn save_errors_name_the_operation_and_path() {
		let error = at_path(
			"replace",
			Path::new("/container/Library/Application Support/Poopterm/config.toml"),
			io::Error::from(io::ErrorKind::PermissionDenied),
		);
		assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
		assert!(error.to_string().contains("could not replace"));
		assert!(
			error
				.to_string()
				.contains("/container/Library/Application Support/Poopterm/config.toml")
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_windows_directory_prefers_the_known_folder_and_joins_its_leaf() {
		let known = || Some(PathBuf::from(r"C:\Users\me\AppData\Roaming"));
		let env = |name: &str| (name == "APPDATA").then(|| OsString::from(r"C:\stale"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", known, env),
			Some(PathBuf::from(r"C:\Users\me\AppData\Roaming\poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn the_environment_fills_in_when_the_known_folder_fails() {
		let none = || None;
		let env = |name: &str| (name == "LOCALAPPDATA").then(|| OsString::from(r"C:\Local"));
		assert_eq!(
			windows_dir("LOCALAPPDATA", "poopterm-cache", none, env),
			Some(PathBuf::from(r"C:\Local\poopterm-cache"))
		);
		// An empty variable names nothing, and no source at all gives none.
		assert_eq!(
			windows_dir("LOCALAPPDATA", "poopterm", none, |_| Some(OsString::new())),
			None
		);
		assert_eq!(
			windows_dir("LOCALAPPDATA", "poopterm", none, |_| None),
			None
		);
	}

	#[cfg(windows)]
	#[test]
	fn an_empty_known_folder_falls_back_to_the_environment() {
		let empty = || Some(PathBuf::new());
		let env = |name: &str| (name == "APPDATA").then(|| OsString::from(r"C:\Roaming"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", empty, env),
			Some(PathBuf::from(r"C:\Roaming\poopterm"))
		);
		assert_eq!(
			windows_dir("APPDATA", "poopterm", empty, |_| None),
			None,
			"an empty folder is no directory"
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_trailing_separator_on_the_base_does_not_double() {
		let known = || Some(PathBuf::from(r"C:\Users\me\AppData\Local\"));
		assert_eq!(
			windows_dir("LOCALAPPDATA", "poopterm-state", known, |_| None),
			Some(PathBuf::from(r"C:\Users\me\AppData\Local\poopterm-state"))
		);
	}

	#[test]
	fn a_relative_environment_base_names_no_directory() {
		// A relative base would put config and generated shell scripts in
		// whatever directory the process happened to start in.
		let none = || None;
		let env = |name: &str| (name == "LOCALAPPDATA").then(|| OsString::from("relative"));
		assert_eq!(windows_dir("LOCALAPPDATA", "poopterm", none, env), None);
	}

	#[cfg(windows)]
	#[test]
	fn a_relative_known_folder_names_no_directory() {
		let known = || Some(PathBuf::from("relative"));
		let env = |name: &str| (name == "LOCALAPPDATA").then(|| OsString::from(r"C:\Local"));
		assert_eq!(
			windows_dir("LOCALAPPDATA", "poopterm", known, env),
			Some(PathBuf::from(r"C:\Local\poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn an_empty_or_relative_base_falls_through_to_the_next_absolute_one() {
		let empty = || Some(PathBuf::new());
		let env = |name: &str| (name == "APPDATA").then(|| OsString::from(r"C:\Roaming"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", empty, env),
			Some(PathBuf::from(r"C:\Roaming\poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_relative_environment_does_not_replace_a_known_absolute_folder() {
		let known = || Some(PathBuf::from(r"C:\Users\me\AppData\Roaming"));
		let env = |name: &str| (name == "APPDATA").then(|| OsString::from("relative"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", known, env),
			Some(PathBuf::from(r"C:\Users\me\AppData\Roaming\poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_relative_known_folder_uses_an_absolute_environment() {
		let known = || Some(PathBuf::from("relative"));
		let env = |name: &str| (name == "APPDATA").then(|| OsString::from(r"C:\Roaming"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", known, env),
			Some(PathBuf::from(r"C:\Roaming\poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn two_relative_bases_name_no_directory() {
		let known = || Some(PathBuf::from("known"));
		let env = |_: &str| Some(OsString::from("environment"));
		assert_eq!(windows_dir("APPDATA", "poopterm", known, env), None);
	}

	#[cfg(windows)]
	#[test]
	fn a_drive_root_is_absolute() {
		let known = || Some(PathBuf::from(r"C:\"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", known, |_| None),
			Some(PathBuf::from(r"C:\poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_drive_with_forward_slashes_is_absolute() {
		let env = |_: &str| Some(OsString::from("C:/Users/me"));
		assert_eq!(
			windows_dir("APPDATA", "poopterm", || None, env),
			Some(PathBuf::from("C:/Users/me/poopterm"))
		);
	}

	#[cfg(windows)]
	#[test]
	fn a_relative_variable_name_is_never_resolved_against_the_cwd() {
		let env = |_: &str| Some(OsString::from(r".\relative"));
		assert_eq!(windows_dir("APPDATA", "poopterm", || None, env), None);
	}

	#[cfg(windows)]
	#[test]
	fn a_trailing_separator_on_the_environment_base_does_not_double() {
		let env = |name: &str| (name == "LOCALAPPDATA").then(|| OsString::from(r"C:\Local\"));
		assert_eq!(
			windows_dir("LOCALAPPDATA", "poopterm", || None, env),
			Some(PathBuf::from(r"C:\Local\poopterm"))
		);
	}

	#[test]
	fn an_empty_known_folder_and_an_empty_variable_name_nothing() {
		assert_eq!(
			windows_dir(
				"APPDATA",
				"poopterm",
				|| Some(PathBuf::new()),
				|_| Some(OsString::new())
			),
			None
		);
	}

	#[cfg(windows)]
	#[test]
	fn the_real_windows_directories_are_absolute_distinct_and_named_for_their_use() {
		// The system's own folders: every use gets its own directory, so
		// clearing the cache can never wipe the config or the session state.
		let config = config_dir().expect("a config directory");
		let data = data_dir().expect("a data directory");
		let state = state_dir().expect("a state directory");
		let cache = cache_dir().expect("a cache directory");
		for dir in [&config, &data, &state, &cache] {
			assert!(dir.is_absolute(), "{dir:?}");
		}
		let all = [config, data, state, cache];
		let distinct: std::collections::BTreeSet<_> = all.iter().collect();
		assert_eq!(distinct.len(), all.len(), "{all:?}");
		assert!(all[0].ends_with("poopterm"), "{:?}", all[0]);
		assert!(all[1].ends_with("poopterm"), "{:?}", all[1]);
		assert!(all[2].ends_with("poopterm-state"), "{:?}", all[2]);
		assert!(all[3].ends_with("poopterm-cache"), "{:?}", all[3]);
	}

	#[cfg(windows)]
	#[test]
	fn the_config_file_is_config_toml_under_the_config_directory() {
		if std::env::var_os("POOPTERM_CONFIG").is_some() {
			return; // the environment names the file itself
		}
		let path = config_path();
		assert_eq!(path.file_name().unwrap(), "config.toml");
		assert_eq!(path.parent(), config_dir().as_deref());
	}

	#[test]
	fn save_replaces_the_file_and_preserves_unknown_settings() {
		let scratch = crate::scratch_tests::Scratch::new("config", "save");
		let path = scratch.join("Library/Application Support/Poopterm/config.toml");
		save(
			&path,
			&[("custom", "\"kept\"".into()), ("theme", "\"dark\"".into())],
		)
		.unwrap();
		save(&path, &[("theme", "\"light\"".into())]).unwrap();
		let saved = fs::read_to_string(path).unwrap();
		assert!(saved.contains("custom = \"kept\""));
		assert!(saved.contains("theme = \"light\""));
		assert!(!saved.contains("theme = \"dark\""));
	}
	#[test]
	fn comments_quotes_duplicates_and_unknown_keys() {
		let text = "# User config\nfont_size = 12\nfont_size = 20 # comment\ncustom = \"a#b\"\n";
		assert_eq!(value(text, "custom").as_deref(), Some("a#b"));
		assert_eq!(Preferences::parse(text).font_size, FontSize::points(20));
		let result = updated(text, &[("font_size", "24".into())]);
		assert_eq!(result.matches("font_size").count(), 1);
		assert!(result.contains("custom = \"a#b\""));
		assert!(result.starts_with("# User config\n"));
		assert_eq!(updated(&result, &[("font_size", "24".into())]), result);
	}
	#[test]
	fn fractional_font_sizes_are_kept_bounded_and_saved_as_written() {
		let size = |text: &str| Preferences::parse(text).font_size;
		assert_eq!(size("font_size = 13.5"), FontSize::hundredths(1350));
		assert_eq!(size("font_size = \"12.25\""), FontSize::hundredths(1225));
		assert_eq!(size("font_size = 9.5"), FontSize::points(10));
		assert_eq!(size("font_size = 32.25"), FontSize::points(32));
		assert_eq!(size("font_size = nan"), FontSize::points(18));
		let saved = updated(
			"font_size = 18\n",
			&[("font_size", size("font_size = 13.5").to_string())],
		);
		assert_eq!(saved, "font_size = 13.5\n");
		assert_eq!(size(&saved), FontSize::hundredths(1350));
	}
	#[test]
	fn headers_stacked_by_old_releases_collapse_to_one() {
		// Releases before 0.4 prepended this header on every save.
		let text = "# Poopterm configuration\n# Poopterm configuration\n# Poopterm configuration\ntheme = \"bark\"\n# mine\n# mine\n";
		let result = updated(text, &[("font_size", "16".into())]);
		assert_eq!(result.matches("# Poopterm configuration").count(), 1);
		assert!(result.starts_with("# Poopterm configuration\ntheme"));
		assert_eq!(
			result.matches("# mine").count(),
			2,
			"other comments are the user's"
		);
	}
	#[test]
	fn reduced_motion_is_off_unless_the_config_turns_it_on() {
		assert!(!Preferences::default().reduce_motion);
		assert!(!Preferences::parse("").reduce_motion);
		assert!(Preferences::parse("reduce_motion = true").reduce_motion);
		assert!(!Preferences::parse("reduce_motion = false").reduce_motion);
		assert!(
			!Preferences::parse("reduce_motion = yes").reduce_motion,
			"not a bool"
		);
	}

	#[test]
	fn the_touch_ui_is_auto_unless_the_config_says_on_or_off() {
		use crate::ui::touch_ui::TouchUi;
		assert_eq!(Preferences::default().touch_ui, TouchUi::Auto);
		assert_eq!(Preferences::parse("").touch_ui, TouchUi::Auto);
		assert_eq!(
			Preferences::parse("touch_ui = \"on\"").touch_ui,
			TouchUi::On
		);
		assert_eq!(
			Preferences::parse("touch_ui = \"OFF\"").touch_ui,
			TouchUi::Off
		);
		assert_eq!(
			Preferences::parse("touch_ui = off # no key bar").touch_ui,
			TouchUi::Off
		);
		assert_eq!(
			Preferences::parse("touch_ui = \"phone\"").touch_ui,
			TouchUi::Auto,
			"an unknown value falls back"
		);
		assert_eq!(
			Preferences::parse("touch_ui = \"on\"\ntouch_ui = \"off\"").touch_ui,
			TouchUi::Off,
			"the last one wins, as for every key"
		);
	}

	#[test]
	fn blur_is_off_unless_the_config_turns_it_on() {
		assert!(!Preferences::default().blur);
		assert!(!Preferences::parse("").blur);
		// A config written before the key, with opacity set, keeps loading.
		let old = Preferences::parse("opacity = 80\nshow_tabs = false");
		assert!(!old.blur);
		assert_eq!(old.opacity, 80);
		assert!(Preferences::parse("blur = true").blur);
		assert!(!Preferences::parse("blur = false").blur);
		assert!(!Preferences::parse("blur = 20").blur, "not a bool");
	}

	#[test]
	fn a_saved_blur_loads_and_keeps_everything_else() {
		let before = "# mine\nopacity = 80\nmystery = 1\n";
		for blur in [true, false] {
			let saved = updated(before, &[("blur", blur.to_string())]);
			assert_eq!(Preferences::parse(&saved).blur, blur);
			assert_eq!(Preferences::parse(&saved).opacity, 80);
			assert!(saved.starts_with("# mine\nopacity = 80\nmystery = 1\n"));
			// Saving again replaces the line rather than adding one.
			let again = updated(&saved, &[("blur", (!blur).to_string())]);
			assert_eq!(again.matches("blur").count(), 1);
			assert_eq!(Preferences::parse(&again).blur, !blur);
		}
	}

	#[test]
	fn blur_reads_the_forms_the_other_switches_do() {
		assert!(Preferences::parse("blur = true # frosted").blur);
		assert!(Preferences::parse("  blur=true").blur);
		assert!(
			!Preferences::parse("blur = true\nblur = false").blur,
			"last wins"
		);
		assert!(!Preferences::parse("# blur = true").blur);
		assert!(!Preferences::parse("background_blur = true").blur);
	}

	#[test]
	fn invalid_preferences_are_bounded() {
		let p = Preferences::parse(
			"font_size = 999\nscrollback_lines = 999999999\nrestore_sessions = nonsense\nopacity = 120",
		);
		assert_eq!(p.font_size, FontSize::points(32));
		assert_eq!(p.scrollback_lines, 100_000);
		assert!(p.restore_sessions);
		assert_eq!(p.opacity, 100);
		assert_eq!(
			Preferences::parse("font_size = -1").font_size,
			FontSize::points(18)
		);
		assert_eq!(Preferences::parse("opacity = 25").opacity, 60);
	}
	#[test]
	fn tab_and_bar_preferences_default_on_and_parse_independently() {
		let defaults = Preferences::default();
		assert!(defaults.show_tabs);
		assert!(!defaults.vertical_tabs);
		assert!(defaults.show_new_tab_button);
		assert!(defaults.show_settings_button);
		assert!(defaults.show_bottom_bar);

		let configured = Preferences::parse(
			"show_tabs = false\nvertical_tabs = true\nshow_new_tab_button = false\nshow_settings_button = false\nshow_bottom_bar = false",
		);
		assert!(!configured.show_tabs);
		assert!(configured.vertical_tabs);
		assert!(!configured.show_new_tab_button);
		assert!(!configured.show_settings_button);
		assert!(!configured.show_bottom_bar);
	}
	#[test]
	fn padding_defaults_to_eight_pixels_and_is_bounded() {
		assert_eq!(Preferences::default().padding, 8);
		assert_eq!(Preferences::parse("").padding, 8);
		assert_eq!(Preferences::parse("padding = 0").padding, 0);
		assert_eq!(Preferences::parse("padding = 12").padding, 12);
		assert_eq!(Preferences::parse("padding = 400").padding, 32);
		assert_eq!(Preferences::parse("padding = wide").padding, 8);
		assert_eq!(Preferences::parse("padding = -4").padding, 8);
	}
	#[test]
	fn screen_checksums_follow_the_build_unless_set() {
		use crate::term::checksums::ScreenChecksums;
		let build = if cfg!(debug_assertions) {
			ScreenChecksums::On
		} else {
			ScreenChecksums::Off
		};
		assert_eq!(Preferences::default().screen_checksums, build);
		assert_eq!(Preferences::parse("font_size = 20").screen_checksums, build);
		for (text, expected) in [
			("screen_checksums = \"off\"", ScreenChecksums::Off),
			(
				"screen_checksums = \"alternate\"",
				ScreenChecksums::Alternate,
			),
			("screen_checksums = on # for vttest", ScreenChecksums::On),
			(
				"screen_checksums = \"on\"\nscreen_checksums = \"off\"",
				ScreenChecksums::Off,
			),
			("screen_checksums = \"always\"", build),
			("screen_checksums = true", build),
		] {
			assert_eq!(
				Preferences::parse(text).screen_checksums,
				expected,
				"{text}"
			);
		}
	}

	#[test]
	fn renderer_defaults_to_auto() {
		assert_eq!(Preferences::default().renderer, RendererPreference::Auto);
		assert_eq!(Preferences::parse("").renderer, RendererPreference::Auto);
		assert_eq!(
			Preferences::parse("font_size = 20\nshow_tabs = false").renderer,
			RendererPreference::Auto
		);
	}
	#[test]
	fn renderer_preference_accepts_all_documented_values() {
		assert_eq!(
			Preferences::parse("renderer = \"auto\"").renderer,
			RendererPreference::Auto
		);
		assert_eq!(
			Preferences::parse("renderer = \"software\"").renderer,
			RendererPreference::Software
		);
		assert_eq!(
			Preferences::parse("renderer = \"gpu\"").renderer,
			RendererPreference::Gpu
		);
	}
	#[test]
	fn renderer_preference_is_compatible_with_plain_and_unknown_values() {
		assert_eq!(
			Preferences::parse("renderer = software # old hand-written style").renderer,
			RendererPreference::Software
		);
		assert_eq!(
			Preferences::parse("renderer = fast").renderer,
			RendererPreference::Auto
		);
		assert_eq!(
			Preferences::parse("renderer = GPU").renderer,
			RendererPreference::Auto
		);
	}
	#[test]
	fn last_renderer_setting_wins_without_affecting_other_preferences() {
		let preferences = Preferences::parse(
			"renderer = \"software\"\nfont_size = 22\nrenderer = \"gpu\"\npadding = 7",
		);
		assert_eq!(preferences.renderer, RendererPreference::Gpu);
		assert_eq!(preferences.font_size, FontSize::points(22));
		assert_eq!(preferences.padding, 7);
		assert!(preferences.show_tabs);
	}
	#[cfg(unix)]
	#[test]
	fn xdg_variables_must_be_absolute_paths() {
		// The XDG Base Directory spec says to ignore empty and relative values.
		let home = Path::new("/home/me");
		let base = |value: Option<&str>| xdg_base(value.map(Into::into), Some(home), ".local/state");
		assert_eq!(base(Some("/srv/state")), Some("/srv/state".into()));
		assert_eq!(base(Some("")), Some("/home/me/.local/state".into()));
		assert_eq!(base(Some("state")), Some("/home/me/.local/state".into()));
		assert_eq!(base(None), Some("/home/me/.local/state".into()));
		assert_eq!(xdg_base(None, None, ".local/state"), None);
	}
}
