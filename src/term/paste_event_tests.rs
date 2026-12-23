//! Kitty paste events (`?5522`): the MIME list sent on a paste and the
//! one-time-password read that follows it.

use std::time::Instant;

use crate::{
	graphics::base64,
	parser::Parser,
	term::{Term, clipboard::Selection},
	theme::{Theme, ThemeKind},
};

fn terminal() -> Term {
	Term::new(20, 4, Theme::from_kind(ThemeKind::Poop), "/".into())
}

fn feed(term: &mut Term, bytes: &[u8]) {
	Parser::new().advance(term, bytes);
}

fn replies(term: &mut Term) -> Vec<String> {
	std::mem::take(&mut term.responses)
		.into_iter()
		.map(|reply| String::from_utf8(reply).unwrap())
		.collect()
}

/// The password in a paste notification.
fn password(notification: &[u8]) -> String {
	let text = String::from_utf8_lossy(notification);
	let start = text.find("pw=").unwrap() + 3;
	let end = text[start..].find(char::from(0x1b)).unwrap() + start;
	text[start..end].to_owned()
}

/// A read request for `mime`, with `pw` (or none) and no id.
fn read(pw: &str, mime: &str) -> Vec<u8> {
	let mut request = String::from("\x1b]5522;type=read");
	if !pw.is_empty() {
		request.push_str(":pw=");
		request.push_str(pw);
	}
	request.push(';');
	request.push_str(&base64::encode(mime.as_bytes(), true));
	request.push_str("\x1b\\");
	request.into_bytes()
}

#[test]
fn the_mode_is_reported_by_decrqm() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b[?5522$p");
	if replies(&mut t) != ["\x1b[?5522;2$y"] {
		return Err("the mode starts reset");
	}
	feed(&mut t, b"\x1b[?5522h\x1b[?5522$p");
	if replies(&mut t) != ["\x1b[?5522;1$y"] {
		return Err("the mode can be set");
	}
	Ok(())
}

#[test]
fn a_paste_lists_the_types_and_grants_one_read() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b[?5522h");
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let text = String::from_utf8_lossy(&notification);
	if !text.starts_with("\x1b]5522;type=read:status=OK") {
		return Err("the notification starts as a read reply");
	}
	if !text.contains("mime=Lg==")
		|| !text.contains("dGV4dC9wbGFpbjtjaGFyc2V0PXV0Zi04IHRleHQvcGxhaW4=")
	{
		return Err("it carries the MIME list under the dot type");
	}
	feed(&mut t, &read(&password(&notification), "text/plain"));
	let found = replies(&mut t);
	if found
		!= [
			"\x1b]5522;type=read:status=OK\x1b\\",
			"\x1b]5522;type=read:status=DATA:mime=dGV4dC9wbGFpbg==;aGVsbG8=\x1b\\",
			"\x1b]5522;type=read:status=DONE\x1b\\",
		] {
		return Err("OK, one DATA packet and DONE");
	}
	// The password is single use.
	feed(&mut t, &read(&password(&notification), "text/plain"));
	if replies(&mut t) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("a second read is refused");
	}
	Ok(())
}

#[test]
fn a_wrong_password_does_not_consume_the_grant() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	feed(&mut t, &read("wrong", "text/plain"));
	if replies(&mut t) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("the wrong password is refused");
	}
	feed(&mut t, &read(&pw, "text/plain"));
	if replies(&mut t).len() != 3 {
		return Err("the right password still reads the paste");
	}
	Ok(())
}

#[test]
fn a_type_the_paste_does_not_have_is_refused() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	feed(&mut t, &read(&pw, "image/png"));
	if replies(&mut t) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("only text is on this paste");
	}
	feed(&mut t, &read(&pw, "text/plain"));
	if replies(&mut t).len() != 3 {
		return Err("the grant survives an unavailable type");
	}
	Ok(())
}

#[test]
fn the_list_can_be_asked_for_without_a_password() -> Result<(), String> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	feed(&mut t, &read(&pw, "."));
	let found = replies(&mut t);
	if found.len() != 3
		|| !found[1].contains("mime=Lg==")
		|| !found[1].contains("dGV4dC9wbGFpbjtjaGFyc2V0PXV0Zi04IHRleHQvcGxhaW4=")
	{
		let mut message = String::from("a dot asks for the types themselves: ");
		message.push_str(&found.join("|"));
		return Err(message);
	}
	Ok(())
}

#[test]
fn a_grant_expires() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	t.paste_grant.as_mut().unwrap().expires = Instant::now() - std::time::Duration::from_secs(1);
	feed(&mut t, &read(&pw, "text/plain"));
	if replies(&mut t) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("an expired password is refused");
	}
	Ok(())
}

/// The id in the last reply.
fn packets(term: &mut Term, request: &[u8]) -> Vec<String> {
	feed(term, request);
	replies(term)
}

/// A read request for `mime`, with a password and an id.
fn read_with_id(pw: &str, mime: &str, id: &str) -> Vec<u8> {
	let mut request = String::from("\x1b]5522;type=read");
	if !pw.is_empty() {
		request.push_str(":pw=");
		request.push_str(pw);
	}
	if !id.is_empty() {
		request.push_str(":id=");
		request.push_str(id);
	}
	request.push(';');
	request.push_str(&base64::encode(mime.as_bytes(), true));
	request.push_str("\x1b\\");
	request.into_bytes()
}

#[test]
fn the_notification_has_three_packets_and_both_text_types() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let text = String::from_utf8_lossy(&notification);
	if text.matches("\x1b]5522;type=read:status=").count() != 3 {
		return Err("OK, DATA and DONE");
	}
	if !text.contains("status=DATA:mime=Lg==") {
		return Err("the type list is the dot type");
	}
	let pw = password(&notification);
	if pw.is_empty()
		|| !pw
			.bytes()
			.all(|b| b.is_ascii_alphabetic() || b.is_ascii_digit() || b == b'=' || b == b'+' || b == b'/')
	{
		return Err("the password is base64");
	}
	Ok(())
}

#[test]
fn primary_pastes_say_which_selection_they_came_from() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Primary).unwrap();
	if !String::from_utf8_lossy(&notification).contains("status=OK:loc=primary:pw=") {
		return Err("primary is named in the notification");
	}
	let pw = password(&notification);
	if packets(&mut t, &read_with_id(&pw, "text", "")) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("the location alone does not grant a clipboard read");
	}
	Ok(())
}

#[test]
fn both_available_text_types_are_sent() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hi", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain;charset=utf-8 text/plain"));
	let data: Vec<&String> = found
		.iter()
		.filter(|packet| packet.contains("status=DATA"))
		.collect();
	if data.len() != 2 {
		return Err("one packet per matching MIME type");
	}
	if !data.iter().all(|packet| packet.contains("aGk=")) {
		return Err("both carry the same text");
	}
	Ok(())
}

#[test]
fn a_read_echoes_its_id_on_every_packet() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read_with_id(&pw, "text/plain", "ab-1"));
	if found.len() != 3 || !found.iter().all(|packet| packet.contains(":id=ab-1")) {
		return Err("OK, DATA and DONE all carry the id");
	}
	Ok(())
}

#[test]
fn a_long_paste_arrives_in_four_kibibyte_chunks() -> Result<(), &'static str> {
	let mut t = terminal();
	let text = "x".repeat(9000);
	let notification = t.begin_paste_event(&text, Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain"));
	let data = 9000_usize.div_ceil(4096);
	if found.len() != data + 2 {
		return Err("two full chunks and one remainder, plus OK and DONE");
	}
	if !found[1].contains(&base64::encode(&vec![b'x'; 4096], true)) {
		return Err("the first chunk is 4096 bytes");
	}
	Ok(())
}

#[test]
fn a_list_request_needs_no_password() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = packets(&mut t, &read("", "."));
	if found.len() != 3 {
		return Err("OK, one DATA packet and DONE");
	}
	Ok(())
}

#[test]
fn a_list_without_a_grant_still_lists_the_types() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = packets(&mut t, &read("", "."));
	if found.len() != 3 || !found[0].contains("status=OK") || !found[1].contains("mime=Lg==") {
		return Err("the type list is public");
	}
	Ok(())
}

#[test]
fn a_list_with_a_grant_keeps_the_grant() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	packets(&mut t, &read(&pw, "."));
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if found.len() != 3 {
		return Err("reading the list does not use the password");
	}
	Ok(())
}

#[test]
fn a_malformed_mime_list_is_an_error() -> Result<(), &'static str> {
	let mut t = terminal();
	let found = packets(&mut t, b"\x1b]5522;type=read;***\x1b\\");
	if found != ["\x1b]5522;type=read:status=EINVAL\x1b\\"] {
		return Err("bad base64 is EINVAL");
	}
	Ok(())
}

#[test]
fn a_read_without_a_grant_is_refused() -> Result<(), &'static str> {
	let mut t = terminal();
	if packets(&mut t, &read("any", "text/plain")) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("there is nothing to read");
	}
	Ok(())
}

#[test]
fn the_wrong_location_is_refused() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let mut request = String::from("\x1b]5522;type=read:loc=primary:pw=");
	request.push_str(&pw);
	request.push(';');
	request.push_str(&base64::encode(b"text/plain", true));
	request.push_str("\x1b\\");
	if packets(&mut t, request.as_bytes()) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("a clipboard grant does not read the primary selection");
	}
	Ok(())
}

#[test]
fn a_grant_is_single_use_across_types() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	packets(&mut t, &read(&pw, "text/plain"));
	if packets(&mut t, &read(&pw, "text/plain;charset=utf-8"))
		!= ["\x1b]5522;type=read:status=EPERM\x1b\\"]
	{
		return Err("the same password cannot read twice");
	}
	Ok(())
}

#[test]
fn too_much_text_is_not_stored() -> Result<(), &'static str> {
	let mut t = terminal();
	let too_big = "x".repeat(crate::term::clipboard::MAX_PASTE_EVENT + 1);
	if t
		.begin_paste_event(&too_big, Selection::Clipboard)
		.is_some()
	{
		return Err("the grant has a limit");
	}
	if t.paste_grant.is_some() {
		return Err("a refused paste leaves no grant");
	}
	Ok(())
}

#[test]
fn empty_text_is_a_valid_paste() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if found.len() != 2 || !found[0].contains("status=OK") || !found[1].contains("status=DONE") {
		return Err("an empty paste has no DATA packet");
	}
	Ok(())
}

#[test]
fn every_paste_gets_a_fresh_password() -> Result<(), &'static str> {
	let mut t = terminal();
	let a = password(&t.begin_paste_event("a", Selection::Clipboard).unwrap());
	let b = password(&t.begin_paste_event("b", Selection::Clipboard).unwrap());
	if a == b {
		return Err("the passwords are independent");
	}
	Ok(())
}

#[test]
fn setting_the_mode_again_keeps_the_grant() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	feed(&mut t, b"\x1b[?5522h\x1b[?5522h");
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if found.len() != 3 {
		return Err("the mode is not part of the grant");
	}
	Ok(())
}

#[test]
fn saving_and_restoring_mode_5522_works() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b[?5522h\x1b[?5522s\x1b[?5522l");
	feed(&mut t, b"\x1b[?5522$p");
	if replies(&mut t) != ["\x1b[?5522;2$y"] {
		return Err("it was reset after saving");
	}
	feed(&mut t, b"\x1b[?5522r\x1b[?5522$p");
	if replies(&mut t) != ["\x1b[?5522;1$y"] {
		return Err("restoring sets it again");
	}
	Ok(())
}

#[test]
fn a_hard_reset_turns_the_mode_off() -> Result<(), &'static str> {
	let mut t = terminal();
	feed(&mut t, b"\x1b[?5522h\x1bc\x1b[?5522$p");
	if replies(&mut t) != ["\x1b[?5522;2$y"] {
		return Err("RIS");
	}
	Ok(())
}

#[test]
fn metadata_may_come_in_any_order() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let mut request = String::from("\x1b]5522;type=read:id=abc:pw=");
	request.push_str(&pw);
	request.push(';');
	request.push_str(&base64::encode(b"text/plain", true));
	request.push_str("\x1b\\");
	let found = packets(&mut t, request.as_bytes());
	if found.len() != 3 || !found.iter().all(|packet| packet.contains(":id=abc")) {
		return Err("field order does not matter");
	}
	Ok(())
}

#[test]
fn a_primary_grant_reads_the_primary_selection() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("primary", Selection::Primary).unwrap();
	let pw = password(&notification);
	let mut request = String::from("\x1b]5522;type=read:loc=primary:pw=");
	request.push_str(&pw);
	request.push(';');
	request.push_str(&base64::encode(b"text/plain", true));
	request.push_str("\x1b\\");
	let found = packets(&mut t, request.as_bytes());
	if found.len() != 3 {
		return Err("the primary selection matches loc=primary");
	}
	Ok(())
}

#[test]
fn the_requested_type_list_may_contain_whitespace() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, " image/png \n text/plain \t"));
	if found.len() != 3 {
		return Err("types are split on whitespace");
	}
	Ok(())
}

#[test]
fn a_mime_type_is_matched_without_case_folding() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	if packets(&mut t, &read(&pw, "TEXT/PLAIN")) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("MIME types are case sensitive");
	}
	Ok(())
}

#[test]
fn exactly_one_chunk_needs_no_split() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t
		.begin_paste_event(&"x".repeat(4096), Selection::Clipboard)
		.unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if found.len() != 3 {
		return Err("4096 bytes is one DATA packet");
	}
	Ok(())
}

#[test]
fn one_byte_over_a_chunk_splits_in_two() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t
		.begin_paste_event(&"x".repeat(4097), Selection::Clipboard)
		.unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if found.len() != 4 || !found[2].contains("eA==") {
		return Err("4097 bytes is a full chunk and one byte");
	}
	Ok(())
}

#[test]
fn non_ascii_text_is_counted_in_bytes() -> Result<(), &'static str> {
	let mut t = terminal();
	let text = "é".repeat(3000);
	let notification = t.begin_paste_event(&text, Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if found.len() != 4 {
		return Err("6000 UTF-8 bytes are two chunks: 4096 and 1904");
	}
	Ok(())
}

#[test]
fn nul_bytes_survive_the_round_trip() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t
		.begin_paste_event("a\u{0}b\u{0}", Selection::Clipboard)
		.unwrap();
	let pw = password(&notification);
	let found = packets(&mut t, &read(&pw, "text/plain"));
	if !found[1].contains("YQBiAA==") {
		return Err("NUL is base64 data like any byte");
	}
	Ok(())
}

#[test]
fn a_new_paste_invalidates_the_old_password() -> Result<(), &'static str> {
	let mut t = terminal();
	let first = password(&t.begin_paste_event("first", Selection::Clipboard).unwrap());
	let second = password(&t.begin_paste_event("second", Selection::Clipboard).unwrap());
	packets(&mut t, &read(&first, "text/plain"));
	if !replies(&mut t).is_empty() {
		return Err("unread replies");
	}
	let found = packets(&mut t, &read(&second, "text/plain"));
	if found.len() != 3 || !found[1].contains("c2Vjb25k") {
		return Err("the newest grant is readable");
	}
	Ok(())
}

#[test]
fn an_empty_password_is_refused() -> Result<(), &'static str> {
	let mut t = terminal();
	let _ = t.begin_paste_event("hello", Selection::Clipboard);
	if packets(&mut t, &read("", "text/plain")) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("pw= is not a password");
	}
	Ok(())
}

#[test]
fn an_unknown_metadata_key_is_ignored() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let mut request = String::from("\x1b]5522;type=read:name=whatever:pw=");
	request.push_str(&pw);
	request.push(';');
	request.push_str(&base64::encode(b"text/plain", true));
	request.push_str("\x1b\\");
	if packets(&mut t, request.as_bytes()).len() != 3 {
		return Err("unknown keys do not stop the read");
	}
	Ok(())
}

#[test]
fn invalid_utf8_after_base64_is_einval() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Clipboard).unwrap();
	let pw = password(&notification);
	let mut request = String::from("\x1b]5522;type=read:pw=");
	request.push_str(&pw);
	request.push_str(";//8=\x1b\\");
	if packets(&mut t, request.as_bytes()) != ["\x1b]5522;type=read:status=EINVAL\x1b\\"] {
		return Err("the MIME list must be UTF-8");
	}
	Ok(())
}

#[test]
fn the_grant_keeps_its_selection_after_a_failed_read() -> Result<(), &'static str> {
	let mut t = terminal();
	let notification = t.begin_paste_event("hello", Selection::Primary).unwrap();
	let pw = password(&notification);
	let mut request = String::from("\x1b]5522;type=read:pw=");
	request.push_str(&pw);
	request.push(';');
	request.push_str(&base64::encode(b"text/plain", true));
	request.push_str("\x1b\\");
	if packets(&mut t, request.as_bytes()) != ["\x1b]5522;type=read:status=EPERM\x1b\\"] {
		return Err("the clipboard does not match loc=primary");
	}
	let mut request = String::from("\x1b]5522;type=read:loc=primary:pw=");
	request.push_str(&pw);
	request.push(';');
	request.push_str(&base64::encode(b"text/plain", true));
	request.push_str("\x1b\\");
	if packets(&mut t, request.as_bytes()).len() != 3 {
		return Err("the grant survives the wrong location");
	}
	Ok(())
}
