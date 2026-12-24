# Configuration

Everything Poopterm can be told: the config file and its keys, themes and
fonts, environment variables, shortcuts, shell integration, sessions and
terminfo. Settings (the menu button, ☰, by the tabs) edits the same file.

- [Config file](#config-file)
- [Themes](#themes)
- [Fonts](#fonts)
- [Layout and window](#layout-and-window)
- [Environment variables](#environment-variables)
- [Shortcuts](#shortcuts)
- [Shell integration](#shell-integration)
- [Working directories and session restore](#working-directories-and-session-restore)
- [Login shell](#login-shell)
- [macOS app bundle](#macos-app-bundle)
- [Terminfo](#terminfo)

## Themes

Poopterm includes Dark Mode, Light Mode, the official Nord palette, all three
Rosé Pine variants (Main, Moon, Dawn), all four Catppuccin flavors, Bark, AMOLED
Black, Dracula and its light Alucard, Gruvbox Dark and Light, Tokyo Night,
Solarized, One Dark, One Half Light, Kanagawa, Everforest Dark, Ayu, Sonokai (a
Monokai Pro-like palette), Night Owl and Light Owl, and signature Poop themes. A theme recolors the terminal itself: its 16 ANSI colors, default
foreground and background, and (where the theme publishes them) cursor and
selection. Switching themes recolors text already on screen and in scrollback;
colors a program set with OSC 4, 10–12, 17 or 19 stay on top of the new theme.
On light themes, bright colors 8–15 are darkened only as far as needed to read.

Name a theme in `config.toml` with `theme = "…"`. The community themes are
named `tokyo-night`, `tokyo-night-storm`, `tokyo-night-light`,
`solarized-dark` (or `solarized`), `solarized-light`, `one-dark`,
`one-half-light` (or `one-light`), `kanagawa-wave` (or `kanagawa`),
`kanagawa-dragon`, `kanagawa-lotus`, `everforest-dark` (or `everforest`), `ayu-dark` (or `ayu`), `ayu-mirage`, `ayu-light`,
`sonokai`, `night-owl` and `light-owl` (or `night-owl-light`). Where a
published text color is too faint for tabs, buttons and popovers to stay at
WCAG AA, a stronger color of the same palette draws the text: `base1` in
Solarized Dark, `base02` in Solarized Light `lotusInk2` in Kanagawa Lotus
and the opaque text color in Ayu Light.

To follow the desktop's light or dark appearance, name a theme for each:

```toml
theme_light = "catppuccin-latte"
theme_dark = "catppuccin-mocha"
```

The window switches as soon as the desktop does. While the desktop has not
said, or for an appearance without its own key, `theme` shows; and
`POOPTERM_THEME` wins over all three.

| Theme | Author | License | Source |
|-------|--------|---------|--------|
| Nord | Arctic Ice Studio & Sven Greb | MIT | nordtheme.com |
| Rosé Pine, Moon, Dawn | Rosé Pine | MIT | rosepinetheme.com |
| Catppuccin (all flavors) | Catppuccin | MIT | catppuccin.com |
| Dracula, Alucard | Zeno Rocha and Dracula Theme | MIT | draculatheme.com |
| Gruvbox Dark, Light | Pavel Pertsev | MIT | github.com/morhetz/gruvbox |
| Tokyo Night, Storm, Light | Enkia | MIT | github.com/enkia/tokyo-night-vscode-theme |
| Solarized Dark, Light | Ethan Schoonover | MIT | github.com/altercation/solarized |
| One Dark | Joshua Dick | MIT | github.com/joshdick/onedark.vim |
| One Half Light | Son A. Pham | MIT | github.com/sonph/onehalf |
| Kanagawa Wave, Dragon, Lotus | Tommaso Laurenzi | MIT | github.com/rebelot/kanagawa.nvim |
| Everforest Dark | sainnhe | MIT | github.com/sainnhe/everforest |
| Ayu Dark, Mirage, Light | Konstantin Pschera & Ike Kurghinyan | MIT | github.com/ayu-theme/vscode-ayu |
| Sonokai | sainnhe | MIT | github.com/sainnhe/sonokai |
| Night Owl, Light Owl | Sarah Drasner | MIT | github.com/sdras/night-owl-vscode-theme |
| Bark | after Chris Kempson's base16 | MIT | github.com/chriskempson/base16 |
| Dark/Light Mode, AMOLED Black, Poop | Poopterm contributors | AGPL-3.0-or-later | this repository |

Settings shows the picked theme's credit under the picker. Choose a theme in **Settings** or press
**Cmd+Shift+T** on macOS or **Ctrl+Shift+T** elsewhere to cycle through them. The selection is saved to a config file
and restored on the next launch. AMOLED Black uses a pure black background with
warm gold accents.

## Config file

The default config path is `~/Library/Application Support/poopterm/config.toml`
on macOS and `~/.config/poopterm/config.toml` on Linux and FreeBSD (or
`$XDG_CONFIG_HOME/poopterm/config.toml` when `XDG_CONFIG_HOME` is set). Open
tabs are kept in `$XDG_STATE_HOME/poopterm` and generated files in
`$XDG_DATA_HOME/poopterm`. Create
the file or open **Settings** from the menu button (☰) by the tabs. Settings
opens in a separate window with a theme picker, wallpaper chooser and strength
control, font-size and scrollback controls, session restore, tab visibility and
orientation, compact tabs, tab-button visibility, and a bottom-bar toggle.
Compact mode gives the active horizontal tab more space while shrinking inactive
tabs. In vertical mode it collapses the sidebar into a narrow icon rail. Click
**Save** to apply the preferences:

```toml
theme = "catppuccin-mocha"
font_size = 18          # Points, 10–32; fractions such as 13.5 work
scrollback_lines = 5000 # 0–100000; 0 disables history
restore_sessions = true
opacity = 100           # main window opacity, 60–100 (macOS, Linux, BSDs)
blur = false            # blur what shows through a translucent window
show_tabs = true
vertical_tabs = false
compact_tabs = false
chrome_style = "flat"   # "flat", "minimal" or "bevel" (only here, not in Settings)
show_new_tab_button = true
show_settings_button = true
show_bottom_bar = true
padding = 0             # Space around the grid in logical pixels, 0–32
reduce_motion = false   # Hold kitty graphics animations on their current frame
touch_ui = "auto"       # "auto", "on" or "off": the key bar and on-screen keyboard
screen_checksums = "off" # "off", "alternate" or "on": answer DECRQCRA (vttest, esctest); on by default in development builds
wallpaper = "/Users/you/Pictures/terminal.webp" # optional PNG, JPEG, or WebP
wallpaper_strength = 35 # 0–100; 0 hides the image, 100 shows it at full strength
shortcut_new_tab = "super+t"
shortcut_settings = "super+,"
shortcut_command_palette = "super+shift+p"
shortcut_cycle_theme = "super+shift+t"
shortcut_search = "super+f"
shortcut_close_tab = "super+w"
```

`renderer` accepts `auto` (the default), `gpu` and `software`. On Linux and
FreeBSD, `auto` and `gpu` draw the terminal grid with Vulkan on Wayland and Xlib
windows, while software paints the wallpaper, tabs and bars around it; elsewhere
all three draw in software for now
([#30](https://github.com/poopware-laboratories/poopterm/issues/30)). `auto`
leaves the window to software when the only Vulkan device is drawn by the CPU
(llvmpipe), which is slower than our software renderer; `gpu` uses it. Both fall
back to software, with a message on standard error, when no device suits the
window or the GPU fails while drawing. The `POOPTERM_RENDERER` environment variable, set to one
of the same three values, overrides `renderer` for one run without changing the
file; any other value is ignored.

The Vulkan renderer uses some optional extensions when the device offers them
and works as before without them. `POOPTERM_VULKAN_DISABLE` turns them off by
short name, comma-separated, or all of them with `all`, for a driver that offers
one but gets it wrong:

| Short name | Extension | What it does |
|---|---|---|
| `incremental_present` | `VK_KHR_incremental_present` | Tells the compositor which rows changed, so it redraws only those |
| `fifo_latest_ready` | `VK_KHR_present_mode_fifo_latest_ready`, or the older `VK_EXT_present_mode_fifo_latest_ready` | Where the window has no mailbox mode (NVIDIA under XWayland), shows the newest frame ready at each refresh instead of the oldest queued, so typing reaches the screen sooner |
| `memory_budget` | `VK_EXT_memory_budget` | Keeps the glyph atlas to half of the video memory still free, leaving room for other programs, instead of a fixed 256 MB cap |

`decorations` chooses who draws the title bar on Linux and FreeBSD Wayland:
`auto` (the default), `client` or `server`. With `auto`, Poopterm puts the
minimize, maximize and close buttons in its tab header, and lets the edges
resize the window, only where the compositor draws no title bar of its own
(GNOME) and the horizontal tab header is shown; elsewhere (sway, KDE, X11) the
desktop keeps decorating. `client` always draws them, `server` never does. The
buttons follow the desktop's `button-layout` read from the settings portal.
When the portal does not answer, plain GNOME gets a close button on the right,
and every other desktop minimize, maximize and close. The settings window does not change this key; edit the file.

`window_frame` makes the window a plain square. `normal` (the default) keeps
the platform's frame; `"none"` removes the title bar, the window buttons (the
macOS traffic lights, or the buttons Poopterm draws on Linux and FreeBSD) and
the rounded corners, leaving the terminal, with the tab bar along the top when
tabs are shown. The empty part of the tab bar still drags the window, and the
edges still resize it. On Linux and FreeBSD it overrides `decorations` and
applies as soon as Settings saves it; on macOS the window is created without a
frame, so the change takes effect at the next launch. Settings > Layout has a
"Square window (no title bar)" switch for it, and unknown values keep the frame.

`chrome_style` chooses how tabs, bars, popovers and Settings are drawn. Pick
Flat or Minimal under **Settings → Layout → Chrome style**, then **Save**.
Bevel is only turned on by writing it in this file. All three styles work with
any theme, and an unknown value falls back to `flat`.

- **Flat** (the default) separates surfaces with color.
- **Bevel** lights bars and buttons from above. Tabs and selected commands
  get glossy accents, fields look inset, and popovers cast shadows. Settings
  does not offer it: write `chrome_style = "bevel"` and restart Poopterm.
- **[Minimal](screenshots/minimal/)** uses smaller toolbar text, an accent
  on the current tab, and a status bar that blends into the terminal. It
  keeps the directory, grid size, running commands, errors, and broadcast
  warnings visible. It omits the theme name and successful exit codes.
  The new tab button follows the tabs when they fit, leaving space to drag
  the window. Appearance shows the selected theme's eight standard ANSI
  colors before you save.

Saving other settings leaves `chrome_style` as you wrote it. With Bevel on,
the Chrome style control shows neither choice selected, and picking one
replaces Bevel in the file.

With Minimal, the command palette shows up to eight matches at a time.
Use the arrow keys, mouse wheel or trackpad to move through results.
Press Enter or click a row to run a command. The shortcut hints follow
your configured bindings.

`touch_ui` turns on the phone UI: tapping the terminal raises the on-screen
keyboard, and a key bar above it adds Esc, Ctrl (held for the next key), Tab,
the arrows, the command palette and a key that hides the keyboard. With
`auto` (the default) it is on when every output is phone-sized (under 600
logical pixels on its short side, in either orientation), or once a finger
touches the window while no mouse or touchpad has moved in it, so a tablet
gets it at the first touch and a laptop's touch screen keeps the desktop UI.
`on` and `off` force it either way. In the phone UI the window has no
minimum size and does not ask for one at launch, so the compositor's size
(Phosh, Plasma Mobile, Sxmo) holds, and the keyboard comes up at launch. On
Linux and FreeBSD the keyboard is raised through the input method (Wayland's
`text-input-v3`), which squeekboard and Maliit answer (as a terminal, so squeekboard shows its
terminal layout); the window allows it
only in the phone UI, and not while Settings is open. iOS always has the
phone UI and ignores the key. The settings window does not change it; edit
the file.

`screen_checksums` decides whether programs may ask for checksums of the
screen (DECRQCRA), which vttest and esctest use to check what was drawn.
Asked one cell at a time they read the screen back, to a remote host as
well, so release builds keep it `off`; `alternate` answers only on the
alternate screen, where a full-screen program draws, never on the shell's
own; `on` always answers. Development builds default to `on`. It applies
to tabs opened after the change.

### Theme names and custom colors

`theme` accepts `darkmode`, `light-mode`, `nord`, `rose-pine` (or the legacy
`rosepine` alias), `rose-pine-moon`, `rose-pine-dawn`, `catppuccin-latte`,
`catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `bark`,
`amoled-black`, `dracula`, `alucard` (or `dracula-light`), `gruvbox-dark`
(or `gruvbox`), `gruvbox-light`, `poop`, or `custom`. `color8` to `color15`
set the bright colors. The custom theme starts from the Poop
palette and accepts optional six-digit RGB overrides. Color keys can also
override a built-in theme; AMOLED Black keeps its pure black background. The older `macos-dark` and
`macos-light` values remain accepted for existing configs.

```toml
theme = "custom"
foreground = "#E8D5B0"
background = "#24170B"
border = "#7A4E1F"
color0 = "#1E1409"
color1 = "#D9534F"
color2 = "#8BC34A"
color3 = "#E0B040"
color4 = "#5C9BD6"
color5 = "#B06AC8"
color6 = "#4FB6B0"
color7 = "#E8D5B0"
font_family = "JetBrains Mono"
font_weight = 400       # Regular cut; Settings lists the weights the family has
```

## Fonts

`font_family` picks an installed font by family name (any case). Poopterm keeps
a database of installed fonts in `~/.cache/poopterm/fonts.db` (under
`$XDG_CACHE_HOME`), checks it against the font directories' modification times
at startup, and reads only new or changed fonts when they differ.
It scans `fonts` in each XDG data directory, `~/.fonts`, and the directories
fontconfig's configuration names (`/etc/fonts/fonts.conf` or `FONTCONFIG_FILE`,
with the files it includes), so fonts installed only there, as on NixOS, are
found too.
`font_weight` picks the regular weight from the cuts the family has, using
CSS font weights (`400` is regular, `700` bold). The Settings Fonts page lists
only real upright cuts and previews them; a family without the number uses its
nearest weight. Bold text uses the next heavier cut, or is synthesized when the
chosen weight is already the heaviest.
`font_features` chooses the OpenType features used to shape terminal text.
The default is `"ccmp,rlig,liga,calt"`, which keeps composition and the
ligature features fonts expect. Add coding features such as `zero`, `ss01` or
`cv01`, or remove `calt` to turn ligatures off:

```toml
font_features = "ccmp,rlig,liga,calt,zero,ss01"
# The array form is accepted too:
# font_features = ["ccmp", "rlig", "liga", "calt", "zero", "ss01"]
```

Tags are four ASCII letters or digits and are case-insensitive. Features
that substitute a single character are applied per cell; the rest shape
ordinary runs. A feature the font does not have is harmless.

`font_path` or the `POOPTERM_FONT` environment variable selects a font file
instead, and takes precedence over `font_family`; `POOPTERM_FONT` takes
precedence over `font_path`. Glyphs missing from a custom font fall back to the
bundled DejaVu Sans Mono for Powerline font. Emoji draw in color from an installed color font: bitmaps (CBDT, such as Noto Color Emoji; sbix, such as Apple Color Emoji) or layered COLR version 0 outlines (such as Twemoji Mozilla), including ZWJ sequences, keycaps, flags and skin tones; COLR version 1 and SVG glyphs are not read yet. For complete htop or other Nerd
Font icon coverage, choose a Nerd Font Mono family or file. Use a monospaced
font for predictable cell alignment.

Tabs, the status bar, search, the command palette and Settings are drawn in a
proportional UI font: `ui_font_family` when it is installed, otherwise the
first installed of Inter, Adwaita Sans, Cantarell, Noto Sans, Roboto, Ubuntu,
DejaVu Sans and Liberation Sans (SF Pro Text, SF Pro, Helvetica Neue,
Helvetica and Arial on macOS), and the bundled font when none is.

Poopterm also searches common system font directories for up to eight TTF
fonts with Nerd Font, Symbol, or Awesome in their filenames. Characters none
of those fonts have (CJK, math, rare scripts) are drawn from an installed font
that has them, found through the font cache and always the same one:
monospace before proportional, upright regular weights first, then smaller
files.

## Layout and window

The grid fills the window by default; `padding` (also on the Settings Layout
page) adds space around it. Whatever the padding, the space left over where the
window is not a whole number of cells takes the colors of the cells at the
grid's edges, so full-screen programs' backgrounds reach the window edge.
Settings changes apply immediately after saving; session restore takes effect on
the next launch. Reducing scrollback discards the oldest lines. Invalid numbers
fall back to defaults or are clamped to supported limits. Other config keys and
comments are preserved when Settings saves. Toolbar text keeps its own size.

Use the **Window opacity** controls in Settings and save to make the main
window translucent; the separate Settings window stays opaque. The default is
100%.

- On macOS, the entire terminal window fades, text included.
- On Linux and the BSDs, only the background and the wallpaper are drawn at
  that opacity; text, images, the tab and status bars' controls and the
  window's border stay opaque. The window is made transparent from the
  start, so changes apply as soon as Settings saves. It takes a compositor
  that shows windows' alpha (any Wayland compositor; on X11, a compositing
  window manager such as KWin, Mutter or picom). The GPU renderer needs the
  surface to offer pre-multiplied alpha, as Mesa's and NVIDIA's drivers do;
  the software renderer shows it through its own Wayland presenter, which
  sends ARGB8888 buffers. Without either, as under X11 with the software
  renderer, the window stays opaque.

The **Blur** switch beside the opacity stepper (`blur = true`) blurs what is
behind a translucent window, where the system can. At 100% opacity nothing is
asked of it. How strong the blur is, the system or compositor decides.

- On macOS, through the window server's background blur, which has no public
  API (the call apps such as terminals commonly use). To show it, the
  window's content is faded over a clear backing rather than the whole
  window, which looks the same apart from the blur.
- On Wayland, through `ext-background-effect-v1` where the compositor offers
  it and says it can blur, else through KDE's `org_kde_kwin_blur`.
  Compositors with neither show the window unblurred.
- On X11, through the `_KDE_NET_WM_BLUR_BEHIND_REGION` window property, which
  KWin and some other compositing window managers read.
- On Linux and the BSDs the window must also show its alpha, as above.

On Linux and FreeBSD, windows carry the Wayland app id and X11 class
`poopterm`, which matches `poopterm.desktop`. Start Poopterm with
`--app-id NAME` to give one instance its own id, so compositor rules can
single it out, for example a floating dropdown terminal on sway:

```sh
# ~/.config/sway/config
for_window [app_id="dropdown"] floating enable, resize set 1200 600
bindsym $mod+grave exec poopterm --app-id dropdown
```

The name is 1 to 255 letters, digits, dots, underscores and dashes. Windows
opened with another id no longer match `poopterm.desktop`, so docks may show a
generic icon for them.

## Environment variables

Set `POOPTERM_CONFIG` to use a config file at another path. `POOPTERM_THEME`
can override the saved setting for a single launch, for example:

```sh
POOPTERM_THEME=catppuccin-mocha cargo run --release
```

```sh
POOPTERM_THEME=catppuccin-latte poopterm
```

## Shortcuts

The `shortcut_new_tab`, `shortcut_command_palette`, `shortcut_cycle_theme`,
`shortcut_search`, `shortcut_close_tab`, `shortcut_previous_prompt`,
`shortcut_next_prompt`, `shortcut_zoom_in`, `shortcut_zoom_out`, and
`shortcut_zoom_reset` config keys accept `ctrl`, `shift`, `alt`, and `super`
plus a character key or one of `up`, `down`, `left`, `right`, `pageup`,
`pagedown`, `home`, `end`, `tab`, `enter`, `space`, or `plus`. Defaults use the platform's common
shortcuts listed in the [README](../README.md#keyboard-shortcuts): **Cmd+T** / **Ctrl+Shift+N** opens a tab, **Cmd+Shift+P** / **Ctrl+Shift+P**
opens the command palette, **Cmd+Shift+T** / **Ctrl+Shift+T** cycles themes, **Cmd+F** /
**Ctrl+Shift+F** searches, **Cmd+W** / **Ctrl+Shift+W** closes a tab, and
**Cmd+Up/Down** / **Ctrl+Shift+Up/Down** jumps between prompts, and **Cmd** /
**Ctrl** with **=**, **-** or **0** zooms. The sample values
above are for macOS. Selecting tabs 1 to 9 with **Cmd** / **Ctrl** and a
digit is a fixed binding.

**Cmd+,** on macOS or **Ctrl+,** elsewhere opens Settings or focuses its
existing window. Change `shortcut_settings` on the Clipboard page.
A chord the config gives to one action is taken from any other action it is the
default of, which then has none until you bind it.

Copy, paste and tab cycling have their own keys, also on the **Settings →
Clipboard** page: `shortcut_copy` and `shortcut_paste` (**Cmd+C** and
**Cmd+V** / **Ctrl+Shift+C** and **Ctrl+Shift+V**), and
`shortcut_next_tab` and `shortcut_previous_tab` (**Cmd+Shift+]** and
**Cmd+Shift+[** on macOS, written `super+shift+}` and `super+shift+{` since
Shift makes the brackets braces; **Ctrl+Tab** and **Ctrl+Shift+Tab** elsewhere).
To keep Ctrl+Tab on macOS, set `shortcut_next_tab = "ctrl+tab"`. Paste works in the search bar too. A
chord bound to one of them no longer reaches the program, and the old one
does again: `shortcut_paste = "shift+insert"` frees **Ctrl+Shift+V**.

`shortcut_quick_select` (**Cmd+Shift+Space** / **Ctrl+Shift+Space**) labels the URLs,
paths, commit hashes and IPv4 addresses on the focused pane's screen with
one or two letters, those nearest the bottom first and the same text with
the same label. Typing a label copies its text; ending it with a capital
opens it as a modifier-click on a link does (hashes and addresses are
copied). **Backspace** takes back a letter and **Esc** leaves.

Split panes have their own keys, also on the **Settings → Panes** page:
`shortcut_split_right` (**Cmd+D** / **Ctrl+Shift+D**),
`shortcut_split_down` (**Cmd+Shift+D** / **Ctrl+Shift+E**),
`shortcut_focus_pane_left`, `shortcut_focus_pane_right`,
`shortcut_focus_pane_up` and `shortcut_focus_pane_down` (**Cmd+Option** /
**Ctrl+Alt** with an arrow), and `shortcut_next_pane` and
`shortcut_previous_pane` (**Cmd+]** and **Cmd+[** / **Ctrl+Alt+]** and
**Ctrl+Alt+[**). `shortcut_close_tab` closes the focused pane, and the tab
with its last pane.

On Linux, clipboard shortcuts need a clipboard command-line tool: `wl-clipboard`
for Wayland (`wl-copy` and `wl-paste`), or `xclip`/`xsel` for X11.

## Shell integration

Poopterm's hooks report command start/exit and the current working directory.
They power prompt jumps, "Copy last command output", and a tab marker (plus a window attention request) when a
command of 10 s or more finishes while you are not looking.

**zsh, fish, bash and nushell load them automatically**, without editing your
startup files (zsh through a temporary `ZDOTDIR` that then restores yours, fish
and nushell through `XDG_DATA_DIRS`, bash through `--rcfile`). Bash's loader reads `/etc/profile`
and the first available login profile before installing hooks, or `.bashrc`
when no login profile exists. Bash ignores `--rcfile` with `-l`, so this shell
is interactive but does not set bash's `login_shell` flag. Set `shell_integration = "off"` in `config.toml` to disable
this. The hooks also make `ssh` connect with `TERM=xterm-256color`, since
remote hosts rarely have Poopterm's terminfo entry; set
`POOPTERM_SSH_KEEP_TERM=1` to keep it. fish 4 marks its prompts itself
(its `mark-prompt` feature), so there the fish hook only reports the
directory.

Nushell marks prompts and commands and reports the directory itself (as
`$env.config.shell_integration` sets, on by default), so its hook only adds
the command line, with OSC 633 E. It loads from nushell's vendor autoload
directories, after `config.nu` (a nushell with `$nu.vendor-autoload-dirs`;
older ones need it added by hand, as below). Instead of wrapping `ssh`, which
would replace an `ssh` command you define in `config.nu`, it sets
`TERM=xterm-256color` while a command line that runs `ssh` runs, and restores it
at the next prompt; nothing else, `SSH_AUTH_SOCK` included, changes.

At a PowerShell prompt, Poopterm loads the hooks itself with
`-NoExit -Command`, after the user's profile, so nothing needs editing there;
`cmd.exe` has no hook mechanism and is started bare. To install the hooks by
hand, review the output and append it to the startup file for the shell you
use:

```sh
poopterm --print-shell-integration zsh >> ~/.zshrc
poopterm --print-shell-integration bash >> ~/.bashrc
poopterm --print-shell-integration fish >> ~/.config/fish/config.fish
poopterm --print-shell-integration nu | save --append $nu.config-path
poopterm --print-shell-integration powershell | Add-Content $PROFILE
```

Use only the command matching your shell. Restart the shell after adding it.
Remove the generated block between the `poopterm shell integration` comments to
disable the hooks. Without them, Poopterm still launches the
shell and tracks OSC 7/133 markers emitted by other integrations.

## Working directories and session restore

New tabs inherit the active shell's directory. macOS and Linux discover the
shell directory when opening a tab or closing the window. Shells can also report
it using OSC 7. On BSD, install the optional shell hooks above to report
directory changes. A directory reported from another host, such as a shell over
ssh, is not used for new tabs; the status bar names that host instead.
Close the window to save its tabs; reopening starts fresh login shells in the
saved directories. Running programs and terminal output are not restored.
Closing a tab removes it from the saved list, including the last tab.
When a program other than the shell has the terminal (an editor, a build,
`top`), closing its pane or tab asks first, naming the program: **Enter**, or
the close shortcut again, closes it and ends the program, and **Esc** keeps it.
A shell waiting at its prompt closes at once.
State is stored in `sessions.txt` in the state directory (`$XDG_STATE_HOME/poopterm`,
or `~/Library/Application Support/poopterm` on macOS), with a limit of 12
restored tabs. Missing directories fall back to the home directory.

A dot marks unseen background output; `!` marks a terminal bell. Switching to a
tab clears its indicator.

## Login shell

Poopterm launches the shell from `$SHELL` (falling back to `/bin/sh`) as a login
shell on macOS, Linux, and BSD. For zsh, this loads both `~/.zprofile` and
`~/.zshrc`.

## macOS app bundle

Put Homebrew's `shellenv` setup in `~/.zprofile` so GUI-launched shells inherit
its PATH. For Apple Silicon:

```sh
eval "$(/opt/homebrew/bin/brew shellenv)"
```

For Intel Macs, use `/usr/local/bin/brew` instead. Commands such as `hyfetch`
must be installed and available on the PATH in that login shell.

## Terminfo

Shells run with `TERM=xterm-poopterm`, an entry that advertises only what
Poopterm supports (truecolor, styled underlines, synchronized output, focus
events, …), when it is installed system-wide; otherwise they get
`TERM=xterm-256color`. A per-user copy (`~/.terminfo`) is not used, because
`sudo` cannot see it and programs such as `sudo dmesg` would lose their
colors. `make install` installs the entry system-wide, or run
`poopterm --print-terminfo | sudo tic -x -`.

There are two entries under the same name. The full one advertises every
capability Poopterm implements and needs ncurses 6.1 or later (Linux, the
BSDs, Homebrew's ncurses). macOS's own `/usr/bin/tic` is ncurses 6.0, which
refuses compiled entries over 4096 bytes ("error writing"); it gets the
small entry, `poopterm --print-terminfo small`, which leaves out the
standard margin capabilities, Ctrl+Alt keys, reply patterns and the Sixel
and styled-underline flags. `make install` tries the full entry and falls
back to the small one by itself. Set `term = "xterm-256color"`
(or any name) in `config.toml` to override.
