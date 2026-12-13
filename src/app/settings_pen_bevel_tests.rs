//! Tests of the Settings switches and segmented controls under the bevelled
//! look: they draw what `render::bevel_controls` draws, in the same boxes,
//! with the same labels and keyboard focus as the flat look, which itself
//! stays as it was.
use super::{
	settings_pen::{knob_rect, segment_rect, segmented_rect, switch_hit, switch_rect},
	settings_pen_tests::{inside, record, texts},
};
use crate::{
	render::{
		bevel_controls,
		painter::ButtonStyle,
		scene::{Command, Rect, Scene},
	},
	ui::{
		bevel::Look,
		bevel_controls::{Palette, segmented, switch},
	},
};

const LABELS: [&str; 2] = ["Flat", "Bevel"];

fn bevel(style: ButtonStyle) -> ButtonStyle {
	ButtonStyle {
		look: Look::Bevel,
		..style
	}
}

/// The colors the pen in `settings_pen_tests::record` draws with.
fn palette(style: ButtonStyle) -> Palette {
	Palette {
		background: style.background,
		border: style.border,
		accent: style.accent,
		fg: 0xeeeeee,
	}
}

/// What paints: every command but text and focus marks.
fn shapes(commands: &[Command]) -> Vec<Command> {
	let shape = |command: &&Command| !matches!(command, Command::Text { .. } | Command::Focusable(_));
	commands.iter().filter(shape).cloned().collect()
}

fn focusables(commands: &[Command]) -> Vec<Rect> {
	let focus = |command: &Command| match *command {
		Command::Focusable(rect) => Some(rect),
		_ => None,
	};
	commands.iter().filter_map(focus).collect()
}

fn bounds(command: &Command) -> Rect {
	match *command {
		Command::Rect(rect, _) | Command::RoundRect(rect, ..) => rect,
		ref other => panic!("not a shape: {other:?}"),
	}
}

fn bands(commands: &[Command]) -> usize {
	commands
		.iter()
		.filter(|command| matches!(command, Command::Rect(..)))
		.count()
}

#[test]
fn the_knob_sits_two_pixels_in_from_the_left_end_or_the_right_when_on() {
	for s in [1, 2] {
		let track = switch_rect(900 * s, 200, s);
		let (x, y, w, _) = track;
		assert_eq!(
			knob_rect(track, false, s),
			(x + 2 * s, y + 2 * s, 16 * s, 16 * s)
		);
		assert_eq!(
			knob_rect(track, true, s),
			(x + w - 18 * s, y + 2 * s, 16 * s, 16 * s)
		);
	}
}

#[test]
fn a_bevelled_switch_draws_what_the_bevelled_controls_draw() {
	for scale in [1, 2] {
		for on in [false, true] {
			let commands = record(scale, |pen, p, style| pen.switch(p, bevel(style), 200, on));
			let mut direct = Scene::new(900 * scale, 600 * scale);
			let style = bevel(ButtonStyle {
				scale,
				..super::settings_pen_tests::STYLE
			});
			let track = switch_rect(900 * scale, 200, scale);
			let rects = (track, knob_rect(track, on, scale));
			bevel_controls::switch(&mut direct, rects, &switch(palette(style), on), scale);
			assert_eq!(shapes(&commands), direct.commands, "x{scale} on {on}");
		}
	}
}

#[test]
fn a_bevelled_switch_paints_only_inside_its_track() {
	for scale in [1, 2] {
		for on in [false, true] {
			let commands = record(scale, |pen, p, style| pen.switch(p, bevel(style), 200, on));
			let track = switch_rect(900 * scale, 200, scale);
			for shape in shapes(&commands) {
				let (x, y, w, h) = bounds(&shape);
				assert!(inside((x, y), track), "x{scale} {shape:?}");
				assert!(inside((x + w - 1, y + h - 1), track), "x{scale} {shape:?}");
			}
		}
	}
}

#[test]
fn the_switch_keeps_its_click_area_for_focus_in_either_look() {
	for look in [Look::Flat, Look::Bevel] {
		let commands = record(1, |pen, p, style| {
			pen.switch(p, ButtonStyle { look, ..style }, 200, true)
		});
		assert_eq!(focusables(&commands), [switch_hit(900, 200, 1)], "{look:?}");
		assert!(texts(&commands).is_empty(), "{look:?}");
	}
}

#[test]
fn the_flat_switch_stays_two_flat_pills_and_the_bevel_shades_in_bands() {
	let flat = record(1, |pen, p, style| pen.switch(p, style, 200, false));
	assert_eq!(bands(&flat), 0);
	assert_eq!(shapes(&flat).len(), 2);
	let lit = record(1, |pen, p, style| pen.switch(p, bevel(style), 200, false));
	assert!(bands(&lit) > 0);
}

#[test]
fn a_bevelled_segmented_control_draws_what_the_bevelled_controls_draw() {
	for scale in [1, 2] {
		for selected in [0, 1] {
			let commands = record(scale, |pen, p, style| {
				pen.segmented(p, bevel(style), 200, &LABELS, selected)
			});
			let mut direct = Scene::new(900 * scale, 600 * scale);
			let style = bevel(ButtonStyle {
				scale,
				..super::settings_pen_tests::STYLE
			});
			let rects = (
				segmented_rect(900 * scale, 200, scale),
				segment_rect(900 * scale, 200, scale, selected, 2),
			);
			bevel_controls::segmented(&mut direct, rects, &segmented(palette(style)), scale);
			assert_eq!(shapes(&commands), direct.commands, "x{scale} #{selected}");
		}
	}
}

#[test]
fn bevelled_segments_keep_the_flat_labels_places_and_focus() {
	for scale in [1, 2] {
		let draw = |look| {
			record(scale, |pen, p, style| {
				pen.segmented(p, ButtonStyle { look, ..style }, 200, &LABELS, 1)
			})
		};
		let (flat, lit) = (draw(Look::Flat), draw(Look::Bevel));
		assert_eq!(texts(&flat), texts(&lit), "x{scale}");
		assert_eq!(focusables(&flat), focusables(&lit), "x{scale}");
	}
}

#[test]
fn the_chosen_label_reads_on_the_gloss_and_the_others_on_the_well() {
	for selected in [0, 1] {
		let commands = record(1, |pen, p, style| {
			pen.segmented(p, bevel(style), 200, &LABELS, selected)
		});
		let colors: Vec<u32> = commands
			.iter()
			.filter_map(|command| match command {
				Command::Text { color, .. } => Some(*color),
				_ => None,
			})
			.collect();
		let look = segmented(palette(bevel(super::settings_pen_tests::STYLE)));
		assert_eq!(colors[selected], look.chosen_ink, "#{selected}");
		assert_eq!(colors[1 - selected], look.ink, "#{selected}");
	}
}

#[test]
fn a_bevelled_segmented_control_paints_only_inside_its_track() {
	for scale in [1, 2] {
		let commands = record(scale, |pen, p, style| {
			pen.segmented(p, bevel(style), 200, &LABELS, 0)
		});
		let track = segmented_rect(900 * scale, 200, scale);
		for shape in shapes(&commands) {
			let (x, y, w, h) = bounds(&shape);
			assert!(inside((x, y), track) && inside((x + w - 1, y + h - 1), track));
		}
	}
}

#[test]
fn a_bevelled_control_with_nothing_selected_is_only_its_well() {
	for scale in [1, 2] {
		for selected in [LABELS.len(), usize::MAX] {
			let commands = record(scale, |pen, p, style| {
				pen.segmented(p, bevel(style), 200, &LABELS, selected)
			});
			let style = bevel(ButtonStyle {
				scale,
				..super::settings_pen_tests::STYLE
			});
			let look = segmented(palette(style));
			let mut well = Scene::new(900 * scale, 600 * scale);
			let track = segmented_rect(900 * scale, 200, scale);
			let radius = crate::ui::metrics::Corner::Control.radius(scale);
			crate::render::bevel::relief(&mut well, track, radius, look.track, scale);
			assert_eq!(shapes(&commands), well.commands, "x{scale} #{selected}");
			assert_eq!(texts(&commands).len(), LABELS.len());
			assert_eq!(focusables(&commands).len(), LABELS.len());
		}
	}
}
