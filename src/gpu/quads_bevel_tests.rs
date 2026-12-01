//! Tests that the bevelled chrome draws as quads exactly as software paints
//! it: its gradients' bands, glossy faces, reliefs and shadows, in a dark
//! and a light theme, at two scales, and the Settings switches and
//! segmented controls.
use super::quads_chrome_tests::assert_draws_like_software;
use crate::{
	render::{bevel_controls, bevel_scene_tests::chrome_scenes, painter::ButtonStyle, scene::Scene},
	theme::{Theme, ThemeKind},
	ui::{
		bevel::Look,
		bevel_controls::{Palette, segmented, switch},
	},
};

#[test]
fn bevelled_chrome_draws_as_quads_as_software_paints_it() {
	for kind in [ThemeKind::Poop, ThemeKind::MacOsLight] {
		let theme = Theme::from_kind(kind);
		for scale in [1, 2] {
			for (what, scene, _) in chrome_scenes(&theme, scale, Look::Bevel) {
				assert_draws_like_software(&scene, &format!("{kind:?} x{scale} {what}"));
			}
		}
	}
}

#[test]
fn bevelled_settings_buttons_draw_as_quads_as_software_paints_them() {
	for (background, border) in [(0x1e1e2e, 0x9090a0), (0xf4f4f6, 0xc0c0c8)] {
		for scale in [1, 2] {
			let style = ButtonStyle {
				scale,
				background,
				border,
				accent: 0x3060ff,
				look: Look::Bevel,
			};
			let mut scene = Scene::new(120 * scale, 60 * scale);
			scene.fill(background);
			scene.button((4 * scale, 4 * scale, 80 * scale, 32 * scale), style, false);
			scene.button((4 * scale, 40 * scale, 30 * scale, 16 * scale), style, true);
			let what = format!("{background:06x} x{scale}");
			assert_draws_like_software(&scene, &what);
		}
	}
}

/// The Settings window's colors in `theme`, as the window draws them.
fn palette(theme: &Theme) -> Palette {
	Palette {
		background: theme.bg,
		border: theme.border,
		accent: theme.palette[4],
		fg: theme.fg,
	}
}

#[test]
fn bevelled_switches_draw_as_quads_as_software_paints_them() {
	for kind in [ThemeKind::Poop, ThemeKind::MacOsLight] {
		let theme = Theme::from_kind(kind);
		for scale in [1, 2] {
			for on in [false, true] {
				let s = scale;
				let mut scene = Scene::new(60 * s, 40 * s);
				scene.fill(theme.bg);
				let track = (10 * s, 10 * s, 34 * s, 20 * s);
				let left = if on { 24 * s } else { 12 * s };
				let knob = (left, 12 * s, 16 * s, 16 * s);
				let look = switch(palette(&theme), on);
				bevel_controls::switch(&mut scene, (track, knob), &look, s);
				assert_draws_like_software(&scene, &format!("{kind:?} x{s} on {on}"));
			}
		}
	}
}

#[test]
fn bevelled_segmented_controls_draw_as_quads_as_software_paints_them() {
	for kind in [ThemeKind::Poop, ThemeKind::MacOsLight] {
		let theme = Theme::from_kind(kind);
		for scale in [1, 2] {
			let s = scale;
			let mut scene = Scene::new(180 * s, 40 * s);
			scene.fill(theme.bg);
			let rects = (
				(10 * s, 6 * s, 156 * s, 28 * s),
				(88 * s, 8 * s, 76 * s, 24 * s),
			);
			let look = segmented(palette(&theme));
			bevel_controls::segmented(&mut scene, rects, &look, s);
			assert_draws_like_software(&scene, &format!("{kind:?} x{s}"));
		}
	}
}
