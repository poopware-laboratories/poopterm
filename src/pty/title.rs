//! The title a tab shows: the user's rename, else the shell's title, else
//! the foreground job while it has the terminal.
/// The title a terminal has before a shell sets one.
pub(crate) const DEFAULT: &str = "Shell";

pub(crate) fn title(
	custom: Option<&str>,
	tab: Option<&str>,
	shell: &str,
	job: Option<&str>,
) -> String {
	if let Some(custom) = custom {
		return custom.to_owned();
	}
	if let Some(tab) = tab {
		return tab.to_owned();
	}
	if shell != DEFAULT {
		return shell.to_owned();
	}
	job.unwrap_or(DEFAULT).to_owned()
}

#[cfg(test)]
#[path = "title_tests.rs"]
mod tests;
