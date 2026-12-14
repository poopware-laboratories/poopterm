//! Tests of the overlay models: the palette's matching, and where the
//! search box and command palette float and what they show.
use super::{
	contrast::{TEXT, ratio},
	header::{TabPalette, header_colors},
	overlays::{
		PALETTE_COMMANDS, Place, command_action, command_palette, palette_commands, palette_matches,
		palette_row_at, search_box, search_buttons, selected_command, shortcut_hints, stays_open,
		step_selection,
	},
	search_controls::{SearchControl, geometry},
};
use crate::{
	input::shortcuts::{ShortcutAction, Shortcuts},
	render::{
		header::{HeaderColors, Rect, pressed_fill},
		popover::Popover,
	},
	theme::{Theme, ThemeKind},
};

fn theme() -> Theme {
	Theme::from_kind(ThemeKind::MacOsDark)
}

fn place(window: (usize, usize), scale: usize) -> Place {
	Place {
		window,
		top: 44 * scale,
		scale,
	}
}

fn search(query: &str, matches: usize, current: usize) -> Popover<'_> {
	search_box(
		place((1000, 600), 1),
		(query, matches, current),
		14.0,
		&theme(),
	)
}

fn palette(query: &str, renaming: bool) -> Popover<'_> {
	command_palette(place((1000, 600), 1), (query, renaming), 14.0, &theme())
}

fn texts<'a>(popover: &Popover<'a>) -> Vec<&'a str> {
	popover.rows.iter().map(|row| row.text).collect()
}

#[test]
fn an_empty_query_matches_every_command_in_order() {
	assert_eq!(palette_matches(""), palette_commands());
}

/// The palette's own commands, then the other shortcut actions.
const EVERY: [&str; 28] = [
	"New tab",
	"Settings",
	"About poopterm",
	"Cycle theme",
	"Copy last command output",
	"Close tab",
	"Rename active tab",
	"Save scrollback to file",
	"Broadcast input to all panes",
	"Search",
	"Previous prompt",
	"Next prompt",
	"Zoom in",
	"Zoom out",
	"Reset zoom",
	"Split right",
	"Split down",
	"Focus pane left",
	"Focus pane right",
	"Focus pane above",
	"Focus pane below",
	"Next pane",
	"Previous pane",
	"Copy",
	"Paste",
	"Previous tab",
	"Next tab",
	"Quick select",
];

#[test]
fn the_palette_offers_its_commands_then_every_shortcut_action_once() {
	assert_eq!(palette_commands(), EVERY);
	for action in ShortcutAction::ALL {
		let listed = EVERY.iter().filter(|&&c| c == action.label()).count();
		let expected = usize::from(action != ShortcutAction::CommandPalette);
		assert_eq!(listed, expected, "{action:?}");
		assert_eq!(command_action(action.label()), Some(action));
	}
	assert_eq!(command_action("Settings"), Some(ShortcutAction::Settings));
}

#[test]
fn a_name_typed_whole_or_as_a_start_comes_first() {
	assert_eq!(
		palette_matches("copy"),
		["Copy", "Copy last command output"]
	);
	assert_eq!(
		palette_matches("next"),
		["Next prompt", "Next pane", "Next tab"]
	);
	// No name is or starts with "pane": matches keep the palette's order.
	let pane = [
		"Broadcast input to all panes",
		"Focus pane left",
		"Focus pane right",
		"Focus pane above",
		"Focus pane below",
		"Next pane",
		"Previous pane",
	];
	assert_eq!(palette_matches("pane"), pane);
	assert_eq!(
		palette_matches("Zoom"),
		["Zoom in", "Zoom out", "Reset zoom"]
	);
}

#[test]
fn palette_taps_hit_only_visible_rows_and_respect_the_current_query() {
	let place = place((390, 844), 1);
	let theme = theme();
	let palette = command_palette(place, ("settings", false), 14.0, &theme);
	let row = palette.rows.first().unwrap().rect;
	let center = (row.0 + row.2 / 2, row.1 + row.3 / 2);
	let center = (center.0 as f64, center.1 as f64);
	assert_eq!(
		palette_row_at(
			place,
			("settings", false),
			false,
			center,
			&theme,
			(super::bevel::Look::Flat, 0)
		),
		Some(0)
	);
	assert_eq!(
		palette_row_at(
			place,
			("settings", false),
			true,
			center,
			&theme,
			(super::bevel::Look::Flat, 0)
		),
		None
	);
	assert_eq!(
		palette_row_at(
			place,
			("settings", false),
			false,
			(0.0, 0.0),
			&theme,
			(super::bevel::Look::Flat, 0)
		),
		None
	);
	assert_eq!(
		palette_row_at(
			place,
			("no match", false),
			false,
			center,
			&theme,
			(super::bevel::Look::Flat, 0)
		),
		None
	);
}

#[test]
fn commands_match_anywhere_in_their_name_ignoring_case() {
	assert_eq!(
		palette_matches("tab"),
		[
			"New tab",
			"Close tab",
			"Rename active tab",
			"Previous tab",
			"Next tab"
		]
	);
	assert_eq!(palette_matches("SETT"), ["Settings"]);
	assert_eq!(
		palette_matches("t p"),
		["About poopterm", "Next prompt", "Next pane"]
	);
	assert_eq!(palette_matches("zzz"), Vec::<&str>::new());
}

#[test]
fn matching_lowers_the_case_of_letters_beyond_ascii_too() {
	// No command holds these, but lowering must not panic or match wrongly.
	assert!(palette_matches("ÉCRAN").is_empty());
	assert_eq!(palette_matches("ABOUT POOPTERM"), ["About poopterm"]);
}

#[test]
fn the_search_box_floats_at_the_top_right_below_the_tabs() {
	let popover = search("poop", 8, 0);
	assert_eq!(popover.rect, (608, 52, 380, 50));
	assert_eq!(popover.field.rect, (616, 60, 242, 34));
	assert_eq!(popover.field.text, "poop");
	assert_eq!(popover.field.placeholder, "Find");
	assert!(popover.rows.is_empty() && popover.note.is_none());
}

#[test]
fn the_search_box_counts_matches_once_there_is_a_query() {
	assert_eq!(search("", 0, 0).field.trailing, None);
	assert_eq!(search("", 5, 2).field.trailing, None);
	assert_eq!(
		search("x", 0, 0).field.trailing.as_deref(),
		Some("No matches")
	);
	assert_eq!(search("x", 8, 0).field.trailing.as_deref(), Some("1 of 8"));
	assert_eq!(search("x", 8, 7).field.trailing.as_deref(), Some("8 of 8"));
}

#[test]
fn a_narrow_window_narrows_the_search_box_to_its_margins() {
	let popover = search_box(place((300, 600), 1), ("x", 1, 0), 14.0, &theme());
	assert_eq!(popover.rect, (12, 52, 276, 50));
	let tiny = search_box(place((10, 600), 1), ("x", 1, 0), 14.0, &theme());
	assert_eq!((tiny.rect.0, tiny.rect.2), (0, 0));
	assert_eq!(tiny.field.rect.2, 0);
}

#[test]
fn the_search_box_doubles_at_twice_the_scale() {
	let popover = search_box(place((2000, 1200), 2), ("x", 1, 0), 28.0, &theme());
	assert_eq!(popover.rect, (2000 - 760 - 24, 104, 760, 100));
	assert_eq!(popover.field.rect, (2000 - 760 - 24 + 16, 120, 484, 68));
	assert_eq!(popover.style.scale, 2);
}

#[test]
fn popovers_take_the_header_colors_with_readable_dim_text() {
	let theme = theme();
	for popover in [search("x", 1, 0), palette("", false)] {
		let colors = header_colors(&theme);
		let dim = TabPalette::new(&theme).dim;
		assert_eq!(popover.style.colors, HeaderColors { dim, ..colors });
		assert_eq!(popover.style.px, 14.0);
	}
}

#[test]
fn the_palette_floats_centered_under_the_tabs() {
	let popover = palette("", false);
	assert_eq!(
		(popover.rect.0, popover.rect.1, popover.rect.2),
		(240, 68, 520)
	);
	assert_eq!(popover.field.rect, (248, 76, 504, 34));
	assert_eq!(popover.field.placeholder, "Run a command");
	assert_eq!(popover.field.trailing, None);
}

#[test]
fn the_palette_lists_every_matching_command_in_rows_below_the_field() {
	let popover = palette("", false);
	// As many as fit above the window's bottom: 14 of 28 at 600 pixels.
	assert_eq!(texts(&popover), EVERY[..14]);
	for (index, row) in popover.rows.iter().enumerate() {
		assert_eq!(row.rect, (248, 114 + 32 * index, 504, 32), "row {index}");
	}
	// The field, the rows, and the inset below them.
	assert_eq!(popover.rect.3, 46 + 14 * 32 + 8);
	assert!(popover.note.is_none());
}

#[test]
fn the_first_match_is_selected_as_enter_runs_it() {
	for query in ["", "tab", "o", "copy"] {
		let popover = palette(query, false);
		let selected: Vec<_> = popover.rows.iter().filter(|row| row.selected).collect();
		assert_eq!(selected.len(), 1, "{query:?}");
		assert_eq!(selected[0].text, palette_matches(query)[0], "{query:?}");
		assert!(popover.rows[0].selected, "{query:?}");
	}
}

#[test]
fn the_palette_shrinks_to_its_matches() {
	let popover = palette("tab", false);
	assert_eq!(
		texts(&popover),
		[
			"New tab",
			"Close tab",
			"Rename active tab",
			"Previous tab",
			"Next tab"
		]
	);
	assert_eq!(popover.rect.3, 46 + 5 * 32 + 8);
	assert_eq!(popover.field.text, "tab");
}

#[test]
fn without_matches_the_palette_says_so_in_a_row_of_its_own() {
	let popover = palette("zzz", false);
	assert!(popover.rows.is_empty());
	let (rect, note) = popover.note.unwrap();
	assert_eq!(note, "No matching commands");
	assert_eq!(rect, (248, 114, 504, 32));
	assert_eq!(popover.rect.3, 46 + 32 + 8);
}

#[test]
fn renaming_a_tab_shows_its_name_and_what_the_keys_do() {
	let popover = palette("my shell", true);
	assert!(popover.rows.is_empty(), "no commands while renaming");
	assert_eq!(popover.field.text, "my shell");
	assert_eq!(popover.field.placeholder, "Tab name");
	let (_, note) = popover.note.unwrap();
	assert_eq!(note, "Enter renames the tab, Esc cancels");
	// A name that matches commands lists none of them.
	assert!(palette("tab", true).rows.is_empty());
}

#[test]
fn a_short_window_lists_only_the_rows_that_fit() {
	// From 68 down: the field takes 46, then rows of 32 and an inset of 8.
	for (height, rows) in [
		(600, 14),
		(300, 5),
		(250, 4),
		(249, 3),
		(186, 2),
		(185, 1),
		(154, 1),
	] {
		let popover = command_palette(place((1000, height), 1), ("", false), 14.0, &theme());
		assert_eq!(popover.rows.len(), rows, "height {height}");
		assert!(popover.rect.1 + popover.rect.3 <= height, "height {height}");
	}
	// Always one line, however short.
	let tiny = command_palette(place((1000, 50), 1), ("", false), 14.0, &theme());
	assert_eq!(tiny.rows.len(), 1);
}

#[test]
fn the_palette_doubles_at_twice_the_scale() {
	let popover = command_palette(place((2000, 1200), 2), ("", false), 28.0, &theme());
	assert_eq!(popover.rect, (480, 136, 1040, 2 * (46 + 14 * 32 + 8)));
	assert_eq!(popover.rows[1].rect, (496, 136 + 92 + 64, 1008, 64));
}

/// Whether `inner` lies inside `outer`.
fn inside(inner: Rect, outer: Rect) -> bool {
	inner.0 >= outer.0
		&& inner.1 >= outer.1
		&& inner.0 + inner.2 <= outer.0 + outer.2
		&& inner.1 + inner.3 <= outer.1 + outer.3
}

#[test]
fn fields_and_rows_stay_inside_their_popover_in_order_at_any_size() {
	let theme = theme();
	for scale in [1, 2, 3] {
		for width in (60..1400).step_by(97) {
			for height in (220..1000).step_by(71) {
				let place = place((width * scale, height * scale), scale);
				let at = format!("{width}×{height} at {scale}x");
				let popovers = [
					search_box(place, ("x", 3, 1), 14.0, &theme),
					command_palette(place, ("", false), 14.0, &theme),
					command_palette(place, ("zzz", false), 14.0, &theme),
					command_palette(place, ("name", true), 14.0, &theme),
				];
				for popover in popovers {
					let rect = popover.rect;
					assert!(rect.0 + rect.2 <= width * scale, "{at}: {rect:?}");
					assert!(rect.1 + rect.3 <= height * scale, "{at}: {rect:?}");
					assert!(inside(popover.field.rect, rect), "{at}");
					let mut bottom = popover.field.rect.1 + popover.field.rect.3;
					let lines = popover.rows.iter().map(|row| row.rect);
					for line in lines.chain(popover.note.map(|(rect, _)| rect)) {
						assert!(inside(line, rect), "{at}: {line:?} in {rect:?}");
						assert!(line.1 >= bottom, "{at}: lines overlap");
						bottom = line.1 + line.3;
					}
				}
			}
		}
	}
}

fn every_theme() -> Vec<Theme> {
	let mut kinds = vec![ThemeKind::MacOsDark];
	while kinds.last().unwrap().next() != ThemeKind::MacOsDark {
		kinds.push(kinds.last().unwrap().next());
	}
	kinds.into_iter().map(Theme::from_kind).collect()
}

#[test]
fn every_theme_keeps_popover_text_readable_where_it_is_drawn() {
	use super::contrast::{TEXT, ratio};
	for theme in every_theme() {
		let place = place((1000, 600), 1);
		let colors = command_palette(place, ("", false), 14.0, &theme)
			.style
			.colors;
		let name = theme.kind.name();
		// The query and caret on the field, rows on the panel and the
		// selected row; the placeholder, count and note are dim.
		let drawn = [
			("query", colors.fg, colors.hover),
			("row", colors.fg, colors.bar),
			("selected row", colors.fg, colors.raised),
			("placeholder", colors.dim, colors.hover),
			("count", colors.dim, colors.hover),
			("note", colors.dim, colors.bar),
		];
		for (what, color, under) in drawn {
			let contrast = ratio(color, under);
			assert!(
				contrast >= TEXT,
				"{name}: {what} {color:06x} on {under:06x} is {contrast:.2}"
			);
		}
	}
}

#[test]
fn spaces_in_a_query_match_like_any_other_character() {
	assert_eq!(palette_matches("w t"), ["New tab"]);
	assert_eq!(
		palette_matches(" tab"),
		[
			"New tab",
			"Close tab",
			"Rename active tab",
			"Previous tab",
			"Next tab"
		]
	);
	assert!(palette_matches("tab ").is_empty());
	assert_eq!(palette_matches(" ").len(), 24, "all but the one-word names");
}

#[test]
fn typing_a_whole_command_name_selects_that_command() {
	for command in EVERY {
		for query in [command.to_owned(), command.to_uppercase()] {
			let popover = palette(&query, false);
			assert_eq!(texts(&popover)[0], command, "{query:?}");
			assert!(popover.rows[0].selected, "{query:?}");
		}
	}
}

#[test]
fn a_query_longer_than_every_command_matches_none() {
	let long = "New tab".repeat(10);
	assert!(palette_matches(&long).is_empty());
	assert_eq!(palette(&long, false).field.text, long);
}

#[test]
fn both_popovers_float_a_fixed_distance_below_the_top_of_the_terminal() {
	let theme = theme();
	for top in [0, 30, 44, 100] {
		let place = Place {
			window: (1000, 600),
			top,
			scale: 1,
		};
		let search = search_box(place, ("x", 1, 0), 14.0, &theme);
		let palette = command_palette(place, ("", false), 14.0, &theme);
		assert_eq!(search.rect.1, top + 8, "top {top}");
		assert_eq!(palette.rect.1, top + 24, "top {top}");
		assert_eq!(palette.rows[0].rect.1, top + 24 + 46, "top {top}");
	}
}

#[test]
fn the_palette_triples_at_three_times_the_scale() {
	let popover = command_palette(place((3000, 1800), 3), ("tab", false), 42.0, &theme());
	assert_eq!(popover.rect, (720, 132 + 72, 1560, 3 * (46 + 5 * 32 + 8)));
	assert_eq!(popover.field.rect, (744, 228, 1512, 102));
	assert_eq!(popover.rows[2].rect, (744, 204 + 138 + 192, 1512, 96));
}

#[test]
fn rows_and_notes_line_up_with_the_field() {
	for (query, renaming) in [("", false), ("zzz", false), ("x", true)] {
		let popover = palette(query, renaming);
		let field = popover.field.rect;
		let lines = popover.rows.iter().map(|row| row.rect);
		for line in lines.chain(popover.note.map(|(rect, _)| rect)) {
			assert_eq!((line.0, line.2), (field.0, field.2), "{query:?}");
		}
	}
}

#[test]
fn renaming_with_an_empty_name_shows_the_placeholder_and_the_note() {
	let popover = palette("", true);
	assert_eq!(popover.field.text, "");
	assert_eq!(popover.field.placeholder, "Tab name");
	let (rect, note) = popover.note.unwrap();
	assert_eq!(note, "Enter renames the tab, Esc cancels");
	assert_eq!(rect, popover_row(0));
	assert_eq!(popover.rect.3, 46 + 32 + 8, "one line for the note");
}

fn popover_row(index: usize) -> Rect {
	(248, 114 + 32 * index, 504, 32)
}

#[test]
fn only_renaming_a_tab_keeps_the_palette_open_to_edit_the_name() {
	for command in PALETTE_COMMANDS {
		assert_eq!(
			stays_open(command),
			command == "Rename active tab",
			"{command}"
		);
	}
	// The palette then shows the name in its field, not commands.
	let popover = palette("Shell", true);
	assert!(popover.rows.is_empty() && popover.field.text == "Shell");
}

#[test]
fn what_people_type_to_rename_a_tab_keeps_the_palette_open() {
	// Enter runs the first match; only the rename command keeps the palette.
	let enter = |query: &str| palette_matches(query).first().copied();
	for query in ["rename", "REN", "active", "Rename active tab"] {
		assert_eq!(enter(query), Some("Rename active tab"), "{query:?}");
		assert!(enter(query).is_some_and(stays_open), "{query:?}");
	}
	// "tab" first matches "New tab", which closes the palette.
	for query in ["tab", "new", "settings", "close", "copy"] {
		let command = enter(query).unwrap();
		assert!(!stays_open(command), "{query:?} runs {command}");
	}
	// Nothing matched: Enter closes the palette.
	assert!(!enter("zzz").is_some_and(stays_open));
	// Commands are compared whole, as the palette lists them.
	assert!(!stays_open("rename active tab") && !stays_open("Rename"));
}

#[test]
fn commands_with_a_shortcut_name_its_action() {
	assert_eq!(command_action("New tab"), Some(ShortcutAction::NewTab));
	assert_eq!(
		command_action("Cycle theme"),
		Some(ShortcutAction::CycleTheme)
	);
	assert_eq!(command_action("Close tab"), Some(ShortcutAction::CloseTab));
	for command in ["About poopterm", "Rename active tab", "nonsense", ""] {
		assert_eq!(command_action(command), None, "{command:?}");
	}
}

#[test]
fn every_named_command_is_a_palette_command() {
	let named: Vec<_> = PALETTE_COMMANDS
		.into_iter()
		.filter(|command| command_action(command).is_some())
		.collect();
	assert_eq!(named, ["New tab", "Settings", "Cycle theme", "Close tab"]);
}

#[test]
fn hints_show_each_commands_bound_chord_in_the_platform_style() {
	let shortcuts = Shortcuts::from_config("shortcut_new_tab = ctrl+shift+n");
	let hints = shortcut_hints(&shortcuts, false);
	assert_eq!(hints("New tab").as_deref(), Some("Ctrl+Shift+N"));
	assert_eq!(hints("Settings"), Some(shortcuts.settings.display(false)));
	let hints = shortcut_hints(&shortcuts, true);
	assert_eq!(hints("New tab").as_deref(), Some("⌃⇧N"));
}

#[test]
fn a_rebound_shortcut_shows_in_the_hint() {
	let shortcuts = Shortcuts::from_config("shortcut_close_tab = alt+q");
	assert_eq!(
		shortcut_hints(&shortcuts, false)("Close tab").as_deref(),
		Some("Alt+Q")
	);
}

#[test]
fn rows_get_their_hints_and_the_rest_stay_bare() {
	let mut popover = palette("", false);
	assert!(popover.rows.iter().all(|row| row.hint.is_none()));
	let shortcuts = Shortcuts::from_config("");
	popover.add_hints(shortcut_hints(&shortcuts, false));
	let hinted: Vec<_> = popover
		.rows
		.iter()
		.filter(|row| row.hint.is_some())
		.map(|row| row.text)
		.collect();
	// Every row with a shortcut, of those that fit: all but the palette's
	// own commands that have none.
	let mut expected = vec!["New tab", "Settings", "Cycle theme", "Close tab"];
	expected.extend(&EVERY[9..14]);
	assert_eq!(hinted, expected);
}

#[test]
fn a_note_row_takes_no_hint() {
	let mut popover = palette("zzz", false);
	assert!(popover.rows.is_empty());
	popover.add_hints(|_| Some("Ctrl+X".to_owned()));
	assert!(popover.note.is_some() && popover.rows.is_empty());
}

#[test]
fn hints_follow_the_rows_a_query_leaves() {
	let shortcuts = Shortcuts::from_config("");
	let mut popover = palette("tab", false);
	popover.add_hints(shortcut_hints(&shortcuts, false));
	let shown: Vec<_> = popover
		.rows
		.iter()
		.map(|row| (row.text, row.hint.is_some()))
		.collect();
	assert_eq!(
		shown,
		[
			("New tab", true),
			("Close tab", true),
			("Rename active tab", false),
			("Previous tab", true),
			("Next tab", true)
		]
	);
}

#[test]
fn hints_leave_the_rows_text_and_selection_alone() {
	let mut plain = palette("", false);
	let mut hinted = palette("", false);
	hinted.add_hints(|_| Some("X".to_owned()));
	assert_eq!(texts(&plain), texts(&hinted));
	let selected = |popover: &Popover| {
		popover
			.rows
			.iter()
			.map(|row| row.selected)
			.collect::<Vec<_>>()
	};
	assert_eq!(selected(&plain), selected(&hinted));
	plain.add_hints(|_| None);
	assert!(plain.rows.iter().all(|row| row.hint.is_none()));
}

#[test]
fn adding_hints_again_replaces_the_old_ones() {
	let mut popover = palette("", false);
	popover.add_hints(|_| Some("old".to_owned()));
	popover.add_hints(|command| (command == "Settings").then(|| "new".to_owned()));
	let hints: Vec<_> = popover
		.rows
		.iter()
		.filter_map(|row| row.hint.as_deref())
		.collect();
	assert_eq!(hints, ["new"]);
}

#[test]
fn the_search_box_starts_with_no_buttons_until_they_are_added() {
	assert!(search("x", 1, 0).buttons.is_empty());
}

#[test]
fn the_search_boxs_buttons_sit_where_the_geometry_puts_them() {
	let place = place((1000, 600), 1);
	let buttons = search_buttons(place, false, None);
	let rects: Vec<_> = buttons.iter().map(|button| button.rect).collect();
	let wanted: Vec<_> = geometry(place)
		.buttons
		.into_iter()
		.map(|(_, rect)| rect)
		.collect();
	assert_eq!(rects, wanted);
	let glyphs: Vec<_> = buttons.iter().map(|button| button.glyph).collect();
	assert_eq!(glyphs, ["↑", "↓", "Aa", "×"]);
}

#[test]
fn only_the_case_button_is_on_and_only_the_hovered_one_is_lit() {
	let place = place((1000, 600), 1);
	let flags = |case, hover| {
		search_buttons(place, case, hover)
			.iter()
			.map(|button| (button.hovered, button.active))
			.collect::<Vec<_>>()
	};
	assert_eq!(flags(false, None), [(false, false); 4]);
	assert_eq!(
		flags(true, Some(SearchControl::Close)),
		[(false, false), (false, false), (false, true), (true, false)]
	);
}

#[test]
fn a_window_too_narrow_for_buttons_gets_none() {
	assert!(search_buttons(place((200, 400), 1), true, None).is_empty());
}

#[test]
fn the_field_never_runs_under_a_button_at_any_window_width() {
	for width in [120, 260, 340, 420, 700, 1400] {
		let place = place((width, 600), 1);
		let popover = search_box(place, ("query", 12, 3), 14.0, &theme());
		let field_end = popover.field.rect.0 + popover.field.rect.2;
		for button in search_buttons(place, false, None) {
			assert!(button.rect.0 >= field_end, "at {width}");
		}
		let panel_end = popover.rect.0 + popover.rect.2;
		assert!(field_end <= panel_end, "at {width}");
	}
}

#[test]
fn a_lit_buttons_glyph_reads_on_its_fill_in_every_built_in_theme() {
	let mut kinds = vec![ThemeKind::MacOsDark];
	while kinds.last().unwrap().next() != ThemeKind::MacOsDark {
		kinds.push(kinds.last().unwrap().next());
	}
	for kind in kinds {
		let theme = Theme::from_kind(kind);
		let colors = search_box(place((1000, 600), 1), ("", 0, 0), 14.0, &theme)
			.style
			.colors;
		for fill in [colors.hover, pressed_fill(colors)] {
			let contrast = ratio(colors.fg, fill);
			assert!(contrast >= TEXT, "{kind:?} on {fill:06x}: {contrast:.2}");
		}
		let resting = ratio(colors.dim, colors.bar);
		assert!(resting >= TEXT, "{kind:?} at rest: {resting:.2}");
	}
}

#[test]
fn every_state_of_the_search_buttons_lights_the_right_ones() {
	let place = place((1000, 600), 1);
	let controls = [
		SearchControl::Previous,
		SearchControl::Next,
		SearchControl::Case,
		SearchControl::Close,
	];
	for case in [false, true] {
		for hover in controls.iter().map(|&control| Some(control)).chain([None]) {
			for (index, button) in search_buttons(place, case, hover).iter().enumerate() {
				assert_eq!(button.hovered, hover == Some(controls[index]), "{index}");
				assert_eq!(button.active, case && index == 2, "{index}");
			}
		}
	}
}

#[test]
fn the_search_buttons_double_at_twice_the_scale() {
	let one = search_buttons(place((1000, 600), 1), false, None);
	let two = search_buttons(place((2000, 1200), 2), false, None);
	assert_eq!(one.len(), two.len());
	for (a, b) in one.iter().zip(&two) {
		assert_eq!((b.rect.2, b.rect.3), (a.rect.2 * 2, a.rect.3 * 2));
	}
}

#[test]
fn the_buttons_stay_with_the_search_box_in_a_narrow_window() {
	let place = place((300, 600), 1);
	let popover = search_box(place, ("x", 1, 0), 14.0, &theme());
	let end = popover.rect.0 + popover.rect.2;
	let buttons = search_buttons(place, false, None);
	assert_eq!(buttons.len(), 4);
	for button in &buttons {
		assert!(button.rect.0 + button.rect.2 <= end);
	}
	assert!(popover.field.rect.2 >= 100);
}

#[test]
fn the_search_box_still_counts_matches_beside_its_buttons() {
	let popover = search("word", 20, 4);
	assert_eq!(popover.field.trailing.as_deref(), Some("5 of 20"));
	assert_eq!(popover.field.placeholder, "Find");
}

#[test]
fn stepping_moves_one_row_and_wraps_at_both_ends() {
	assert_eq!(step_selection(0, 7, 1), 1);
	assert_eq!(step_selection(6, 7, 1), 0, "past the last row to the first");
	assert_eq!(
		step_selection(0, 7, -1),
		6,
		"before the first row to the last"
	);
	assert_eq!(step_selection(3, 7, -1), 2);
}

#[test]
fn stepping_with_no_rows_stays_at_the_top() {
	for delta in [-3, -1, 0, 1, 3] {
		assert_eq!(step_selection(0, 0, delta), 0);
		assert_eq!(step_selection(5, 0, delta), 0);
	}
}

#[test]
fn a_selection_past_the_rows_a_query_left_counts_as_the_first_before_stepping() {
	// Seven rows were shown and the sixth selected; the query now leaves two.
	assert_eq!(step_selection(5, 2, 1), 1, "down from the first");
	assert_eq!(
		step_selection(5, 2, -1),
		1,
		"up from the first wraps to the last"
	);
	assert_eq!(step_selection(1, 1, 1), 0);
}

#[test]
fn stepping_a_whole_lap_comes_back_to_where_it_started() {
	for count in 1..=7 {
		for start in 0..count {
			let mut at = start;
			for _ in 0..count {
				at = step_selection(at, count, 1);
			}
			assert_eq!(at, start, "{count} rows from {start}");
		}
	}
}

#[test]
fn the_selected_command_is_the_row_at_that_index_among_the_matches() {
	for (index, command) in PALETTE_COMMANDS.iter().enumerate() {
		assert_eq!(selected_command("", index), Some(*command));
	}
	let tabs = palette_matches("tab");
	assert_eq!(selected_command("tab", 1), Some(tabs[1]));
}

#[test]
fn a_selection_past_the_matches_runs_the_last_one_and_none_runs_nothing() {
	let tabs = palette_matches("tab");
	assert_eq!(selected_command("tab", 99), tabs.last().copied());
	assert_eq!(selected_command("zzz", 0), None);
	assert_eq!(selected_command("zzz", 4), None);
}

#[test]
fn enter_with_the_selection_at_the_top_runs_what_it_always_did() {
	for query in ["", "tab", "SETT", "t p"] {
		assert_eq!(
			selected_command(query, 0),
			palette_matches(query).first().copied(),
			"{query:?}"
		);
	}
}

#[test]
fn selecting_a_row_marks_exactly_that_row() {
	for index in 0..PALETTE_COMMANDS.len() {
		let mut popover = palette("", false);
		popover.select(index);
		let marked: Vec<_> = popover
			.rows
			.iter()
			.enumerate()
			.filter(|(_, row)| row.selected)
			.map(|(at, _)| at)
			.collect();
		assert_eq!(marked, [index]);
	}
}

#[test]
fn selecting_past_the_last_row_marks_the_last_one() {
	let mut popover = palette("tab", false);
	let last = popover.rows.len() - 1;
	popover.select(99);
	assert!(popover.rows[last].selected);
	assert_eq!(popover.rows.iter().filter(|row| row.selected).count(), 1);
}

#[test]
fn selecting_with_no_rows_changes_nothing() {
	let mut none = palette("zzz", false);
	none.select(3);
	assert!(none.rows.is_empty() && none.note.is_some());
	let mut renaming = palette("name", true);
	renaming.select(0);
	assert!(renaming.rows.is_empty());
}

#[test]
fn selecting_keeps_the_text_and_hints_of_every_row() {
	let mut popover = palette("", false);
	popover.add_hints(|command| (command == "New tab").then(|| "⌘T".to_owned()));
	let before: Vec<_> = popover
		.rows
		.iter()
		.map(|row| (row.text, row.hint.clone()))
		.collect();
	popover.select(2);
	let after: Vec<_> = popover
		.rows
		.iter()
		.map(|row| (row.text, row.hint.clone()))
		.collect();
	assert_eq!(before, after);
}
