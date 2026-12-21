//! Frames shown on an X11 window: through MIT-SHM where the server shares
//! memory with us, else in `PutImage` requests, with libxcb opened at run
//! time.
// libxcb calls still share blocks; our own X11 protocol code replaces them
// and removes this.
#![expect(clippy::multiple_unsafe_ops_per_block)]
pub(crate) mod blur;
#[cfg(test)]
pub(crate) mod blur_tests;
pub(crate) mod client;
#[cfg(test)]
mod client_tests;
#[cfg(test)]
mod fake_tests;
#[cfg(test)]
pub(crate) mod outside_tests;
pub(crate) mod presenter;
#[cfg(test)]
mod presenter_buffers_tests;
#[cfg(test)]
mod presenter_put_tests;
#[cfg(test)]
mod presenter_tests;
#[cfg(test)]
mod real_tests;
pub(crate) mod setup;
#[cfg(test)]
mod setup_tests;
