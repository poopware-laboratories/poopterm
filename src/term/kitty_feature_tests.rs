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

/// The keys echoed for `keys`, each probed alone for `action`.
fn echoed(action: char, keys: &[&str]) -> Vec<String> {
	keys
		.iter()
		.filter(|key| {
			let request = format!("\x1b_Ga=q,i=9,e={action},{key}\x1b\\");
			let found = feed(&mut terminal(), request.as_bytes());
			match found.as_slice() {
				[reply] if *reply == format!("\x1b_Gi=9,e={action},{key};OK\x1b\\") => true,
				[reply] if *reply == format!("\x1b_Gi=9,e={action};OK\x1b\\") => false,
				other => panic!("{action} {key}: {other:?}"),
			}
		})
		.map(|key| (*key).to_owned())
		.collect()
}

#[test]
fn a_value_that_is_not_understood_leaves_its_key_out() {
	// "A key that is missing from the reply is not supported, at least not
	// with the value specified in the query."
	let refused = [
		"f=7",
		"f=999",
		"f=-32",
		"t=x",
		"t=D",
		"o=y",
		"s=-1",
		"v=-1",
		"S=-1",
		"O=-1",
		"N=2",
		"N=3",
		"C=2",
		"C=-1",
		"U=2",
		"U=7",
		"x=-1",
		"y=-1",
		"w=-1",
		"h=-1",
		"X=-1",
		"Y=-1",
		"c=-1",
		"r=-1",
		"p=-1",
		"P=-1",
		"Q=-1",
		"z=2147483648",
		"H=2147483648",
		"V=4294967295",
	];
	assert_eq!(echoed('T', &refused), [""; 0]);
	assert_eq!(
		echoed('f', &["X=2", "X=-1", "z=2147483648", "f=5"]),
		[""; 0]
	);
	assert_eq!(echoed('c', &["C=2", "C=-1", "w=-4"]), [""; 0]);
	assert_eq!(echoed('a', &["s=4", "s=-1", "v=-1", "c=-1"]), [""; 0]);
	assert_eq!(echoed('d', &["d=b", "d=B", "d=k", "x=-1", "p=-1"]), [""; 0]);
}

#[test]
fn every_value_the_protocol_gives_a_meaning_is_echoed() {
	let transmission = [
		"f=8",
		"f=16",
		"f=24",
		"f=100",
		"t=f",
		"t=t",
		"o=z",
		"s=1",
		"v=16384",
		"S=9",
		"O=4294967295",
		"N=1",
	];
	for action in ['t', 'T', 'q', 'f'] {
		let keys = &transmission[..transmission.len() - usize::from(action == 'f')];
		assert_eq!(echoed(action, keys), keys, "{action}");
	}
	let display = [
		"p=4294967295",
		"x=1",
		"y=2",
		"w=3",
		"h=4",
		"X=5",
		"Y=6",
		"c=7",
		"r=8",
		"C=1",
		"U=1",
		"z=-2147483648",
		"z=2147483647",
		"P=9",
		"Q=10",
		"H=-3",
		"V=-4",
	];
	assert_eq!(echoed('T', &display), display);
	assert_eq!(echoed('p', &display), display);
	let frame = ["x=1", "y=2", "c=3", "r=4", "z=-1", "X=1", "Y=4278190335"];
	assert_eq!(echoed('f', &frame), frame);
	let compose = [
		"c=1", "r=2", "x=3", "y=4", "w=5", "h=6", "X=7", "Y=8", "C=1",
	];
	assert_eq!(echoed('c', &compose), compose);
	let control = ["s=1", "s=2", "s=3", "r=1", "z=-5", "c=2", "v=1", "v=9"];
	assert_eq!(echoed('a', &control), control);
}

#[test]
fn every_way_to_delete_is_echoed_but_the_default() {
	let ways: Vec<String> = "AcCfFnNiIpPqQrRxXyYzZ"
		.chars()
		.map(|which| format!("d={which}"))
		.collect();
	let ways: Vec<&str> = ways.iter().map(String::as_str).collect();
	assert_eq!(echoed('d', &ways), ways);
	assert_eq!(echoed('d', &["x=1", "y=2", "z=-3", "p=4"]).len(), 4);
	// Deleting everything on screen is what `d` means when it is missing.
	assert_eq!(echoed('d', &["d=a"]), [""; 0]);
}

#[test]
fn keys_of_another_action_are_left_out() {
	// Transmitting alone shows nothing, and showing alone transmits nothing.
	let display = ["x=1", "w=2", "c=3", "C=1", "U=1", "z=4", "P=5", "H=6"];
	assert_eq!(echoed('t', &display), [""; 0]);
	assert_eq!(echoed('q', &display), [""; 0]);
	let transmission = ["f=24", "t=f", "o=z", "s=1", "S=1", "O=1", "N=1"];
	assert_eq!(echoed('p', &transmission), [""; 0]);
	assert_eq!(echoed('f', &["w=1", "h=1", "C=1", "U=1", "P=1"]), [""; 0]);
	assert_eq!(echoed('c', &["s=1", "z=1", "f=24", "U=1"]), [""; 0]);
	assert_eq!(echoed('a', &["x=1", "C=1", "f=24", "d=i"]), [""; 0]);
	assert_eq!(echoed('d', &["c=1", "r=1", "f=24", "N=1"]), [""; 0]);
}

#[cfg(unix)]
#[test]
fn shared_memory_is_echoed_where_there_is_any() {
	assert_eq!(echoed('T', &["t=s"]), ["t=s"]);
}

#[cfg(windows)]
#[test]
fn shared_memory_is_left_out_where_there_is_none() {
	assert_eq!(echoed('T', &["t=s"]), [""; 0]);
}

/// A 2×1 RGB image sent as two chunks with `between` fed in the middle:
/// the replies, and how many images are stored.
fn upload_with(between: &[u8]) -> (Vec<String>, usize) {
	let mut t = terminal();
	let mut found = feed(&mut t, b"\x1b_Ga=t,i=5,f=24,s=2,v=1,m=1;AAAA\x1b\\");
	found.extend(feed(&mut t, between));
	found.extend(feed(&mut t, b"\x1b_Gm=0;AAAA\x1b\\"));
	(found, t.kitty_images.len())
}

#[test]
fn a_feature_query_leaves_a_chunked_upload_alone() {
	assert_eq!(upload_with(b"").0, ["\x1b_Gi=5;OK\x1b\\"]);
	for query in [
		&b"\x1b_Ga=q,i=9,e=T,U=1\x1b\\"[..],
		b"\x1b_Ga=q,i=9,e=T,U=1;\x1b\\",
		// "any payload is ignored", and so is `m`, valid base64 or not.
		b"\x1b_Ga=q,i=9,e=T,U=1,m=1;AAAAAAAA\x1b\\",
		b"\x1b_Ga=q,i=9,e=T,U=1;!!\x1b\\",
	] {
		assert_eq!(
			upload_with(query),
			(
				vec![
					"\x1b_Gi=9,e=T,U=1;OK\x1b\\".to_owned(),
					"\x1b_Gi=5;OK\x1b\\".to_owned()
				],
				1
			),
			"{:?}",
			String::from_utf8_lossy(query)
		);
	}
}

#[test]
fn unanswered_and_cancelled_feature_queries_leave_the_upload_alone_too() {
	for query in [
		&b"\x1b_Ga=q,e=T\x1b\\"[..],
		b"\x1b_Ga=q,i=9,e=z\x1b\\",
		// CAN ends the string halfway.
		b"\x1b_Ga=q,i=9,e=T;AA\x18",
	] {
		assert_eq!(
			upload_with(query),
			(vec!["\x1b_Gi=5;OK\x1b\\".to_owned()], 1)
		);
	}
}

#[test]
fn sizes_are_echoed_up_to_the_largest_that_works() {
	let limits = [("s", 16384), ("v", 16384), ("c", 4096), ("r", 4096)];
	for (key, most) in limits {
		let (fits, over) = (format!("{key}={most}"), format!("{key}={}", most + 1));
		assert_eq!(echoed('T', &[&fits, &over]), [fits.as_str()]);
	}
	// Frame numbers have no such limit.
	assert_eq!(echoed('f', &["c=4097", "r=4097"]).len(), 2);
}

#[test]
fn one_query_sorts_out_what_works_from_what_does_not() {
	let mut t = terminal();
	let found = feed(
		&mut t,
		b"\x1b_Ga=q,i=9,I=3,e=T,q=1,U=1,f=999,t=d,C=2,h=20,c=5000,z=-1,Q=0,J=4\x1b\\",
	);
	assert_eq!(found, ["\x1b_Gi=9,e=T,h=20,z=-1,U=1;OK\x1b\\"]);
}
