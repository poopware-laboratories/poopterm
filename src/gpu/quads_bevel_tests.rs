//! Tests that the bevelled chrome draws as quads exactly as software paints
//! it: its gradients' bands, glossy faces, reliefs and shadows, in a dark
//! and a light theme, at two scales.
use super::quads_chrome_tests::assert_draws_like_software;
use crate::{
	render::{bevel_scene_tests::chrome_scenes, painter::ButtonStyle, scene::Scene},
	theme::{Theme, ThemeKind},
	ui::bevel::Look,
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
