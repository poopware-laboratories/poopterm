# Protocols and compatibility

What Poopterm understands beyond the basics, and where it stops. Every
sequence follows its specification, including queries and replies; unknown
or unsupported sequences are ignored silently, never echoed. Everything a
program can make the terminal store has an explicit limit.

## Compatibility

Poopterm is an opinionated xterm. It implements the control sequences in
xterm's [ctlseqs](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html),
with their queries and replies: the VT100 to VT525 controls xterm
emulates (margins, rectangles, character sets, soft fonts, the status
line, the locator, presentation, checksum and mode reports) and xterm's
own extensions (mouse modes, key modifier options, the title, color and
rendition stacks, XTVERSION and its other reports). The few it leaves out
on purpose are listed, with their reasons, under
[Deliberately unsupported](#deliberately-unsupported); the modern
protocols below come on top. Where xterm leaves a choice to its
resources, Poopterm makes one and says so: the stream is always UTF-8,
widths follow Unicode rather than East Asian conventions, the bell is a
mark on the tab rather than a sound, and programs cannot move or resize
the window, read the clipboard unasked, or write files.
Nerd Font icon glyphs are not bundled, but you can select a Nerd Font Mono file
with `font_path` or `POOPTERM_FONT`.

## Modern terminal protocols

- **Synchronized output:** `ESC [ ? 2026 h` opens an update block; `ESC [ ? 2026 l`
  commits it. Grid changes stay hidden until the commit. A 250 ms timeout prevents
  a broken application from leaving the display frozen. `CSI ? 2026 $ p` queries
  the mode. See the [protocol specification](https://github.com/contour-terminal/vt-extensions/blob/master/synchronized-output.md).
- **Unicode Core / grapheme clusters:** not supported. `CSI ? 2027 h/l` is
  accepted and ignored, and `CSI ? 2027 $ p` answers `4` (permanently
  reset): widths follow each character as wcwidth counts it (a VS16 emoji
  stays one cell, a skin-toned one takes four), so a program must not lay
  out by cluster. See the
  [specification](https://github.com/contour-terminal/terminal-unicode-core).
- **Dark and light themes:** `CSI ? 996 n` answers `CSI ? 997 ; 1 n` for a
  dark default background or `; 2 n` for a light one. With `CSI ? 2031 h`
  set, the same report is sent when a theme change crosses between the two
  (`CSI ? 2031 l` stops it); setting the mode does not report by itself.
- **In-band resizes:** with `CSI ? 2048 h`, Poopterm sends
  `CSI 48 ; rows ; cols ; pixel-height ; pixel-width t` when the mode is set
  and after every resize; `CSI ? 2048 $ p` reports the mode. This gives
  programs on serial lines and Windows the size without `SIGWINCH`.
- **Paste events:** with mode `5522` set, a paste no longer uses bracketed
  paste. Instead the program receives kitty OSC 5522 `OK`/`DATA`/`DONE`
  packets listing the available MIME types (`text/plain;charset=utf-8` and
  `text/plain`) and a single-use password; a read carrying that password
  returns exactly the pasted text, in 4 KiB base64 chunks. A `.` read lists
  the types only and needs no password. The password expires after 30 s, is
  invalidated by the read, and is scoped to the clipboard the paste came
  from. See [the specification](https://rockorager.dev/misc/bracketed-paste-mime/).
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
  in the status bar. Poopterm's own hooks for zsh, bash, fish, nushell and
  PowerShell load automatically (see [Shell integration](configuration.md#shell-integration)). The hooks also emit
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
  in any MIME type, up to 64 MiB. Ordinary read requests are refused, so
  programs cannot read clipboard contents without consent; the only read
  Poopterm answers is the one-time, paste-scoped read described under
  **Paste events**.
- **Colors:** every xterm and kitty color sequence, with queries: OSC 4,
  5/6, 10–19 and their resets, kitty's OSC 21, and the color stack
  (XTPUSHCOLORS, XTPOPCOLORS, XTREPORTCOLORS, and kitty's OSC 30001 /
  30101). XTPUSHSGR and XTPOPSGR (`CSI # {` / `CSI # }`, or their
  aliases `CSI # p` / `CSI # q`) save and restore the rendition, all of it
  or the attributes chosen, ten levels deep. Specifications are
  XParseColor's: `rgb:`, `rgbi:`, `#…`, X11 names, and the CIE spaces
  `CIEXYZ:`, `CIEuvY:`, `CIExyY:`, `CIELab:` and `CIELuv:`, converted to
  sRGB under a D65 white point (TekHVC is not supported). iTerm2's
  `SetColors` also accepts palette indices (`i:N`, 0–255) and an `@alpha`
  suffix, which is ignored because Poopterm's colors are opaque.
- **Notifications:** OSC 9, OSC 777 and kitty's OSC 99 (with buttons,
  icons, closing and activation reports) become desktop notifications,
  through D-Bus on Linux and FreeBSD and `osascript` on macOS, rate limited
  per tab.
- **Program status:** OSC 7501 (working, blocked, done, failed) and OSC 9;4
  progress mark tabs and draw a progress bar.
- **Titles and tabs:** OSC 0, 1 and 2 set the icon name and title, which
  `CSI 22 t` / `CSI 23 t` save and restore, ten deep; XTTITLEPOS
  (`CSI # S`) reports how many are saved, and that ten fit. XTSMTITLE / XTRMTITLE
  (`CSI > Pm t` / `CSI > Pm T`) take them as hexadecimal (0) and as UTF-8
  rather than ISO-8859-1 (2, on by default). ConEmu's OSC 9;3 names a tab,
  9;9 reports the directory and 9;12 marks a prompt. OSC 22 sets the mouse
  pointer shape.
- **Scaled text:** kitty's [text sizing protocol](https://sw.kovidgoyal.net/kitty/text-sizing-protocol/)
  (OSC 66) draws text up to seven times larger, or at a fraction of a
  cell, following its rules for wrapping, overwriting and erasing.
- **Margins:** DECSTBM (`CSI Pt ; Pb r`) sets the top and bottom margins;
  with DECLRMM (`CSI ? 69 h`) set, DECSLRM (`CSI Pl ; Pr s`) sets the left
  and right ones (without it, `CSI s` saves the cursor). XTMARGINS
  (`CSI > Ps e`) changes how the margins affect carriage return: bit 1
  always returns CR to the left margin, bit 2 returns it to column one from
  past the right margin, and bit 4 makes the left/right checks independent
  of the top/bottom margins; `CSI ? e` reports the options as
  `CSI > Ps e`. Text wraps from the right margin to the left one; CR, BS,
  forward tabs, CUF and CUB stop at the margins from inside them; line
  feeds and RI at a margin scroll only the rectangle inside all four, and
  only when the cursor is inside it; SU and SD (also `CSI Ps ^`) scroll that rectangle.
  Origin mode counts rows and columns from the margins. DECSTR, RIS,
  DECALN and resizing remove the left and right margins. Inside the
  margins ICH and DCH shift cells up to the right margin, IL and DL move
  lines only between the left and right margins, DECIC and DECDC
  (`CSI Pn ' }` / `CSI Pn ' ~`) insert and delete columns in every row of
  the region, DECBI and DECFI (`ESC 6` / `ESC 9`) scroll the region
  sideways at a margin, and SL and SR (`CSI Pn SP @` / `CSI Pn SP A`)
  shift it wherever the cursor is; from outside the margins, ICH, DCH, IL,
  DL, DECIC and DECDC do nothing (option 4 lifts the vertical half of that
  check).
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
- **Soft character sets:** DECDLD (`DCS Pfn ; Pcn ; Pe ; Pcmw ; Pss ;
  Pt ; Pcmh ; Pcss { Dscs sixels ST`) loads one set of up to 96 glyphs,
  each at most 10 × 16 pixels (Pcmw 0 is 10 wide, or 6 for the 132-column
  Pss values; 2–4 are the VT200's 5 × 10, 6 × 10 and 7 × 10, and 5–10
  pixel widths; Pcmh 0 is 16). Pcn is the first position (1 is `!` in a
  94-character set, 0 the space in a 96-character one), `/` starts the
  next six pixel rows and `;` the next glyph; Pe 1 keeps the earlier
  glyphs of the same set and size, while 0 and 2 start empty. SCS with the same Dscs (`ESC ( Dscs`
  for a 94-character set, `ESC - Dscs` for 96) designates it, even over a
  built-in set's name, and DECCIR reports it. Its characters print as the
  private-use code points U+10FC00–U+10FC5F (the position after the
  space), which is what copying them gives; they draw as their pixels
  scaled to fill the cell, in the cell's colors and on double-size rows,
  and as `⸮` where no glyph is loaded. A new load replaces the set; RIS
  clears it and DECSTR keeps it. Loads with a parameter out of range, or
  a Dscs that is not one or two intermediates and a final, are ignored.
  CAN ends a load as ST does, since the parser cannot tell them apart.
  Primary DA lists soft sets (7).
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
- **Keys:** DECCKM (`?1`) and DECKPAM/DECNKM (`ESC =`, `?66`) choose
  application cursor and keypad keys; DECARM (`?8`) key repeat; DECBKM
  (`?67`) makes Backspace send BS rather than DEL; xterm's `?1034`,
  `?1036` and `?1039` make Alt (the Meta key) set the eighth bit or send
  ESC first, `?1035` keeps keypad digits under Num Lock and `?1037` makes
  Delete send DEL. XTMODKEYS (`CSI > Pp ; Pv m`), XTFMTKEYS
  (`CSI > Pp ; Pv f`), their queries (`CSI ? Pp m`, `CSI > Pp g`) and
  `CSI > Ps n` set, report and disable modifyCursorKeys,
  modifyFunctionKeys, modifyKeypadKeys, modifyOtherKeys (with its mask)
  and their formats. KAM (`CSI 2 h`) locks the keyboard.
- **User-defined keys:** DECUDK (`DCS Pc ; Pl | Ky/St ; … ST`) loads the
  shifted function keys F5–F20 (key numbers 11–34, with DEC's gaps) with up
  to 1 KiB per key. `Pc=0` clears every key first, `Pc=1` replaces only the
  keys named; the lock parameter is ignored and DECDSR 25 reports the keys
  unlocked, as xterm does. Your terminal sends the stored string for the
  matching shift+function key; a hard reset clears the table.
- **Kitty multiple cursors:** `CSI > SHAPE;CO-ORD TYPE:CO-ORDINATES… SP q`
  sets extra block, beam, underline or follow-the-main cursors at cells or
  in rectangles, `CSI > 0;… SP q` clears them, and `CSI > 100 SP q` reports
  the current set. The support query `CSI > SP q` reports
  `1;2;3;29;100;101`. Rectangles and cells are clamped to the screen and the
  whole set is bounded to 4,096 cursor cells; shapes 30 and 40 (recoloring
  text and cursors) are not advertised or drawn.
- **Kitty pointer-left event:** while the program tracks the mouse in SGR
  pixels (`?1016`), leaving the window sends `CSI < 160 ; x ; y M` (bit 8
  set, bit 5 motion, modifiers in the low bits), as kitty 0.42.2 added.
- **Pointer and Shift:** typing hides the mouse pointer until it moves,
  as XTSMPOINTER (`CSI > Ps p`) chooses: 0 never, 1 only while no program
  tracks the mouse (the default), 2 always but shown on leaving the
  window, 3 always. A missing parameter reads as 0, since it cannot be
  told from one. Modifier keys alone do not hide it. While a program
  tracks the mouse, Shift-clicks and Shift-drags select text instead of
  reaching it; XTSHIFTESCAPE (`CSI > 1 s`) hands them to the program and
  `CSI > 0 s` takes them back. The wheel keeps its Shift bit either way.
  RIS restores both defaults; DECSTR keeps them.
- **Status line:** the VT320's host-writable status line. DECSSDT
  (`CSI Ps $ ~`) sets its type: 0 none (the default), 1 indicator, 2
  host-writable; DECSASD (`CSI Ps $ }`) sends output to the main display
  (0) or the status line (1), which only a host-writable line accepts.
  Below level 3 (VT300) both are ignored, and other values change
  nothing. Poopterm draws the text in its own status bar, in place of the
  directory (a link under the pointer still wins), without renditions;
  the indicator type leaves the bar as it is. On the status line, text
  goes in at the cursor's column and stops at the last one (no wrap);
  CR, BS and HT move along it, and line feeds are ignored. Of cursor
  positioning only the column applies (CUP, HVP, CHA, HPA, CUF, CUB,
  HPR, HPB), and EL, ECH, ICH and DCH edit the line. Modes, SGR,
  character sets (SCS, SO/SI, single shifts), IRM, tab stops, queries,
  OSC and DCS strings act as usual; DECANM and anything else that would
  move the cursor or edit the main display (ED, IND, scrolling,
  margins, rectangles, DECSC, DECALN) is ignored. DECSTR and DECSCL
  return to the main display, a new type empties the line, and RIS
  erases it and sets the type back to none. DECRQSS reports both
  settings. A resize keeps the first columns; the line has the
  terminal's width. The terminfo entry's status-line capabilities (`hs`,
  `tsl`, `fsl`, `dsl`) still set the window title, as xterm's do.
- **Queries:** DECRQSS (`DCS $ q`) reports SGR, margins, cursor style,
  conformance level, page size, DECSACE, the status line's type and
  display (DECSSDT, DECSASD) and the XTFMTKEYS/XTQMODKEYS key options;
  XTGETTCAP (`DCS + q`) answers from poopterm's terminfo entry;
  XTWINOPS reports sizes in cells and pixels (`CSI 14/16/18/19 t`),
  XTSMGRAPHICS (`CSI ? Pi ; Pa ; Pv S`) reports the Sixel color-register
  count (1) and geometry (2) and refuses changes, and XTQALLOWED (OSC 60)
  names the optional categories that are allowed. OSC 61 answers an empty
  list (nothing can be disallowed), and OSC 62 names the implemented
  subcategories with the keywords of xterm's matching `disallowed*`
  resources (`allowTitleOps` has none). Font operations are not among them. The cursor
  position (`CSI 6 n`, and DECXCPR `CSI ? 6 n` with its page) counts from
  the margins in origin mode. DECID (`ESC Z`) answers as primary DA
  does; DECRQDE (`CSI " v`) reports the screen as one page shown whole;
  DECRQUPSS (`CSI & u`) names DEC Supplemental Graphic, the set
  `ESC ( <` designates (the hardware default; xterm prefers Latin-1),
  and DECAUPSS (`DCS Ps ! u`) is ignored, as xterm ignores it in UTF-8
  mode; DECREQTPARM (`CSI Ps x`, Ps 0 or 1) reports
  no parity, eight bits and 38400 baud. DECST8C (`CSI ? 5 W`) puts the
  tab stops back every eight columns.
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
  level 1 (VT100) takes no 8-bit controls, level 2 (VT200) leaves DECRQM,
  DECRQDE and DECRQUPSS unanswered, level 3 (VT300) ignores DECSLRM
  (`CSI s` saves the cursor), level 4 (VT400) ignores DECNCSM and
  DECST8C, and level 5, the default, has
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
  Reverse wraparound (`?45`, on by default) takes a backspace at the
  start of a line to the end of the line above, stopping at the top
  margin; xterm's extended form (`?1045`) also takes it from the top line
  to the bottom one (the bottom margin inside the region), and works on
  its own, as xterm's original mode 45 did.
  DECRQM reports xterm's modes for fixed behavior as permanent: a key
  press scrolls to the live screen (`?1011` set), output does not
  (`?1010` reset), the stream is UTF-8 (`?1020` set), East Asian
  ambiguous characters and emoji with VS15/VS16 keep their own width
  (`?1021`, `?1022` reset), and private-use characters take one cell
  (`?1023` set).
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
  transparency, raster dimensions, and integer pixel aspect ratios.
  Sixel scrolling (`?80`, on by default) and keeping the cursor to the
  right of a scrolling image (`?8452`) are supported. Defensive
  limits cap an image at 4,096 × 4,096 pixels, 16 megapixels, and 4 MiB encoded.
  Each screen retains at most 16 images and evicts older images to keep its
  retained bitmap budget near 4 megapixels; a single accepted image can exceed
  that budget. Oversized or malformed transfers are discarded. Images scroll
  into the scrollback with the text and are dropped when they leave it; text
  written over an image erases the whole image (partial bitmap erasure is not
  implemented). See [DEC's Sixel reference](https://vt100.net/docs/vt3xx-gp/chapter14.html).
- **Kitty graphics:** APC `G` commands transmit RGB, RGBA, indexed
  (`f=8`, `f=16`, resolved against the palette when received) and PNG data,
  optionally zlib-compressed, directly (chunked with `m=1`), from a file, a
  temporary file or shared memory; place, query and delete images (every
  `d=` selector, with uppercase freeing); and support z-index layering under
  or over text and backgrounds, relative placements, Unicode placeholders
  (`U=1`, with the placement id in the underline color), animation frames, composition and terminal-driven playback, the
  `N=1` transient usage hint (such images are evicted before others), and
  the 0.50 `e=` feature query (which echoes the supported keys for the
  probed action). Images scroll into the scrollback and are cleared by
  `ED 2`, RIS and the alternate screen as the protocol specifies. Limits:
  256 MiB per transmission, 16,384 pixels per side and 64 megapixels per
  image, 320 MiB of decoded images and 4,096 images per terminal (least
  recently used, transient and off-screen images are evicted first),
  65,536 frames per image. File transmissions accept only absolute paths
  outside `/proc`, `/sys` and `/dev` (except `/dev/shm`). A temporary file
  (`t=t`) is deleted once read when its path contains
  `tty-graphics-protocol` and it lies below a temporary directory, with no
  directory in between that other users can write to; any other is read and
  kept. Whatever keeps a file or shared memory from being shown, the reply is
  `EBADF:Failed to read image file`, so a program on another machine learns
  nothing about local files; the reason is in Diagnostics. Indexed images
  keep the colors resolved when they arrived; a later theme change does not
  recolor them. See the [protocol specification](https://sw.kovidgoyal.net/kitty/graphics-protocol/).

## Deliberately unsupported

These are recognized or ignored rather than half-implemented:

- **Tektronix 4014 and ReGIS** (`?38`, `DCS p`): xterm's vector-graphics
  modes. Sixel and the kitty graphics protocol cover images.
- **Printing and logging:** MC (`CSI Ps i`, `CSI ? Ps i`), DECGEPM
  (`?43`) and xterm's logging (`?46`, OSC 46). There is no printer, and a
  program choosing a log file would be writing files. DECPFF and DECPEX
  (`?18`, `?19`) are stored and reported but print nothing.
- **Highlight mouse tracking** (`?1001`, XTHIMOUSE `CSI Ps;…;Ps T`): it
  makes the terminal wait for the program before a selection ends.
  Button-event and any-event tracking (`?1002`, `?1003`) do the same work.
- **Bells:** the margin bell (`?44`), bell volumes (DECSWBV
  `CSI Ps SP t`, DECSMBV `CSI Ps SP u`) and the bell's window actions
  (`?1042` urgency hint, `?1043` raise). The bell is silent and marks the
  tab.
- **Keyboard LEDs:** DECLL (`CSI Ps q`).
- **Screen size from programs:** DECSCPP (`CSI Ps $ |`) and DECSNLS
  (`CSI Ps * |`), like the XTWINOPS resizes below; DECRQSS reports the
  current size for both.
- **X resources and properties:** OSC 3, XTGETXRES (below) and XTSETTCAP
  (`DCS + p`). XTGETTCAP answers from poopterm's terminfo entry.
- **Function-key emulations:** termcap, Sun, HP, SCO, legacy and VT220
  keyboards (`?1050`–`?1053`, `?1060`, `?1061`). Keys follow poopterm's
  terminfo entry, the key modifier options and the kitty protocol.
- **Interface resources:** the rxvt toolbar and scrollbar (`?10`,
  `?30`), fastScroll (`?1014`), the blinking-cursor resource read-backs
  (`?13`, `?14`) and the selection and clipboard resources (`?1040`,
  `?1041`, `?1044`) are settings, not program controls; DECRQM answers 0
  for them.
- **readline mouse and paste modes** (`?2001`–`?2003`, `?2005`,
  `?2006`). OSC 133's `click_events` moves the shell's cursor instead.
- **ANSI conformance levels and encodings:** `ESC SP L`, `M` and `N`,
  and `ESC % @` / `ESC % G`. The stream is always UTF-8. `ESC F`, xterm's
  HP cursor-to-lower-left, is also ignored, as xterm's
  `hpLowerleftBugCompat` default leaves it.
- **XTCHECKSUM** (`CSI Ps # y`): DECRQCRA answers with the VT420's
  checksum, and xterm's variants presuppose its own attribute-aware sum.
- **VT525 color assignment:** DECAC (`CSI Ps ; Pf ; Pb , |`), DECATC
  (`CSI Ps ; Pf ; Pb , }`) and DECSTGLT. They assign palette indices to
  the default and window colors, which a theme's colors cannot report
  truthfully. DECRQSS answers them as invalid.
- **DECRQSS for XTSMTITLE** (`DCS $ q > Pm t`): ctlseqs lists it without
  a reply format, so it is answered as invalid rather than guessed;
  XTSMTITLE itself works.
- **Font operations:** OSC 50 is ignored and `allowFontOps` is absent from
  OSC 60; fonts are chosen in the settings, not by programs. `allowMouseOps`,
  `allowColorOps`, `allowTcapOps`, `allowTitleOps`, `allowWindowOps` and
  `allowPasteControls` are allowed.
- **DECSWT:** OSC 21 is kitty's color protocol here, as in kitty and
  Ghostty, so DEC's VT520 title sequence, which uses the same number, does
  not set the title. A title sent that way reaches the color protocol as an
  unknown field and is answered as kitty's specification requires:
  `OSC 21 ; unknown=<base64 of the text> ST`, never the text itself.
- **XTGETXRES (`DCS + Q`)** is ignored: it reads xterm's X resources, which
  Poopterm does not have, so every name would be answered as invalid.
- **tmux and screen passthrough (`DCS tmux; … ST`):** the wrapper means
  nothing here, since no multiplexer sits between the program and
  Poopterm. The doubled `ESC` inside it ends the DCS, as the DEC parser's
  state machine requires (vte agrees), so the wrapped sequence runs as if
  the program had sent it directly.
- **Kitty file transfer (OSC 5113)** is ignored: copying files through the
  terminal needs a consent prompt and file picker that Poopterm does not
  have, and the protocol gives programs no safe default without one.
- **Program-controlled window geometry:** XTWINOPS requests to move,
  resize, raise, lower, iconify or maximize the window are ignored, and so
  are the queries for its position (`CSI 13 t`), the screen's size in
  pixels (`CSI 15 t`) and the titles (`CSI 20/21 t`). The size reports
  (`CSI 14/16/18/19 t`) are answered, and the state query (`CSI 11 t`)
  always answers not iconified.
