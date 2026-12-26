# Performance

## Measuring

All benchmarks share one deterministic corpus (`src/bench/corpus.rs`) of
what programs actually send a terminal; `poopterm --benchmark --list` shows
it: build logs, colored compiler output with hyperlinks, `ls --color`,
highlighted source, accented/Greek/Cyrillic prose, CJK, emoji with ZWJ
sequences and combining marks, full-screen TUI redraws in synchronized
output, editor scrolling with scroll regions, progress bars, truecolor
half-block art, cursor motion, shell prompts with OSC 133/7/0/8, Sixel, and
kitty graphics (raw RGBA, PNG, zlib). Results are per workload plus an
overall figure (total bytes over total time), so a regression in one use
case cannot hide behind another.

**Headless**, parser and terminal, then with a frame rendered every MiB.
Each run starts with a full scrollback, as after real use, so costs that grow
with history show up:

```sh
cargo build --release
./target/release/poopterm --benchmark                      # 16 MiB per workload, 120×40
./target/release/poopterm --benchmark --mib 64 --only log,tui --size 200x50
./target/release/poopterm --benchmark --kib 64 --read 16 --frame-every 64  # interactive
./target/release/poopterm --benchmark --repeat 5 --markdown   # for a pull request
```

Each stage of each workload runs once untimed on an eighth of its bytes,
then `--repeat` times (default 3); cells show the median MB/s with the
slowest and fastest run, and the overall row is total bytes over total
time at the medians, per stage. `--markdown` prints the same as a table.

`--stages` picks the columns. `ceiling` is this machine's limit for a
workload: an untimed model of a terminal counts the cells the stream writes
and the history cells it keeps, and the timed part only reads every byte
once, writes that many 16-byte cells and copies the kept ones into a
history ring (`bench/ceiling.rs`, safe code). No terminal written in safe
code can beat it on the same machine, so `parse` against `ceiling` shows
how much is left, workload by workload; run it on any device to find that
device's goal. For images it counts only reading the escape strings, not
decoding them. `parse` and `render` are headless: the parser fed from
memory, then with frames drawn. `pty` is the kernel's
ceiling: `cat` writes the workload through a real PTY at `--size` and
nothing is parsed. `pipeline` sends the same bytes through Poopterm's own
reader thread, output queue and parser thread, as a window would, without
drawing. Each comes cooked (the terminal's default settings, so the kernel
turns `\n` into `\r\n`) and raw (`stty -opost`), so you can tell the
kernel's cost from ours; rates count the workload's bytes either way. A
note under the table lists the workloads whose pipeline reaches 90% of the
PTY ceiling in the same mode: those are kernel-bound, and a faster parser
will not show there.

```sh
./target/release/poopterm --benchmark --stages all --markdown
```

`--read` sets the bytes per parser call (default 64 KiB, one PTY read) and
`--frame-every` the bytes between frames (default 1 MiB). Small values model
interactive programs, which write a few bytes at a time and get a frame for
most writes.

**End to end**, in any terminal (also for comparing emulators), run the
benchmark inside it with `--terminal`:

```sh
./target/release/poopterm --benchmark --terminal                # 16 MiB × 3 runs per workload
./target/release/poopterm --benchmark --terminal --mib 64 --repeat 5 --only log,emoji
./target/release/poopterm --benchmark --terminal --markdown     # for a pull request
```

It writes each workload to the terminal it runs in, cooked and raw, beside
the PTY ceiling at the same size, and the same notes mark the workloads
where the terminal reaches 90% of that ceiling: there the kernel, not the
terminal, sets the pace. The workloads are built for the terminal's size
(`stty size`; `--size` overrides it), so every terminal gets identical
bytes, and each timer stops only after a DA1 (`CSI c`) round-trip proves
the terminal parsed everything. Compare terminals at the same size, since
grid size affects the cost. `--stages` mixes `terminal` and
`terminal-raw` with any other stage; `all` leaves them out, since they need
a terminal to run in.

The terminal is named by its XTVERSION reply (`CSI > q`), not `TERM_PROGRAM`,
which a terminal launched from another one inherits. Settings go through
`stty` on the terminal: echo and line editing off while measuring, output
processing on or off per mode, and everything restored afterwards, also
after an error or Ctrl-C, which stops the run. The screen is cleared at the
end, kitty images included. Every write, including the warm-up, ends on a
whole escape sequence and UTF-8 character: a DA1 query that lands inside an
unfinished `CSI` is answered by Poopterm and xterm, but dropped by kitty.

A last note gives the terminal's resident memory (RSS) at the start and the
end, and its peak (`VmHWM`, Linux only). The terminal is the first ancestor
not attached to the benchmark's own terminal; under tmux or screen that is
the multiplexer's server. Compare memory only between runs with the same
workloads, size and scrollback limit.

**Frames and typing latency**, in Poopterm's own windows:
`POOPTERM_FRAME_STATS=<file>` makes a run write its samples as JSON on
exit (frame kinds, then every frame's paint, show and whole-frame time and
every key-to-frame latency, in µs). Pick the renderer with
`POOPTERM_RENDERER=software` or `gpu`, give the window a fixed size, and
have its shell paint full screens (waiting for a DA1 reply after each) or
echo typed keys in raw mode. `scripts/bench-frames.py` does all of it on
sway (windows floated and sized with `swaymsg`, keys typed with `wtype`),
alternating renderers and builds, and prints the medians of the run
medians with their spread as a Markdown table:

```sh
POOPTERM_RENDERER=gpu POOPTERM_FRAME_STATS=/tmp/gpu.json ./target/release/poopterm
python3 scripts/bench-frames.py --runs 5 --binary /tmp/poopterm-before --binary target/release/poopterm
```

**Parser only**, without rendering: `cargo test --release -- --ignored
--nocapture parser_throughput`. **PTY ceiling**: `--stages pty,pty-raw`.
**Inflate**: `inflate_throughput`, the same way (our decoder against
`miniz_oxide`). The other benchmarks are listed in
[`testing.md`](testing.md#running).

Run-to-run noise on one machine is a few percent, more than many single
changes gain. Compare by alternating the two builds several times
(A B B A …) and report the medians with their spread; for changes under
about 2%, also compare instruction counts with `perf stat -e
instructions:u`, which barely vary between runs.

To profile, build the `profiling` profile (release plus symbols) and use
`perf`. User-space events work without root at the default
`kernel.perf_event_paranoid=2`; to see kernel time too (page faults, PTY
reads), lower it for the session with `sudo sysctl -w
kernel.perf_event_paranoid=1 kernel.kptr_restrict=0`.

```sh
cargo build --profile profiling
perf record -e cycles:u -- ./target/profiling/poopterm --benchmark --only emoji
perf report --sort sym
```

Where `perf` is unavailable, callgrind works on the same build (slower, but
exact instruction counts):

```sh
valgrind --tool=callgrind ./target/profiling/poopterm --benchmark --only kitty-png --mib 4 --no-render
callgrind_annotate --inclusive=yes callgrind.out.<pid> | head -40
```

The profile includes generating the corpus; look at the costs under
`bench::measure`.

### Profile-guided optimization

`scripts/pgo.py` (or the `make pgo*` targets) builds an instrumented
binary, trains it, merges the profiles with the toolchain's own
`llvm-profdata` (from the `llvm-tools` component, added if missing) and
rebuilds with them. No other tools are needed.

```sh
make pgo             # instrument, train on the benchmark corpus, build optimized
make pgo-use         # dogfood the instrumented terminal; closing it adds a profile
make pgo-build       # rebuild from every profile collected so far
make bolt            # Linux: profile the PGO build and lay it out with BOLT
make pgo-compare     # release vs PGO vs BOLT, same benchmark
make install         # build what releases ship and install it system-wide
make pgo-clean       # forget the profiles
make pgo-clean-all   # forget the PGO and BOLT builds too
make doctor          # the LLVM tools found and their versions; changes nothing
```

Training has three parts. `poopterm --benchmark` needs no window and covers
every workload, the parser, terminal state and rendering (`PGO_MIB`, default
8, sets its size). A second run feeds every workload in 16-byte reads with a
frame every 64 bytes, so interactive paths (key echo, prompts, frequent
frames) are trained too, not only floods. Then, on Linux and FreeBSD,
`scripts/window_training.py` uses the terminal in a real window, on an X
server of its own (Xvfb) that never touches your desktop: it shows the
workloads, images included, types, scrolls, selects, searches, opens the
palette, a tab and a split pane, once drawing in software and once on Mesa's
software GPU (lavapipe). It needs Xvfb and libXtst; without them, or without
lavapipe, training goes on and says what it left out. Sessions with
`make pgo-use` add real programs and your own habits.

Whatever training does not reach is left out of the profile
(`llvm-profdata merge --sparse`). Counted zero times, a function would be
compiled as not worth optimizing: a profile without the window training made
software-drawn windows cost 2.5 times the cycles per frame. Left out, it is
optimized as in a plain build. macOS and Windows, which train without a
window, rely on this.

Profiles accumulate under `target/pgo/profiles` until `make pgo-clean`;
after large code changes, clean and retrain. Instrumented builds run
several times slower than the optimized one, so the training runs' tables
go to `target/pgo/training.log` (BOLT's to `target/pgo/bolt/training.log`)
instead of the screen; they say nothing about the build being installed.
Measure that with `make pgo-compare`.

Released amd64 and arm64 Debian packages and the RPM ship the PGO build, laid
out by BOLT on x86-64. arm64 goes without: BOLT would undo the linker's fix
for a bug of Cortex-A53 CPUs (erratum 843419), which many phones and boards
have, and refuses a binary that holds it. The release jobs run `scripts/pgo.py dist` in an Ubuntu
22.04 container on a machine of that architecture
(`scripts/package-deb-container.sh ARCH dist`). It instruments, trains and
rebuilds, then puts the result at `target/release/poopterm`. It ships the
best build that worked and warns about the rest: PGO without BOLT if BOLT
fails, a plain release build if PGO does. `target/pgo/manifest.json` records
which one, with the tools' versions and the binary's hash, and the release
notes say so for the x86-64 packages. The armhf package is a plain,
cross-compiled release build.

`dist` trains from scratch each time; `SESSIONS=1` adds what `make pgo-use`
saved. `make install` (once `make pgo-install`, which still works) builds and
installs the same binary. It first says what this system gets, and stops if
the tools or the destination are missing or if `sudo` would make root build
in your checkout; afterwards it compares what it installed with what it built. `TUNE=native` tunes it for this CPU and `TUNE=portable`
for any; the default is native on macOS and portable elsewhere.

PGO needs rustup's `llvm-tools` component (`rustup component add
llvm-tools`); nothing installs it for you. It works on Linux, macOS, FreeBSD
and Windows (`python scripts/pgo.py dist`, without `make`); BOLT works on
64-bit Linux only. CI makes these builds on all four when a pull request
changes the build itself (`scripts/build-changed.sh`), and on `main`.

On an i3-N305 (headless, medians
of three alternating runs) the trained build is 5% faster overall: cursor
+14%, editor +14%, shell +12%, source +10%, tui +10%, compiler +9%, and
emoji −2.5%. Fed interactively (`--read 16 --frame-every 64`) it is 13%
faster.

Those runs predate BOLT and the window training. The whole pipeline on a Ryzen
5 5600XT, in CPU cycles of Poopterm's own code (`perf stat` and `perf record`,
`cycles:u`, medians of seven alternating runs), against the PGO + BOLT build
of 26.12.4, whose profile matched none of that code: fed interactively −12.6%,
a frame in a window −8.3% drawn in software and −11% on the GPU (lavapipe's own
cycles left out), and floods the same within about 1% (parse +1.3%, render
+0.3%, through a PTY −0.6%). Against a plain build, floods take 3 to 4% fewer
cycles, interactive output 13%, and frames in a window 18% (software) and 36%
(GPU). Context-sensitive PGO (a second instrumented build after inlining, through
rustc's own `rust-lld`), ext-TSP block placement, a higher hot-code cutoff and
weighted profiles were tried on top and gained nothing.

### BOLT

On Linux, `make bolt` (and `dist`, when `llvm-bolt` and `merge-fdata` are
installed: Fedora `llvm-bolt`, Debian and Ubuntu `bolt-<version>`, named
through `LLVM_BOLT` and `MERGE_FDATA` when they carry the version) lays the
PGO build out again. Its major version must match rustc's LLVM for `dist`;
`make bolt` only warns. Releases use LLVM's own build, pinned in
`scripts/fetch-bolt.sh`: move that pin with `rust-toolchain.toml` when rustc
moves to another LLVM. The PGO build links with `--emit-relocs` and keeps its
symbols so BOLT can move code; `bolt` instruments it, runs the same training,
merges the profiles and rewrites it: basic blocks by ext-TSP, functions by
cache-directed sort, cold code split off, identical functions folded. The new
code goes into the old text section without huge-page alignment, so the
binary keeps the PGO build's size (5.2 MB); `target/pgo/optimized` keeps the
unbolted build for comparison, and `make pgo-compare` runs all three. If BOLT
fails, `dist` ships the PGO build with a warning; without the tools it says
so and does the same.

The instrumented and the optimized build must share every cargo profile
setting (`strip`, `lto`, …): cargo hashes them into each symbol, a profile
finds functions by symbol, and the compiler ignores one that matches nothing
without a word. On Linux the script checks that the profile knows some of
Poopterm's functions, says how many, and refuses it otherwise. From #75 until
that check, the Linux builds kept symbols for BOLT in the optimized build
only, so PGO reached none of Poopterm's own code.

Instrumentation works everywhere, CI VMs included, which have no LBR. On
hardware with branch records, `scripts/pgo.py bolt --lbr` samples them with
perf instead (not tried on such a CPU yet). On the
i3-N305 (medians of three alternating runs, PGO against PGO + BOLT) BOLT adds
2.9% overall and 2.3% fed interactively: shell +9.6%, compiler +7.0%, sixel
+6.5%, truecolor +5.0%, cjk +3.8%, cursor +3.1%; kitty-png −0.9% is within
noise.

## Results

Intel i3-N305 (8 E-cores, AVX2), Linux 7.3 (CachyOS), sway, `performance`
governor, plain release builds (no PGO): the headless table from 26.11.62
with the faster end-mark search (`d5557eb`), the window table from 26.11.51
(`0bd2aad`), the first with every PTY on our own layer. 16 MiB per
workload, five runs each,
median MB/s with the slowest and fastest run; the overall row is total
bytes over total time.

**Headless and through a PTY**, `poopterm --benchmark --stages all
--repeat 5` at 120×40. `parse` feeds the parser from memory, `+render` adds
a frame every MiB, `pty` is `cat` through a real PTY (the kernel's
ceiling), and `+pipeline` is our reader and parser threads behind that PTY,
cooked (`\n` becomes `\r\n` in the kernel) and raw:

| Workload | parse | +render | pty | pty raw | +pipeline | +pipeline raw |
|---|--:|--:|--:|--:|--:|--:|
| log | 424 (388–436) | 327 (322–334) | 100 (94–107) | 425 (413–436) | 101 (88–107) | 317 (303–329) |
| compiler | 259 (255–263) | 235 (231–238) | 84 (84–86) | 424 (420–448) | 84 (82–85) | 204 (201–207) |
| ls | 329 (316–329) | 272 (263–283) | 87 (84–92) | 431 (426–440) | 84 (81–99) | 243 (221–251) |
| source | 225 (220–226) | 206 (199–207) | 116 (112–122) | 430 (410–453) | 111 (110–116) | 178 (176–179) |
| unicode | 177 (173–187) | 177 (153–177) | 80 (76–82) | 419 (404–428) | 77 (76–79) | 159 (156–162) |
| cjk | 226 (218–228) | 210 (204–211) | 80 (76–82) | 419 (412–433) | 75 (73–77) | 183 (162–184) |
| emoji | 180 (177–180) | 170 (157–170) | 63 (62–66) | 425 (417–437) | 62 (61–76) | 146 (144–149) |
| tui | 328 (324–336) | 282 (279–284) | 283 (274–310) | 430 (408–435) | 250 (242–254) | 256 (249–258) |
| editor | 347 (339–348) | 298 (292–299) | 198 (195–201) | 428 (414–434) | 192 (190–198) | 265 (258–269) |
| progress | 463 (442–464) | 380 (370–381) | 275 (273–278) | 416 (412–430) | 270 (265–272) | 337 (326–343) |
| truecolor | 304 (299–314) | 252 (246–254) | 268 (265–272) | 443 (432–451) | 244 (237–249) | 244 (235–248) |
| cursor | 224 (221–225) | 212 (210–214) | 278 (274–282) | 426 (417–446) | 183 (178–186) | 183 (180–187) |
| shell | 215 (214–216) | 198 (196–199) | 101 (98–116) | 437 (422–457) | 98 (98–99) | 175 (170–178) |
| sixel | 194 (189–195) | 155 (154–155) | 301 (289–312) | 428 (422–432) | 161 (160–161) | 158 (157–160) |
| kitty-rgba | 1269 (1170–1286) | 618 (611–634) | 298 (294–300) | 430 (423–435) | 261 (246–269) | 394 (373–401) |
| kitty-png | 145 (144–146) | 128 (128–128) | 299 (286–309) | 425 (413–443) | 123 (119–126) | 123 (122–124) |
| kitty-zlib | 311 (303–313) | 246 (243–248) | 295 (294–313) | 437 (433–451) | 247 (242–249) | 242 (233–248) |
| **overall** | **258** | **226** | **135** | **428** | **122** | **204** |

Kernel-bound (`+pipeline` at 90% or more of `pty`): cooked, log, compiler,
ls, source, unicode, cjk, emoji, editor, progress, truecolor and shell;
raw, kitty-rgba.

**End to end in a window**, `poopterm --benchmark --terminal --repeat 5`
as the shell of a Poopterm window (GPU renderer) of 86×42 cells, beside
the PTY ceiling measured in the same run. Its `pty raw` column predates the
faster end-mark search and reads about 20% low: the reader timing the PTY
stages spent half its time looking for the mark that ends the output.

| Workload | pty | pty raw | terminal | terminal raw |
|---|--:|--:|--:|--:|
| log | 101 (94–103) | 364 (361–371) | 99 (95–110) | 322 (314–323) |
| compiler | 86 (82–89) | 345 (333–354) | 88 (86–89) | 206 (204–209) |
| ls | 96 (85–109) | 357 (345–366) | 96 (94–100) | 255 (249–258) |
| source | 118 (109–131) | 345 (344–353) | 117 (116–119) | 176 (175–178) |
| unicode | 80 (78–82) | 344 (328–361) | 76 (75–77) | 157 (147–158) |
| cjk | 77 (74–78) | 348 (338–372) | 77 (71–82) | 178 (170–184) |
| emoji | 67 (65–79) | 355 (329–365) | 67 (67–70) | 144 (143–145) |
| tui | 277 (273–285) | 348 (345–356) | 270 (263–272) | 324 (319–325) |
| editor | 206 (195–215) | 357 (343–359) | 196 (194–198) | 256 (254–257) |
| progress | 275 (245–282) | 355 (346–366) | 266 (261–268) | 359 (350–359) |
| truecolor | 254 (249–281) | 351 (336–357) | 259 (253–261) | 263 (251–268) |
| cursor | 277 (268–291) | 348 (342–356) | 193 (192–194) | 187 (183–192) |
| shell | 105 (98–119) | 347 (312–357) | 99 (92–101) | 168 (164–171) |
| sixel | 293 (279–299) | 351 (342–359) | 157 (150–159) | 152 (149–153) |
| kitty-rgba | 305 (294–308) | 345 (323–371) | 280 (258–290) | 478 (477–494) |
| kitty-png | 297 (284–308) | 344 (332–354) | 123 (104–124) | 119 (112–122) |
| kitty-zlib | 298 (286–300) | 346 (339–356) | 252 (248–259) | 249 (246–257) |
| **overall** | **138** | **350** | **126** | **206** |

Kernel-bound (terminal at 90% or more of the PTY): cooked, every workload
but cursor, sixel, kitty-png and kitty-zlib; raw, tui, progress and
kitty-rgba. Resident memory went from 67 to 143 MiB over the run.

Cooked, as programs normally write, the kernel's newline translation sets
the pace: text workloads arrive at 63–120 MB/s whatever the terminal does,
and Poopterm reaches 90% of that ceiling on 13 of 17 workloads. Raw, the
parser is the limit again, and the window runs within a few percent of the
headless pipeline (206 against 204 MB/s overall). Below 200 MB/s even
headless are emoji, kitty-png, unicode and sixel; through the raw pipeline
also source, cjk, cursor and shell. Kitty RGBA raw measured above `cat`'s
raw ceiling in the window run because that ceiling was set by the slow
end-mark search; with it fixed, `cat` raw reaches 430 MB/s.

### 26.10 results

The same machine, plain release builds.
**Headless** is `poopterm --benchmark --mib 16 --no-render` at 120×40,
starting from a full scrollback, median of 3 runs: first at 26.10.3 plus
the synchronized-output and combining-mark changes below (`d48ebd6`), then
at 26.10.42 with our own inflate (#57), and at 26.10.93 (after the
regression recovery, runtime CPU dispatch and the emoji work). **End to end** is
`scripts/bench-throughput.py --mib 16 --repeat 3` in a Poopterm window of
100×30 cells (median MB/s), at `d48ebd6` and again at 26.10.137 (the
median of three alternated runs on sway, from the
[mimalloc purge comparison](#eager-mimalloc-purging-2026-10-31)).

| Workload | End to end (`d48ebd6`) | End to end (26.10.137) | Headless (`d48ebd6`) | Headless (26.10.42) | Headless (26.10.93) |
|----------|-----------:|-----------:|---------:|---------:|---------:|
| log (plain ASCII) | 86 | 118 | 204 | 248 | 276 |
| compiler (colors, hyperlinks) | 77 | 116 | 122 | 153 | 188 |
| ls --color | 86 | 112 | 143 | 182 | 223 |
| source (highlighted) | 105 | 129 | 131 | 139 | 175 |
| unicode (accented, Greek, Cyrillic) | 83 | 81 | 92 | 138 | 154 |
| cjk | 86 | 84 | 102 | 154 | 173 |
| emoji (ZWJ, combining marks) | 63 | 75 | 69 | 120 | 135 |
| tui (sync blocks, htop-like) | 161 | 219 | 175 | 204 | 241 |
| editor (scroll regions) | 159 | 237 | 165 | 213 | 265 |
| progress bars | 175 | 314 | 190 | 286 | 371 |
| truecolor half blocks | 248 | 246 | 261 | 240 | 260 |
| cursor motion | 119 | 179 | 123 | 144 | 186 |
| shell prompts (OSC 133/7/0/8) | 90 | 123 | 115 | 142 | 153 |
| sixel | 72 | 150 | 76 | 149 | 152 |
| kitty-rgba | 301 | 375 | 1021 | 1023 | 1070 |
| kitty-png | 108 | 111 | 111 | 113 | 116 |
| kitty-zlib | 224 | 238 | 233 | 246 | 231 |
| **overall** | **108** | **137** | **133** | **175** | **198** |

End-to-end figures sit below headless ones where the PTY and the window
cost more than parsing: at `d48ebd6` plain ASCII parsed at 204 MB/s but
arrived at 86 MB/s, and raw kitty RGBA is limited by the PTY, not the
decoder. Where parsing dominates (emoji, Unicode, tui) the two are close.
Truecolor's headless figure has varied between 240 and 260 MB/s across
builds without a code change behind it. At 26.10.93 the workloads still
below 200 MB/s headless are emoji, sixel, shell, unicode, cjk, source,
kitty-png, cursor and compiler; between runs the medians move by a few
percent, so compare builds by alternating them (see above).

### Before 26.10

The first round of work, 0.43.0 to 26.10.0, on an X11 window at 100×30:

| Payload | 0.43.0 | 26.10.0 | Main change |
|---------|-------:|--------:|-------------|
| ASCII | 0.3 MB/s | ~100 MB/s | pipeline, pacing, row grid, SIMD fast path |
| Unicode | 0.3 MB/s | ~65 MB/s | pipeline, pacing, row grid, 16-byte cells |
| CSI-heavy | 0.3 MB/s | ~112 MB/s | pipeline, pacing |
| Cursor movement | 0.3 MB/s | ~58 MB/s | pipeline, pacing |

## What changed, and why

| Problem | Fix | Where |
|---------|-----|-------|
| The reader blocked on the UI thread for every 16 KiB read, and nearly every read triggered a full-window render. | Shared output queue with one wake-up per batch and backpressure at 1 MiB; redraws paced to the display. | `pty/queue.rs`, `app/frame_pacer.rs` |
| Each line feed memmoved the whole screen. | Row-based `Grid`; scrolling rotates rows and moves scrolled-off rows into the scrollback. | `term/grid.rs` |
| Cells were 52 bytes, because an inline `[char; 8]` was reserved for combining marks. | 16-byte cells; marks and hyperlinks interned in a side table. | `term/extras.rs` |
| Every printed character re-derived its style and checked clusters and wide characters. | ASCII runs printed with one cell template per row segment. | `parser/print.rs` |
| vte dispatches one callback per character. | SIMD ground-state fast path; batching on the vte path. Later replaced by the in-house tokenizer. | `src/vt` |
| Every erase repaired wide characters on every row. | Repair only the touched row. | `parser/csi.rs` |
| Each drawn cell did two SipHash lookups plus a fontdue lookup. | One FxHash lookup per cell. | `render/glyphs.rs` |
| `config.toml` was read from disk on every key press. | Shortcuts parsed once. | `input/shortcuts.rs` |

Measured and rejected: batching scrollback evictions through a row pool,
because it showed no reproducible end-to-end gain and slowed the parser
benchmark.

## Threads, damage tracking and floods (26.10)

Parsing moved to a thread per tab and rendering became damage-tracked (see
[`architecture.md`](architecture.md)). Findings worth knowing before changing
either:

- **Throughput was not the win; responsiveness was.** Before, the UI thread
  parsed, and during a flood it barely rendered: on the Unicode payload it
  drew 2 frames in the last second, with a 1.06 s freeze. Now it draws 29
  (max gap 39 ms) at the same throughput.
- **Full frames compete with parsing even on other cores.** A HiDPI window
  (2232×1432) is 12.8 MB per frame; drawing it at 60 fps during a flood cut
  Unicode throughput from 66 to 55 MB/s. The parser executed the same
  instructions but at lower IPC; pinning threads to separate L2 clusters made
  no difference, which points at the shared L3 and memory bandwidth. Hence
  floods render at 30 fps (`app::FramePacer::set_flooding`): measured at
  16/33/100 ms frame intervals, Unicode went 55/64/67 MB/s.
- **Fills into softbuffer's buffer were slow.** ~75% of frame time was
  plain fills straight into the X11 shared-memory segment. Rendering into a
  persistent back buffer and copying only changed rows avoids that.

32 MiB ×3 medians, 100×30, same session: previous build vs 26.10.

| Payload | Before | 26.10 |
|---------|-------:|------:|
| ASCII | 97.5 | 94.8 |
| Unicode | 66.7 | 64.8 |
| CSI-heavy | 108.7 | 106.6 |
| Cursor movement | 56.6 | 55.4 |

These differences are within run-to-run noise (the baseline's ASCII figure
ranged 89–97 MB/s over the day).

## Synchronized output and combining marks (26.10)

- **History-dependent costs were invisible.** Each headless run used a
  fresh terminal, so tui read 188 MB/s while a real terminal with a full
  scrollback managed 30. Every `?2026` block cloned the whole `Term`,
  scrollback and image stores included. Runs now start from a full
  scrollback, and a block freezes one `Frame` of the visible screen instead
  (`term/sync.rs`): tui went from 32 to about 180 MB/s headless.
- **Interning combining marks** hashed a freshly built entry with SipHash
  for every mark. Hashing in one write and looking up once (`term/extras.rs`)
  recovered a 10% regression; a 256-slot cache of `(id, mark) → id` in front
  of the table took emoji from 43 to 69 MB/s headless. SipHash stays,
  because programs choose the hashed content.
- **Titles** set by prompts on every line were filtered character by
  character; short printable-ASCII titles are now copied whole (shell +7%).
- **Profile-guided optimization** (`make pgo`, and every release) adds
  about 5% overall on top of all this, 13% when fed interactively; BOLT
  (`make bolt`) about 3% more.

## Follow-up work (26.10)

The TODO throughput work was implemented and validated with the parser and
terminal equivalence tests: UTF-8 decoding and width handling for common
ranges, scrollback row reuse, the empty-image fast path, and bounded parsing
for common CSI sequences. Poopterm preserves incomplete UTF-8 input across
feeds, including when a multibyte character is split between reads.

The PTY producer ceiling was measured on an Apple M4 with the discard-reader
benchmark in `scripts/bench-pty.py` (64 MiB ×3): ASCII 320, Unicode 323,
CSI-heavy 325, and cursor movement 305 MB/s. This confirms that the producer
path can exceed the 200 MB/s end-to-end goal on this host.

An owned-buffer queue prototype varied by payload in a 64 MiB ×5 comparison
(ASCII 213→266 MB/s, Unicode 242→225, CSI 189→194, cursor 162→165). A second
paired run did not complete, so the optimization was removed instead of
claiming an unproven gain. Selection and search row damage is checked by
pixel-equivalence tests; an ignored 300-frame test measured 25.6 ms for full
redraw and 3.39 ms for partial redraw at 100×30 cells and a 1000×600 surface.

## Parser, terminal and image work (26.10.28 onward)

Each change was measured headless at 16 MiB in alternating runs against
the `main` it was based on; gains are for the workloads it targeted.

| Change | Gain | Where |
|--------|------|-------|
| Scrollback as trimmed rows in one ring buffer, instead of a `VecDeque` of rows (#44) | compiler +22%, ls +13%, log +11% | `term/scrollback.rs` |
| SIMD UTF-8 validation (Keiser–Lemire, AVX2 at runtime) instead of `str::from_utf8` (#45) | unicode +31%, emoji +19%, cjk +19% | `vt/utf8.rs` |
| Blank only the written prefix of rows scrolled into history (#47) | compiler, ls, tui +5% | `term/grid.rs` |
| Fill cells with 32-byte AVX2 stores (#48) | editor +12%, progress +7% | `term/fill.rs` |
| Generated width table instead of `unicode-width`'s range chain (#49) | emoji +16%, cjk +15%, progress +15% | `src/width.rs` |
| Repeated marks answered without making the extras table unique (#50) | emoji +5% | `term/extras.rs` |
| Line feeds rotate row headers in one move (#51) | log, compiler, cjk +1–2% | `term/grid.rs` |
| Narrow multibyte runs printed sixteen bytes at a time (#52) | unicode +10% | `parser/narrow.rs` |
| Narrow and wide cell words built once per segment (#53) | cjk −3.5% instructions | `parser/print.rs` |
| History rows written with non-temporal stores, one `sfence` per unlock (#54); replaced by safe `copy_from_slice` in 26.11, which costs log −19%, ls −17% until history rows are compact | log +10%, ls +4% | `term/scrollback.rs` |
| Marks joined to clusters without ending the print segment (#55) | emoji +12%, tui +6% | `parser/cluster.rs` |
| Sixel decoded into one flat buffer with alpha resolved up front (#56) | sixel +90% | `src/sixel.rs` |
| Our own inflate for kitty `o=z` (#57) | kitty-zlib +5% | `src/inflate` |
| Each grid row records its used extent: history pushes scan only that far, erases to the end stop there (#73) | emoji +13%, cjk +10%, log +10%, ls +10%, compiler +9%, unicode +9%, shell +7%, cursor +5%; truecolor −5% | `term/grid.rs` |

Measured and rejected along the way:

- A ring of rows for the screen grid, so a full-screen scroll only moves an
  index: scrolling workloads gained 3–6%, but cursor-addressed ones lost
  2–3%.
- Non-temporal stores with a fence per row: −11% (one fence per unlock is
  what landed in #54).
- Inlining the mark-joining helper: LLVM then spilled the character
  iterator in the CJK loop, costing 7% more instructions.

## Images (26.10)

Headless `--benchmark` on the i3-N305, 16 MiB per workload, 120×40, parser
and terminal (with a frame rendered every MiB in parentheses), in MB/s of
encoded input:

| Workload | Before the kitty protocol | Now |
|----------|-------------------------:|----:|
| kitty-rgba | ignored | ~1020–1110 (~700) | 1070 |
| kitty-zlib | ignored | ~246 (~210) | 231 |
| kitty-png | ignored | ~113 (~107) | 116 |

Before, APC strings were dropped unread, so those workloads only measured
the scan for their end. Decoding base64 with SIMD took kitty-rgba from about
954 to 1113 MB/s. Reserving the exact size of raw payloads up front showed no
reproducible gain and was dropped.

Zlib payloads now go through our own inflate (`src/inflate`), which beats
`miniz_oxide` on every stream in `inflate_throughput` except stored
(incompressible) data:

| Stream (zlib level 6) | Ours, MB/s | miniz_oxide, MB/s |
|-----------------------|-----------:|------------------:|
| RGB gradient 32×32 | 213 | 210 |
| RGB gradient 256×256 | 284 | 261 |
| random, 1 MiB (stored blocks) | 4962 | 6648 |
| words, 1 MiB | 1090 | 854 |
| runs, 1 MiB | 3544 | 2991 |
| short periods, 1 MiB | 1279 | 878 |

PNG encoders send mostly literals, which one lookup per byte decoded about
7% slower than `miniz_oxide`. Looking up two literals at once, in an 11-bit
table, doubled that (Apple M4; both versions in one binary, taking turns;
best of 25):

| Stream | Before, MB/s | After, MB/s | miniz_oxide, MB/s |
|--------|-------------:|------------:|------------------:|
| PNG 32×24 | 329 | 441 | 364 |
| PNG 256×192 | 475 | 1012 | 512 |
| RGB gradient 32×32 | 368 | 386 | 366 |
| RGB gradient 256×256 | 459 | 473 | 474 |
| words, 1 MiB | 3009 | 3137 | 1235 |
| short periods, 1 MiB | 4275 | 4546 | 2331 |

The larger table costs more to build, which made small streams slower until
building it doubled the filled part for each code length instead of writing
every slot. Pairing literals is skipped in blocks made of matches, where it
cost 3%. Five lookups per refill instead of four gained 1% on gradients and
lost 3% on PNG streams.

Small images spend most of their time building each stream's Huffman
tables, which is why kitty-zlib gains less than the large streams.

PNG now goes through our own decoder (`src/png`) instead of the `image`
crate. `kitty-png` went from 191.0 (133.8–196.2) to 221.7 (195.5–230.1) MB/s
(Apple M4, ten interleaved runs), and `png_throughput` measures, in MB/s of
decoded RGBA:

| Image | Ours | `image` crate | Ratio |
|-------|-----:|--------------:|------:|
| 64×64, like a screenshot | 1306 | 827 | 1.58× |
| 512×512, like a screenshot | 1647 | 1427 | 1.15× |
| 1024×1024, like a screenshot | 2598 | 2115 | 1.23× |
| 32×32, busy | 396 | 392 | 1.01× |
| 128×128, busy | 626 | 513 | 1.22× |
| 256×256, busy | 673 | 512 | 1.31× |

Undoing Paeth rows four at a time along a diagonal took that filter from 4.5
to 1.85 ns a pixel.

Sixel was the slowest workload at about 80 MB/s: each row was its own
`Vec`, resized on every paint, then copied into a bitmap with a second pass
to add alpha. Decoding into one flat buffer of final pixels doubled it
(#56).

## Where the time goes now

During a flood the parser thread is the bottleneck: it is ~100% busy and the
queue stays near full. Headless profiles at 26.10.42 (`perf record -e
cycles:u`, 16 MiB, shares of the whole run, which includes generating the
corpus) of the workloads still furthest below 200 MB/s:

| Workload | Largest costs |
|----------|---------------|
| emoji | `print_text` 30%, line feeds (`scroll_region_up`) 18%, `memmove` 11%, `join_marks` 10%, UTF-8 validation 5% |
| unicode | `print_text` 37%, line feeds 15%, `memmove` 11%, fills 6%, UTF-8 validation 4% |
| cursor | `Parser::advance` 25%, fills 11%, CSI final bytes 10%, `clear_range` 7%, CSI dispatch 7% |
| shell | `Parser::advance` 30%, line feeds 14%, `memmove` 9%, OSC dispatch 5%, `from_utf8` on OSC strings 5% |
| source | `Parser::advance` 36%, `memmove` 12%, SGR 12%, line feeds 10% |

Text workloads now spend most of their time writing cells and scrolling
(the `memmove` is mostly rows copied into history); escape-sequence
workloads spend it in `Parser::advance`, the per-sequence path that the
compatibility work of 26.10.23–26.10.27 made slower (see the regression
in [`TODO.md`](../TODO.md)). The plan toward 200 MB/s on every payload is
there too.

## Whole-cell ASCII stores (Apple M4)

The ASCII path assigned `Cell` fields separately, while the Unicode path
already built whole vector words. The ASCII writer now uses that same cell
representation, replacing only the character lane with a byte-derived scalar.
A safe wrapper checks equal lengths before the mutable word conversion;
layout, bounds, style and failure-path tests accompany the change.

On Apple M4, native release, identical saved Ghostty-generated ASCII,
120×80, four alternating processes per build, the isolated change measured
528→695 MB/s with 5000 history lines and 663→934 with history disabled.
After rebasing onto the SIMD UTF-8 fix, the same comparison measured
510→659 and 663→913 respectively. File loading, terminal creation and
teardown are included; generation is excluded. These are headless gains.

Six real software windows at 100×30, 5000 history lines and five passes per
file measured overlapping ASCII window medians: 246–253 before, 245–248
after. No windowed ASCII gain is established; the live output path remains
a separate bottleneck. Text and hyperlink snapshots matched on the saved
ASCII, raw/common-width UTF-8, styled, grapheme and numbered-history fixtures.

## Aarch64 UTF-8 validation (Apple M4)

A sample of Ghostty-generated UTF-8 with matching positive character widths
spent about a third of CPU samples in `str::from_utf8`: only x86 had a SIMD
validator. The aarch64 path now uses the existing lookup tables in safe
16-byte portable SIMD, lowering to NEON table lookups. Strings below eight
bytes keep the scalar path; a crossover microbenchmark found its setup
cheaper there. No parser, width, history, hyperlink or grapheme semantics change.

On an Apple M4, release with `-C target-cpu=native`, saved Ghostty-generated
files, 120×80, four alternating process measurements per build, fresh terminals
with 5000 history lines: common-width UTF-8 144→199 MB/s and mixed graphemes
164→239 MB/s. ASCII remained about 523→524 MB/s. The process timer includes
file loading, setup and teardown; both builds read identical files in 64 KiB
parser calls. The unfiltered random UTF-8 file has different display widths
between engines, so it is not used for an equal-state engine comparison.

In six alternating software-rendered windows at 100×30, 5000 history lines,
five timed passes per file per window, the medians of the three window
medians were 145→201 MB/s for common-width UTF-8 and 163→225 for graphemes.
Window noise was substantial: UTF-8 window medians ranged 115–145 before and
132–201 after. ASCII's ranges overlapped, so no windowed ASCII gain is claimed.
The timer waits for a DA1 reply after every payload.

The broader built-in corpus at 120×80, 16 MiB, no rendering, three alternating
runs per build improved from 387 to 416 MB/s overall. A separate 64 MiB check
of ASCII, truecolor and shell found truecolor within 1% and no repeatable
shell slowdown. These are host-specific observations, not a fastest-terminal
claim. Text and hyperlink snapshots matched before and after on the saved
ASCII, raw UTF-8, common-width UTF-8, styled, grapheme and retention fixtures.

## The x86-64 baseline: x86-64-v2 (26.11)

x86-64 builds target x86-64-v2 (SSE3, SSSE3, SSE4.1, SSE4.2, POPCNT,
CMPXCHG16B) instead of the original SSE2-only x86-64: `.cargo/config.toml`
enables those features, and `scripts/build.sh` adds them whenever
`RUSTFLAGS` is set, since that variable replaces the config (makepkg);
`pgo.py` adds them to its own. They are enabled one by one, not with
`-Ctarget-cpu=x86-64-v2`: LLVM's x86-64-v2 model also brings Sandy Bridge
tuning, which turns rotates into `shld`. On this Alder Lake-N that made
SipHash (the hyperlink table) take about 10% of the shell workload, and
cost shell and compiler 8% more cycles for the same instructions. The
five hot paths keep their x86-64-v3 copy, chosen at run time.
`src/cpu_baseline.rs` reads CPUID before anything else runs and refuses an
older CPU by name; `is_x86_feature_detected!` cannot, because it answers
`true` for every feature the build enables.

A v2 build was chosen over a runtime v2 copy because v2 speed cannot be
measured honestly on a v3 machine, while raising the floor costs nothing on
any CPU from about 2009 on. Proof that it runs where it should: CI runs the
binary on Alpine under `qemu-x86_64 -cpu Nehalem` (it starts) and
`-cpu Penryn` (it refuses, exit 1). Locally, a static build passed the
whole test suite on an emulated Nehalem, apart from the tests that load
shared libraries, which a static binary cannot. Hosts whose own libraries
are built for v3 (CachyOS) cannot run anything under an older emulated CPU,
so try it with a static binary there.

## Local macOS CPU builds (26.10.132)

`make`, `make install` and local PGO builds use `-Ctarget-cpu=native` on
macOS. Rustc detects the processor and tunes dependencies as well as the
terminal. CI, cross compilation, staged packages and `pgo.py dist` default
to portable architecture builds; `POOPTERM_PORTABLE=1` opts out locally.
Explicit `target-cpu` flags take precedence. This is a source-build policy,
not compilation at app startup.

Apple M4 (`rustc --print target-cpus` identifies the host as `apple-m4`),
plain release versus native release, `--benchmark --mib 32`, 120×40. Three
runs each, ordered A B B A A B, parser MB/s median (min–max):

| Workload | Portable release | Native release | Change |
|---|---:|---:|---:|
| log | 518.5 (518.4–523.1) | 524.9 (518.6–531.4) | +1.2% |
| compiler | 403.1 (340.6–419.4) | 407.4 (395.7–410.3) | +1.1% |
| ls | 451.6 (451.1–460.3) | 448.5 (447.9–459.5) | -0.7% |
| source | 396.4 (394.9–408.7) | 390.7 (388.3–393.7) | -1.4% |
| unicode | 231.8 (230.9–236.2) | 229.4 (229.3–232.4) | -1.0% |
| cjk | 305.7 (304.6–313.8) | 303.7 (300.5–308.9) | -0.7% |
| emoji | 223.2 (222.9–228.6) | 227.7 (222.3–228.3) | +2.0% |
| tui | 492.8 (488.3–523.2) | 496.9 (486.9–505.6) | +0.8% |
| editor | 511.7 (507.3–527.3) | 519.2 (503.4–519.5) | +1.5% |
| progress | 682.6 (679.2–685.4) | 693.0 (677.9–696.9) | +1.5% |
| truecolor | 747.9 (744.8–752.2) | 747.2 (746.0–758.8) | -0.1% |
| cursor | 463.7 (462.4–472.6) | 460.7 (446.3–460.9) | -0.6% |
| shell | 356.0 (351.3–368.3) | 357.4 (346.4–358.0) | +0.4% |
| sixel | 374.9 (373.2–383.0) | 373.7 (361.5–374.4) | -0.3% |
| kitty-rgba | 3884.8 (3825.6–3952.8) | 3948.0 (3822.9–3980.2) | +1.6% |
| kitty-png | 190.5 (190.2–193.7) | 194.7 (188.5–195.2) | +2.2% |
| kitty-zlib | 484.2 (483.7–491.8) | 496.0 (485.9–498.5) | +2.4% |
| overall | 392.9 (388.9–402.8) | 395.5 (390.1–397.1) | +0.7% |

Overall +0.7% is inside the run-to-run spread; this does not establish a
repeatable throughput improvement or a ranking against another terminal.
The native build option is provided for host-specific builds, not as a
measured performance claim.

## Bounded macOS PTY batching experiment (2026-10-28)

A diagnostic 2 GiB ASCII stream delivered 2,147,483,840 bytes to both the
reader and parser. macOS returned 2,097,152 individual 1 KiB reads despite
64 KiB read buffers; the parser consumed about 1.53 million batches.
The issue is handoff overhead, rather than missing input.

The candidate detects at least 64 KiB in a 2 ms window. During the resulting
2 ms lease, a partial queue batch waits for 4 KiB or a requested 50 μs
condition-variable timeout, whichever comes first. Closing flushes immediately;
sparse output bypasses the timeout. No terminal lock is held while waiting.
The timeout is a scheduling request, not a hard wall-clock latency guarantee.
Other production platforms retain their original queue policy.

Apple M4, native release 26.10.135, software presentation, 100×30 verified grid,
normal PTY output processing and 5000 scrollback lines. Identical saved official
Ghostty-generated ASCII, shared-positive-width Unicode and grapheme inputs;
our DA1 completion timer. Five timed passes after warmup per input per window;
three windows per build, A B B A A B, no concurrent builds or benchmarks.
Values below are medians of window medians, decimal MB/s.

| Input | Baseline | 4 KiB / 50 μs candidate |
|---|---:|---:|
| ASCII | 243.8 | 260.3 |
| Common-width Unicode | 201.3 | 201.8 |
| Graphemes | 224.8 | 225.1 |

ASCII improved 6.8%; other inputs were essentially unchanged in these runs.
Idle DA1 round-trip medians were about 78 versus 79 μs. Immediately after
writing a 1 MiB flood, reply medians were about 63 versus 98 μs. These include
Python/termios/PTY overhead and any residual parsing after the writes, rather
than measuring keyboard-to-pixel latency.

Rejected tuning: a 16 KiB / 50 μs target improved default-settings ASCII
241→270 MB/s but reduced grapheme throughput 225→199 MB/s. The 100 μs variant
also added more post-flood reply delay. Those larger targets are not retained.
This experiment compares Poopterm against itself; it does not establish a win
over Ghostty. Ghostty still led the separately measured matching-history ASCII
and common-width Unicode tests.

With raw output and history disabled, the 4 KiB candidate measured ASCII
257.0→263.0 MB/s, common-width Unicode 207.0→201.8, and graphemes 235.6→235.5.
An additional Unicode-only A B B A A B repeat measured 208.7→206.4 MB/s
(-1.1%); individual candidate windows ranged 197.0–207.5 MB/s versus baseline
207.3–208.8. This remaining variation/cost is a limitation, not a Unicode
speedup claim. Suppressing queue notifications alone did not reproduce the
ASCII gain (242.6→243.8 MB/s in the separate default-settings series).

## Eager mimalloc purging (2026-10-31)

mimalloc kept freed pages committed for a second and purged them only on a
later allocation, so an idle terminal never gave back what a flood or a
cleared scrollback had used. `allocator.rs` sets the purge delay to 0 at
startup.

Linux, Intel N-series (ADL-N), sway, 100×30, `scripts/bench-throughput.py`
at 16 MiB × 3, `--settle 2`. Runs alternated, three per variant: the
default, then `MIMALLOC_PURGE_DELAY=0` on the same binary. Medians across
runs, with min–max, MB/s:

| Workload | Default | Purge at once |
|---|---:|---:|
| log | 118.3 (115.1–120.4) | 119.3 (114.7–120.6) |
| compiler | 116.0 (112.3–116.2) | 116.5 (115.8–116.6) |
| ls | 112.4 (111.4–112.5) | 114.4 (114.3–116.7) |
| source | 129.2 (127.7–131.8) | 127.9 (127.4–129.0) |
| unicode | 80.5 (79.7–81.3) | 81.8 (81.1–82.6) |
| cjk | 83.7 (82.3–84.9) | 85.3 (84.3–86.0) |
| emoji | 74.9 (72.7–76.0) | 75.0 (73.5–75.1) |
| tui | 218.7 (147.5–224.3) | 219.9 (216.8–224.5) |
| editor | 236.8 (232.7–240.1) | 237.6 (232.3–238.5) |
| progress | 314.3 (306.5–314.3) | 309.3 (306.7–310.2) |
| truecolor | 245.9 (245.5–252.5) | 250.1 (248.3–252.9) |
| cursor | 179.0 (177.9–180.1) | 176.5 (171.2–179.8) |
| shell | 123.3 (120.6–123.6) | 119.7 (116.4–124.7) |
| sixel | 150.2 (149.6–151.6) | 144.3 (143.6–145.7) |
| kitty-rgba | 374.8 (368.4–381.1) | 366.1 (365.4–374.3) |
| kitty-png | 111.0 (111.0–111.0) | 110.7 (110.6–111.1) |
| kitty-zlib | 238.3 (237.7–239.6) | 238.6 (234.8–239.0) |
| overall | 136.6 (134.9–137.8) | 137.3 (136.6–138.1) |

Throughput holds overall. Sixel is about 4% lower, outside the default's
range; the other workloads overlap. Peak RSS barely moves (170 → 168 MiB),
and RSS after each workload is mostly live data (history, images).

The gain is memory given back afterwards. A 64 MiB `log` flood followed by
`ESC [2J ESC [3J`, RSS in MiB, five alternated runs each:

| | Default | Purge at once |
|---|---:|---:|
| Start | 84 (84–86) | 77 (76–79) |
| After the flood | 138 (136–140) | 117 (113–125) |
| 3 s after the clear | 138 (136–140) | 106 (102–114) |

With the default, clearing history (which frees the ring since #192) gave
nothing back at all.

## Mapped font files (2026-11-01)

Font files were read whole onto the heap with `fs::read`: the main font, the
configured fallbacks and every installed fallback a character pulled in.
They are now mapped read-only (`mapped.rs`, `fonts::data`), so they cost
shared, evictable page cache, and only the pages in use are resident.

Linux, Intel N-series (ADL-N), sway, `JetBrainsMono Nerd Font Mono` 18 pt.
Memory of one window whose shell printed CJK, Hangul, math, braille and
emoji (so their fallback fonts load), from `/proc/PID/smaps_rollup`, five
alternating runs, medians with min–max, MiB:

| | Before | Mapped |
|---|---:|---:|
| Private | 66.5 (66.1–68.9) | 30.8 (30.2–31.2) |
| Anonymous | 61.0 (60.6–63.3) | 23.8 (23.2–24.2) |
| PSS | 72.8 (72.4–75.2) | 37.4 (36.8–37.8) |
| RSS | 104.8 (104.4–107.2) | 70.1 (69.5–70.4) |
| Shared clean | 38.2 (38.2–38.3) | 39.3 (39.1–39.3) |

`scripts/bench-throughput.py` at 16 MiB × 3, `--settle 1`, 90×26, three
alternating runs per binary: overall throughput 139.9 (138.7–140.3) before
and 140.3 (138.1–140.8) MB/s after, every workload within a few percent
either way; resident memory at the start 86.9 → 63.6 MiB and at the peak
152.7 → 121.0 MiB. Glyphs are cached once drawn, so floods do not read
font bytes and the page faults of a first use do not show.

## GPU baseline (2026-11-01)

Before the chrome moves to the GPU (#29): the main window draws its grid
with Vulkan over a backdrop software paints, copied and uploaded whole each
frame. Linux, Intel N-series (ADL-N) with its integrated GPU, sway,
`JetBrainsMono Nerd Font Mono` 18 pt, release build. Five alternating runs
per renderer, each a window floated and sized with `swaymsg`, whose shell
paints 300 different full screens about 30 times a second, then echoes 40
keys typed with `wtype` 120 ms apart; `POOPTERM_FRAME_STATS` samples, medians
of the run medians with min–max, ms. Paint is software drawing, show is the
GPU's recording, upload, submission and presentation (or the software
presenter), frame is all of `draw`; latency runs from the key event to the
end of the first frame after its echo.

| Window | Renderer | Frame | Paint | Show | Latency | Latency p95 |
|---|---|---:|---:|---:|---:|---:|
| 1000×600, scale 1 | software | 0.98 (0.95–0.99) | 0.72 (0.71–0.73) | 0.26 (0.24–0.27) | 0.37 (0.31–0.38) | 0.76 (0.42–0.92) |
| 1000×600, scale 1 | gpu | 1.20 (1.19–1.22) | 0.20 (0.20–0.21) | 0.99 (0.98–1.00) | 1.32 (1.30–1.32) | 1.92 (1.79–2.65) |
| 1920×1080, scale 2 | software | 2.00 (2.00–2.05) | 1.30 (1.28–1.34) | 0.70 (0.69–0.71) | 0.42 (0.42–0.45) | 0.57 (0.51–0.96) |
| 1920×1080, scale 2 | gpu | 3.32 (3.30–3.36) | 0.85 (0.83–0.89) | 2.48 (2.45–2.54) | 3.68 (3.60–3.73) | 4.85 (4.75–5.67) |

(Scale 2 is `swaymsg output eDP-1 scale 2`; sway clamps the 1000×600
request to the 960×540 logical output.) The GPU path is slower than
software today: showing a frame is dominated by copying and uploading the
whole backdrop, and typing pays it on every key, where software redraws
only the damaged rows. Moving the chrome to the GPU removes the backdrop.

### Chrome as quads

With the chrome drawn as quads, a window without a wallpaper sends no
backdrop: the whole frame is quads. Same machine, method and configuration,
`main` before the change and the branch after, alternated:

| Window | Build | Renderer | Frame | Paint | Show | Latency | Latency p95 |
|---|---|---|---:|---:|---:|---:|---:|
| 1000×600, scale 1 | before | software | 0.95 (0.94–1.06) | 0.71 (0.70–0.76) | 0.24 (0.23–0.28) | 0.36 (0.30–0.37) | 0.71 (0.44–0.99) |
| 1000×600, scale 1 | before | gpu | 1.19 (1.17–1.26) | 0.20 (0.19–0.23) | 0.97 (0.96–1.02) | 1.34 (1.30–2.33) | 1.71 (1.58–4.03) |
| 1000×600, scale 1 | after | software | 0.97 (0.96–1.26) | 0.70 (0.70–0.84) | 0.25 (0.24–0.39) | 0.35 (0.31–0.36) | 0.44 (0.44–0.83) |
| 1000×600, scale 1 | after | gpu | 0.38 (0.37–0.40) | 0.12 (0.11–0.12) | 0.25 (0.24–0.27) | 0.54 (0.54–0.59) | 0.82 (0.76–1.01) |
| 1920×1080, scale 2 | before | software | 2.03 (2.01–2.04) | 1.32 (1.29–1.33) | 0.70 (0.69–0.70) | 0.43 (0.38–0.44) | 0.56 (0.55–0.56) |
| 1920×1080, scale 2 | before | gpu | 3.27 (3.25–3.34) | 0.85 (0.84–0.87) | 2.45 (2.41–2.52) | 3.74 (3.73–3.83) | 4.84 (4.66–5.14) |
| 1920×1080, scale 2 | after | software | 2.01 (1.98–2.05) | 1.30 (1.29–1.32) | 0.70 (0.69–0.71) | 0.43 (0.40–0.45) | 0.51 (0.49–0.90) |
| 1920×1080, scale 2 | after | gpu | 0.27 (0.26–0.27) | 0.06 (0.05–0.06) | 0.20 (0.19–0.21) | 0.68 (0.65–0.70) | 0.81 (0.79–1.24) |

The GPU now draws a full frame 2.5× (scale 1) to 7× (scale 2) faster than
software, whose cost grows with the pixels it paints. Typing latency is
still higher than software's, which redraws only the damaged rows: the GPU
redraws every quad and waits on presentation. Images are now drawn on the
GPU (#27).

### Wallpaper as a texture

With the wallpaper drawn as one texture, uploaded once, a window with a
wallpaper sends no backdrop either. `scripts/bench-frames.py` at 1000×600,
wallpaper at 60%, three alternating runs, `main` before and the branch
after, milliseconds:

| Build | Renderer | Frame | Paint | Show | Latency | Latency p95 |
|---|---|---:|---:|---:|---:|---:|
| before | software | 1.13 (1.10–1.14) | 0.83 (0.81–0.85) | 0.27 (0.26–0.27) | 0.54 (0.53–0.56) | 1.08 (1.04–1.16) |
| before | gpu | 1.59 (1.54–1.64) | 0.52 (0.49–0.53) | 1.02 (1.02–1.05) | 1.74 (1.69–1.79) | 2.57 (2.09–2.73) |
| after | software | 1.16 (1.13–1.18) | 0.85 (0.83–0.89) | 0.26 (0.25–0.26) | 0.54 (0.52–0.54) | 0.89 (0.69–1.08) |
| after | gpu | 0.37 (0.37–0.37) | 0.17 (0.17–0.17) | 0.18 (0.18–0.18) | 0.59 (0.58–0.60) | 0.86 (0.83–0.89) |

A GPU frame with a wallpaper now costs what one without does (0.37 ms, 4.3×
faster than before), and typing latency drops from 1.74 to 0.59 ms.

Flood throughput does not depend on the renderer: the parser bounds it and
frames are capped at 30 fps. `scripts/bench-throughput.py` (16 MiB × 3) as
the shell of a window opened at 86×42, three alternating runs per
renderer, MB/s, and resident memory at the end of each workload, MiB:

| Workload | Software | GPU | RSS software / GPU |
|---|---:|---:|---:|
| log | 121 (120–122) | 124 (123–125) | 58 / 100 |
| compiler | 117 (114–118) | 117 (115–118) | 54 / 98 |
| ls | 115 (112–117) | 115 (108–117) | 54 / 98 |
| source | 130 (126–133) | 130 (128–133) | 54 / 98 |
| unicode | 80 (80–82) | 81 (80–82) | 54 / 98 |
| cjk | 86 (84–86) | 84 (81–84) | 63 / 104 |
| emoji | 74 (73–75) | 74 (74–75) | 62 / 102 |
| tui | 331 (328–333) | 331 (320–341) | 68 / 103 |
| editor | 242 (237–245) | 243 (243–243) | 68 / 103 |
| progress | 319 (304–320) | 317 (313–320) | 69 / 105 |
| truecolor | 259 (245–260) | 254 (249–260) | 69 / 107 |
| cursor | 193 (192–194) | 195 (189–195) | 69 / 107 |
| shell | 124 (124–125) | 125 (125–129) | 71 / 107 |
| sixel | 149 (148–151) | 148 (139–148) | 78 / 107 |
| kitty-rgba | 387 (363–395) | 391 (390–394) | 81 / 111 |
| kitty-png | 116 (115–118) | 118 (118–118) | 83 / 113 |
| kitty-zlib | 248 (246–249) | 245 (243–250) | 82 / 113 |

The GPU path holds about 40 MiB more, mostly the Vulkan driver's.

### GPU finished (26.11.16)

With everything drawn on the GPU (text, chrome, images, wallpaper and the
Settings window; software only as the fallback and opt-in), the same
measurements on `main` (`3224472`, released as 26.11.16). Frames:
`scripts/bench-frames.py --runs 5`, alternating, milliseconds:

| Window | Renderer | Frame | Paint | Show | Latency | Latency p95 |
|---|---|---:|---:|---:|---:|---:|
| 1000×600, scale 1 | software | 1.00 (0.98–1.02) | 0.71 (0.70–0.73) | 0.28 (0.27–0.28) | 0.44 (0.43–0.45) | 0.54 (0.50–1.05) |
| 1000×600, scale 1 | gpu | 0.38 (0.35–0.39) | 0.17 (0.15–0.18) | 0.19 (0.19–0.20) | 0.55 (0.53–0.60) | 1.00 (0.78–1.22) |
| 1920×1080, scale 2 | software | 1.91 (1.90–1.95) | 1.14 (1.13–1.16) | 0.76 (0.75–0.76) | 0.55 (0.51–0.56) | 0.66 (0.65–1.02) |
| 1920×1080, scale 2 | gpu | 0.31 (0.31–0.32) | 0.13 (0.13–0.13) | 0.17 (0.17–0.17) | 0.56 (0.55–0.58) | 0.68 (0.64–0.84) |

A full GPU frame is 2.6× (scale 1) to 6.2× (scale 2) faster than software,
and its cost no longer grows with the pixels. Typing latency matches
software at scale 2 and stays about 0.1 ms above it at scale 1, where
software redraws only the damaged rows and the GPU waits on submission.

Flood throughput in a window (`scripts/bench-throughput.py --mib 16
--repeat 3` as the shell, 86×45, three alternating runs per renderer), MB/s,
and resident memory at the end of each workload, MiB:

| Workload | Software | GPU | RSS software / GPU |
|---|---:|---:|---:|
| log | 120 (118–120) | 121 (118–123) | 44 / 90 |
| compiler | 114 (111–114) | 115 (113–118) | 45 / 90 |
| ls | 110 (110–114) | 113 (112–116) | 45 / 96 |
| source | 128 (124–131) | 133 (133–135) | 47 / 96 |
| unicode | 82 (80–82) | 82 (81–84) | 52 / 96 |
| cjk | 84 (81–85) | 83 (82–86) | 56 / 97 |
| emoji | 73 (72–75) | 73 (71–75) | 54 / 100 |
| tui | 277 (273–280) | 281 (280–288) | 61 / 102 |
| editor | 230 (230–231) | 248 (235–248) | 61 / 102 |
| progress | 312 (309–313) | 318 (316–322) | 63 / 110 |
| truecolor | 255 (241–256) | 258 (251–259) | 63 / 114 |
| cursor | 184 (184–184) | 184 (183–185) | 63 / 114 |
| shell | 123 (120–126) | 128 (122–129) | 69 / 114 |
| sixel | 146 (145–147) | 148 (147–149) | 75 / 115 |
| kitty-rgba | 383 (368–388) | 390 (389–395) | 77 / 120 |
| kitty-png | 116 (114–116) | 119 (118–120) | 78 / 118 |
| kitty-zlib | 237 (237–242) | 242 (241–246) | 76 / 117 |
| **overall** | 138 | 141 | |

The parser still bounds floods, so both renderers stay within a few
percent; the GPU path holds 40–50 MiB more, mostly the Vulkan driver's.
Headless (`poopterm --benchmark`, 120×40, five runs) is unchanged by the
renderer: 253 (251–254) MB/s overall.

## Transparent huge pages off (2026-11-10)

mimalloc 3 asks for transparent huge pages on its arenas (`allow_thp`,
on by default: `madvise(MADV_HUGEPAGE)`), and where the system's mode is
`always` the kernel gives them anyway. A terminal touches little of each
2 MiB page, and purging cannot give back a page still partly in use, so
huge pages kept 15–30 MiB more resident and made memory creep up after
each clear. `allocator.rs` turns them off with `PR_SET_THP_DISABLE` and
mimalloc's option, from a constructor that runs before the Rust runtime
allocates; the shell's child clears the flag again, so programs run in
the terminal keep the system's choice.

Linux, Intel N-series (ADL-N), sway, THP `[always]`, release builds of
`main` (26.11.72) and the change, alternated. Window at 900×600 with
`scrollback_lines = 20000`, flooded with `seq` (400 000 lines), then
`ESC [3J`, twice; `/proc/<pid>/smaps_rollup`, two runs each, MiB:

| | main, software | change, software | main, GPU | change, GPU |
|---|--:|--:|--:|--:|
| idle RSS | 31.5–32.6 | 20.7 | 68.9–73.7 | 60.9 |
| after a flood | 59.1–63.2 | 42.5–43.1 | 102.1–104.8 | 82.8–83.8 |
| after `ESC [3J` | 40.1–43.2 | 22.5–23.1 | 82.1–84.8 | 62.8–63.8 |
| private after `ESC [3J` | 34.1–37.3 | 16.7–17.2 | 42.7–45.5 | 23.5–24.5 |
| anonymous huge pages | 12–44 | 0 | 12–44 | 0 |

Headless, `poopterm --benchmark --repeat 5` (120×40, 16 MiB a workload),
three runs each alternated, medians across runs with min–max, MB/s. Peak
RSS 56 MiB on `main`, 45 MiB with the change, in every run:

| Workload | main, parse | change, parse | main, +render | change, +render |
|---|--:|--:|--:|--:|
| log | 426.7 (390.2–429.1) | 425.4 (414.6–428.1) | 324.6 (323.8–328.0) | 316.2 (313.5–322.9) |
| compiler | 258.5 (256.5–259.3) | 257.8 (250.5–258.7) | 232.0 (231.2–235.6) | 229.9 (224.7–230.3) |
| ls | 314.1 (314.0–318.3) | 317.0 (307.4–318.1) | 269.6 (264.8–273.6) | 271.6 (262.9–271.6) |
| source | 218.0 (217.5–222.6) | 218.6 (214.3–220.7) | 198.4 (195.2–200.8) | 198.3 (195.3–202.9) |
| unicode | 194.9 (194.1–195.8) | 194.0 (191.1–195.3) | 172.5 (171.6–176.0) | 171.5 (169.8–172.2) |
| cjk | 228.0 (224.8–228.3) | 226.6 (224.6–228.0) | 207.1 (203.0–210.7) | 206.1 (202.1–207.9) |
| emoji | 177.2 (175.9–178.1) | 176.6 (175.6–177.7) | 166.8 (166.1–167.4) | 164.1 (163.3–165.2) |
| tui | 335.5 (330.8–336.6) | 329.2 (328.8–329.6) | 280.0 (276.8–281.0) | 277.9 (269.6–280.6) |
| editor | 345.7 (345.6–351.4) | 347.0 (342.9–350.3) | 296.4 (295.8–296.8) | 294.1 (291.7–298.6) |
| progress | 454.8 (449.8–457.2) | 457.4 (440.9–458.5) | 367.1 (367.1–376.3) | 372.9 (365.6–373.4) |
| truecolor | 309.9 (299.6–311.3) | 293.6 (289.3–295.8) | 246.7 (236.3–249.1) | 238.9 (238.7–242.1) |
| cursor | 232.5 (231.1–234.2) | 231.9 (229.3–233.5) | 215.3 (213.6–218.4) | 215.6 (212.1–217.1) |
| shell | 206.9 (206.6–207.6) | 206.1 (204.5–208.0) | 189.8 (189.3–190.0) | 187.9 (185.1–188.3) |
| sixel | 182.3 (181.6–182.5) | 183.5 (181.6–183.6) | 143.9 (142.5–144.7) | 144.6 (143.1–145.3) |
| kitty-rgba | 1192.8 (1191.2–1197.8) | 1175.3 (1164.0–1185.5) | 582.2 (575.6–584.4) | 590.4 (584.4–596.2) |
| kitty-png | 138.8 (138.8–140.4) | 139.7 (139.5–139.9) | 121.3 (121.2–122.2) | 122.4 (121.9–122.5) |
| kitty-zlib | 296.5 (296.3–298.2) | 301.2 (296.2–302.6) | 234.3 (234.1–235.1) | 236.4 (235.3–236.8) |
| overall | 256.0 (253.6–257.0) | 255.4 (252.2–255.6) | 219.6 (218.1–219.9) | 218.3 (215.9–219.7) |

The cost is about 1% overall and 3–5% on truecolor, whose full-width
colour rows touch the most memory: `perf stat` on truecolor and editor
(five runs each) shows instructions unchanged, dTLB load misses 15.8k →
32.4k, store misses 69.6k → 210.6k and cycles up 1.0%. Huge pages through
`madvise` alone (the Debian, Ubuntu and Fedora default) and mimalloc's
large OS pages measured the same as `always`: no gain to keep them for.
