//! Frames shown on a Wayland window through `wl_shm`, with
//! libwayland-client opened at run time.
// libwayland calls still share blocks; our own wire protocol code replaces
// them and removes this.
#![expect(clippy::multiple_unsafe_ops_per_block)]
pub(crate) mod blur;
#[cfg(test)]
mod blur_edge_tests;
#[cfg(test)]
mod blur_tests;
pub(crate) mod client;
#[cfg(test)]
mod client_tests;
mod events;
#[cfg(test)]
mod events_tests;
#[cfg(test)]
mod fake_blur_rules_tests;
#[cfg(test)]
mod fake_blur_tests;
#[cfg(test)]
mod fake_rules_tests;
#[cfg(test)]
mod fake_tests;
#[cfg(test)]
pub(crate) mod outside_tests;
pub(crate) mod presenter;
#[cfg(test)]
mod presenter_alpha_tests;
#[cfg(test)]
mod presenter_edge_tests;
#[cfg(test)]
mod presenter_globals_tests;
#[cfg(test)]
mod presenter_tests;
mod protocols;
#[cfg(test)]
mod protocols_tests;
#[cfg(test)]
mod real_tests;
mod registry;
#[cfg(test)]
mod registry_tests;
