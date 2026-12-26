//! The kitty graphics protocol: commands, transfers, decoding and storage.
//! `term/kitty.rs` applies commands to the terminal.
mod animation;
mod command;
mod compose;
pub(crate) mod decode;
mod diacritics;
#[cfg(test)]
mod indexed_tests;
mod media;
mod placeholder;
mod receiver;
mod store;

pub(crate) use animation::Playback;
pub(crate) use command::{Command, Error, default_value};
pub(crate) use compose::compose;
pub(crate) use decode::{MAX_SIDE, decode, decode_indexed};
pub(crate) use media::{MEDIA, load_with};
pub(crate) use placeholder::{Cell as PlaceholderInput, PLACEHOLDER, resolve_row};
pub(crate) use receiver::{Receiver, Transmission};
pub(crate) use store::{Store, Virtual};

/// Largest decoded payload (image data or compressed data) per transmission.
pub(crate) const MAX_TRANSFER: usize = 256 << 20;
