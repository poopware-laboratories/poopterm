//! Kitty graphics feature queries (`a=q,e=…`): supported keys echoed back.

use crate::{
	parser::Parser,
	term::Term,
	theme::{Theme, ThemeKind},
};

fn feed(term: &mut Term, bytes: &[u8]) -> Vec<String> {
	Parser::new().advance(term, bytes);
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

fn terminal() -> Term {
	Term::new(10, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

#[test]
fn placeholders_and_cursor_movement_are_reported() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,i=31,e=T,U=1,C=1\x1b\\");
	if found != ["\x1b_Gi=31,e=T,C=1,U=1;OK\x1b\\"] {
		return Err("supported keys are echoed, defaults are not");
	}
	Ok(())
}

#[test]
fn frame_features_are_reported() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,i=32,e=f,r=1,X=1\x1b\\");
	if found != ["\x1b_Gi=32,e=f,r=1,X=1;OK\x1b\\"] {
		return Err("frame loading and overwrite are supported");
	}
	Ok(())
}

#[test]
fn an_unsupported_key_is_left_out_and_an_unknown_action_is_silent() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,i=33,e=f,Q=9\x1b\\");
	if found != ["\x1b_Gi=33,e=f;OK\x1b\\"] {
		return Err("Q is not a frame key");
	}
	if !feed(&mut t, b"\x1b_Ga=q,i=34,e=z\x1b\\").is_empty() {
		return Err("an unknown action has no feature reply");
	}
	Ok(())
}

#[test]
fn a_feature_query_needs_an_image_id() -> Result<(), &'static str> {
	let mut t = terminal();
	if !feed(&mut t, b"\x1b_Ga=q,e=T,U=1\x1b\\").is_empty() {
		return Err("the protocol requires i");
	}
	Ok(())
}

#[test]
fn every_supported_probe_answers_with_its_own_letter() -> Result<(), &'static str> {
	for probe in ["T", "t", "p", "f", "c", "a", "d"] {
		let mut t = terminal();
		let request = format!("\x1b_Ga=q,i=7,e={probe}\x1b\\");
		let found = feed(&mut t, request.as_bytes());
		if found.len() != 1 || !found[0].starts_with(&format!("\x1b_Gi=7,e={probe};OK")) {
			return Err("each action can be probed");
		}
	}
	Ok(())
}

#[test]
fn default_values_are_not_echoed() -> Result<(), &'static str> {
	let cases = [("t=d", ""), ("f=32", ""), ("R=0", "")];
	for (key, _) in cases {
		let mut t = terminal();
		let request = format!("\x1b_Ga=q,i=9,e=T,{key}\x1b\\");
		let found = feed(&mut t, request.as_bytes());
		if found != ["\x1b_Gi=9,e=T;OK\x1b\\"] {
			return Err("a default value is left out");
		}
	}
	Ok(())
}

#[test]
fn non_default_values_are_echoed() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(
		&mut t,
		b"\x1b_Ga=q,i=9,e=T,t=f,f=24,s=3,v=4,c=5,r=6,C=1,N=1\x1b\\",
	);
	if found != ["\x1b_Gi=9,e=T,c=5,f=24,r=6,s=3,t=f,v=4,C=1,N=1;OK\x1b\\"] {
		return Err("present, supported values are echoed");
	}
	Ok(())
}

#[test]
fn keys_the_action_does_not_take_are_left_out() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,i=9,e=a,P=1,Q=2,U=1\x1b\\");
	if found != ["\x1b_Gi=9,e=a;OK\x1b\\"] {
		return Err("animation does not take placement keys");
	}
	Ok(())
}

#[test]
fn an_unknown_probe_is_silent_even_with_a_valid_id() -> Result<(), &'static str> {
	let mut t = terminal();
	if !feed(&mut t, b"\x1b_Ga=q,i=9,e=z\x1b\\").is_empty() {
		return Err("z is not an action");
	}
	Ok(())
}

#[test]
fn a_probe_without_an_image_id_is_silent() -> Result<(), &'static str> {
	let mut t = terminal();
	for request in [&b"\x1b_Ga=q,e=T\x1b\\"[..], b"\x1b_Ga=q,i=0,e=T\x1b\\"] {
		if !feed(&mut t, request).is_empty() {
			return Err("the protocol requires a nonzero i");
		}
	}
	Ok(())
}

#[test]
fn a_feature_query_does_not_create_an_image() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b_Ga=q,i=9,e=T,U=1\x1b\\");
	if t.kitty_images.len() != 0 {
		return Err("nothing is stored");
	}
	Ok(())
}

#[test]
fn the_quiet_key_does_not_suppress_a_feature_reply() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,i=9,e=T,q=2\x1b\\");
	if found != ["\x1b_Gi=9,e=T;OK\x1b\\"] {
		return Err("q is not echoed and does not silence OK");
	}
	Ok(())
}

#[test]
fn numeric_keys_keep_their_decimal_form() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,i=9,e=f,X=1,Y=65535\x1b\\");
	if found != ["\x1b_Gi=9,e=f,X=1,Y=65535;OK\x1b\\"] {
		return Err("numbers are numbers");
	}
	Ok(())
}

#[test]
fn a_feature_query_with_an_image_number_is_still_a_query() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = feed(&mut t, b"\x1b_Ga=q,I=4,e=T,U=1\x1b\\");
	if !found.is_empty() {
		return Err("the feature query needs i, not only I");
	}
	Ok(())
}
