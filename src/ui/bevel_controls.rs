//! The Settings window's switches and segmented controls in the bevelled
//! look: tracks sunk into the page, raised knobs, and glossy accent faces
//! for what is on or chosen. Pure colors; drawing is
//! `render::bevel_controls`.
use super::{
	bevel::{Relief, dark, gloss, gloss_base, ink_on, raised, sunken},
	contrast::{TEXT, UI, ratio, readable},
};
use crate::render::{blend::blend, header::edge_of};

/// The colors the Settings window draws its controls from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Palette {
	/// The page.
	pub background: u32,
	/// Outlines, which quiet shades lean toward.
	pub border: u32,
	/// What is on or chosen.
	pub accent: u32,
	/// Text.
	pub fg: u32,
}

/// How a track is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
	/// A well sunk into the page.
	Sunken(Relief),
	/// A glossy face over `base`, outlined in `edge`.
	Glossy { base: u32, edge: u32 },
}

/// A bevelled switch: its track and the knob riding in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Switch {
	pub track: Face,
	pub knob: Relief,
}

/// A bevelled segmented control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Segmented {
	/// The well the segments sit in.
	pub track: Relief,
	/// The chosen segment's glossy base and its outline.
	pub chosen: (u32, u32),
	/// The chosen segment's label.
	pub chosen_ink: u32,
	/// The other labels.
	pub ink: u32,
}

/// The face of a well: the quiet shade the flat segmented track has.
pub(crate) fn well(colors: Palette) -> u32 {
	blend(colors.background, colors.border, 70)
}

/// The glossy accent face of what is on or chosen.
fn accent_gloss(colors: Palette) -> (u32, u32) {
	let base = gloss_base(colors.background, colors.accent);
	(base, edge_of(base))
}

/// The switch, `on` or off: an off track sinks into the page, an on one
/// glosses in the accent, and the knob is a raised white face either way,
/// outlined dark enough to see wherever its face alone would not stand out
/// 3:1 from the track.
pub(crate) fn switch(colors: Palette, on: bool) -> Switch {
	let lit = dark(colors.background);
	let (track, under) = if on {
		let (base, edge) = accent_gloss(colors);
		let sheen = [gloss(base, 0, 100), base, gloss(base, 99, 100)];
		(Face::Glossy { base, edge }, sheen.to_vec())
	} else {
		let well = sunken(well(colors), lit);
		(Face::Sunken(well), vec![well.top, well.bottom])
	};
	let mut knob = raised(0xffffff, lit);
	let seen = |shade: &u32| ratio(knob.top, *shade).min(ratio(knob.bottom, *shade));
	if !under.iter().all(|shade| seen(shade) >= UI) {
		knob.edge = readable(knob.edge, 0x000000, &under, UI);
	}
	Switch { track, knob }
}

/// The segmented control: a sunken track, the chosen segment glossy with
/// its label in white or ink, and the others in the flat look's muted
/// shade, moved toward the text until it reads 4.5:1 down the track.
pub(crate) fn segmented(colors: Palette) -> Segmented {
	let track = sunken(well(colors), dark(colors.background));
	let chosen = accent_gloss(colors);
	let muted = blend(colors.fg, colors.background, 70);
	let ink = readable(muted, colors.fg, &[track.top, track.bottom], TEXT);
	Segmented {
		track,
		chosen,
		chosen_ink: ink_on(chosen.0),
		ink,
	}
}
