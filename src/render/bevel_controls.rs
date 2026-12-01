//! The Settings window's switches and segmented controls drawn in the
//! bevelled look, from the colors `ui::bevel_controls` works out.
use super::{
	bevel::{glossy, relief},
	scene::{Rect, Scene},
};
use crate::ui::{
	bevel_controls::{Face, Segmented, Switch},
	metrics::Corner,
};

/// Draws a switch: its `track`, rounded into a pill, finished as `look`
/// says, and its round raised `knob`.
pub(crate) fn switch(p: &mut Scene, (track, knob): (Rect, Rect), look: &Switch, scale: usize) {
	let radius = track.3 / 2;
	match look.track {
		Face::Sunken(well) => relief(p, track, radius, well, scale),
		Face::Glossy { base, edge } => glossy(p, track, radius, (base, edge), scale),
	}
	relief(p, knob, knob.3 / 2, look.knob, scale);
}

/// Draws a segmented control's sunken `track` and its `chosen` segment's
/// glossy face. The labels are the caller's.
pub(crate) fn segmented(
	p: &mut Scene,
	(track, chosen): (Rect, Rect),
	look: &Segmented,
	scale: usize,
) {
	relief(p, track, Corner::Control.radius(scale), look.track, scale);
	glossy(p, chosen, Corner::Chip.radius(scale), look.chosen, scale);
}
