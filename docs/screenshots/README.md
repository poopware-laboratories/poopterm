# Pull request screenshots

Before-and-after screenshots that pull requests link to, kept on `main` so the
links keep working. Each folder belongs to one pull request:

| Folder | Pull request |
|---|---|
| [minimal/](minimal/) | Minimal desktop style with a Flat comparison, macOS and Linux tab bars, command palette and Settings |
| `ui-header/` | #136, flat header bar in a proportional UI font |
| `antialiased-shapes/` | #137, antialiased rounded corners |
| `sidebar/` | #138, tab sidebar drawn like the header bar |
| `status/` | #139, status bar in the header's colors |
| `overlay-screenshots/` | #140, search box and command palette as popovers |
| `rename-screenshots/` | #141, palette kept open to rename a tab |
| `gpu-images/` | images drawn as GPU textures, beside software |
| `gpu-settings/` | the Settings window drawn on the GPU, beside software |
| `light-brights/` | bright colors (bold prompts) readable on light themes |
| `window-buttons/` | Linux window buttons in the header: light and dark, hovered and pressed; `auto` on sway (none) and `client` with the portal's `appmenu:close` |
| `chrome-colors/` | chrome colors derived from the theme, muted inactive tabs and 8 px padding, before and after in poop, darkmode and light-mode |
| `settings-focus/` | the Settings window with the keyboard focus ring on a control (Font size minus on the Appearance page, a switch on Layout), poop and light-mode; composed from the window's own scene, since keystrokes cannot reach the window in the capture setup |
| `dim-panes/` | two split panes showing the same screen, the focused one at full strength and the inactive one dimmed with a hollow cursor, poop and light-mode; drawn with the grid renderer itself |
| `palette-arrows/` | the command palette with the fourth row selected by the arrow keys, poop and light-mode; drawn from the model, since keystrokes cannot reach the window in the capture setup |
| `settings-segmented/` | the Layout page with a Top | Side segmented control for tab position, poop and light-mode; drawn by the page's own function, since keystrokes cannot open the window in the capture setup |
| `settings-nav/` | the Settings window with a sidebar of pages in place of the header buttons and back button, before and after; drawn from the page models, since keystrokes cannot open the window in the capture setup |
| `settings-switches/` | the Layout page's rows with switches in place of Enabled/Disabled buttons, poop and light-mode; drawn with the page's own pen calls, since keystrokes cannot open the window in the capture setup |
| `pane-badge/` | tabs that hold split panes show a panes icon, accent when active and muted otherwise, poop and light-mode; drawn with the header's own drawing code, since the capture setup cannot split a pane |
| `tab-bar/` | the header's new shape: 40 px high, the active tab joined to the terminal with rounded top corners, before and after in poop and light-mode |
| `palette-hints/` | each palette command's shortcut shown at its row's right end; the palette drawn from its model, since keystrokes cannot reach the window in the capture setup |
| `settings-rows/` | the Settings main page with its rows laid out from one table of gaps, before and after in poop and light-mode; drawn from the page's model, since keystrokes cannot open the window in the capture setup |
| `about-page/` | the About page centered with the name, release and tagline above quiet notices, before and after in poop and light-mode; drawn from the page's model, since keystrokes cannot open the window in the capture setup |
| `search-controls/` | the search box with previous, next, case and close buttons (case on, next hovered), against the old bare field; drawn from the model, since keystrokes cannot open the search box in the capture setup |
| `window-frame/` | `window_frame = "none"` on macOS: `before-framed.png` is the default window with traffic lights, `after-square.png` the square window with the tab bar flush at the top, `after-square-no-tabs.png` with tabs hidden (just the terminal and status bar); captured from the release build with `screencapture -l`, since keystrokes cannot open Settings in the capture setup |
| `ligatures/` | #493, JetBrains Mono `calt` ligatures drawn through the shaped glyph path |
| `text-contrast/` | #490, small terminal text with and without edge contrast |
| `font-styles/` | #489, real bold, italic and bold-italic faces selected from the configured family, beside synthetic fallbacks |
| `sleek-ui/` | prototype of `chrome_style = "bevel"`, a chrome lit from above (bevelled bars and buttons, glossy active tab and selection, sunken fields, popover shadows): `before/` is the default flat look, `after/` the bevelled one, each with tabs and the command palette, the sidebar and search box, and Settings on its Appearance and Layout pages (with the Flat \| Bevel control it had then; Bevel is now set only in `config.toml`), in poop and light-mode; drawn from the window's own models by the ignored `chrome_mockup` test; `window/` is the release build on Metal, flat and bevel, captured with `screencapture -l` |

New screenshots go into a new folder here, in the same pull request they
illustrate, never on a separate branch; see
[visual checks](../testing.md#visual-checks).
