//! Built-in color themes and the xterm 256-color palette.
use std::env;

use crate::ui::contrast::{TEXT, luminance, readable};

// ---- Built-in themes --------------------------------------------------------

pub(crate) const DEFAULT_FG: u32 = 0xE8D5B0; // cream
pub(crate) const DEFAULT_BG: u32 = 0x24170B; // dark chocolate
pub(crate) const BORDER_COL: u32 = 0x7A4E1F; // caramel rim
pub(crate) const PALETTE: [u32; 8] = [
	0x1E1409, // black
	0xD9534F, // red
	0x8BC34A, // green
	0xE0B040, // yellow
	0x5C9BD6, // blue
	0xB06AC8, // magenta
	0x4FB6B0, // cyan
	0xE8D5B0, // white
];

/// Selected text's foreground and background, unless a program sets them.
pub(crate) const SELECTION_COLORS: (u32, u32) = (0x1E1E2E, 0x89B4FA);
/// The same on light themes, where the light blue would barely show.
pub(crate) const LIGHT_THEME_SELECTION_COLORS: (u32, u32) = (0xFFFFFF, 0x1E66F5);

#[derive(Clone, Copy)]
pub(crate) struct Theme {
	pub(crate) kind: ThemeKind,
	pub(crate) fg: u32,
	pub(crate) bg: u32,
	pub(crate) border: u32,
	pub(crate) palette: [u32; 8],
	/// Colors 8 to 15 as the theme publishes them; `None` derives them from
	/// xterm's (see [`bright_palette`]).
	pub(crate) bright: Option<[u32; 8]>,
	/// The cursor's color; `None` draws it in the text's color.
	pub(crate) cursor: Option<u32>,
	/// Selected text's foreground and background; `None` picks a readable
	/// default for the background.
	pub(crate) selection: Option<(u32, u32)>,
}

/// What a theme leaves to Poopterm: the Poop colors, xterm's brights, the
/// cursor in the text color and the default selection.
const UNSET: Theme = Theme {
	kind: ThemeKind::Poop,
	fg: DEFAULT_FG,
	bg: DEFAULT_BG,
	border: BORDER_COL,
	palette: PALETTE,
	bright: None,
	cursor: None,
	selection: None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemeKind {
	MacOsDark,
	MacOsLight,
	Nord,
	RosePine,
	RosePineMoon,
	RosePineDawn,
	CatppuccinLatte,
	CatppuccinFrappe,
	CatppuccinMacchiato,
	CatppuccinMocha,
	Bark,
	AmoledBlack,
	Poop,
	Dracula,
	Alucard,
	GruvboxDark,
	GruvboxLight,
	TokyoNight,
	TokyoNightStorm,
	TokyoNightLight,
	SolarizedDark,
	SolarizedLight,
	OneDark,
	OneHalfLight,
	KanagawaWave,
	KanagawaDragon,
	KanagawaLotus,
	EverforestDark,
	AyuDark,
	AyuMirage,
	AyuLight,
	Sonokai,
	NightOwl,
	LightOwl,
	Custom,
}

impl ThemeKind {
	pub(crate) fn parse(value: &str) -> Option<Self> {
		match value.trim().trim_matches('"').to_ascii_lowercase().as_str() {
			"darkmode" | "macos" | "mac" | "macos-dark" => Some(Self::MacOsDark),
			"light-mode" | "light mode" | "macos-light" | "light" => Some(Self::MacOsLight),
			"nord" => Some(Self::Nord),
			"rose-pine" | "rosepine" | "rose-pine-main" => Some(Self::RosePine),
			"rose-pine-moon" => Some(Self::RosePineMoon),
			"rose-pine-dawn" => Some(Self::RosePineDawn),
			"catppuccin" | "catppuccin-mocha" => Some(Self::CatppuccinMocha),
			"catppuccin-latte" => Some(Self::CatppuccinLatte),
			"catppuccin-frappe" => Some(Self::CatppuccinFrappe),
			"catppuccin-macchiato" => Some(Self::CatppuccinMacchiato),
			"bark" => Some(Self::Bark),
			"amoled-black" | "amoled" => Some(Self::AmoledBlack),
			"poop" => Some(Self::Poop),
			"dracula" => Some(Self::Dracula),
			"alucard" | "dracula-light" => Some(Self::Alucard),
			"gruvbox" | "gruvbox-dark" => Some(Self::GruvboxDark),
			"gruvbox-light" => Some(Self::GruvboxLight),
			"custom" => Some(Self::Custom),
			other => crate::theme_community::named(other).map(|entry| entry.kind),
		}
	}
	pub(crate) fn name(self) -> &'static str {
		match self {
			Self::MacOsDark => "darkmode",
			Self::MacOsLight => "light-mode",
			Self::Nord => "nord",
			Self::RosePine => "rose-pine",
			Self::RosePineMoon => "rose-pine-moon",
			Self::RosePineDawn => "rose-pine-dawn",
			Self::CatppuccinLatte => "catppuccin-latte",
			Self::CatppuccinFrappe => "catppuccin-frappe",
			Self::CatppuccinMacchiato => "catppuccin-macchiato",
			Self::CatppuccinMocha => "catppuccin-mocha",
			Self::Bark => "bark",
			Self::AmoledBlack => "amoled-black",
			Self::Poop => "poop",
			Self::Dracula => "dracula",
			Self::Alucard => "alucard",
			Self::GruvboxDark => "gruvbox-dark",
			Self::GruvboxLight => "gruvbox-light",
			Self::Custom => "custom",
			community => crate::theme_community::entry(community).map_or("poop", |entry| entry.name),
		}
	}
	pub(crate) fn next(self) -> Self {
		match self {
			Self::MacOsDark => Self::MacOsLight,
			Self::MacOsLight => Self::Nord,
			Self::Nord => Self::RosePine,
			Self::RosePine => Self::RosePineMoon,
			Self::RosePineMoon => Self::RosePineDawn,
			Self::RosePineDawn => Self::CatppuccinLatte,
			Self::CatppuccinLatte => Self::CatppuccinFrappe,
			Self::CatppuccinFrappe => Self::CatppuccinMacchiato,
			Self::CatppuccinMacchiato => Self::CatppuccinMocha,
			Self::CatppuccinMocha => Self::Bark,
			Self::Bark => Self::AmoledBlack,
			Self::AmoledBlack => Self::Dracula,
			Self::Dracula => Self::Alucard,
			Self::Alucard => Self::GruvboxDark,
			Self::GruvboxDark => Self::GruvboxLight,
			Self::GruvboxLight => Self::TokyoNight,
			Self::Poop => Self::MacOsDark,
			Self::Custom => Self::MacOsDark,
			community => crate::theme_community::after(community),
		}
	}
}

impl Theme {
	pub(crate) fn from_kind(kind: ThemeKind) -> Self {
		match kind {
			ThemeKind::MacOsDark => Self {
				kind,
				fg: 0xE6E6E6,
				bg: 0x1E1E1E,
				border: 0x3A3A3C,
				palette: [
					0x000000, 0xC23621, 0x25BC26, 0xADAD27, 0x492EE1, 0xD338D3, 0x33BBC8, 0xBBBBBB,
				],
				..UNSET
			},
			ThemeKind::MacOsLight => Self {
				kind,
				fg: 0x1D1D1F,
				bg: 0xF5F5F7,
				border: 0xD2D2D7,
				palette: [
					0x6E6E73, 0xC41E3A, 0x248A3D, 0x9A6700, 0x0066CC, 0x8944AB, 0x007A82, 0x1D1D1F,
				],
				..UNSET
			},
			ThemeKind::Nord => Self {
				kind,
				fg: 0xD8DEE9,
				bg: 0x2E3440,
				border: 0x434C5E,
				palette: [
					0x3B4252, 0xBF616A, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x88C0D0, 0xE5E9F0,
				],
				cursor: Some(0xD8DEE9),
				selection: Some((0xD8DEE9, 0x434C5E)),
				..UNSET
			},
			ThemeKind::RosePine => Self {
				kind,
				fg: 0xE0DEF4,
				bg: 0x191724,
				border: 0x26233A,
				palette: [
					0x26233A, 0xEB6F92, 0x31748F, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEBBCBA, 0xE0DEF4,
				],
				..UNSET
			},
			ThemeKind::RosePineMoon => Self {
				kind,
				fg: 0xE0DEF4,
				bg: 0x232136,
				border: 0x393552,
				palette: [
					0x393552, 0xEB6F92, 0x3E8FB0, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEA9A97, 0xE0DEF4,
				],
				..UNSET
			},
			ThemeKind::RosePineDawn => Self {
				kind,
				fg: 0x464261,
				bg: 0xFAF4ED,
				border: 0xF2E9E1,
				palette: [
					0xF2E9E1, 0xB4637A, 0x286983, 0xEA9D34, 0x56949F, 0x907AA9, 0xD7827E, 0x464261,
				],
				..UNSET
			},
			ThemeKind::CatppuccinLatte => Self {
				kind,
				fg: 0x4C4F69,
				bg: 0xEFF1F5,
				border: 0xCCD0DA,
				palette: [
					0x5C5F77, 0xD20F39, 0x40A02B, 0xDF8E1D, 0x1E66F5, 0xEA76CB, 0x179299, 0xACB0BE,
				],
				bright: Some([
					0x6C6F85, 0xD20F39, 0x40A02B, 0xDF8E1D, 0x1E66F5, 0xEA76CB, 0x179299, 0xBCC0CC,
				]),
				cursor: Some(0xDC8A78),
				..UNSET
			},
			ThemeKind::CatppuccinFrappe => Self {
				kind,
				fg: 0xC6D0F5,
				bg: 0x303446,
				border: 0x414559,
				palette: [
					0x51576D, 0xE78284, 0xA6D189, 0xE5C890, 0x8CAAEE, 0xCA9EE6, 0x81C8BE, 0xA5ADCE,
				],
				bright: Some([
					0x626880, 0xE78284, 0xA6D189, 0xE5C890, 0x8CAAEE, 0xCA9EE6, 0x81C8BE, 0xB5BFE2,
				]),
				cursor: Some(0xF2D5CF),
				..UNSET
			},
			ThemeKind::CatppuccinMacchiato => Self {
				kind,
				fg: 0xCAD3F5,
				bg: 0x24273A,
				border: 0x363A4F,
				palette: [
					0x494D64, 0xED8796, 0xA6DA95, 0xEED49F, 0x8AADF4, 0xF5BDE6, 0x8BD5CA, 0xA5ADCB,
				],
				bright: Some([
					0x5B6078, 0xED8796, 0xA6DA95, 0xEED49F, 0x8AADF4, 0xF5BDE6, 0x8BD5CA, 0xB8C0E0,
				]),
				cursor: Some(0xF4DBD6),
				..UNSET
			},
			ThemeKind::CatppuccinMocha => Self {
				kind,
				fg: 0xCDD6F4,
				bg: 0x1E1E2E,
				border: 0x45475A,
				palette: [
					0x45475A, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xA6ADC8,
				],
				bright: Some([
					0x585B70, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xBAC2DE,
				]),
				cursor: Some(0xF5E0DC),
				..UNSET
			},
			ThemeKind::Bark => Self {
				kind,
				fg: 0xD0D0D0,
				bg: 0x101010,
				border: 0x2B2B2B,
				palette: [
					0x101010, 0xAB4642, 0xA1B56C, 0xF7CA88, 0x7CAFC2, 0xBA8BAF, 0x86C1B9, 0xD0D0D0,
				],
				..UNSET
			},
			ThemeKind::AmoledBlack => Self {
				kind,
				fg: 0xE9E4D4,
				bg: 0x000000,
				border: 0x1B1B1B,
				palette: [
					0x121212, 0xFF5C57, 0x8CE88A, 0xF2C14E, 0xD4AF37, 0xC792EA, 0x6EDBD2, 0xE9E4D4,
				],
				..UNSET
			},
			ThemeKind::Poop => Self { kind, ..UNSET },
			ThemeKind::Dracula
			| ThemeKind::Alucard
			| ThemeKind::GruvboxDark
			| ThemeKind::GruvboxLight => crate::theme_more::theme(kind),
			ThemeKind::Custom => {
				let mut theme = Self::from_kind(ThemeKind::Poop);
				theme.kind = ThemeKind::Custom;
				theme
			}
			community => crate::theme_community::theme(community),
		}
	}

	pub(crate) fn load() -> Self {
		Self::load_for(None)
	}

	/// The theme to show for `appearance`, with the configured colors over
	/// it (see `theme_follow`).
	pub(crate) fn load_for(appearance: Option<crate::theme_follow::Appearance>) -> Self {
		let text = std::fs::read_to_string(crate::config::config_path()).unwrap_or_default();
		let env = env::var("POOPTERM_THEME").ok();
		Self::from_config(&text, env.as_deref(), appearance)
	}

	/// [`Self::load_for`] from the config file's `text` and the
	/// environment's `POOPTERM_THEME`.
	pub(crate) fn from_config(
		text: &str,
		env: Option<&str>,
		appearance: Option<crate::theme_follow::Appearance>,
	) -> Self {
		let value = |key: &str| crate::config::value(text, key);
		let (theme, light, dark) = (value("theme"), value("theme_light"), value("theme_dark"));
		let choices = crate::theme_follow::Choices {
			env,
			theme: theme.as_deref(),
			light: light.as_deref(),
			dark: dark.as_deref(),
		};
		let kind = crate::theme_follow::chosen(choices, appearance);
		let mut theme = Self::from_kind(kind);
		if kind == ThemeKind::AmoledBlack {
			return theme;
		}
		for (key, target) in [
			("foreground", &mut theme.fg),
			("background", &mut theme.bg),
			("border", &mut theme.border),
		] {
			if let Some(color) = value(key).and_then(|value| parse_color(&value)) {
				*target = color;
			}
		}
		theme.override_colors(|index| value(&format!("color{index}")).and_then(|v| parse_color(&v)));
		theme
	}

	/// Replaces the 16 ANSI colors `config` gives, by index: 0 to 7 in the
	/// palette, 8 to 15 in the brights (derived first when the theme has none).
	pub(crate) fn override_colors(&mut self, config: impl Fn(usize) -> Option<u32>) {
		for (index, color) in self.palette.iter_mut().enumerate() {
			if let Some(value) = config(index) {
				*color = value;
			}
		}
		for index in 0..8 {
			if let Some(value) = config(index + 8) {
				self.bright.get_or_insert(BRIGHT)[index] = value;
			}
		}
	}

	/// Colors 8 to 15: the theme's own, or else xterm's, made readable on a
	/// light background.
	pub(crate) fn bright_colors(&self) -> [u32; 8] {
		readable_brights(self.bright.unwrap_or(BRIGHT), self.fg, self.bg)
	}
}

pub(crate) fn parse_color(value: &str) -> Option<u32> {
	let value = value.trim().trim_matches('"');
	let value = value
		.strip_prefix('#')
		.or_else(|| value.strip_prefix("0x"))?;
	(value.len() == 6)
		.then(|| u32::from_str_radix(value, 16).ok())
		.flatten()
}

/// xterm's bright colors, 8 to 15, made for dark backgrounds.
const BRIGHT: [u32; 8] = [
	0x808080, 0xFF5555, 0x55FF55, 0xFFFF55, 0x5555FF, 0xFF55FF, 0x55FFFF, 0xFFFFFF,
];

/// Colors 8 to 15 for a theme drawn `fg` on `bg`: xterm's, except on a
/// background lighter than the text, where each is darkened (toward black,
/// which keeps its hue) only as far as it must to read as text.
#[cfg(test)]
pub(crate) fn bright_palette(fg: u32, bg: u32) -> [u32; 8] {
	readable_brights(BRIGHT, fg, bg)
}

/// `brights` as they are on a dark theme; on a light one, each darkened as
/// [`bright_palette`] does, so bold and bright text stays readable even when
/// a theme publishes brights as light as its normal colors.
pub(crate) fn readable_brights(brights: [u32; 8], fg: u32, bg: u32) -> [u32; 8] {
	if luminance(bg) <= luminance(fg) {
		return brights;
	}
	brights.map(|color| readable(color, 0x000000, &[bg], TEXT))
}

pub(crate) fn xterm_color(index: u8, palette: [u32; 8], bright: [u32; 8]) -> u32 {
	if index < 8 {
		return palette[index as usize];
	}
	if index < 16 {
		return bright[index as usize - 8];
	}
	if index < 232 {
		let n = index - 16;
		let component = |v: u8| if v == 0 { 0 } else { 55 + 40 * v as u32 };
		return (component(n / 36) << 16) | (component((n / 6) % 6) << 8) | component(n % 6);
	}
	let gray = 8 + 10 * (index as u32 - 232);
	(gray << 16) | (gray << 8) | gray
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::contrast::ratio as contrast_ratio;

	#[test]
	fn built_in_theme_foreground_background_meet_wcag_aa() {
		let kinds = [
			ThemeKind::MacOsDark,
			ThemeKind::MacOsLight,
			ThemeKind::Nord,
			ThemeKind::RosePine,
			ThemeKind::RosePineMoon,
			ThemeKind::RosePineDawn,
			ThemeKind::CatppuccinLatte,
			ThemeKind::CatppuccinFrappe,
			ThemeKind::CatppuccinMacchiato,
			ThemeKind::CatppuccinMocha,
			ThemeKind::Bark,
			ThemeKind::AmoledBlack,
			ThemeKind::Dracula,
			ThemeKind::Alucard,
			ThemeKind::GruvboxDark,
			ThemeKind::GruvboxLight,
			ThemeKind::TokyoNight,
			ThemeKind::TokyoNightStorm,
			ThemeKind::TokyoNightLight,
			ThemeKind::SolarizedDark,
			ThemeKind::SolarizedLight,
			ThemeKind::OneDark,
			ThemeKind::OneHalfLight,
			ThemeKind::KanagawaWave,
			ThemeKind::KanagawaDragon,
			ThemeKind::KanagawaLotus,
			ThemeKind::EverforestDark,
			ThemeKind::AyuDark,
			ThemeKind::AyuMirage,
			ThemeKind::AyuLight,
			ThemeKind::Sonokai,
			ThemeKind::NightOwl,
			ThemeKind::LightOwl,
			ThemeKind::Poop,
		];

		for kind in kinds {
			let theme = Theme::from_kind(kind);
			let ratio = contrast_ratio(theme.fg, theme.bg);
			assert!(
				ratio >= 4.5,
				"{} contrast is {ratio:.2}:1, below WCAG AA's 4.5:1",
				theme.kind.name()
			);
		}
	}

	#[test]
	fn nord_and_rose_pine_variants_match_their_palettes() {
		let variants = [
			(
				ThemeKind::Nord,
				"nord",
				0xD8DEE9,
				0x2E3440,
				0x434C5E,
				[
					0x3B4252, 0xBF616A, 0xA3BE8C, 0xEBCB8B, 0x81A1C1, 0xB48EAD, 0x88C0D0, 0xE5E9F0,
				],
			),
			(
				ThemeKind::RosePine,
				"rose-pine",
				0xE0DEF4,
				0x191724,
				0x26233A,
				[
					0x26233A, 0xEB6F92, 0x31748F, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEBBCBA, 0xE0DEF4,
				],
			),
			(
				ThemeKind::RosePineMoon,
				"rose-pine-moon",
				0xE0DEF4,
				0x232136,
				0x393552,
				[
					0x393552, 0xEB6F92, 0x3E8FB0, 0xF6C177, 0x9CCFD8, 0xC4A7E7, 0xEA9A97, 0xE0DEF4,
				],
			),
			(
				ThemeKind::RosePineDawn,
				"rose-pine-dawn",
				0x464261,
				0xFAF4ED,
				0xF2E9E1,
				[
					0xF2E9E1, 0xB4637A, 0x286983, 0xEA9D34, 0x56949F, 0x907AA9, 0xD7827E, 0x464261,
				],
			),
		];

		for (kind, name, fg, bg, border, palette) in variants {
			let theme = Theme::from_kind(kind);
			assert_eq!(theme.kind, kind);
			assert_eq!(kind.name(), name);
			assert_eq!(ThemeKind::parse(name), Some(kind));
			assert_eq!((theme.fg, theme.bg, theme.border), (fg, bg, border));
			assert_eq!(theme.palette, palette);
		}
	}

	#[test]
	fn canonical_theme_config_names_round_trip() {
		let themes = [
			(ThemeKind::MacOsDark, "darkmode"),
			(ThemeKind::MacOsLight, "light-mode"),
			(ThemeKind::Nord, "nord"),
			(ThemeKind::RosePine, "rose-pine"),
			(ThemeKind::RosePineMoon, "rose-pine-moon"),
			(ThemeKind::RosePineDawn, "rose-pine-dawn"),
			(ThemeKind::CatppuccinLatte, "catppuccin-latte"),
			(ThemeKind::CatppuccinFrappe, "catppuccin-frappe"),
			(ThemeKind::CatppuccinMacchiato, "catppuccin-macchiato"),
			(ThemeKind::CatppuccinMocha, "catppuccin-mocha"),
			(ThemeKind::Bark, "bark"),
			(ThemeKind::AmoledBlack, "amoled-black"),
			(ThemeKind::Poop, "poop"),
			(ThemeKind::Custom, "custom"),
		];
		for (kind, name) in themes {
			assert_eq!(kind.name(), name);
			assert_eq!(ThemeKind::parse(name), Some(kind));
		}
	}

	#[test]
	fn next_cycles_through_nord_and_every_rose_pine_variant() {
		assert_eq!(ThemeKind::MacOsLight.next(), ThemeKind::Nord);
		assert_eq!(ThemeKind::Nord.next(), ThemeKind::RosePine);
		assert_eq!(ThemeKind::RosePine.next(), ThemeKind::RosePineMoon);
		assert_eq!(ThemeKind::RosePineMoon.next(), ThemeKind::RosePineDawn);
		assert_eq!(ThemeKind::RosePineDawn.next(), ThemeKind::CatppuccinLatte);
		assert_eq!(ThemeKind::Poop.next(), ThemeKind::MacOsDark);
		assert_eq!(ThemeKind::Custom.next(), ThemeKind::MacOsDark);
	}

	#[test]
	fn theme_cycle_visits_every_builtin_theme_in_order_and_wraps() {
		let themes = [
			ThemeKind::MacOsDark,
			ThemeKind::MacOsLight,
			ThemeKind::Nord,
			ThemeKind::RosePine,
			ThemeKind::RosePineMoon,
			ThemeKind::RosePineDawn,
			ThemeKind::CatppuccinLatte,
			ThemeKind::CatppuccinFrappe,
			ThemeKind::CatppuccinMacchiato,
			ThemeKind::CatppuccinMocha,
			ThemeKind::Bark,
			ThemeKind::AmoledBlack,
			ThemeKind::Dracula,
			ThemeKind::Alucard,
			ThemeKind::GruvboxDark,
			ThemeKind::GruvboxLight,
			ThemeKind::TokyoNight,
			ThemeKind::TokyoNightStorm,
			ThemeKind::TokyoNightLight,
			ThemeKind::SolarizedDark,
			ThemeKind::SolarizedLight,
			ThemeKind::OneDark,
			ThemeKind::OneHalfLight,
			ThemeKind::KanagawaWave,
			ThemeKind::KanagawaDragon,
			ThemeKind::KanagawaLotus,
			ThemeKind::EverforestDark,
			ThemeKind::AyuDark,
			ThemeKind::AyuMirage,
			ThemeKind::AyuLight,
			ThemeKind::Sonokai,
			ThemeKind::NightOwl,
			ThemeKind::LightOwl,
			ThemeKind::Poop,
		];
		for (index, theme) in themes.iter().enumerate() {
			assert_eq!(theme.next(), themes[(index + 1) % themes.len()]);
		}
	}

	#[test]
	fn rose_pine_keeps_its_legacy_config_name() {
		assert_eq!(ThemeKind::parse("rosepine"), Some(ThemeKind::RosePine));
		assert_eq!(ThemeKind::parse("ROSE-PINE"), Some(ThemeKind::RosePine));
		assert_eq!(ThemeKind::parse(" \"NORD\" "), Some(ThemeKind::Nord));
		assert_eq!(
			ThemeKind::parse(" \"ROSE-PINE-MAIN\" "),
			Some(ThemeKind::RosePine)
		);
		assert_eq!(
			ThemeKind::parse(" \"ROSE-PINE-MOON\" "),
			Some(ThemeKind::RosePineMoon)
		);
		assert_eq!(
			ThemeKind::parse(" \"ROSE-PINE-DAWN\" "),
			Some(ThemeKind::RosePineDawn)
		);
		assert_eq!(
			ThemeKind::parse("rose-pine-moon"),
			Some(ThemeKind::RosePineMoon)
		);
		assert_eq!(
			ThemeKind::parse("rose-pine-dawn"),
			Some(ThemeKind::RosePineDawn)
		);
	}

	#[test]
	fn unknown_theme_and_rose_pine_names_are_rejected() {
		for name in ["nord-dark", "rose-pine-sunrise", "rose-pine-dusk"] {
			assert_eq!(ThemeKind::parse(name), None);
		}
	}

	#[test]
	fn theme_labels_and_catppuccin_palette_match_expected_values() {
		assert_eq!(ThemeKind::MacOsDark.name(), "darkmode");
		assert_eq!(ThemeKind::MacOsLight.name(), "light-mode");
		assert_eq!(ThemeKind::parse("macos-dark"), Some(ThemeKind::MacOsDark));
		assert_eq!(ThemeKind::parse("macos-light"), Some(ThemeKind::MacOsLight));

		let flavors = [
			(
				ThemeKind::CatppuccinLatte,
				0x4C4F69,
				0xEFF1F5,
				0xCCD0DA,
				[
					0x5C5F77, 0xD20F39, 0x40A02B, 0xDF8E1D, 0x1E66F5, 0xEA76CB, 0x179299, 0xACB0BE,
				],
			),
			(
				ThemeKind::CatppuccinFrappe,
				0xC6D0F5,
				0x303446,
				0x414559,
				[
					0x51576D, 0xE78284, 0xA6D189, 0xE5C890, 0x8CAAEE, 0xCA9EE6, 0x81C8BE, 0xA5ADCE,
				],
			),
			(
				ThemeKind::CatppuccinMacchiato,
				0xCAD3F5,
				0x24273A,
				0x363A4F,
				[
					0x494D64, 0xED8796, 0xA6DA95, 0xEED49F, 0x8AADF4, 0xF5BDE6, 0x8BD5CA, 0xA5ADCB,
				],
			),
			(
				ThemeKind::CatppuccinMocha,
				0xCDD6F4,
				0x1E1E2E,
				0x45475A,
				[
					0x45475A, 0xF38BA8, 0xA6E3A1, 0xF9E2AF, 0x89B4FA, 0xF5C2E7, 0x94E2D5, 0xA6ADC8,
				],
			),
		];
		for (kind, fg, bg, border, palette) in flavors {
			let theme = Theme::from_kind(kind);
			assert_eq!(
				(theme.fg, theme.bg, theme.border, theme.palette),
				(fg, bg, border, palette)
			);
		}
	}

	#[test]
	fn bark_theme_matches_its_terminal_colors() {
		assert_eq!(ThemeKind::parse("Bark"), Some(ThemeKind::Bark));
		assert_eq!(ThemeKind::Bark.name(), "bark");
		assert_eq!(ThemeKind::CatppuccinMocha.next(), ThemeKind::Bark);
		assert_eq!(ThemeKind::Bark.next(), ThemeKind::AmoledBlack);
		let theme = Theme::from_kind(ThemeKind::Bark);
		assert_eq!(theme.kind.name(), "bark");
		assert_eq!(
			(theme.fg, theme.bg, theme.border),
			(0xD0D0D0, 0x101010, 0x2B2B2B)
		);
		assert_eq!(
			theme.palette,
			[
				0x101010, 0xAB4642, 0xA1B56C, 0xF7CA88, 0x7CAFC2, 0xBA8BAF, 0x86C1B9, 0xD0D0D0,
			]
		);
	}

	const LIGHT: [ThemeKind; 11] = [
		ThemeKind::MacOsLight,
		ThemeKind::RosePineDawn,
		ThemeKind::CatppuccinLatte,
		ThemeKind::Alucard,
		ThemeKind::GruvboxLight,
		ThemeKind::TokyoNightLight,
		ThemeKind::SolarizedLight,
		ThemeKind::OneHalfLight,
		ThemeKind::KanagawaLotus,
		ThemeKind::AyuLight,
		ThemeKind::LightOwl,
	];
	const XTERM_BRIGHT: [u32; 8] = [
		0x808080, 0xFF5555, 0x55FF55, 0xFFFF55, 0x5555FF, 0xFF55FF, 0x55FFFF, 0xFFFFFF,
	];

	fn brights(kind: ThemeKind) -> [u32; 8] {
		let theme = Theme::from_kind(kind);
		bright_palette(theme.fg, theme.bg)
	}

	#[test]
	fn every_bright_color_reads_as_text_on_every_light_theme() {
		for kind in LIGHT {
			let bg = Theme::from_kind(kind).bg;
			for (index, color) in brights(kind).into_iter().enumerate() {
				let ratio = contrast_ratio(color, bg);
				assert!(
					ratio >= 4.5,
					"{} color {}: {color:06X} is {ratio:.2}:1",
					kind.name(),
					index + 8
				);
			}
		}
	}

	#[test]
	fn the_light_mode_prompt_green_is_readable_and_still_green() {
		// The bug: bright green 55FF55 on F5F5F7 was 1.2:1.
		let color = brights(ThemeKind::MacOsLight)[2];
		assert_eq!(color, 0x2B812B);
		let [red, green, blue] = [16, 8, 0].map(|shift| color >> shift & 0xFF);
		assert!(green > red && green > blue);
	}

	#[test]
	fn bright_colors_on_light_themes_keep_their_hue() {
		let channels = |color: u32| [16, 8, 0].map(|shift| color >> shift & 0xFF);
		// Which channels are the strongest, as a bit mask.
		let strongest = |color: u32| {
			let c = channels(color);
			let max = *c.iter().max().unwrap();
			c.iter()
				.fold(0, |mask, &v| mask << 1 | u8::from(max - v < 16))
		};
		for kind in LIGHT {
			for (index, (color, xterm)) in brights(kind).into_iter().zip(XTERM_BRIGHT).enumerate() {
				if index == 0 || index == 7 {
					continue; // Grays have no hue to keep.
				}
				assert_eq!(
					strongest(color),
					strongest(xterm),
					"{} {color:06X}",
					kind.name()
				);
			}
		}
	}

	#[test]
	fn bright_colors_darken_only_as_far_as_they_must() {
		let theme = Theme::from_kind(ThemeKind::MacOsLight);
		let brights = brights(ThemeKind::MacOsLight);
		// Bright blue already reads at 4.7:1 and is left alone.
		assert_eq!(brights[4], 0x5555FF);
		for (color, xterm) in brights.into_iter().zip(XTERM_BRIGHT) {
			if color != xterm {
				let ratio = contrast_ratio(color, theme.bg);
				assert!(
					ratio < 4.7,
					"{color:06X} is darker than needed: {ratio:.2}:1"
				);
			}
		}
	}

	#[test]
	fn dark_themes_keep_xterms_bright_colors() {
		let light = LIGHT.map(Some);
		let mut kind = ThemeKind::MacOsDark;
		loop {
			if !light.contains(&Some(kind)) {
				assert_eq!(brights(kind), XTERM_BRIGHT, "{}", kind.name());
			}
			kind = kind.next();
			if kind == ThemeKind::MacOsDark {
				break;
			}
		}
	}

	#[test]
	fn a_light_background_from_the_config_gets_readable_brights_too() {
		// A dark theme with `background = "#ffffff"` and a dark foreground.
		let brights = bright_palette(0x000000, 0xFFFFFF);
		assert!(brights.iter().all(|&c| contrast_ratio(c, 0xFFFFFF) >= 4.5));
		// Equal colors are not a light background.
		assert_eq!(bright_palette(0x777777, 0x777777), XTERM_BRIGHT);
	}

	#[test]
	fn only_colors_8_to_15_follow_the_bright_palette() {
		let palette = Theme::from_kind(ThemeKind::MacOsLight).palette;
		let bright = brights(ThemeKind::MacOsLight);
		assert_eq!(xterm_color(2, palette, bright), 0x248A3D);
		assert_eq!(xterm_color(8, palette, bright), bright[0]);
		assert_eq!(xterm_color(10, palette, bright), 0x2B812B);
		assert_eq!(xterm_color(15, palette, bright), bright[7]);
		// The 6x6x6 cube and the grays stay xterm's.
		assert_eq!(xterm_color(46, palette, bright), 0x00FF00);
		assert_eq!(xterm_color(255, palette, bright), 0xEEEEEE);
	}
}
