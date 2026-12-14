//! Tests for reading font directories out of fontconfig's configuration:
//! the elements and attributes that name paths, and following includes.
use super::fontconfig::*;
use std::{
	fs,
	path::{Path, PathBuf},
};

/// An empty directory for one test.
fn scratch(name: &str) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("poopterm-fontconfig-{}-{name}", std::process::id()));
	let _ = fs::remove_dir_all(&dir);
	fs::create_dir_all(&dir).unwrap();
	dir
}

fn env() -> Env<'static> {
	Env {
		home: Some(Path::new("/home/u")),
		data_home: Some(Path::new("/home/u/.local/share")),
		config_home: Some(Path::new("/home/u/.config")),
	}
}

fn parse(xml: &str) -> Vec<Entry> {
	entries(xml, Path::new("/etc/fonts"), &env())
}

fn dir(path: &str) -> Entry {
	Entry::Dir(path.into())
}

fn include(path: &str) -> Entry {
	Entry::Include(path.into())
}

#[test]
fn reads_absolute_directories_in_document_order() {
	let xml = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
	<dir>/usr/share/fonts</dir>
	<dir>/nix/store/abc-inter-4.1</dir>
</fontconfig>"#;
	assert_eq!(
		parse(xml),
		[dir("/usr/share/fonts"), dir("/nix/store/abc-inter-4.1")]
	);
}

#[test]
fn a_tilde_means_the_home_directory() {
	assert_eq!(parse("<dir>~/.fonts</dir>"), [dir("/home/u/.fonts")]);
	assert_eq!(parse("<dir>~</dir>"), [dir("/home/u")]);
	let homeless = Env {
		home: None,
		..env()
	};
	assert_eq!(
		entries("<dir>~/.fonts</dir>", Path::new("/etc/fonts"), &homeless),
		[]
	);
}

#[test]
fn the_xdg_prefix_joins_the_data_home() {
	assert_eq!(
		parse(r#"<dir prefix="xdg">fonts</dir>"#),
		[dir("/home/u/.local/share/fonts")]
	);
	let without = Env {
		data_home: None,
		..env()
	};
	let xml = r#"<dir prefix="xdg">fonts</dir>"#;
	assert_eq!(entries(xml, Path::new("/etc/fonts"), &without), []);
}

#[test]
fn the_relative_prefix_joins_the_files_directory() {
	assert_eq!(
		parse("<dir prefix='relative'>extra</dir>"),
		[dir("/etc/fonts/extra")]
	);
}

#[test]
fn directories_relative_to_the_working_directory_are_skipped() {
	// fontconfig resolves these against its caller's working directory,
	// which means nothing for a terminal started from anywhere.
	assert_eq!(parse("<dir>fonts</dir>"), []);
	assert_eq!(parse(r#"<dir prefix="cwd">fonts</dir>"#), []);
	assert_eq!(parse(r#"<dir prefix="default">fonts</dir>"#), []);
}

#[test]
fn includes_resolve_against_the_files_directory_or_config_home() {
	assert_eq!(
		parse(r#"<include ignore_missing="yes">conf.d</include>"#),
		[include("/etc/fonts/conf.d")]
	);
	assert_eq!(
		parse(r#"<include ignore_missing="yes" prefix="xdg">fontconfig/fonts.conf</include>"#),
		[include("/home/u/.config/fontconfig/fonts.conf")]
	);
	assert_eq!(
		parse("<include>~/.fonts.conf</include><include>/etc/x.conf</include>"),
		[include("/home/u/.fonts.conf"), include("/etc/x.conf")]
	);
	// The relative prefix takes the text as written, tilde and all.
	assert_eq!(
		parse(r#"<include prefix="relative">~/x.conf</include>"#),
		[include("/etc/fonts/~/x.conf")]
	);
	let homeless = Env {
		home: None,
		..env()
	};
	let xml = "<include>~/.fonts.conf</include>";
	assert_eq!(entries(xml, Path::new("/etc/fonts"), &homeless), []);
	let without = Env {
		config_home: None,
		..env()
	};
	let xml = r#"<include prefix="xdg">fontconfig/fonts.conf</include>"#;
	assert_eq!(entries(xml, Path::new("/etc/fonts"), &without), []);
}

#[test]
fn comments_and_other_elements_are_not_directories() {
	let xml = r#"<fontconfig>
	<!-- <dir>/commented/out</dir> -->
	<!-- a > b <dir>/also/commented</dir> -->
	<cachedir>/var/cache/fontconfig</cachedir>
	<dirs>/not/an/element</dirs>
	<directory>/nor/this</directory>
	<match><test name="family"><string>dir</string></test></match>
	<dir/>
	<dir></dir>
	<dir>   </dir>
	<dir>/kept</dir>
</fontconfig>"#;
	assert_eq!(parse(xml), [dir("/kept")]);
}

#[test]
fn text_is_trimmed_and_entities_decoded() {
	assert_eq!(
		parse("<dir>\n\t/fonts/a&amp;b &lt;c&gt; &quot;d&quot; &apos;e&apos;\n</dir>"),
		[dir("/fonts/a&b <c> \"d\" 'e'")]
	);
	// Numeric and unknown entities are kept as written.
	assert_eq!(parse("<dir>/f/&#65;&x;</dir>"), [dir("/f/&#65;&x;")]);
}

#[test]
fn attribute_values_may_hold_a_closing_bracket() {
	assert_eq!(
		parse(r#"<dir salt="a>b" prefix="relative">x</dir>"#),
		[dir("/etc/fonts/x")]
	);
}

#[test]
fn malformed_documents_yield_what_was_complete() {
	assert_eq!(parse("<dir>/a</dir><dir>/b"), [dir("/a")]);
	assert_eq!(
		parse("<dir>/a</dir><!-- never closed <dir>/b</dir>"),
		[dir("/a")]
	);
	assert_eq!(parse("<dir>/a</other>"), []);
	assert_eq!(parse("<dir prefix=\"xdg>fonts</dir>"), []);
	assert_eq!(parse("<"), []);
	assert_eq!(parse(""), []);
}

#[test]
fn follows_includes_of_files_and_numbered_conf_directories() {
	let root = scratch("includes");
	let conf_d = root.join("conf.d");
	fs::create_dir_all(&conf_d).unwrap();
	fs::write(
		root.join("fonts.conf"),
		"<fontconfig><dir>/first</dir>\
		 <include ignore_missing=\"yes\">conf.d</include>\
		 <include ignore_missing=\"yes\">missing.conf</include>\
		 <dir>/last</dir></fontconfig>",
	)
	.unwrap();
	fs::write(conf_d.join("10-b.conf"), "<dir>/ten</dir>").unwrap();
	fs::write(
		conf_d.join("05-a.conf"),
		"<dir>/five</dir><dir>/first</dir>",
	)
	.unwrap();
	// Not processed: no leading digit, or not ending in `.conf`.
	fs::write(conf_d.join("a-10.conf"), "<dir>/letter</dir>").unwrap();
	fs::write(conf_d.join("20-x.conf.bak"), "<dir>/backup</dir>").unwrap();
	fs::write(conf_d.join("README"), "<dir>/readme</dir>").unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		["/first", "/five", "/ten", "/last"].map(PathBuf::from)
	);
}

#[test]
fn include_cycles_are_read_once() {
	// Read again on every visit, a file including itself twice would spend
	// the whole file budget before the files after it.
	let root = scratch("cycle");
	fs::write(
		root.join("fonts.conf"),
		"<include>a.conf</include><include>late.conf</include>",
	)
	.unwrap();
	fs::write(
		root.join("a.conf"),
		"<include>b.conf</include><dir>/a</dir><include>a.conf</include><include>a.conf</include>",
	)
	.unwrap();
	fs::write(
		root.join("b.conf"),
		"<dir>/b</dir><include>a.conf</include>",
	)
	.unwrap();
	fs::write(root.join("late.conf"), "<dir>/late</dir>").unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		["/b", "/a", "/late"].map(PathBuf::from)
	);
}

#[test]
fn a_missing_configuration_names_no_directories() {
	let root = scratch("missing");
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		Vec::<PathBuf>::new()
	);
	assert_eq!(font_dirs(&root, &env()), Vec::<PathBuf>::new());
}

#[test]
fn the_configuration_file_comes_from_fontconfig_file_when_absolute() {
	assert_eq!(
		config_file(Some("/custom/fonts.conf".into())),
		PathBuf::from("/custom/fonts.conf")
	);
	assert_eq!(
		config_file(Some("relative.conf".into())),
		PathBuf::from(DEFAULT_FILE)
	);
	assert_eq!(config_file(Some("".into())), PathBuf::from(DEFAULT_FILE));
	assert_eq!(config_file(None), PathBuf::from(DEFAULT_FILE));
}

#[test]
fn reads_a_nixos_style_configuration() {
	// NixOS lists each font package's store path in a generated file that
	// conf.d links to; none of them is under an XDG data directory.
	let root = scratch("nixos");
	let store = root.join("store");
	let conf_d = root.join("conf.d");
	fs::create_dir_all(&store).unwrap();
	fs::create_dir_all(&conf_d).unwrap();
	let generated = store.join("00-nixos-cache.conf");
	fs::write(
		&generated,
		"<?xml version='1.0'?>\n<!DOCTYPE fontconfig SYSTEM 'urn:fontconfig:fonts.dtd'>\n\
		 <fontconfig>\n<!-- Font directories -->\n\
		 <dir>/nix/store/abc-inter-4.1</dir>\n\
		 <dir>/nix/store/def-nerd-fonts-jetbrains-mono</dir>\n</fontconfig>\n",
	)
	.unwrap();
	std::os::unix::fs::symlink(&generated, conf_d.join("00-nixos-cache.conf")).unwrap();
	fs::write(
		root.join("fonts.conf"),
		"<fontconfig><include ignore_missing=\"yes\">conf.d</include>\
		 <dir>/nix/store/ghi-dejavu-fonts-minimal</dir></fontconfig>",
	)
	.unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		[
			"/nix/store/abc-inter-4.1",
			"/nix/store/def-nerd-fonts-jetbrains-mono",
			"/nix/store/ghi-dejavu-fonts-minimal",
		]
		.map(PathBuf::from)
	);
}

#[test]
fn oversized_files_are_read_only_up_to_the_limit() {
	let root = scratch("oversized");
	let padding = " ".repeat(MAX_FILE_SIZE as usize);
	fs::write(
		root.join("fonts.conf"),
		format!("<dir>/early</dir>{padding}<dir>/late</dir>"),
	)
	.unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		[PathBuf::from("/early")]
	);
}

#[test]
fn the_number_of_files_read_is_bounded() {
	let root = scratch("many");
	let conf_d = root.join("conf.d");
	fs::create_dir_all(&conf_d).unwrap();
	fs::write(root.join("fonts.conf"), "<include>conf.d</include>").unwrap();
	for n in 0..MAX_FILES + 10 {
		fs::write(
			conf_d.join(format!("{n:04}.conf")),
			format!("<dir>/{n}</dir>"),
		)
		.unwrap();
	}
	// The root file counts against the limit too.
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()).len(),
		MAX_FILES - 1
	);
}

#[test]
fn single_quoted_values_may_hold_brackets_and_double_quotes() {
	assert_eq!(
		parse(r#"<dir salt='a>"b' prefix="relative">x</dir><dir>/next</dir>"#),
		[dir("/etc/fonts/x"), dir("/next")]
	);
	assert_eq!(
		parse(r#"<dir salt="it's" prefix='relative'>y</dir>"#),
		[dir("/etc/fonts/y")]
	);
}

#[test]
fn start_tags_may_break_across_whitespace() {
	assert_eq!(
		parse("<dir\n\tprefix=\"relative\"\n>x</dir><dir\tprefix = 'xdg'>fonts</dir>"),
		[dir("/etc/fonts/x"), dir("/home/u/.local/share/fonts")]
	);
	assert_eq!(
		parse("<include\r\nprefix=\"xdg\">a.conf</include>"),
		[include("/home/u/.config/a.conf")]
	);
}

#[test]
fn an_unquoted_prefix_is_no_prefix() {
	// Not XML; read as if the attribute were absent.
	assert_eq!(parse("<dir prefix=-xdg->fonts</dir>"), []);
	assert_eq!(parse("<dir prefix=xdg>/abs</dir>"), [dir("/abs")]);
	assert_eq!(parse("<dir prefix>/abs</dir>"), [dir("/abs")]);
}

#[test]
fn declarations_instructions_and_end_tags_are_skipped() {
	let xml = "<?xml version=\"1.0\"?>\
		<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\
		<?pi target='<dir>/in-pi</dir>'?>\
		</fontconfig><dir>/after</dir></fontconfig>";
	assert_eq!(parse(xml), [dir("/after")]);
}

#[test]
fn a_tilde_without_a_slash_is_not_the_home_directory() {
	assert_eq!(parse("<dir>~other/fonts</dir>"), []);
	assert_eq!(
		parse("<dir prefix=\"relative\">~/fonts</dir>"),
		[dir("/etc/fonts/~/fonts")]
	);
}

#[test]
fn invalid_utf8_is_read_lossily() {
	let root = scratch("utf8");
	let mut bytes = b"<dir>/a\xff</dir>".to_vec();
	bytes.extend_from_slice(b"<dir>/b</dir>");
	fs::write(root.join("fonts.conf"), bytes).unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		["/a\u{FFFD}", "/b"].map(PathBuf::from)
	);
}

#[test]
fn an_element_ending_on_the_last_allowed_byte_is_read() {
	let root = scratch("limit");
	let element = "<dir>/edge</dir>";
	let fill = |extra: usize| {
		let padding = " ".repeat(MAX_FILE_SIZE as usize - element.len() + extra);
		fs::write(root.join("fonts.conf"), format!("{padding}{element}")).unwrap();
		font_dirs(&root.join("fonts.conf"), &env())
	};
	assert_eq!(fill(0), [PathBuf::from("/edge")]);
	assert_eq!(fill(1), Vec::<PathBuf>::new());
}

#[test]
fn an_included_directory_without_numbered_files_names_nothing() {
	let root = scratch("empty-conf-d");
	let conf_d = root.join("conf.d");
	fs::create_dir_all(conf_d.join("10-a-directory.conf")).unwrap();
	fs::write(conf_d.join("readme.conf"), "<dir>/no-digit</dir>").unwrap();
	fs::write(
		root.join("fonts.conf"),
		"<include>conf.d</include><dir>/root</dir>",
	)
	.unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		[PathBuf::from("/root")]
	);
}

/// An environment lookup holding only `vars`.
fn vars(vars: &[(&str, &Path)]) -> impl Fn(&str) -> Option<std::ffi::OsString> + use<> {
	let vars: Vec<(String, PathBuf)> = vars
		.iter()
		.map(|(name, value)| (name.to_string(), value.to_path_buf()))
		.collect();
	move |name| {
		vars
			.iter()
			.find(|(key, _)| key == name)
			.map(|(_, value)| value.clone().into_os_string())
	}
}

/// A fontconfig file in the shape most distributions ship: the system
/// directories, then the user's directories and configuration under the
/// XDG homes, and `~/.fonts` for older setups.
const DISTRIBUTION_CONF: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
	<dir>/usr/share/fonts</dir>
	<dir>/usr/local/share/fonts</dir>
	<dir prefix="xdg">fonts</dir>
	<!-- the following element will be removed in the future -->
	<dir>~/.fonts</dir>
	<include ignore_missing="yes" prefix="xdg">fontconfig/conf.d</include>
	<include ignore_missing="yes" prefix="xdg">fontconfig/fonts.conf</include>
	<cachedir>/var/cache/fontconfig</cachedir>
</fontconfig>
"#;

#[test]
fn reads_the_file_fontconfig_file_names_with_the_xdg_homes_it_is_given() {
	let root = scratch("system-vars");
	let (data, config) = (root.join("data"), root.join("config"));
	fs::create_dir_all(config.join("fontconfig/conf.d")).unwrap();
	fs::write(root.join("fonts.conf"), DISTRIBUTION_CONF).unwrap();
	fs::write(
		config.join("fontconfig/conf.d/50-user.conf"),
		"<dir>/opt/user-fonts</dir>",
	)
	.unwrap();
	fs::write(
		config.join("fontconfig/fonts.conf"),
		"<dir prefix=\"xdg\">more-fonts</dir>",
	)
	.unwrap();
	let lookup = vars(&[
		("FONTCONFIG_FILE", &root.join("fonts.conf")),
		("XDG_DATA_HOME", &data),
		("XDG_CONFIG_HOME", &config),
	]);
	assert_eq!(
		system_dirs(Some(Path::new("/home/u")), lookup),
		[
			PathBuf::from("/usr/share/fonts"),
			"/usr/local/share/fonts".into(),
			data.join("fonts"),
			"/home/u/.fonts".into(),
			"/opt/user-fonts".into(),
			data.join("more-fonts"),
		]
	);
}

#[test]
fn the_xdg_homes_default_to_the_home_directory() {
	let root = scratch("system-defaults");
	let home = root.join("home");
	fs::create_dir_all(home.join(".config/fontconfig")).unwrap();
	fs::write(root.join("fonts.conf"), DISTRIBUTION_CONF).unwrap();
	fs::write(
		home.join(".config/fontconfig/fonts.conf"),
		"<dir>/from-the-default-config-home</dir>",
	)
	.unwrap();
	// Relative XDG values are ignored, as the XDG specification asks.
	let lookup = vars(&[
		("FONTCONFIG_FILE", &root.join("fonts.conf")),
		("XDG_DATA_HOME", Path::new("relative/data")),
		("XDG_CONFIG_HOME", Path::new("relative/config")),
	]);
	assert_eq!(
		system_dirs(Some(&home), lookup),
		[
			PathBuf::from("/usr/share/fonts"),
			"/usr/local/share/fonts".into(),
			home.join(".local/share/fonts"),
			home.join(".fonts"),
			"/from-the-default-config-home".into(),
		]
	);
}

#[test]
fn without_a_home_only_absolute_directories_remain() {
	let root = scratch("system-homeless");
	fs::write(root.join("fonts.conf"), DISTRIBUTION_CONF).unwrap();
	let lookup = vars(&[("FONTCONFIG_FILE", &root.join("fonts.conf"))]);
	assert_eq!(
		system_dirs(None, lookup),
		["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from)
	);
}

#[test]
fn dangling_links_in_an_included_directory_are_skipped() {
	// Debian links conf.d entries to conf.avail; a removed package can leave
	// a link to nothing.
	let root = scratch("dangling");
	let conf_d = root.join("conf.d");
	fs::create_dir_all(&conf_d).unwrap();
	std::os::unix::fs::symlink(root.join("gone.conf"), conf_d.join("10-gone.conf")).unwrap();
	fs::write(conf_d.join("20-kept.conf"), "<dir>/kept</dir>").unwrap();
	fs::write(root.join("fonts.conf"), "<include>conf.d</include>").unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		[PathBuf::from("/kept")]
	);
}

#[test]
fn a_directory_included_twice_is_read_once() {
	let root = scratch("twice");
	let conf_d = root.join("conf.d");
	fs::create_dir_all(&conf_d).unwrap();
	fs::write(conf_d.join("10-a.conf"), "<dir>/a</dir>").unwrap();
	fs::write(
		root.join("fonts.conf"),
		"<include>conf.d</include><dir>/between</dir><include>conf.d/</include>",
	)
	.unwrap();
	assert_eq!(
		font_dirs(&root.join("fonts.conf"), &env()),
		["/a", "/between"].map(PathBuf::from)
	);
}
