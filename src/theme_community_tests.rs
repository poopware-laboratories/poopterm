//! The community themes: their colors against what each project publishes,
//! their names, contrast under both chrome looks, credits and notices.
use crate::{
	theme::{Theme, ThemeKind, xterm_color},
	theme_community::{COMMUNITY, named},
	theme_upstream_tests::UPSTREAM,
	ui::{
		bevel::{bar_light, gloss, gloss_base},
		chrome_colors::{chrome_colors, is_dark},
		contrast::{TEXT, luminance, ratio},
	},
};

/// Config name and picker label of each community theme, in cycle order.
const NAMES: [(ThemeKind, &str, &str); 17] = [
	(ThemeKind::TokyoNight, "tokyo-night", "Tokyo Night"),
	(
		ThemeKind::TokyoNightStorm,
		"tokyo-night-storm",
		"Tokyo Night Storm",
	),
	(
		ThemeKind::TokyoNightLight,
		"tokyo-night-light",
		"Tokyo Night Light",
	),
	(ThemeKind::SolarizedDark, "solarized-dark", "Solarized Dark"),
	(
		ThemeKind::SolarizedLight,
		"solarized-light",
		"Solarized Light",
	),
	(ThemeKind::OneDark, "one-dark", "One Dark"),
	(ThemeKind::OneHalfLight, "one-half-light", "One Half Light"),
	(ThemeKind::KanagawaWave, "kanagawa-wave", "Kanagawa Wave"),
	(
		ThemeKind::KanagawaDragon,
		"kanagawa-dragon",
		"Kanagawa Dragon",
	),
	(ThemeKind::KanagawaLotus, "kanagawa-lotus", "Kanagawa Lotus"),
	(
		ThemeKind::EverforestDark,
		"everforest-dark",
		"Everforest Dark",
	),
	(ThemeKind::AyuDark, "ayu-dark", "Ayu Dark"),
	(ThemeKind::AyuMirage, "ayu-mirage", "Ayu Mirage"),
	(ThemeKind::AyuLight, "ayu-light", "Ayu Light"),
	(ThemeKind::Sonokai, "sonokai", "Sonokai"),
	(ThemeKind::NightOwl, "night-owl", "Night Owl"),
	(ThemeKind::LightOwl, "light-owl", "Light Owl"),
];

/// Shorter or other-spelled names a config may use.
const ALIASES: [(&str, ThemeKind); 6] = [
	("solarized", ThemeKind::SolarizedDark),
	("one-light", ThemeKind::OneHalfLight),
	("kanagawa", ThemeKind::KanagawaWave),
	("everforest", ThemeKind::EverforestDark),
	("ayu", ThemeKind::AyuDark),
	("night-owl-light", ThemeKind::LightOwl),
];

const LIGHT: [ThemeKind; 6] = [
	ThemeKind::TokyoNightLight,
	ThemeKind::SolarizedLight,
	ThemeKind::OneHalfLight,
	ThemeKind::KanagawaLotus,
	ThemeKind::AyuLight,
	ThemeKind::LightOwl,
];

fn themes() -> impl Iterator<Item = Theme> {
	NAMES.into_iter().map(|(kind, ..)| Theme::from_kind(kind))
}

#[test]
fn every_color_matches_the_upstream_definition() {
	for upstream in &UPSTREAM {
		let theme = Theme::from_kind(upstream.kind);
		let (name, from) = (upstream.kind.name(), upstream.from);
		let colors = upstream.colors.map(|(_, color)| color);
		assert_eq!(theme.kind, upstream.kind);
		assert_eq!(theme.fg, colors[0], "{name} foreground, {from}");
		assert_eq!(theme.bg, colors[1], "{name} background, {from}");
		assert_eq!(theme.cursor, Some(colors[2]), "{name} cursor, {from}");
		assert_eq!(
			theme.selection,
			Some((colors[3], colors[4])),
			"{name} selection, {from}"
		);
		let bright = theme.bright.expect(name);
		for index in 0..8 {
			assert_eq!(
				theme.palette[index],
				colors[5 + index],
				"{name} {}, {from}",
				upstream.colors[5 + index].0
			);
			assert_eq!(
				bright[index],
				colors[13 + index],
				"{name} {}, {from}",
				upstream.colors[13 + index].0
			);
		}
	}
}

#[test]
fn the_upstream_fixtures_cover_every_community_theme() {
	let fixtures: Vec<_> = UPSTREAM.iter().map(|upstream| upstream.kind).collect();
	let table: Vec<_> = COMMUNITY.iter().map(|entry| entry.kind).collect();
	let listed: Vec<_> = NAMES.iter().map(|&(kind, ..)| kind).collect();
	assert_eq!(fixtures, listed);
	assert_eq!(table, listed);
}

#[test]
fn names_round_trip_and_labels_read_as_the_projects_do() {
	for (kind, name, label) in NAMES {
		assert_eq!(kind.name(), name);
		assert_eq!(ThemeKind::parse(name), Some(kind), "{name}");
		assert_eq!(named(name).map(|entry| entry.label), Some(label));
		let shouted = format!(" \"{}\" ", name.to_ascii_uppercase());
		assert_eq!(ThemeKind::parse(&shouted), Some(kind), "{shouted}");
	}
}

#[test]
fn aliases_parse_but_are_written_back_as_the_full_name() {
	for (alias, kind) in ALIASES {
		assert_eq!(ThemeKind::parse(alias), Some(kind), "{alias}");
		assert_ne!(kind.name(), alias);
	}
}

#[test]
fn no_two_themes_answer_to_one_name() {
	let mut seen = Vec::new();
	for entry in &COMMUNITY {
		for name in [entry.name, entry.alias] {
			if !name.is_empty() {
				assert!(!seen.contains(&name), "{name}");
				seen.push(name);
			}
		}
	}
}

#[test]
fn near_misses_and_empty_names_are_no_theme() {
	for name in [
		"",
		"\"\"",
		"tokyo",
		"tokyonight",
		"solarized-dim",
		"one-half-dark",
		"kanagawa-paper",
		"ayu-night",
		"monokai",
		"owl",
	] {
		assert_eq!(ThemeKind::parse(name), None, "{name:?}");
		assert!(named(name).is_none(), "{name:?}");
	}
}

#[test]
fn the_cycle_runs_through_them_between_gruvbox_and_poop() {
	assert_eq!(ThemeKind::GruvboxLight.next(), NAMES[0].0);
	for pair in NAMES.windows(2) {
		assert_eq!(pair[0].0.next(), pair[1].0, "{}", pair[0].1);
	}
	assert_eq!(ThemeKind::LightOwl.next(), ThemeKind::Poop);
}

#[test]
fn text_and_selected_text_meet_wcag_aa() {
	for theme in themes() {
		let name = theme.kind.name();
		let text = ratio(theme.fg, theme.bg);
		assert!(text >= TEXT, "{name} text: {text:.2}");
		let (fg, bg) = theme.selection.expect(name);
		let selected = ratio(fg, bg);
		assert!(selected >= TEXT, "{name} selection: {selected:.2}");
	}
}

#[test]
fn cursor_selection_and_border_show_against_the_background() {
	for theme in themes() {
		let name = theme.kind.name();
		assert_ne!(theme.cursor, Some(theme.bg), "{name} cursor");
		assert_ne!(theme.selection.map(|(_, bg)| bg), Some(theme.bg), "{name}");
		assert_ne!(theme.border, theme.bg, "{name} border");
		assert!(
			ratio(theme.border, theme.bg) < ratio(theme.fg, theme.bg),
			"{name}: the border outshouts the text"
		);
	}
}

#[test]
fn exactly_the_light_ones_have_a_light_background() {
	for theme in themes() {
		let light = luminance(theme.bg) > luminance(theme.fg);
		assert_eq!(light, LIGHT.contains(&theme.kind), "{}", theme.kind.name());
		assert_eq!(is_dark(&theme), !light);
	}
}

#[test]
fn dark_ones_draw_their_published_brights_unchanged() {
	for theme in themes().filter(is_dark) {
		assert_eq!(
			Some(theme.bright_colors()),
			theme.bright,
			"{}",
			theme.kind.name()
		);
	}
}

#[test]
fn light_ones_darken_brights_until_they_read() {
	for kind in LIGHT {
		let theme = Theme::from_kind(kind);
		for index in 8..16 {
			let color = xterm_color(index, theme.palette, theme.bright_colors());
			let contrast = ratio(color, theme.bg);
			assert!(contrast >= TEXT, "{} {index}: {contrast:.2}", kind.name());
		}
	}
}

#[test]
fn chrome_text_reads_on_flat_and_bevelled_bars() {
	for theme in themes() {
		let name = theme.kind.name();
		let colors = chrome_colors(&theme);
		let light = bar_light(colors.chrome, is_dark(&theme));
		let flat = ratio(colors.muted, colors.chrome);
		assert!(flat >= TEXT, "{name} flat: {flat:.2}");
		// The bevelled face shades away from the text, so it reads as well.
		for face in [light.top, light.bottom] {
			let lit = ratio(colors.muted, face);
			assert!(lit >= flat - 0.01, "{name} bevel: {lit:.2} < {flat:.2}");
		}
	}
}

#[test]
fn bevelled_active_tabs_carry_white_text() {
	for theme in themes() {
		let colors = chrome_colors(&theme);
		let base = gloss_base(colors.chrome, colors.accent);
		let name = theme.kind.name();
		assert!(ratio(0xFFFFFF, base) >= TEXT, "{name}");
		assert!(ratio(0xFFFFFF, gloss(base, 0, 100)) >= 3.0, "{name} sheen");
		// The accent still tints the face rather than falling to black.
		assert_ne!(base, 0x000000, "{name}");
	}
}

#[test]
fn config_picks_them_and_may_still_recolor_them() {
	let theme = Theme::from_config("theme = \"kanagawa\"\n", None, None);
	assert_eq!(theme.kind, ThemeKind::KanagawaWave);
	assert_eq!(theme.bg, 0x1F1F28);

	let config = "theme = \"ayu-light\"\nbackground = \"#ffffff\"\ncolor1 = \"#aa0000\"\n";
	let theme = Theme::from_config(config, None, None);
	assert_eq!((theme.bg, theme.palette[1]), (0xFFFFFF, 0xAA0000));
	assert_eq!(theme.palette[2], 0x6CBF43);

	let theme = Theme::from_config("color9 = \"#010203\"\n", Some("night-owl"), None);
	assert_eq!(theme.kind, ThemeKind::NightOwl);
	let bright = theme.bright.unwrap();
	assert_eq!((bright[1], bright[2]), (0x010203, 0x22DA6E));
}

#[test]
fn each_is_credited_to_its_authors_under_mit() {
	for (kind, author, repo) in [
		(
			ThemeKind::TokyoNight,
			"Enkia",
			"enkia/tokyo-night-vscode-theme",
		),
		(
			ThemeKind::SolarizedDark,
			"Ethan Schoonover",
			"altercation/solarized",
		),
		(ThemeKind::OneDark, "Joshua Dick", "joshdick/onedark.vim"),
		(ThemeKind::OneHalfLight, "Son A. Pham", "sonph/onehalf"),
		(
			ThemeKind::KanagawaWave,
			"Tommaso Laurenzi",
			"rebelot/kanagawa.nvim",
		),
		(ThemeKind::EverforestDark, "sainnhe", "sainnhe/everforest"),
		(
			ThemeKind::AyuDark,
			"Konstantin Pschera & Ike Kurghinyan",
			"ayu-theme/vscode-ayu",
		),
		(ThemeKind::Sonokai, "sainnhe", "sainnhe/sonokai"),
		(
			ThemeKind::NightOwl,
			"Sarah Drasner",
			"sdras/night-owl-vscode-theme",
		),
	] {
		let credit = kind.credit();
		assert_eq!((credit.author, credit.license), (author, "MIT"));
		assert_eq!(credit.source, format!("github.com/{repo}"));
	}
}

#[test]
fn credits_point_at_the_repository_the_values_came_from() {
	for upstream in &UPSTREAM {
		let source = upstream.kind.credit().source;
		assert!(
			upstream.from.starts_with(source),
			"{}: {source} vs {}",
			upstream.kind.name(),
			upstream.from
		);
	}
}

#[test]
fn the_notices_carry_each_projects_copyright_and_the_mit_text() {
	let notices = include_str!("../THIRD_PARTY_NOTICES");
	for copyright in [
		"Copyright (c) 2018-present Enkia",
		"Copyright (c) 2011 Ethan Schoonover",
		"Copyright (c) 2015 Joshua Dick",
		"Copyright (c) 2019 Son A. Pham",
		"Copyright (c) 2021 Tommaso Laurenzi",
		"Copyright (c) 2019 sainnhe",
		"Copyright (c) Konstantin Pschera",
		"Copyright (c) 2016 Ike Kurghinyan",
		"Copyright (c) 2020 sainnhe",
		"Copyright (c) 2018 Sarah Drasner",
	] {
		assert!(notices.contains(copyright), "{copyright}");
	}
	for entry in &COMMUNITY {
		let url = format!("https://{}", entry.kind.credit().source);
		assert!(notices.contains(&url), "{url}");
	}
}

#[test]
fn the_configuration_guide_names_every_theme_and_source() {
	let guide = include_str!("../docs/configuration.md");
	for entry in &COMMUNITY {
		assert!(
			guide.contains(&format!("`{}`", entry.name)),
			"{}",
			entry.name
		);
		assert!(guide.contains(entry.kind.credit().source), "{}", entry.name);
	}
}
