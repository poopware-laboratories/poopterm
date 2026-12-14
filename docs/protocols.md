# Protocols and compatibility

What Poopterm understands beyond the basics, and where it stops. Every
sequence follows its specification, including queries and replies; unknown
or unsupported sequences are ignored silently, never echoed. Everything a
program can make the terminal store has an explicit limit.

## Compatibility

Poopterm supports alternate-screen programs such as `nano` and `btop`, common
cursor and editing sequences, device status replies, scroll regions, 256-color
and truecolor output, wide-character cell spacing, combining marks, text selection,
clipboard shortcuts, bracketed paste, and common mouse reporting. It remains a
small emulator rather than a complete xterm implementation; advanced terminal
applications may rely on sequences or input modes that are not supported yet.
Nerd Font icon glyphs are not bundled, but you can select a Nerd Font Mono file
with `font_path` or `POOPTERM_FONT`.

## Modern terminal protocols

- **Synchronized output:** `ESC [ ? 2026 h` opens an update block; `ESC [ ? 2026 l`
  commits it. Grid changes stay hidden until the commit. A 250 ms timeout prevents
  a broken application from leaving the display frozen. `CSI ? 2026 $ p` queries
  the mode. See the [protocol specification](https://github.com/contour-terminal/vt-extensions/blob/master/synchronized-output.md).
- **Kitty keyboard:** the [keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/)
  with every progressive enhancement: disambiguation (1), repeat and
  release events (2), alternate keys (4: the shifted key and the US PC-101
  base layout key), all keys as escape codes (8, modifier and lock keys
  included) and associated text (16). `CSI = flags ; mode u` sets (mode
  1), adds (2) or removes (3) flags, `CSI > flags u` pushes them and
  `CSI < n u` pops `n` entries, on a stack of 16 for each screen (a full
  stack forgets its oldest entry; a pop that empties it turns every flag
  off); RIS clears both, and `CSI ? u` reports the flags. Enter, Tab and
  Backspace stay legacy unless modified or all keys are reported, cursor
  and function keys keep their legacy forms on presses, and modified F3 is
  `CSI 13 ; m ~`, never the `CSI 1 ; m R` of a cursor position report.
  VT52 mode turns the protocol off. Caps Lock and Num Lock are not
  reported as modifier bits, since the window system does not say whether
  they are on.
- **Shell integration:** OSC 133 marks prompts, command input, output and
  completion, following the [semantic prompts proposal](https://gitlab.freedesktop.org/Per_Bothner/specifications/blob/master/proposals/semantic-prompts.md):
  `L` and `A`/`N` start a fresh line, `P` and `k=` mark continuation and right
  prompts, `I` works like `B`, `aid=` tracks nested programs so `N` finishes
  the right command, and `D` takes an exit code and `err=`. With `cl=`, a plain
  click in the line being edited moves the cursor with arrow keys; with kitty's
  `click_events=1` (screen rows) or `2` (rows from the prompt line above), clicks
  in the prompt reach the shell as SGR mouse reports instead, as fish 4 asks.
  kitty's `cmdline=` and `cmdline_url=` on `C` name the running command. Poopterm
  retains the latest 256 markers and shows the running command or exit status
  in the status bar. Poopterm's own hooks for zsh, bash, fish and nushell load
  automatically (see [Shell integration](configuration.md#shell-integration)). The hooks also emit
  OSC 7 so BSD shells can report their working directory. Bash 4.4 or later
  reports the running command from its history, so commands history skips
  (`ignorespace`, `ignoredups`) show none.
- **VS Code shell integration:** OSC 633 `A` to `D` mark commands like OSC 133,
  `E` reports the command line, and `P;Cwd=` the working directory. Other
  properties and the nonce are ignored.
- **Contexts:** OSC 3008 ([UAPI.15](https://uapi-group.org/specifications/specs/osc_context/))
  contexts are tracked up to 32 deep, with invalid fields dropped and resets
  leaving them in place. While you act as another user (`run0`, `elevate`,
  `chpriv`), on a remote host, or in a container or VM, the status bar names
  it in front of the directory.
- **iTerm2 commands:** OSC 1337 supports:
  - `CursorShape`, `HighlightCursorLine` (a cursor guide), `SetMark` (a
    prompt-jump target), `StealFocus`, `RequestAttention` and
    `ClearScrollback`;
  - `CurrentDir`, and `RemoteHost`, which the status bar names when it is
    not this machine;
  - `SetUserVar` and `ReportVariable` (only `user.` variables are reported);
  - `Copy` and `CopyToClipboard`/`EndCopy`, up to 1 MiB;
  - `SetColors` and `ReportCellSize`;
  - `RequestUpload`, answered with `abort`;
  - inline images (`File=`, or `MultipartFile`/`FilePart`/`FileEnd`):
    PNG, JPEG, WebP and GIF (its first frame), sized in cells, pixels, percent or automatically,
    up to 32 MiB per file; files that are not inline (downloads) are
    ignored;
  - tab colors (OSC 6;1;bg) and OSC 21337 session status: an indicator
    dot and a colored status after the tab title.

  Commands that need features Poopterm lacks (profiles, the Touch Bar,
  annotations, blocks, buttons, custom sequences) or the user's
  confirmation (background image files, `OpenURL`) are ignored.
- **Clipboard:** OSC 52 writes the clipboard (`c`, `s`, `s0`) and the
  primary selection (`p`) up to 1 MiB; kitty's OSC 5522 adds chunked writes
  in any MIME type, up to 64 MiB. Read requests are refused, so programs
  cannot read clipboard contents without consent.
- **Colors:** every xterm and kitty color sequence, with queries: OSC 4,
  5/6, 10–19 and their resets, kitty's OSC 21, and the color stack
  (XTPUSHCOLORS, XTPOPCOLORS, XTREPORTCOLORS). XTPUSHSGR and XTPOPSGR save
  and restore the rendition, all of it or the attributes chosen, ten levels
  deep. Specifications are XParseColor's: `rgb:`, `rgbi:`, `#…`, X11
  names, and the CIE spaces `CIEXYZ:`, `CIEuvY:`, `CIExyY:`, `CIELab:` and
  `CIELuv:`, converted to sRGB under a D65 white point (TekHVC is not
  supported).
- **Notifications:** OSC 9, OSC 777 and kitty's OSC 99 (with buttons,
  icons, closing and activation reports) become desktop notifications,
  through D-Bus on Linux and FreeBSD and `osascript` on macOS, rate limited
  per tab.
- **Program status:** OSC 7501 (working, blocked, done, failed) and OSC 9;4
  progress mark tabs and draw a progress bar.
- **Titles and tabs:** OSC 0, 1 and 2 set the icon name and title, which
  `CSI 22 t` / `CSI 23 t` save and restore. XTSMTITLE / XTRMTITLE
  (`CSI > Pm t` / `CSI > Pm T`) take them as hexadecimal (0) and as UTF-8
  rather than ISO-8859-1 (2, on by default). ConEmu's OSC 9;3 names a tab,
  9;9 reports the directory and 9;12 marks a prompt. OSC 22 sets the mouse
  pointer shape.
- **Scaled text:** kitty's [text sizing protocol](https://sw.kovidgoyal.net/kitty/text-sizing-protocol/)
  (OSC 66) draws text up to seven times larger, or at a fraction of a
  cell, following its rules for wrapping, overwriting and erasing.
- **Margins:** DECSTBM (`CSI Pt ; Pb r`) sets the top and bottom margins;
  with DECLRMM (`CSI ? 69 h`) set, DECSLRM (`CSI Pl ; Pr s`) sets the left
  and right ones (without it, `CSI s` saves the cursor). Text wraps from the
  right margin to the left one; CR, BS, forward tabs, CUF and CUB stop at the
  margins from inside them; line feeds and RI at a margin scroll only the
  rectangle inside all four, and only when the cursor is inside it; SU and
  SD scroll that rectangle. Origin mode counts rows and columns from the
  margins. DECSTR, RIS, DECALN and resizing remove the left and right
  margins. Inside the margins ICH and DCH shift cells up to the right
  margin, IL and DL move lines only between the left and right margins,
  DECIC and DECDC (`CSI Pn ' }` / `CSI Pn ' ~`) insert and delete columns
  in every row of the region, DECBI and DECFI (`ESC 6` / `ESC 9`) scroll
  the region sideways at a margin, and SL and SR (`CSI Pn SP @` /
  `CSI Pn SP A`) shift it wherever the cursor is; from outside the
  margins, ICH, DCH, IL, DL, DECIC and DECDC do nothing.
- **Selective erase:** DECSCA (`CSI 1 " q`) protects the characters printed
  after it, until `CSI 0 " q` or `CSI 2 " q`. DECSED (`CSI ? Ps J`) and
  DECSEL (`CSI ? Ps K`) erase like ED and EL but skip protected characters.
  Erased characters become spaces that keep their colors and attributes.
  ED, EL, ECH and DCH erase protected characters as well, and the cells
  they clear lose the protection. DECSC saves the protection, DECSTR and RIS
  clear it, and DECRQSS and DECCIR report it.
- **ISO guarded areas:** SPA (`ESC V`) and EPA (`ESC W`) protect the
  characters printed between them. While SPA's protection is the one in
  force, ED, EL and ECH erase around protected characters, which keep
  everything; the cells around them are cleared as these erases always do.
  DECSCA switches back to DEC protection, which only DECSED and DECSEL
  respect. As in xterm, DECSED and DECSEL also spare characters SPA
  protected. DECSC saves which protection is in force; DECSTR and RIS end it.
- **Character sets:** SCS designates into G0–G3 (`ESC ( ) * +` for
  94-character sets, `ESC - . /` for 96) US ASCII (`B`), DEC Special
  Graphic (`0`), British (`A`), DEC Supplemental (`%5`, `<`), DEC
  Technical (`>`), ISO Latin-1 Supplemental (96, `A`) and the national
  replacement sets of the VT220 manual: Finnish (`C`, `5`), French (`R`,
  `f`), French Canadian (`Q`, `9`), German (`K`), Italian (`Y`),
  Norwegian/Danish (`` ` ``, `E`, `6`), Spanish (`Z`), Swedish (`H`, `7`)
  and Swiss (`=`). National sets show their characters only while
  DECNRCM (`CSI ? 42 h`) is set, and ASCII otherwise; DECSTR and RIS
  reset it, and primary DA lists them (9). Other sets (Dutch,
  Portuguese, Greek, Hebrew, Cyrillic, Turkish, Latin-2) leave the
  designation unchanged. SI, SO, LS2 (`ESC n`) and LS3
  (`ESC o`) lock a set into GL; SS2 and SS3 (`ESC N`, `ESC O`, and the
  8-bit C1 forms) map G2 or G3 for the next character only. Text arrives
  as UTF-8, so LS1R, LS2R and LS3R (`ESC ~ } |`) only record GR for
  DECCIR. DECSC saves the sets, the shifts and a waiting single shift;
  DECCIR reports and DECRSPS restores them all, 96-character sizes
  included. DEC Technical positions with no character, and the sigma
  pieces Unicode lacks, show `␦`.
- **Rectangles:** DECFRA (`CSI Pc ; Pt ; Pl ; Pb ; Pr $ x`) fills a
  rectangle with a printable Latin-1 character (0 or none means a space) in
  the current colors and attributes; DECERA (`CSI Pt ; Pl ; Pb ; Pr $ z`)
  erases one like ED; DECSERA (`CSI Pt ; Pl ; Pb ; Pr $ {`) erases only its
  characters, sparing those DECSCA protected (after SPA, as in xterm, none);
  DECCRA (`CSI Pts ; Pls ; Pbs ; Prs ; Pps ; Ptd ; Pld ; Ppd $ v`) copies
  one as it was, even onto itself, with its colors and attributes (scaled
  text arrives as plain characters; there is one page, so page numbers do
  not matter). Missing or 0 corners mean the screen's edges, values past
  it its last row or column. The margins only matter in origin mode, which
  counts corners from them and keeps rectangles inside them. DECCARA
  (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ r`) sets (1, 4, 5, 7, and xterm's 8) or
  clears (22, 24, 25, 27, 28; 0 or none clears them all) bold, underline,
  blink, inverse and concealment, the last code winning; DECRARA
  (`CSI Pt ; Pl ; Pb ; Pr ; Ps $ t`) reverses them (0 or none reverses
  all five). Both recolor as SGR would have: bold
  brightens the eight base colors and undoes only its own brightening,
  inverse swaps the colors once. DECSACE (`CSI Ps * x`) makes them change
  the stream of characters from one corner to the other (0, 1: through
  whole rows, in origin mode too, skipping cells nothing was written to)
  or the rectangle (2). Primary DA lists rectangular editing (28).
  XTREPORTSGR (`CSI Pt ; Pl ; Pb ; Pr # |`) answers `CSI 0 ; … m` with the
  attributes and colors every cell of a rectangle shares; it tells only
  how text looks, never what it says. Cells hold colors as RGB, so each is
  traced back to the palette: a direct color equal to a palette entry, or
  to the default colors, is reported as that entry, and the foreground of
  dim text is left out.
- **DEC locator:** DECELR (`CSI Ps ; Pu ' z`) turns locator reports on
  (1), on for one report (2) or off (0), in cells or pixels (`Pu` 1);
  DECSLE (`CSI Pm ' {`) reports buttons going down (1) or up (3), 2 and 4
  turn those off and 0 leaves only requests; DECRQLP (`CSI ' |`) asks
  where the locator is; DECEFR (`CSI Pt ; Pl ; Pb ; Pr ' w`) reports once
  when it leaves a rectangle, edges left out being its position. Every
  report is DECLRP (`CSI Pe ; Pb ; Pr ; Pc ; 1 & w`) with the buttons held
  (right 1, middle 2, left 4), or `CSI 0 & w` outside the grid. While the
  locator is on, clicks and motion are its own, and the wheel scrolls.
- **Queries:** DECRQSS (`DCS $ q`) reports SGR, margins, cursor style,
  conformance level, page size and DECSACE; XTGETTCAP (`DCS + q`) answers
  from poopterm's terminfo entry; XTWINOPS reports sizes in cells and pixels
  (`CSI 14/16/18/19 t`). The cursor position (`CSI 6 n`, and DECXCPR
  `CSI ? 6 n` with its page) counts from the margins in origin mode.
  `?12` and the DECSCUSR styles make the cursor blink, half a second
  shown and half hidden, while the window has focus; typing and output
  show it at once, it stops blinking (shown) after 15 idle seconds, and
  reduced motion keeps it steady. DECRQSS reports the style with its
  blink.
  S8C1T (`ESC SP G`) and DECSCL's second parameter make replies start
  with C1 controls; the stream is UTF-8, so each goes out as its code
  point (CSI as `C2 9B`). S7C1T, DECSCL `;1`, level 61 and RIS go back
  to 7-bit; DECSTR keeps the choice, as in xterm. DECSCL soft-resets as
  DECSTR does and sets the conformance level, which DECRQSS reports:
  level 1 (VT100) takes no 8-bit controls, level 2 (VT200) leaves DECRQM
  unanswered, level 3 (VT300) ignores DECSLRM (`CSI s` saves the cursor),
  level 4 (VT400) ignores DECNCSM, and level 5, the default, has
  everything. DECSTR keeps the level; RIS returns to 5.
  VT52 mode (DECANM, `CSI ? 2 l`, left with `ESC <`) understands only the
  VT52's escapes: `ESC A`–`D` and `H` move, `ESC Y` takes a row and column
  offset by 32, `ESC J`/`K` erase, `ESC I` is a reverse line feed,
  `ESC F`/`G` switch line drawing, `ESC =`/`>` the keypad, and `ESC Z`
  answers `ESC / Z`. ANSI sequences do nothing until it is left. Its
  keys: arrows send `ESC A`–`D`, F1–F4 the PF keys `ESC P`–`S`, and the
  application keypad `ESC ? x`.
  DECCOLM (`?3`) works only after `?40`, as in xterm: it erases the
  screen (not with DECNCSM, `?95`), resets the margins and homes the
  cursor, and DECRQM reports the mode, but the window keeps its width.
  `?41`, xterm's more(1) fix: a TAB right after text filled a line to
  its last column wraps first and tabs on the next line. Without it the
  TAB keeps the pending wrap, so the next character starts the next line.
  Double-size lines (`ESC # 3`/`4` DECDHL halves, `ESC # 6` DECDWL,
  `ESC # 5` DECSWL) hold half the columns: printing wraps, the cursor
  stops and reports at the half, and a row turning double loses its
  second half. Erasing a whole row with ED, DECALN and RIS make rows
  single again; sizes scroll with their rows. They are drawn double:
  DECDHL halves show the top and bottom of characters twice as large;
  DECDWL characters keep their height and sit centered in cells twice as
  wide.
  Window moves, resizes and title reports are ignored on purpose.
  DECRQCRA (`CSI * y`) is answered with DECCKSR, the VT420's negated
  16-bit sum of the characters in the rectangle, only as
  `screen_checksums` allows: asked cell by cell, checksums read the screen
  back to whoever sent the request, so release builds answer only when the
  config asks (`"on"`, or `"alternate"` for the alternate screen alone),
  and development builds answer by default, for vttest and esctest.
- **Sixel:** DCS `q` images support RGB/HLS registers, repeated columns,
  transparency, raster dimensions, and integer pixel aspect ratios. Defensive
  limits cap an image at 4,096 × 4,096 pixels, 16 megapixels, and 4 MiB encoded.
  Each screen retains at most 16 images and evicts older images to keep its
  retained bitmap budget near 4 megapixels; a single accepted image can exceed
  that budget. Oversized or malformed transfers are discarded. Images scroll
  into the scrollback with the text and are dropped when they leave it; text
  written over an image erases the whole image (partial bitmap erasure is not
  implemented). See [DEC's Sixel reference](https://vt100.net/docs/vt3xx-gp/chapter14.html).
- **Kitty graphics:** APC `G` commands transmit RGB, RGBA and PNG data,
  optionally zlib-compressed, directly (chunked with `m=1`), from a file, a
  temporary file or shared memory; place, query and delete images (every
  `d=` selector, with uppercase freeing); and support z-index layering under
  or over text and backgrounds, relative placements, Unicode placeholders
  (`U=1`), animation frames, composition and terminal-driven playback.
  Images scroll into the scrollback and are cleared by `ED 2`, RIS and the
  alternate screen as the protocol specifies. Limits: 256 MiB per
  transmission, 16,384 pixels per side and 64 megapixels per image, 320 MiB
  of decoded images and 4,096 images per terminal (least recently used,
  off-screen images are evicted first), 65,536 frames per image. File
  transmissions accept only absolute paths outside `/proc`, `/sys` and
  `/dev` (except `/dev/shm`). See the [protocol specification](https://sw.kovidgoyal.net/kitty/graphics-protocol/).
