//! Popular community themes, one table row each: names, then colors as the
//! project publishes them. `theme_upstream_tests` holds the upstream values
//! under their own key names; [`crate::theme_credits`] names the authors.
//!
//! Where a project publishes a color with alpha (Tokyo Night's and Ayu's
//! text and selection), it is composited over the background here.
//!
//! The chrome derives its tabs, buttons and popovers from the text color, so
//! four themes whose body text is too faint for that draw text in a
//! stronger color of their own palette: `base1` (Solarized Dark), `base02`
//! (Solarized Light), `lotusInk2` (Kanagawa Lotus) and Ayu Light's text
//! color without its alpha. Borders are a quiet
//! surface color, chosen per theme.
use crate::theme::{Theme, ThemeKind};

/// One community theme.
pub(crate) struct Community {
	pub(crate) kind: ThemeKind,
	/// As `config.toml` writes it.
	pub(crate) name: &'static str,
	/// As the Settings picker shows it.
	pub(crate) label: &'static str,
	/// Another name `config.toml` may use, or empty.
	pub(crate) alias: &'static str,
	/// Foreground, background, border, cursor, selected text, selection.
	ui: [u32; 6],
	normal: [u32; 8],
	bright: [u32; 8],
}

/// In the order the theme cycle and the picker visit them.
#[rustfmt::skip]
pub(crate) const COMMUNITY: [Community; 17] = [
	Community { kind: ThemeKind::TokyoNight, name: "tokyo-night", label: "Tokyo Night", alias: "",
		ui: [0xA9B1D6, 0x1A1B26, 0x363B54, 0xC0CAF5, 0xA9B1D6, 0x2B2F41],
		normal: [0x363B54, 0xF7768E, 0x73DACA, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0x787C99],
		bright: [0x363B54, 0xF7768E, 0x73DACA, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xACB0D0] },
	Community { kind: ThemeKind::TokyoNightStorm, name: "tokyo-night-storm", label: "Tokyo Night Storm", alias: "",
		ui: [0xA9B1D6, 0x24283B, 0x414868, 0xC0CAF5, 0xA9B1D6, 0x373D5A],
		normal: [0x414868, 0xF7768E, 0x73DACA, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0x8089B3],
		bright: [0x414868, 0xF7768E, 0x73DACA, 0xE0AF68, 0x7AA2F7, 0xBB9AF7, 0x7DCFFF, 0xA9B1D6] },
	Community { kind: ThemeKind::TokyoNightLight, name: "tokyo-night-light", label: "Tokyo Night Light", alias: "",
		ui: [0x343B59, 0xE6E7ED, 0xC1C2C7, 0x363C4D, 0x343B59, 0xD7D9E1],
		normal: [0x343B58, 0x8C4351, 0x33635C, 0x8F5E15, 0x2959AA, 0x7B43BA, 0x006C86, 0x707280],
		bright: [0x343B58, 0x8C4351, 0x33635C, 0x8F5E15, 0x2959AA, 0x7B43BA, 0x006C86, 0x707280] },
	Community { kind: ThemeKind::SolarizedDark, name: "solarized-dark", label: "Solarized Dark", alias: "solarized",
		ui: [0x93A1A1, 0x002B36, 0x001F27, 0x93A1A1, 0x93A1A1, 0x073642],
		normal: [0x073642, 0xDC322F, 0x859900, 0xB58900, 0x268BD2, 0xD33682, 0x2AA198, 0xEEE8D5],
		bright: [0x002B36, 0xCB4B16, 0x586E75, 0x657B83, 0x839496, 0x6C71C4, 0x93A1A1, 0xFDF6E3] },
	Community { kind: ThemeKind::SolarizedLight, name: "solarized-light", label: "Solarized Light", alias: "",
		ui: [0x073642, 0xFDF6E3, 0xEEE8D5, 0x586E75, 0x073642, 0xEEE8D5],
		normal: [0x073642, 0xDC322F, 0x859900, 0xB58900, 0x268BD2, 0xD33682, 0x2AA198, 0xEEE8D5],
		bright: [0x002B36, 0xCB4B16, 0x586E75, 0x657B83, 0x839496, 0x6C71C4, 0x93A1A1, 0xFDF6E3] },
	Community { kind: ThemeKind::OneDark, name: "one-dark", label: "One Dark", alias: "",
		ui: [0xABB2BF, 0x282C34, 0x3A3E47, 0x5C6370, 0xABB2BF, 0x3E4452],
		normal: [0x2C323C, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2, 0x5C6370],
		bright: [0x3E4452, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2, 0xABB2BF] },
	Community { kind: ThemeKind::OneHalfLight, name: "one-half-light", label: "One Half Light", alias: "one-light",
		ui: [0x383A42, 0xFAFAFA, 0xD4D4D4, 0xBFCEFF, 0x383A42, 0xBFCEFF],
		normal: [0x383A42, 0xE45649, 0x50A14F, 0xC18401, 0x0184BC, 0xA626A4, 0x0997B3, 0xFAFAFA],
		bright: [0x4F525E, 0xE06C75, 0x98C379, 0xE5C07B, 0x61AFEF, 0xC678DD, 0x56B6C2, 0xFFFFFF] },
	Community { kind: ThemeKind::KanagawaWave, name: "kanagawa-wave", label: "Kanagawa Wave", alias: "kanagawa",
		ui: [0xDCD7BA, 0x1F1F28, 0x363646, 0xC8C093, 0xC8C093, 0x2D4F67],
		normal: [0x16161D, 0xC34043, 0x76946A, 0xC0A36E, 0x7E9CD8, 0x957FB8, 0x6A9589, 0xC8C093],
		bright: [0x727169, 0xE82424, 0x98BB6C, 0xE6C384, 0x7FB4CA, 0x938AA9, 0x7AA89F, 0xDCD7BA] },
	Community { kind: ThemeKind::KanagawaDragon, name: "kanagawa-dragon", label: "Kanagawa Dragon", alias: "",
		ui: [0xC5C9C5, 0x181616, 0x373636, 0xC8C093, 0xC8C093, 0x2D4F67],
		normal: [0x0D0C0C, 0xC4746E, 0x8A9A7B, 0xC4B28A, 0x8BA4B0, 0xA292A3, 0x8EA4A2, 0xC8C093],
		bright: [0xA6A69C, 0xE46876, 0x87A987, 0xE6C384, 0x7FB4CA, 0x938AA9, 0x7AA89F, 0xC5C9C5] },
	Community { kind: ThemeKind::KanagawaLotus, name: "kanagawa-lotus", label: "Kanagawa Lotus", alias: "",
		ui: [0x43436C, 0xF2ECBC, 0xE4D794, 0x43436C, 0x43436C, 0xC9CBD1],
		normal: [0x1F1F28, 0xC84053, 0x6F894E, 0x77713F, 0x4D699B, 0xB35B79, 0x597B75, 0x545464],
		bright: [0x8A8980, 0xD7474B, 0x6E915F, 0x836F4A, 0x6693BF, 0x624C83, 0x5E857A, 0x43436C] },
	Community { kind: ThemeKind::EverforestDark, name: "everforest-dark", label: "Everforest Dark", alias: "everforest",
		ui: [0xD3C6AA, 0x2D353B, 0x475258, 0xD3C6AA, 0xD3C6AA, 0x543A48],
		normal: [0x475258, 0xE67E80, 0xA7C080, 0xDBBC7F, 0x7FBBB3, 0xD699B6, 0x83C092, 0xD3C6AA],
		bright: [0x475258, 0xE67E80, 0xA7C080, 0xDBBC7F, 0x7FBBB3, 0xD699B6, 0x83C092, 0xD3C6AA] },
	Community { kind: ThemeKind::AyuDark, name: "ayu-dark", label: "Ayu Dark", alias: "ayu",
		ui: [0xBFBDB6, 0x10141C, 0x32353A, 0xE6B450, 0xBFBDB6, 0x193155],
		normal: [0x1B1F29, 0xF06B73, 0x70BF56, 0xFDB04C, 0x4FBFFF, 0xD0A1FF, 0x93E2C8, 0xC7C7C7],
		bright: [0x686868, 0xF07178, 0xAAD94C, 0xFFB454, 0x59C2FF, 0xD2A6FF, 0x95E6CB, 0xFFFFFF] },
	Community { kind: ThemeKind::AyuMirage, name: "ayu-mirage", label: "Ayu Mirage", alias: "",
		ui: [0xCCCAC2, 0x242936, 0x40444E, 0xFFCC66, 0xCCCAC2, 0x2B4768],
		normal: [0x171B24, 0xF28273, 0x87D96C, 0xFCCA60, 0x6ACDFF, 0xDDBBFF, 0x93E2C8, 0xC7C7C7],
		bright: [0x686868, 0xF28779, 0xD5FF80, 0xFFCD66, 0x73D0FF, 0xDFBFFF, 0x95E6CB, 0xFFFFFF] },
	Community { kind: ThemeKind::AyuLight, name: "ayu-light", label: "Ayu Light", alias: "",
		ui: [0x020A12, 0xFCFCFC, 0xEAEDEF, 0xF29718, 0x5C6166, 0xD7E4F6],
		normal: [0x000000, 0xF06B6C, 0x6CBF43, 0xE7A100, 0x21A1E2, 0xA176CB, 0x4ABC96, 0xC7C7C7],
		bright: [0x686868, 0xF07171, 0x86B300, 0xEBA400, 0x22A4E6, 0xA37ACC, 0x4CBF99, 0xD1D1D1] },
	Community { kind: ThemeKind::Sonokai, name: "sonokai", label: "Sonokai", alias: "",
		ui: [0xE2E2E3, 0x2C2E34, 0x414550, 0xE2E2E3, 0xE2E2E3, 0x414550],
		normal: [0x181819, 0xFC5D7C, 0x9ED072, 0xE7C664, 0x76CCE0, 0xB39DF3, 0xF39660, 0xE2E2E3],
		bright: [0x7F8490, 0xFC5D7C, 0x9ED072, 0xE7C664, 0x76CCE0, 0xB39DF3, 0xF39660, 0xE2E2E3] },
	Community { kind: ThemeKind::NightOwl, name: "night-owl", label: "Night Owl", alias: "",
		ui: [0xD6DEEB, 0x011627, 0x5F7E97, 0x80A4C2, 0xD6DEEB, 0x1D3B53],
		normal: [0x011627, 0xEF5350, 0x22DA6E, 0xC5E478, 0x82AAFF, 0xC792EA, 0x21C7A8, 0xFFFFFF],
		bright: [0x575656, 0xEF5350, 0x22DA6E, 0xFFEB95, 0x82AAFF, 0xC792EA, 0x7FDBCA, 0xFFFFFF] },
	Community { kind: ThemeKind::LightOwl, name: "light-owl", label: "Light Owl", alias: "night-owl-light",
		ui: [0x403F53, 0xFBFBFB, 0xD9D9D9, 0x90A7B2, 0x403F53, 0xE0E0E0],
		normal: [0x403F53, 0xDE3D3B, 0x08916A, 0xE0AF02, 0x288ED7, 0xD6438A, 0x2AA298, 0x93A1A1],
		bright: [0x403F53, 0xDE3D3B, 0x08916A, 0xDAAA01, 0x288ED7, 0xD6438A, 0x2AA298, 0x93A1A1] },
];

/// The theme `name` (lower case) or its alias means.
pub(crate) fn named(name: &str) -> Option<&'static Community> {
	COMMUNITY
		.iter()
		.find(|entry| !name.is_empty() && (entry.name == name || entry.alias == name))
}

/// The row for `kind`, if it is a community theme.
pub(crate) fn entry(kind: ThemeKind) -> Option<&'static Community> {
	COMMUNITY.iter().find(|entry| entry.kind == kind)
}

/// The community theme after `kind`; after the last one comes Poop.
pub(crate) fn after(kind: ThemeKind) -> ThemeKind {
	let mut rest = COMMUNITY.iter().skip_while(|entry| entry.kind != kind);
	rest.nth(1).map_or(ThemeKind::Poop, |entry| entry.kind)
}

/// The built-in theme for a community `kind`; Poop's colors for any other.
pub(crate) fn theme(kind: ThemeKind) -> Theme {
	let Some(entry) = entry(kind) else {
		return Theme::from_kind(ThemeKind::Poop);
	};
	let [fg, bg, border, cursor, selected, selection] = entry.ui;
	Theme {
		kind,
		fg,
		bg,
		border,
		palette: entry.normal,
		bright: Some(entry.bright),
		cursor: Some(cursor),
		selection: Some((selected, selection)),
	}
}
