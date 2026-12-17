//! Notifications on Windows: not wired to the shell yet. Programs asking for
//! one get no notice rather than an error, as a desktop without a
//! notification service would.
use super::Report;
use crate::term::notifications::Notification;

pub(crate) struct Windows;

impl Windows {
	pub(crate) fn new(_report: Report) -> Self {
		Self
	}

	pub(crate) fn show(&self, _key: u64, _replaces: Option<u64>, _notification: &Notification) {}

	pub(crate) fn close(&self, _key: u64) {}
}
