# Architecture

Poopterm is one process with a UI thread plus three threads per tab (PTY
reader, parser, PTY writer). The grid is drawn on the GPU where Vulkan can
draw in the window, and everything else on the CPU, shown through our own
`wl_shm` presenter on Wayland and our own X11 presenter (MIT-SHM, else
`PutImage`), with softbuffer only on macOS.

## Data flow

```mermaid
flowchart LR
	shell([shell]) -- pty --> reader
	subgraph tab [per tab]
		reader[reader thread] --> queue["OutputQueue<br/>(1 MiB, backpressure)"]
		queue --> parser[parser thread<br/>pty::pump]
		parser -- 64 KiB chunks --> term[("SharedTerm<br/>Mutex&lt;Term&gt;")]
		parser -- replies --> writer[PtyWriter]
	end
	writer --> shell
	parser -. "wake: UserEvent::Output" .-> app
	winit([winit events]) --> app[App<br/>UI thread]
	app -- input encoders --> writer
	app -- "lock briefly: state, Frame" --> term
	app --> pacer[FramePacer] --> draw["draw: Frame → damage → canvas"] --> sb(["wl_shm / X11 presenter / softbuffer"])
```

1. **Reading.** `pty::spawn_session` starts a reader thread that appends each
   read to the tab's `OutputQueue`. If parsing falls 1 MiB behind, the reader
   waits, so a flood pushes back on the producing program instead of using
   memory. At end of file it closes the queue.
2. **Parsing.** The tab's parser thread (`pty::pump`) takes everything
   queued and applies it to the `term::SharedTerm` (a `Mutex<Term>`) in
   64 KiB chunks, yielding to a waiting UI thread between chunks. Replies the
   terminal owes the program (cursor reports, device attributes) go straight
   to `PtyWriter`. After each batch it sends `UserEvent::Output(id)` unless
   one is still unacknowledged, and it records whether the batch was a
   backlog (half the queue or more): a *flood*. When the queue is closed and
   drained it sends `UserEvent::Closed(id)`, so a tab's last output is never
   lost.
3. **Reacting.** `App::process_output` (in `app/output.rs`) acknowledges the
   wake-up, then briefly locks the terminal for OSC 52 clipboard writes,
   bell/title/cwd changes (compared with `Session::seen`) and long-command
   notifications.
4. **Drawing.** Output-driven redraws go through `app::FramePacer`: at most
   one frame per monitor refresh, or 30 fps while the active tab floods.
   Input-driven redraws are requested immediately. Each frame copies the
   visible rows into a `term::Frame` under the lock and renders from that
   copy (see Rendering).

The UI thread must not lock a terminal twice: `std::sync::Mutex` would
deadlock, so debug builds track held locks and panic instead.

## Terminal state (`src/term`)

- `Term` holds the screen `Grid`, the scrollback, cursor, modes, palette,
  tab stops, image placements and stored kitty images, and
  shell-integration markers.
- `Grid` stores one `Vec<Cell>` per row. Scrolling rotates row headers (a
  line feed moves them up by one in a single `ptr::copy`) and copies the row
  leaving the screen into the scrollback, so a line feed costs O(columns),
  not O(screen). Only the written prefix of that row is blanked again.
- Each grid row also records how far it is used: every cell after that is
  the padding cell (default colors, blank). Rows entering the history are
  only scanned for trailing padding up to there, and an erase to the end
  of a line in default colors stops there and shortens the row. Printing
  marks the cells it writes; any other `IndexMut` access counts the whole
  row as used, so code that does not know about extents stays correct.
- `term::scrollback::Scrollback` is one ring buffer of cells holding rows
  without their trailing default blanks, so typical output takes a fraction
  of a full row; a row never wraps around the ring's end.
- Runs of cells are filled with 32-byte AVX2 stores when the CPU has them
  (`term/fill.rs`, checked once at runtime), and with `slice::fill`
  (16-byte stores) otherwise.
- `Cell` is 16 bytes: character, foreground, background, attribute bits
  (`term::attr`), width (1 normal, 2 wide, 0 wide-character spacer) and an
  `extra` id. Combining marks, OSC 8 hyperlinks and OSC 66 blocks are interned in
  `term::extras::Extras`, shared copy-on-write with snapshots.
- **Synchronized output** (`?2026`): `begin_sync` freezes a `Frame` of the
  visible screen. Updates and replies apply to the terminal as usual, but
  `Term::snapshot` hands the renderer the frozen frame until the end marker
  or a 250 ms timeout, so it never shows a half-drawn screen. The copy is
  one screen, whatever the history holds.
- The alternate screen swaps in a `Grid` and keeps the primary one in
  `primary_screen`. As in xterm, 47 keeps the alternate text in
  `kept_alternate` for the next 47 or 1047, 1047 clears it when leaving,
  and 1049 saves and restores the cursor as DECSC does; 47 and 1047 leave
  the cursor where it is. Each screen has its own DECSC slot
  (`other_saved_cursor` holds the hidden one's).
- **Reflow.** Auto-wrap marks the row it leaves as continuing on the next
  (beside the used end in the grid, per line in the scrollback); erasing
  through a row's last column, DECALN and wrapping inside left and right
  margins leave it unmarked. A new width joins the marked rows of the
  shell's history and screen into lines and wraps them again
  (`term::reflow::rewrap`, a pure function): wide characters never split,
  colors and marks move with their characters, and the cursor stays on its
  character, keeping a pending wrap when it ends up at a row's end. Prompt
  marks are renumbered and images move with the cursor's row. The
  differential tests in `term/reflow_property_tests.rs` check that a
  resized terminal matches one that printed the same output at the new
  width. A full-screen program's alternate screen is cut instead (it draws
  again on `SIGWINCH`), the shell's screen under it is reflowed, and a
  single column or scaled text (OSC 66) cuts too.

## Tokenizing (`src/vt`)

`vt::Parser` is Poopterm's own escape-sequence tokenizer: the DEC/ECMA-48
state machine, written from the specifications, with SIMD scans
(`vt/simd.rs`, `u8x32`) that find where bulk work ends. It calls a
`vt::Handler`:

- **Text in runs.** Ground state scans to the next C0 control in one pass.
  Pure printable ASCII goes to `print_ascii(&[u8])`; anything else is
  validated once and goes to `print(Text)`, with C1 controls
  (U+0080–U+009F) split out and executed. `vt/utf8.rs` validates with the
  Keiser–Lemire nibble-table algorithm in AVX2 when the CPU has it, and
  `str::from_utf8` elsewhere; only an invalid run takes the per-defect path
  that inserts U+FFFD. `vt::Text` keeps the validated bytes, and its `Chars`
  decodes them without checking them again.
- **Payloads in slices.** OSC fields, DCS payloads (`put(&[u8])`, Sixel) and
  APC strings (`apc_start` / `apc_put` / `apc_end`, the kitty graphics
  protocol) are scanned in bulk, not byte by byte. OSC strings over 4 MiB
  are dropped.
- **CSI parameters in a tight loop** (`sequence.rs`), entered straight from
  ground state on `ESC [`. Anything unusual falls back to the general
  per-byte state machine, so both paths always agree.
- **Split reads.** A UTF-8 character split across reads is completed from
  the next one; sequences carry their state across reads.

Semantics match vte 0.15, which stays as a dev-dependency: `vt/tests.rs`
feeds random streams through both and requires identical events, with our
side split into random reads (and byte-by-byte). Known differences on
purpose: APC strings are delivered (vte drops them), and characters split
across reads are not corrupted (vte 0.15 drops bytes after them).

## Applying sequences (`src/parser`)

`parser::Parser` wraps `vt::Parser` with `Term` as the handler. The
per-family handlers (`csi.rs`, `esc.rs`, `osc.rs`, `sgr.rs`, `print.rs`)
are `impl Term` blocks.

Printing non-ASCII text (`print.rs`) avoids per-character work where it can:

- `narrow.rs` prints runs of narrow one- to three-byte characters (Latin,
  Greek, Cyrillic, punctuation, box drawing) sixteen bytes at a time,
  decoding them with SIMD instead of one by one.
- Widths come from `src/width.rs`, a two-level table (`src/width.bin`,
  13.5 KiB) that `scripts/width_table.py` generates from the Unicode data
  files; `unicode-width` is only the test oracle.
- Cell words for narrow and wide characters are built once per segment.
- Combining marks and joined characters (`cluster.rs`) attach to the cell
  just written without ending the run, through a cold out-of-line helper.

`batched_printing_matches_per_character_printing`
feeds random streams through `parser::Parser` and through vte driving
`Term` one character at a time (`parser::PerCharacter`), and requires
identical terminal state.

Other families have modules of their own, each an `impl Term` that parses
into bounded state in `src/term`:

| Sequences | Parsing | State |
|-----------|---------|-------|
| Colors (OSC 4–6, 10–21, 104–119, color stack) | `osc_color.rs`, `color_spec.rs` | `term::colors` |
| Clipboard (OSC 52, 5522) | `osc_clipboard.rs` | `term::clipboard`, written by the UI thread |
| Notifications (OSC 9, 777, 99) | `osc_notify.rs` | `term::notifications`, shown by `app/notifications.rs` |
| Program status (OSC 7501, 9;4) | `osc_status.rs` | `term::status` |
| Pointer shapes (OSC 22) | `osc_pointer.rs` | `term::pointer` |
| Shell integration (OSC 133, 633, ConEmu 9;n, 3008) | `osc.rs`, `osc_shell.rs` | `shell_integration::markers`, `term::contexts` |
| iTerm2 (OSC 1337, 6;1, 21337) | `osc_iterm.rs`, `osc_tab.rs` | `term::iterm`, `term::iterm_images`, `term::tab_style`, `graphics::iterm` |
| Text sizing (OSC 66) | `osc_text_size.rs` | `term::multicell`, drawn by `render::multicell` |
| DECRQSS, XTGETTCAP (DCS) | `dcs.rs` | `term::dcs`; capabilities from `terminfo_caps` |
| XTWINOPS (`CSI t`) | `window_ops.rs` | title stacks on `Term` |

Requests the UI thread must act on (clipboard writes, notifications, focus
and attention) are queued on `Term` and taken by `App::process_output`.
Replies go to `Term::responses`, moved out of a synchronized-output
snapshot at once so they are never held back.

**Scaled text.** Every cell of an OSC 66 block holds its own copy of the
block (text, size, offset in the block) in `term::extras`, so a row draws,
scrolls and copies alone. While `Term::has_multicells` is set, printing
takes the general path, which applies the protocol's overwriting rules,
and erasing, inserting and deleting erase the blocks they would cut.

## Desktop integration (`src/dbus`, `src/notifier`, `src/cgroup.rs`)

- `dbus` is a D-Bus client written from the specification: the wire format
  (`wire.rs`) in either byte order with the specification's limits, messages,
  and a connection doing SASL EXTERNAL. Tests run against a private
  `dbus-daemon` (`test_bus.rs`).
- `notifier` delivers notifications through the freedesktop.org service, or
  `osascript` on macOS; it rate limits each session (`rate.rs`) and maps
  desktop notification ids back to the program that asked (`routes.rs`).
- `cgroup` (Linux) gives each shell its own cgroup. At startup a worker
  thread asks systemd on the session bus (`StartTransientUnit`, sent without
  awaiting a reply) for a delegated scope holding the terminal, and
  `cgroup_tree` lays it out once the terminal has moved there: a `terminal`
  leaf with `cpu.weight` 400, so a flooding tab cannot slow the UI and parser
  threads, and a `tab-<id>` leaf per tab with `memory.high` at 7/8 of RAM.
  Once the tree is published, `spawn_session` opens the tab's leaf and
  creates the shell in it with `clone3(CLONE_INTO_CGROUP)`, so nothing the
  shell forks in its first milliseconds escapes; a tree that is not ready,
  a kernel before 5.7 or a sandbox that refuses `clone3` forks the shell
  and the worker moves it into its leaf afterwards. Without systemd it
  uses the terminal's own cgroup when that is delegated and holds no other
  process; a shell no leaf can take gets an `app-poopterm-<pid>.scope` of
  its own. Without the unified cgroup2 hierarchy, nothing changes.

  ```mermaid
  flowchart TD
  	scope["app-poopterm-terminal-&lt;pid&gt;.scope<br/>Delegate=yes, controllers: cpu memory pids"]
  	scope --> terminal["terminal<br/>cpu.weight = 400<br/>(UI, reader, parser threads)"]
  	scope --> tab1["tab-&lt;id&gt;<br/>memory.high = 7/8 RAM<br/>cpu.weight = 100"]
  	scope --> tab2["tab-&lt;id&gt;<br/>…"]
  ```

## Images (`src/graphics`, `src/sixel.rs`, `src/term/kitty*.rs`)

Both image protocols end in `graphics::Placement`s on `Term::images` (the
alternate screen keeps the primary screen's in `primary_images`): an
`Arc<Bitmap>` of straight-alpha `0xAARRGGBB` pixels, a grid position (the
row goes negative once scrolled into history), a source rectangle, an
extent, a z-index and, for kitty images, the image and placement ids.
`Term::scroll_images` moves placements with the text. Sixel images are
erased by text written over them; kitty images only by delete commands,
`ED 2`/`ED 3`, RIS and leaving the alternate screen.

The kitty graphics protocol runs on the parser thread:

- `vt` hands APC strings over in slices; `kitty::Receiver` checks the `G`,
  parses the control keys (`kitty::Command`), decodes base64 as it arrives
  (`graphics::base64`, SIMD for whole blocks) and joins chunked transfers.
  Limits are enforced while receiving, before anything is decoded.
- `kitty::load` reads file, temporary-file and shared-memory media;
  `kitty::decode` turns RGB, RGBA and PNG (optionally zlib) into a `Bitmap`.
  Zlib payloads (`o=z`) go through `crate::inflate`, limited to the exact
  image size, and PNG through `crate::png`; JPEG and WebP files still use
  the `image` crate.
- `kitty::Store` keeps images by id and number with a quota and least
  recently used eviction that prefers images not on screen. Each image is an
  `Animation`: its frames, the shown frame and the playback timeline.
  Virtual placements (`U=1`) live there too.
- `term/kitty.rs` applies transmit, place and delete; `term/kitty_animation.rs`
  applies frames, composition and playback. Replies go to `Term::responses`.
- Running animations are advanced by the UI thread (`about_to_wait`), which
  sleeps until the next frame of an animation that is on screen.
- Unicode placeholder cells (U+10EEEE) store the image id as the client set
  the foreground color (`Term::fg_id`). `Term::snapshot` resolves them into
  `Frame::placeholders`, and only while virtual placements exist.

Sixel (`src/sixel.rs`) is decoded with explicit size limits into one flat
buffer of final `0xAARRGGBB` pixels: colors get their alpha when they are
chosen, so the buffer becomes the bitmap as is.

## PNG (`src/png`)

Our own decoder, written from the PNG specification, for kitty `f=100`,
image files and color glyphs, into `0xAARRGGBB` pixels:

- `chunks.rs` reads `IHDR`, `PLTE`, `tRNS` and the `IDAT`s, checking their
  CRCs (`inflate::gzip::crc32`, eight bytes a step). Sizes are checked
  against the caller's limits before anything is allocated for pixels.
- `inflate::zlib_start` decompresses exactly the bytes the image needs.
- `filter.rs` undoes the row filters, a pixel's bytes in SIMD lanes. Up to
  four rows that wait for their left neighbor are undone along a diagonal,
  so their dependency chains overlap.
- `convert.rs` turns samples of every color type and depth into pixels.

Damage that cannot change the pixels is forgiven, as the `image` crate does:
ancillary chunks with a bad CRC are skipped, and the zlib checksum and
anything after the image data are not read.

## Inflate (`src/inflate`)

Our own zlib/DEFLATE decoder (RFC 1950/1951), written from the
specifications, with no `unsafe`:

- `bits.rs` reads 64 bits at a time and refills eight bytes at once.
- `huffman.rs` builds two-level tables (11-bit primary for literals and
  lengths, 8-bit for distances) whose entries hold the kind, value, extra
  bits and code length; over-subscribed and incomplete codes are refused.
  Where literals take an eighth of the code or more, entries whose index
  holds the codes of two literals decode both at once.
- `mod.rs` decodes stored, fixed and dynamic blocks. While enough room
  remains, a fast loop keeps the reader in registers, does up to four
  lookups of literals per refill and copies matches with `u8x16` (whole vectors, a
  splat for distance 1, a `swizzle_dyn` pattern for other short periods);
  near the end a careful per-symbol path takes over.
- `adler.rs` checks Adler-32 with `u32x32` lanes.

The output never grows past the caller's limit, and a match that would end
past it is refused. `miniz_oxide` is the test oracle and compresses the
benchmark corpus.

The renderer draws each row in layers: images below `i32::MIN / 2`, cell
backgrounds, other negative z-indices, text and placeholder slices, then
z-index 0 and above. Images are clipped per row, so damage tracking can
redraw single rows; `render::damage` compares placements by bitmap identity
and position, and placeholder slices row by row.

## Rendering (`src/render`, `src/app/draw*.rs`)

- `render::painter::Painter` wraps the frame buffer with clipped `rect`,
  `round_rect`, `button`, `text` and `glyph` operations.
- `render::scene::Scene` records drawing as data, with `Painter`'s method
  names and arguments. The window chrome (`header`, `sidebar`, `status_bar`,
  `popover`, `label`) draws into a scene that `scene::paint` replays into
  the painter, so a GPU renderer can draw the same commands (#30). Tests
  check that each piece of chrome stays inside its own region.
- `render::translucency` draws window opacity per pixel on Linux and the
  BSDs. A frame's colors are `0x__RRGGBB`, and their top byte, zero in every
  color drawn, says how clear the pixel is. Only the window background is
  marked (and the wallpaper made at its alpha, over a cleared inside), and
  only when the renderer shows alpha. Blending text over it makes pixels
  opaque again. Our Wayland presenter's ARGB8888 buffers and 32-bit X11
  windows take the frame premultiplied. The GPU draws marked rectangles as
  quad kind 4 at their alpha, over a swapchain image it clears first,
  which pre-multiplied composite alpha shows as it is. Other alpha modes
  keep the window opaque.
- `blur` decides when a translucent window asks for blur behind it, and
  with what: on Wayland `present::wayland::blur` (ext-background-effect or
  KDE's protocol, with its own `wl_interface` tables), on X11
  `present::x11::blur` (a window property), opened by `app::blur` once
  first wanted; on macOS `mac_window` fades the view's layer and asks the
  window server. Wayland's takes effect on the surface's next commit.
- `render::glyphs::FontSet` owns the primary and fallback fonts and caches
  rasterized glyphs by `(char, size, presentation)` in an `FxHashMap`; the
  font is resolved only on a cache miss. The order is fixed: the primary
  font, the configured fallbacks, then installed fonts. For those,
  `fonts::fallback::SystemFallback` opens the font database on the first
  missing character (each face records the exact characters its `cmap` maps
  to glyphs it has, read through the same `fonts::cmap::Cmap` lookup that
  draws them, and the cache stores each distinct set once), ranks the faces
  that have the character (memoized per character), and returns the best
  ranked one, loading candidates on the way: at most four per character and
  32 in all. A character's font therefore never
  depends on what was drawn before (#127).

  ```mermaid
  flowchart LR
  	c([character]) --> cache{glyph cache}
  	cache -- hit --> done([glyph])
  	cache -- miss --> primary["primary font<br/>POOPTERM_FONT, font_path,<br/>font_family or bundled"]
  	primary -- missing --> bundled["bundled DejaVu Sans Mono<br/>(when the primary is custom)"]
  	bundled -- missing --> symbols["up to 8 installed Nerd Font,<br/>Symbol and Awesome fonts"]
  	symbols -- missing --> system["installed fonts that map it,<br/>ranked: monospace, regular, small"]
  	primary & bundled & symbols & system -- has it --> done
  ```

  The cache (`render/glyph_cache.rs`) keeps two generations: a hit in the
  older one moves the glyph into the current one, and the trim before each
  frame drops the older generation once both hold more than 4,096 glyphs.
  A screen with more distinct glyphs than that keeps what it draws instead
  of rasterizing it again every frame (#376); a font change clears both.
- Emoji-presentation characters, and those with VS16, prefer a font with a
  color bitmap; VS15 prefers an outline (`glyphs::Presentation`).
  `fonts::cbdt` reads `CBLC`/`CBDT` and `fonts::color` scales the PNG to the
  font size; `Glyph::color` holds those pixels, which the painter blends in
  their own colors, unslanted by italic. `fonts::sbix` reads Apple's
  strikes (#129). `fonts::colr` reads `COLR` version 0 layers with their
  colors from palette 0 of `CPAL`; `Font` rasterizes each layer's outline
  into one box and paints them bottom first. Layers in the text color are
  drawn light, since glyphs are cached without the cell's color. The
  version 1 paint graph and `SVG ` glyphs are not read yet.
- Emoji sequences inside one cell (ZWJ sequences, keycaps, tag flags) are
  shaped by our own GSUB engine (`fonts::gsub`, `fonts::otl`) into the
  font's ligature (`glyphs::clusters`, cached per cluster and size). Flags
  from regional indicator pairs and skin-tone modifiers stay in separate
  cells, as wcwidth counts them; `render::cell_joins` lets the first cell
  draw the joined glyph across both, and the second only its background.
- Programming ligatures and other font features are one glyph per cell.
  `render::grid` shapes a word at a time: a run ends at a blank, a change of
  color or style, a decoration, a link, the cursor or a selection, so a
  ligature looks the same in any window and comes apart only where it is
  pointed at. Features that substitute single characters apply everywhere.
- `render::grid::draw_grid` draws a `GridView`: cells right to left (so wide
  glyphs paint over their spacer), cursor, selection, search match, underline
  and strike styles, hyperlinks, combining marks and images.
- `render::blend` blends glyph coverage four pixels at a time with
  `portable_simd`; the painter runs an x86-64-v3 copy of the glyph path
  when the CPU has it (see [`unsafe.md`](unsafe.md)).
- `app/draw.rs` composes a full frame: background or wallpaper, tab bar
  (`draw_tabs.rs`), terminal grid, search box, command palette, status bar.
  The Settings window's scene is composed by `app/settings_view.rs` and
  drawn by `app/settings_draw.rs`, on the GPU like the main window when it
  can.

**Damage tracking.** `app::canvas::Canvas` keeps a back buffer holding the
last frame and the `Frame` it shows. `render::damage::grid_damage` compares
the new `Frame` with it row by row (cells, marks, links, cursor).
When lines scrolled into history (`Frame::top_line` grew), the old pixels are
shifted up and only the new rows are drawn; with a wallpaper, rows are
redrawn instead, because the wallpaper does not scroll. `app/repaint.rs`
restores the background under damaged rows, redraws them and the tab and
status bars, and copies only changed pixel rows to the window buffer. A full
frame is drawn after resizes, theme or font changes, on tab switches, focus
changes, and while a selection, search match or overlay is shown. Glyphs are
clipped to their row so rows can be redrawn independently. X11 windows get
the whole image each present (they lose contents when exposed); Wayland and
macOS get damage rectangles.

**Presenting (`src/present`).** Our own replacement for softbuffer, which
shows both windows' software frames on Wayland (`app::wayland`); X11 and
macOS still use softbuffer. `present::pool::Pool` picks the window buffer each frame goes into
(at most three, reused once the compositor releases them) and how many
frames old its contents are; `present::copy::History` turns that age and
the changed pixel rows into the rows to copy and the damage to report, and
carries rows changed while every buffer was held over to the next frame.
`present::wayland::Presenter` shows frames on a `wl_surface` through
`wl_shm`, with libwayland-client opened at run time (`library.rs`) and its
objects on a private event queue, so winit's event loop never sees them.
`app::renderer::Software` holds it or softbuffer; a frame that finds every
buffer held is drawn again after the frame interval, and a presenter that
fails hands the window to softbuffer (`renderer::after_shown`).
`present::x11::Presenter` puts whole frames in an X11 window through libxcb,
opened at run time, on the connection under winit's Xlib display: from
memory shared with the server (MIT-SHM 1.2, attached by descriptor), where
a buffer is reused once a round trip sent after its put is answered, or in
`PutImage` requests sized to the server's maximum, over a network.
`present::memory` makes the shared memory both use.

**Drawing on the GPU (`src/gpu/vk`).** `gpu::vk::window::GpuWindow` draws a
window with Vulkan: it makes a surface of the window's handles, picks the
device whose queue draws and shows on it (`choose::suits` says why each other
device cannot, which the fallback to software reports), and keeps a swapchain
of the window's size, remade when the window resizes or the driver says it
is out of date or suboptimal. Images are textures of their own
(`gpu::textures` keeps one per bitmap, by its address, while the bitmap
lives, least recently used first out of a 256 MiB budget). An image the
device or the budget cannot hold whole is box-filtered on the CPU to the
size it is shown at, or as near as fits (`gpu::shrink`), and its quads'
source rectangles carried into the smaller texture; the quads draw
in runs, each with its image's descriptor set bound (`vk::draw`), and text
between images joins the run it is in. Text is kept in the atlas under the
fonts it came from (`FontSet::id`), so new fonts never show old letters. A frame whose glyphs lack room in
the atlas grows it (`gpu::atlas::grown`: twice the pages when they ran out,
pages the next power of two holding a glyph larger than one, within the
device's limits and 256 MiB) and is drawn again. A frame the GPU still
cannot draw (glyphs no atlas it can make holds, images with no room left
for even a texel) is refused, and the renderer forgets the
textures it made. `render::backend::preference` lets `POOPTERM_RENDERER`
override the configured renderer for one run.

`app::gpu::Gpu` puts the main window on it (`app::renderer::Renderer::Gpu`).
Each frame, `App::compose` draws the whole frame on a `QuadPen`: the
background, the wallpaper as one image (`render::background::wallpaper`; the
`Wallpaper` keeps its crop in one `Arc<Bitmap>`, so its texture is uploaded
once), the tab bar, the grid, search box, palette and status bar. The pen
keeps the quads of rows the plan keeps and moves them by the scroll; rows
showing an image are drawn again, because the frame lists its images anew.
Nothing software paints goes under the quads. When the GPU refuses a
frame, or fails in any other way, the window switches to softbuffer for good
(`Renderer::after_gpu`), which draws that frame again.
The Settings window has a `Renderer` of its own, chosen the same way: on the
GPU, its scene is replayed on the pen; `app::gpu::after_drawn` decides, for
both windows, which renderer draws the next frame.

## Input (`src/input`)

All encoders are pure functions with unit tests:

- `keys::encode_key(key, modifiers, modes)`: legacy xterm and kitty
  (`CSI u`) encodings, Alt as ESC prefix, modified cursor and function keys,
  DECCKM application mode.
- `mouse::encode_mouse`: X10, UTF-8 (`?1005`), SGR (`?1006`), urxvt
  (`?1015`) and SGR-Pixels (`?1016`) reports with modifier bits, none in X10 compatibility (`?9`);
  `mouse::tracked` says which events each tracking mode reports.
- `paste::paste_bytes`: CR line endings; strips paste markers from pasted
  text when bracketed paste is on.
- `scroll::ScrollAccumulator`: touchpad pixel deltas to whole lines;
  `alternate_scroll_bytes` for wheel scrolling in alternate-screen programs.
- `shortcuts::Shortcuts`: configurable chords, parsed once from the config.

## Configuration and persistence

- `config.rs`: a small TOML-like `key = value` format. Saving rewrites only
  the changed keys and keeps unknown keys and comments.
- `session_store.rs`: tab working directories in `sessions.txt` (hex-encoded
  paths) next to the config file.
- `theme.rs`: built-in palettes and the xterm 256-color cube.

## Process-wide pieces

- `allocator.rs`: mimalloc options set at startup. Freed memory is purged at
  once, so a cleared scrollback goes back to the system
  ([performance](performance.md#eager-mimalloc-purging-2026-10-31)).
- `mapped.rs`: read-only mappings of whole files. Font files are mapped
  instead of read onto the heap (`fonts::data`), so they cost shared,
  evictable page cache, and only the pages in use are resident.
- `terminfo.rs`: the bundled `xterm-poopterm` entry, and choosing `TERM`
  for spawned shells by whether that entry is installed.
- `platform.rs`: per-platform window tweaks, such as window opacity (macOS
  fades the whole window; Linux and the BSDs mark the window transparent and
  draw the background translucent, see `render::translucency`).
- `cli/`: the command line. `parse` turns arguments into a `Command`;
  `help.txt` is the help, with light markup that `render` lays out and
  colors (only on a terminal, and never under `NO_COLOR`); errors suggest
  the option meant. Tests check that every option the help lists is
  accepted, and every one accepted is listed.
- `bench/`: `poopterm --benchmark` and `--bench-corpus`: the workloads,
  timed headless, through a real PTY (`pty`, `pipeline`) and, with
  `--terminal`, in the terminal the benchmark runs in (`terminal`,
  `replies`, `memory`).
## Crate layout

`src/lib.rs` holds every module and the command-line entry point;
`src/main.rs` is a two-line binary that forwards to `cli_main`. The split
exists so the emulation core can be a library for the `fuzz/` crate, a
separate workspace whose `cargo-fuzz` targets drive the hidden
`poopterm::fuzzing` facade (`src/fuzzing.rs`). The facade compiles only with
the `fuzzing` feature, so the shipped binary, its dependencies and
pull-request CI do not carry the fuzz targets or their vte oracle; `cargo
test` runs their seed corpus ([testing.md](testing.md#fuzzing)).

