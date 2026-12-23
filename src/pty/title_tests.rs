//! The title a tab shows: the user's rename, else the shell's title, else
//! the foreground job while it has the terminal.
use super::{DEFAULT, title};

#[test]
fn a_user_rename_wins_over_everything() {
	assert_eq!(
		title(Some("build"), Some("vim"), "user@host", Some("cargo")),
		"build"
	);
	assert_eq!(title(Some(""), Some("vim"), "user@host", Some("cargo")), "");
}

#[test]
fn the_shells_tab_title_wins_over_its_window_title() {
	assert_eq!(title(None, Some("tab"), "user@host", Some("cargo")), "tab");
}

#[test]
fn the_shells_window_title_wins_over_the_job() {
	assert_eq!(title(None, None, "user@host", Some("cargo")), "user@host");
}

#[test]
fn a_shell_that_left_the_default_title_shows_the_job() {
	assert_eq!(title(None, None, DEFAULT, Some("cargo")), "cargo");
	assert_eq!(title(None, None, DEFAULT, None), DEFAULT);
}

#[test]
fn an_empty_shell_title_is_still_a_title() {
	assert_eq!(title(None, None, "", Some("cargo")), "");
}

#[test]
fn an_empty_job_name_is_shown_when_no_shell_title() {
	assert_eq!(title(None, None, DEFAULT, Some("")), "");
}

#[test]
fn a_job_only_names_a_tab_the_shell_left_unnamed() {
	assert_eq!(title(None, Some("tab"), DEFAULT, Some("cargo")), "tab");
	assert_eq!(title(None, Some("tab"), "user@host", Some("cargo")), "tab");
}

#[test]
fn every_combination_picks_the_first_source_that_is_set() {
	// (custom, tab, shell, job) and what the tab shows.
	type Case<'a> = (
		Option<&'a str>,
		Option<&'a str>,
		&'a str,
		Option<&'a str>,
		&'a str,
	);
	let cases: &[Case] = &[
		(None, None, DEFAULT, None, DEFAULT),
		(None, None, DEFAULT, Some("vim"), "vim"),
		(None, None, "shell", Some("vim"), "shell"),
		(None, Some("tab"), DEFAULT, Some("vim"), "tab"),
		(None, Some("tab"), "shell", None, "tab"),
		(Some("mine"), None, DEFAULT, Some("vim"), "mine"),
		(Some("mine"), Some("tab"), "shell", Some("vim"), "mine"),
		(None, None, "shell", None, "shell"),
		(None, None, "", Some("vim"), ""),
		(None, None, DEFAULT, Some(""), ""),
	];
	for &(custom, tab, shell, job, expected) in cases {
		assert_eq!(
			title(custom, tab, shell, job),
			expected,
			"custom {custom:?}, tab {tab:?}, shell {shell:?}, job {job:?}"
		);
	}
}

#[test]
fn every_source_is_tried_in_order_for_all_shapes() {
	let customs = [None, Some(""), Some("mine")];
	let tabs = [None, Some(""), Some("tab")];
	let shells = [DEFAULT, "", "shell"];
	let jobs = [None, Some(""), Some("job")];
	for custom in customs {
		for tab in tabs {
			for shell in shells {
				for job in jobs {
					let wanted = custom
						.or(tab)
						.or((shell != DEFAULT).then_some(shell))
						.or(job)
						.unwrap_or(DEFAULT);
					assert_eq!(
						title(custom, tab, shell, job),
						wanted,
						"{custom:?} {tab:?} {shell:?} {job:?}"
					);
				}
			}
		}
	}
}
