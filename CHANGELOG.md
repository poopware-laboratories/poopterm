# Changelog

## 26.12.5 "Frosty Firefly" — 2026-12-24

### Added

- Select OpenType features from config (#495) (fonts).
- Preview fonts and select their features (#496) (settings).
- Choose the regular weight from real cuts (#497) (fonts).

### Fixed

- Redraw every letter when the font changes (#502) (gpu).
- Show the font preview (#503) (settings).
- Keep ligatures steady wherever they stand (#504) (render).
- Open the release as a window and start in the profile (#500) (windows).
- Ignore leftover processes when naming what runs in a tab (#506) (windows).

### Performance

- Train pgo in a real window and match its profile (#499) (release).

### Maintenance

- Ship pgo and bolt binaries from one staged pipeline (#498) (release).
- Attach a portable windows build and winget manifests (#501) (release).

## 26.12.4 "Frosty Firefly" — 2026-12-24

### Security

- Harden the Windows port (#494).

### Added

- Interpolate color glyphs when growing (#491) (fonts).
- Shape glyph runs per cell (#493) (render).
- Run poopterm on windows (#492) (windows).

## 26.12.3 "Frosty Firefly" — 2026-12-23

### Added

- Complete xterm and kitty protocols through 2026 (#464) (vt).
- Write the dec host-writable status line (#467) (parser).
- Load dec soft character sets (#468) (parser).
- Answer xterm's remaining reports and aliases (#469) (parser).
- Hide the pointer while typing and let shift select (#470) (input).
- Add extended reverse wraparound and report fixed modes (#471) (parser).
- Follow the portal's button layout changes (#476) (decorations).
- Show X11 windows through our own presenter (#478) (present).
- Remember the foreground job's directory and name (#480) (pty).
- Create shells in their tab's cgroup with clone3 (#477) (cgroup).
- Say when Vulkan draws on a CPU device (#482) (ui).
- Show paused output from packet mode (#481) (pty).
- List shells and cgroups on the diagnostics page (#484) (ui).
- List fonts on the diagnostics page (#485) (ui).
- Draw bold text with real or synthetic bold (#489) (render).
- Add contrast to small text edges (#490) (render).

### Fixed

- Center stepper values between their buttons (#487) (settings).
- Rasterize synthetic italics from their outlines (#486) (render).

### Maintenance

- Read the whole echo before comparing it (#460) (pty).
- Time out the test step so a hang keeps its log (#465) (macos).
- Describe what unsupported sequences really do (#466) (protocols).
- Describe poopterm as an opinionated xterm (#472).
- Update the lockfile (#474) (deps).
- Fuzz every parser of untrusted input (#475) (fuzz).
- Check text files out with LF on every platform (#463) (repo).
- Make Apple checks advisory for merges (#488).

## 26.12.2 "Frosty Firefly" — 2026-12-15

### Added

- Keep the kitty keyboard flags on a stack for each screen (#419) (parser).
- Encode keys with every kitty keyboard flag (#421) (input).
- Answer DECRQCRA rectangle checksums when screen_checksums allows (#423) (parser).
- Wrap before a tab after a full line with xterm's more(1) fix (#425) (parser).
- Make DECSCL's conformance levels leave out later features (#426) (parser).
- Claim DEC technical characters in primary device attributes (#428) (parser).
- Report the pointer through the DEC locator (#429) (input).
- Ship an arm64 Debian package with every release (#453) (release).
- Use macOS shortcuts and paste dropped files as full paths (#448) (input).
- Ship a 32-bit ARM Debian package with every release (#454) (release).
- Add a minimal desktop style and leave bevel to the config (#449) (ui).
- Load the nushell hook automatically (#458) (shell).

### Fixed

- Follow the crate version in the secondary DA reply test (#420) (test).
- Give every stand-in shell a directory of its own (#422) (test).
- Keep the screen_checksums setting through a full reset (#427) (parser).
- Stop aborting when the last tab's shell exits (#430) (app).
- Keep the release scripts' scratch files out of fixed /tmp paths (#435) (release).
- Present whole images after a frame that was not shown (#444) (gpu).
- Let go of the selection when its screen is replaced (#445) (ui).
- Count a terminal that got ready and exited between two looks (#450) (bench).
- Respect the desktop when the button layout portal is unavailable (#447) (ui).
- Erase whole UTF-8 characters on FreeBSD too (#451) (pty).
- Find fonts in the directories fontconfig names (#457) (fonts).

### Performance

- Decode two literals per table lookup (#446) (inflate).
- Decode PNGs with our own decoder (#369) (graphics).

### Maintenance

- Bump anthropics/claude-code-action from 1.0.287 to 1.0.291 in the actions group (#424) (deps).
- Build the iOS app in a job of its own (#431).
- Pin every action to a commit and lint the workflows (#432).
- Shellcheck the repository's shell scripts (#433).
- Lint the Python scripts with ruff (#434).
- Run the Python suite in parallel processes (#436).
- Move to nightly-2026-12-09 (#443) (toolchain).
- Download the pinned tools into the job's own temporary directory (#438).
- Update shellcheck to 0.12.0 and the Vulkan SDK to 1.4.363.1 (#439).
- Run every Python step on Python 3.15 (#440).
- Wait for the WINCH trap to return before the next resize (#452) (pty).
- Add a flake that builds the pgo and bolt package (#456) (nix).

## 26.12.1 "Frosty Firefly" — 2026-12-07

### Added

- Spare ISO guarded areas in ED, EL and ECH (SPA, EPA) (#394) (parser).
- Touch UI for phones running mobile Linux (#392) (app).
- Add seventeen community themes (#390) (theme).
- Reflow lines when the window's width changes (#395) (term).
- Put the tab bar on one center line (#398) (ui).
- Fill, erase and copy rectangles (DECFRA, DECERA, DECSERA, DECCRA) (#399) (parser).
- Change and reverse attributes in rectangles (DECCARA, DECRARA) (#400) (parser).
- Report the rendition a rectangle shares (XTREPORTSGR) (#401) (parser).
- Designate g2 and g3 with locking and single shifts (#404) (parser).
- Draw concealed text hidden instead of baking it into its colors (#403) (render).
- Show national replacement sets while DECNRCM is set (#406) (parser).
- Accept the CIE color specifications of XParseColor (#407) (parser).
- Blink the cursor when programs ask for it (#409) (render).
- Send 8-bit controls in replies after S8C1T or DECSCL (#412) (parser).
- Add VT52 mode (#413) (parser).
- Apply DECCOLM's screen effects behind mode 40 (#411) (parser).
- Keep double-size line attributes and their half-width rows (#414) (parser).
- Send VT52 key escapes in VT52 mode (#415) (input).
- Draw double-size lines double (#416) (render).

### Fixed

- Center chrome text on its letters, not its line box (#397) (render).
- Run DECCARA streams through whole rows in origin mode (#402) (parser).
- Give each screen its own saved cursor and 47, 1047 and 1049 their own rules (#405) (parser).
- Report the DECSACE value that was set (#410) (parser).
- Select the cells drawn on double-size lines (#418) (ui).

### Maintenance

- Update the lockfile to the latest compatible versions (#393) (deps).
- Keep the shell until its resize report is read (#387) (pty).
- Plan discord rich presence through the local ipc socket (#389) (rpc).
- Attach an unsigned ios app to every release (#388) (release).
- Add the Dracula and Gruvbox license notices (#391) (theme).
- Share one macos runner per run, cache rust builds and pin the nightly (#396).
- Run with the DEC margin options (#408) (esctest).
- Close the xterm list (#417) (todo).

## 26.12.0 "Frosty Firefly" — 2026-12-01

### Added

- Draw window opacity per pixel on linux and the bsds (#380) (render).
- Add a bevelled chrome style lit from above (#382) (render).
- Bevel the switches and segmented controls (#386) (settings).
- Blur the desktop behind translucent windows (#383) (app).

### Performance

- Keep the glyphs a frame draws when the cache is over budget (#381) (render).

### Maintenance

- Bump rfd from 0.17.2 to 0.18.0 in the crates group (#361) (deps).
- Bump the actions group with 2 updates (#362) (deps).
- Plan an android port sharing pkg with ios (#384) (android).
- Let a month's codename be chosen ahead (#385) (release).

## 26.11.87 "Lunar Moth" — 2026-11-30

### Added

- Run poopterm on iphone and ipad (#379) (ios).

## 26.11.86 "Lunar Moth" — 2026-11-22

### Security

- Check and open links by what they resolve to (#372).
- Remove paste markers from pasted text in one pass (#374).
- Bound replies waiting for a program to read them (#373).

### Added

- Draw layered COLR version 0 color glyphs (#363) (fonts).
- Make copy, paste and tab cycling shortcuts configurable (#364) (input).
- Tell programs the window size in pixels (#365) (pty).
- Find URLs, paths, hashes and addresses on screen and label them (#367) (ui).
- Quick select labels on screen to copy or open by letter (#368) (ui).
- Ask before closing a pane or tab with a program running (#366) (pty).
- Show GIF inline images through our own decoder (#370) (graphics).
- Select a word with a double click and a row with a triple click (#371) (ui).

## 26.11.85 "Lunar Moth" — 2026-11-16

### Breaking changes

- Require x86-64-v2 on x86-64 (#333).

### Added

- Release weekly, and security fixes at once (#323) (release).
- Let programs turn alternate scroll off with ?1007 (#328) (input).
- Report the mouse in x10 compatibility, utf-8 and urxvt forms (#327) (input).
- Report the mouse in pixels with ?1016 (#330) (input).
- Support left and right margins (DECLRMM, DECSLRM) (#341) (parser).
- Insert, delete and shift columns inside the margins (#342) (parser).
- Advertise left and right margins for tmux (#345) (terminfo).
- Add a full entry for ncurses 6.1 next to the small one for macOS (#346) (terminfo).
- Report permanently reset and stored modes in DECRQM (#348) (parser).
- Answer DECDSR printer, key, locator, macro and session reports (#349) (parser).
- Identify as a VT525, as xterm does at its highest level (#350) (parser).
- Answer DA3 and report the status display settings (#351) (parser).
- Report and restore tab stops (DECTABSR, DECRSPS) (#353) (parser).
- Report and restore the cursor information (DECCIR) (#354) (parser).
- Set and reset the title modes (XTSMTITLE, XTRMTITLE) (#355) (parser).
- Choose the window's app id with --app-id (#357) (cli).
- Save and restore the rendition (XTPUSHSGR, XTPOPSGR) (#358) (parser).
- Protect characters from selective erase (DECSCA, DECSED, DECSEL) (#359) (parser).

### Fixed

- Wait for a free pty instead of failing at once (#329) (pty).
- Answer cursor reports as xterm does and block DECRQCRA (#338) (parser).
- Stop cursor up and down at the margins outside origin mode (#344) (parser).
- Answer color queries in xterm's 16-bit form (#347) (parser).
- Keep a pending wrap across a string terminator (#352) (parser).
- Keep semicolons in OSC 0, 1 and 2 titles (#356) (parser).
- Stop freezing when a program tracks the mouse (#360) (input).

### Maintenance

- Move starting programs into sys (#322) (sys).
- Give each call of a starting program its own unsafe block (#324) (sys).
- Move opening shared libraries into sys (#326) (sys).
- Read the whole line before closing the slave (#331) (pty).
- Run every dispatched copy through one place (#332) (cpu).
- Give each unsafe operation its own block (#334) (vk).
- Give each vulkan handle a type of its own (#335) (vk).
- List the parser hotspots and the xterm gaps (#336) (todo).
- Drop the hotspots that measured flat (#337) (todo).
- Run esctest2 and vttest headless on a real pty (#339) (term).
- Let the vttest walk finish without typing into reports (#340) (term).
- Wait for macOS to hang the slave up after the master closes (#343) (pty).

## 26.11.84 "Lunar Moth" — 2026-11-11

### Maintenance

- Move PTY pairs and terminal settings into sys (#319) (sys).
- Resend the resize until the program reports it (#320) (pty).
- Move watching for program exits into sys (#321) (sys).

## 26.11.83 "Lunar Moth" — 2026-11-11

### Maintenance

- Look up the user and host through sys::user (#317) (sys).
- Check, hang up and wait for processes through sys::process (#318) (sys).

## 26.11.82 "Lunar Moth" — 2026-11-11

### Maintenance

- Map memory and open shared memory through sys::mem (#316) (sys).

## 26.11.81 "Lunar Moth" — 2026-11-11

### Maintenance

- Deny unsafe code outside an allow-list (#314).
- Drop the compact history rows item (#315) (todo).

## 26.11.80 "Lunar Moth" — 2026-11-11

### Maintenance

- Fail pull requests that grow unsafe without docs/unsafe.md (#313).

## 26.11.79 "Lunar Moth" — 2026-11-11

### Maintenance

- Fill cells and copy history rows in safe code (#311) (term).
- One unsafe operation per block (#312).

## 26.11.78 "Lunar Moth" — 2026-11-11

### Maintenance

- Print validated text without unchecked conversions (#310) (vt).

## 26.11.77 "Lunar Moth" — 2026-11-11

### Maintenance

- Store cells safely and put safe code first (#308) (term).
- Measure each workload's ceiling and aim text at 500 MB/s (#309).

## 26.11.76 "Lunar Moth" — 2026-11-11

### Performance

- Read the hovered link under the output handler's lock (#307) (app).

## 26.11.75 "Lunar Moth" — 2026-11-11

### Maintenance

- Replace unsafe with safe code where it compiles the same (#306).

## 26.11.74 "Lunar Moth" — 2026-11-11

### Performance

- Turn transparent huge pages off for the terminal (#305) (memory).

## 26.11.73 "Lunar Moth" — 2026-11-11

### Added

- Say why the device was lost with VK_EXT_device_fault (#304) (gpu).

## 26.11.72 "Lunar Moth" — 2026-11-10

### Added

- Show the GPU's frame time on the diagnostics page (#303) (ui).

## 26.11.71 "Lunar Moth" — 2026-11-10

### Added

- Keep the glyph atlas to half the free video memory with VK_EXT_memory_budget (#302) (gpu).

## 26.11.70 "Lunar Moth" — 2026-11-10

### Added

- Fall back to FIFO_LATEST_READY where the window has no mailbox (#300) (gpu).

### Fixed

- Allocate from the next heap when the first is full (#301) (gpu).

## 26.11.69 "Lunar Moth" — 2026-11-10

### Added

- List the driver, swapchain, glyph atlas and presenter on the diagnostics page (#298) (ui).

## 26.11.68 "Lunar Moth" — 2026-11-10

### Added

- Count the last 600 frames by path on the diagnostics page (#297) (ui).

## 26.11.67 "Lunar Moth" — 2026-11-10

### Maintenance

- Drop shrinking cells below 16 bytes (#295) (todo).
- Retry scripts that a fork elsewhere keeps busy (#296) (pty).

## 26.11.66 "Lunar Moth" — 2026-11-10

### Performance

- Clear one-row erasures without dividing indices (#294) (term).

## 26.11.65 "Lunar Moth" — 2026-11-10

### Maintenance

- List only work still wanted (#293) (todo).

## 26.11.64 "Lunar Moth" — 2026-11-10

### Maintenance

- Keep the slow training tables out of the build output (#292) (pgo).

## 26.11.63 "Lunar Moth" — 2026-11-10

### Performance

- Find the end mark without comparing at every byte (#291) (bench).

## 26.11.62 "Lunar Moth" — 2026-11-09

### Fixed

- Stop shaking the square window by asking if it is maximized (#288) (ui).

## 26.11.61 "Lunar Moth" — 2026-11-09

### Fixed

- End a drag when the system says the mouse button is up (#287) (app).

### Maintenance

- Show the new UI in the screenshot (#286) (readme).

## 26.11.60 "Lunar Moth" — 2026-11-09

### Added

- Dim inactive split panes (#277) (render).
- Move between Settings controls with Tab and show a focus ring (#278) (app).
- Add a square window option with no title bar or window buttons (#279) (ui).
- Set the pane shortcuts in settings (#280) (app).

### Fixed

- Accept the revoked terminal error newer macos reports (#282) (pty).
- Count the Panes page in the Settings focus test (#283) (app).
- Run the login shell when $SHELL is not set (#284) (pty).
- Restore the 26.11.59 release files that a stale merge rolled back (#285) (release).

### Maintenance

- New swirl icon with dark mode and Linux sizes (#281) (assets).

## 26.11.59 "Lunar Moth" — 2026-11-09

### Added

- Choose the tab position with a segmented control (#276) (app).

## 26.11.58 "Lunar Moth" — 2026-11-09

### Added

- Choose a palette command with the arrow keys (#275) (ui).

## 26.11.57 "Lunar Moth" — 2026-11-09

### Added

- Mark tabs that hold split panes with a panes icon (#265) (ui).

## 26.11.56 "Lunar Moth" — 2026-11-09

### Added

- Show Settings toggles as switches (#264) (app).

## 26.11.55 "Lunar Moth" — 2026-11-09

### Maintenance

- Drop portable-pty (#274) (pty).

## 26.11.54 "Lunar Moth" — 2026-11-09

### Maintenance

- Require every job through one check, group dependabot updates (#273).

## 26.11.53 "Lunar Moth" — 2026-11-09

### Maintenance

- Bump unicode-width from 0.2.2 to 0.2.3 (#237) (deps).

## 26.11.52 "Lunar Moth" — 2026-11-09

### Maintenance

- Run workloads on our own pty (#270) (bench).
- Update benchmark figures for 26.11.51 (#271) (bench).
- Accept busybox's fallback width for a saturated size (#272) (bench).

## 26.11.51 "Lunar Moth" — 2026-11-09

### Added

- Run every tab's shell on our own pty (#269) (pty).

## 26.11.50 "Lunar Moth" — 2026-11-09

### Added

- Navigate Settings from a sidebar (#263) (app).

### Fixed

- Ignore window events once the last tab has closed (#268) (app).

## 26.11.49 "Lunar Moth" — 2026-11-09

### Added

- Reap every shell from one thread (#267) (pty).

## 26.11.48 "Lunar Moth" — 2026-11-09

### Added

- Spawn programs on our own ptys (#266) (pty).

## 26.11.47 "Lunar Moth" — 2026-11-09

### Added

- Give the search box previous, next, case and close buttons (#262) (ui).

## 26.11.46 "Lunar Moth" — 2026-11-09

### Added

- Center the About page and rank its lines (#261) (app).

## 26.11.45 "Lunar Moth" — 2026-11-09

### Maintenance

- Lay out the Settings main page from one table of gaps (#260) (app).

## 26.11.44 "Lunar Moth" — 2026-11-09

### Added

- Show each palette command's shortcut beside it (#259) (ui).

## 26.11.43 "Lunar Moth" — 2026-11-09

### Added

- Join the active tab to the terminal in a 40 px header (#258) (ui).

## 26.11.42 "Lunar Moth" — 2026-11-08

### Added

- Derive chrome colors from the theme with blend rules (#257) (ui).

## 26.11.41 "Lunar Moth" — 2026-11-08

### Maintenance

- Wait for ^S to take effect before the program writes (#256) (pty).

## 26.11.40 "Lunar Moth" — 2026-11-08

### Added

- Recolor the terminal with each theme's palette (#252) (theme).
- Split a tab into panes (#255) (ui).
- Draw macos windows with metal by default through our own objective-c bindings (#246) (gpu).

### Fixed

- Open ptys one at a time so FreeBSD's openpty cannot cross them (#250) (pty).

### Maintenance

- Share the quad encoding and software reference between backends (#244) (gpu).
- Name the chrome's corner radii in one table (#253) (ui).

## 26.11.39 "Lunar Moth" — 2026-11-08

### Added

- Allocate pty pairs and set their size without portable-pty (#245) (pty).
- Start every pty with explicit, sane terminal settings (#254) (pty).

## 26.11.38 "Lunar Moth" — 2026-11-08

### Maintenance

- Time workloads through a real pty and in any terminal (#240) (bench).

## 26.11.37 "Lunar Moth" — 2026-11-08

### Fixed

- Set the window title once a frame, not on every output wake (#242) (app).

## 26.11.36 "Lunar Moth" — 2026-11-08

### Maintenance

- Repeat each stage and report medians with their spread (#239) (bench).

## 26.11.35 "Lunar Moth" — 2026-11-05

### Maintenance

- Bump anthropics/claude-code-action from 1.0.261 to 1.0.265 (#238) (deps).

## 26.11.34 "Lunar Moth" — 2026-11-02

### Fixed

- Draw the diagnostics page as the approved design does (#236) (ui).

## 26.11.33 "Lunar Moth" — 2026-11-02

### Added

- Explain every option in a colored help (#235) (cli).

## 26.11.32 "Lunar Moth" — 2026-11-02

### Added

- Show the diagnostics page in settings (#234) (ui).

## 26.11.31 "Lunar Moth" — 2026-11-02

### Added

- Keep warnings and model the diagnostics report (#233) (ui).

## 26.11.30 "Lunar Moth" — 2026-11-02

### Added

- Draw the title bar on compositors that leave it to the window (#232) (ui).

## 26.11.29 "Lunar Moth" — 2026-11-02

### Added

- Route presses on the linux window buttons and edges (#231) (ui).

## 26.11.28 "Lunar Moth" — 2026-11-02

### Added

- Draw the linux window buttons in the header (#230) (ui).

## 26.11.27 "Lunar Moth" — 2026-11-02

### Fixed

- Make bright colors readable on light themes (#229) (theme).

## 26.11.26 "Lunar Moth" — 2026-11-02

### Added

- Model the linux window buttons and resize edges (#228) (ui).

## 26.11.25 "Lunar Moth" — 2026-11-02

### Maintenance

- Trim build paths from release binaries (#227) (release).

## 26.11.24 "Lunar Moth" — 2026-11-02

### Maintenance

- Keep the structs fake-driver tests point at alive (#226) (gpu).

## 26.11.23 "Lunar Moth" — 2026-11-02

### Maintenance

- Remove scratch directories when tests finish (#225).

## 26.11.22 "Lunar Moth" — 2026-11-02

### Performance

- Notify queue waiters only when the queue's state changes (#224) (pty).

## 26.11.21 "Lunar Moth" — 2026-11-02

### Maintenance

- Close the sbix mutation survivors (#223) (fonts).

## 26.11.20 "Lunar Moth" — 2026-11-02

### Maintenance

- Add a fast profile for release-speed tests (#222).

## 26.11.19 "Lunar Moth" — 2026-11-02

### Maintenance

- Keep only line tables as debug info (#221) (dev).

## 26.11.18 "Lunar Moth" — 2026-11-02

### Added

- Draw color glyphs from sbix tables (#220) (fonts).

## 26.11.17 "Lunar Moth" — 2026-11-01

### Maintenance

- Record the final GPU benchmark (#219) (performance).

## 26.11.16 "Lunar Moth" — 2026-11-01

### Fixed

- Resize the grid to the window's new size when its scale changes (#216) (app).

### Maintenance

- Drop the gpu_whole frame kind (#217) (app).
- Describe poopterm as hardware accelerated (#218).

## 26.11.15 "Lunar Moth" — 2026-11-01

### Added

- Shrink images too large for the GPU on the CPU (#215) (gpu).

## 26.11.14 "Lunar Moth" — 2026-11-01

### Added

- Grow the glyph atlas instead of refusing a frame (#214) (gpu).

## 26.11.13 "Lunar Moth" — 2026-11-01

### Maintenance

- Drop the backdrop path (#213) (gpu).

## 26.11.12 "Lunar Moth" — 2026-11-01

### Added

- Draw the settings window on the GPU (#212) (gpu).

## 26.11.11 "Lunar Moth" — 2026-11-01

### Added

- Draw the wallpaper and images in the window on the GPU (#211) (gpu).

## 26.11.10 "Lunar Moth" — 2026-11-01

### Added

- Draw images as textures (#210) (gpu).

## 26.11.9 "Lunar Moth" — 2026-11-01

### Maintenance

- Credit the bark color scheme in the third-party notices (#209).

## 26.11.8 "Lunar Moth" — 2026-11-01

### Performance

- Keep unchanged grid rows' quads between frames (#208) (gpu).

## 26.11.7 "Lunar Moth" — 2026-11-01

### Maintenance

- Add the frame time and typing latency script (#207) (app).

## 26.11.6 "Lunar Moth" — 2026-11-01

### Performance

- Draw frames without a wallpaper as quads alone (#206) (gpu).

## 26.11.5 "Lunar Moth" — 2026-11-01

### Added

- Draw window chrome as quads (#204) (gpu).

## 26.11.4 "Lunar Moth" — 2026-11-01

### Maintenance

- Record frame times and typing latency (#203) (app).

## 26.11.3 "Lunar Moth" — 2026-11-01

### Performance

- Map font files instead of reading them onto the heap (#202) (fonts).

## 26.11.2 "Lunar Moth" — 2026-11-01

### Fixed

- Choose startup symbol fonts by coverage, not directory order (#195) (fonts).

### Maintenance

- Refresh the screenshot, throughput figures and package names (#196) (readme).
- Cover every module in the architecture tables and fix a stale path (#198).
- Keep pull request screenshots on main (#197).
- Retry the connection to a busy X server in CI (#200) (x11).
- Check the settle wait with a lower bound (#199) (bench).
- Fill the results table of the tokenizer plan (#201) (vt).

## 26.11.1 "Lunar Moth" — 2026-11-01

### Fixed

- Give back history memory after clearing it or lowering its limit (#192) (term).

### Performance

- Give freed memory back to the system at once (#194) (alloc).

### Maintenance

- Report the terminal's resident memory (#193) (throughput).

## 26.11.0 "Lunar Moth" — 2026-11-01

### Added

- Add our own x11 presenter over mit-shm and putimage (#191) (present).

## 26.10.137 "Giga Fly" — 2026-10-29

### Performance

- Avoid row-header copies during full-screen scrolling (grid).

## 26.10.136 "Giga Fly" — 2026-10-28

### Performance

- Coalesce dense macos output into bounded batches (pty).

## 26.10.135 "Giga Fly" — 2026-10-28

### Performance

- Store ascii cells as vector words (parser).

### Maintenance

- Tune local builds for the detected host cpu (macos).

## 26.10.134 "Giga Fly" — 2026-10-28

### Performance

- Validate aarch64 utf-8 with simd (vt).

## 26.10.133 "Giga Fly" — 2026-10-27

### Maintenance

- Bump anthropics/claude-code-action from 1.0.254 to 1.0.261 (#176) (deps).

## 26.10.132 "Giga Fly" — 2026-10-26

### Added

- Draw the main window's grid on the GPU, with software fallback (#173) (gpu).
- Show software frames on wayland through our own presenter (#175) (present).

### Maintenance

- Install only the packages we name on ubuntu runners (#174).

## 26.10.131 "Giga Fly" — 2026-10-26

### Added

- Show software frames on Wayland through our own wl_shm presenter (#171) (present).
- Choose the renderer and draw a window on the GPU (#172) (gpu).

## 26.10.130 "Giga Fly" — 2026-10-26

### Added

- Acquire and present swapchain images (#170) (gpu).

## 26.10.129 "Giga Fly" — 2026-10-26

### Added

- Make a window's swapchain and view its images (#169) (gpu).

## 26.10.128 "Giga Fly" — 2026-10-26

### Added

- Plan a window's swapchain from what its surface reports (#168) (gpu).

## 26.10.127 "Giga Fly" — 2026-10-26

### Added

- Choose the swapchain a surface suits (#167) (gpu).

## 26.10.126 "Giga Fly" — 2026-10-26

### Added

- Make vulkan surfaces for wayland, xlib and headless windows (#166) (gpu).

## 26.10.125 "Giga Fly" — 2026-10-26

### Fixed

- Match fallback fonts by exact coverage (#165) (fonts).

## 26.10.124 "Giga Fly" — 2026-10-26

### Added

- Draw the grid with the vulkan renderer (#164) (gpu).

## 26.10.123 "Giga Fly" — 2026-10-25

### Added

- Draw quads with the vulkan pipeline (#163) (gpu).

## 26.10.122 "Giga Fly" — 2026-10-25

### Added

- Allocate the quad pipeline's descriptor set (#162) (gpu).

## 26.10.121 "Giga Fly" — 2026-10-25

### Added

- Add the quad shaders and their vulkan pipeline (#161) (gpu).

## 26.10.120 "Giga Fly" — 2026-10-25

### Added

- Copy between vulkan buffers and image layers with barriers (#160) (gpu).

## 26.10.119 "Giga Fly" — 2026-10-25

### Added

- Record vulkan commands and submit them to raise a timeline (#159) (gpu).

## 26.10.118 "Giga Fly" — 2026-10-25

### Added

- Wait for the gpu with vulkan timeline semaphores (#158) (gpu).

## 26.10.117 "Giga Fly" — 2026-10-25

### Added

- Make vulkan images within the device's limits, viewed as layers (#157) (gpu).

## 26.10.116 "Giga Fly" — 2026-10-25

### Added

- Give vulkan buffers memory of their own, mapped for the cpu (#156) (gpu).

## 26.10.115 "Giga Fly" — 2026-10-25

### Added

- Choose vulkan memory types by what the memory is for (#155) (gpu).

## 26.10.114 "Giga Fly" — 2026-10-25

### Added

- Create a vulkan device with the features the renderer needs (#154) (gpu).

## 26.10.113 "Giga Fly" — 2026-10-25

### Added

- Describe each vulkan device from the driver (#153) (gpu).

## 26.10.112 "Giga Fly" — 2026-10-25

### Added

- Load vulkan at run time with our own bindings (#151) (gpu).
- Choose the integrated gpu first and a queue that draws (#152) (gpu).

## 26.10.111 "Giga Fly" — 2026-10-25

### Added

- Turn the grid's pen calls into ordered quads with an atlas (#149) (gpu).

## 26.10.110 "Giga Fly" — 2026-10-25

### Maintenance

- Draw the grid through a pen a gpu renderer can take (#148) (render).

## 26.10.109 "Giga Fly" — 2026-10-25

### Added

- Store banded glyph records in a paged curve buffer (#147) (gpu).

## 26.10.108 "Giga Fly" — 2026-10-25

### Added

- Pack color bitmaps into evictable atlas pages (#146) (gpu).

## 26.10.107 "Giga Fly" — 2026-10-25

### Added

- Sort glyph curves into horizontal bands (#145) (gpu).

## 26.10.106 "Giga Fly" — 2026-10-25

### Added

- Turn glyph outlines into quadratic curves for gpu coverage (#144) (fonts).

## 26.10.105 "Giga Fly" — 2026-10-25

### Added

- Draw the settings window through a recorded scene (#143) (settings).

## 26.10.104 "Giga Fly" — 2026-10-25

### Added

- Draw window chrome through a recorded scene (#142) (render).

## 26.10.103 "Giga Fly" — 2026-10-25

### Fixed

- Keep the palette open to rename a tab (#141) (ui).

## 26.10.102 "Giga Fly" — 2026-10-25

### Added

- Draw the search box and command palette as flat popovers (#140) (ui).

## 26.10.101 "Giga Fly" — 2026-10-25

### Added

- Draw the status bar in the header's colors (#139) (ui).

## 26.10.100 "Giga Fly" — 2026-10-25

### Added

- Draw the tab sidebar like the header bar (#138) (ui).

## 26.10.99 "Giga Fly" — 2026-10-25

### Added

- Antialias rounded corners (#137) (render).

## 26.10.98 "Giga Fly" — 2026-10-25

### Added

- Draw a flat header bar in a proportional ui font (#136) (ui).

## 26.10.97 "Giga Fly" — 2026-10-25

### Fixed

- Make Cell::words_mut an unsafe fn (#135) (term).

## 26.10.96 "Giga Fly" — 2026-10-25

### Fixed

- Point packages and the about page at the moved repository (#132) (release).

### Maintenance

- Rework the readme and move the reference into docs (#133).
- Add diagrams and note boxes (#134).

## 26.10.95 "Giga Fly" — 2026-10-25

### Maintenance

- Fix stale and broken docs and make them consistent (#131).

## 26.10.94 "Giga Fly" — 2026-10-25

### Maintenance

- Inventory unsafe code and bring status and numbers up to date (#130).

## 26.10.93 "Giga Fly" — 2026-10-25

### Fixed

- Choose fallback fonts by rank, not by what loaded first (#128) (render).

## 26.10.92 "Giga Fly" — 2026-10-25

### Added

- Draw flags and skin tones that span two cells as one emoji (#126) (render).

## 26.10.91 "Giga Fly" — 2026-10-25

### Performance

- Blend glyphs with the x86-64-v3 variant when the cpu has it (#125) (render).

## 26.10.90 "Giga Fly" — 2026-10-25

### Added

- Draw emoji sequences through GSUB ligatures (#124) (render).

## 26.10.89 "Giga Fly" — 2026-10-25

### Fixed

- Keep the tab bar's border out of the padding above the grid (#123) (render).

## 26.10.88 "Giga Fly" — 2026-10-25

### Added

- Honor emoji and text variation selectors (#122) (render).

## 26.10.87 "Giga Fly" — 2026-10-25

### Added

- Lay out a delegated cgroup subtree per tab (#121) (cgroup).

## 26.10.86 "Giga Fly" — 2026-10-25

### Maintenance

- Record that the 26.10.23 parser regression is recovered (#120) (todo).

## 26.10.85 "Giga Fly" — 2026-10-25

### Added

- Allow fractional font sizes (#118) (config).

### Maintenance

- Record that the gpu work is claimed by vx9k (#119) (todo).

## 26.10.84 "Giga Fly" — 2026-10-25

### Fixed

- Extend only fully colored edge rows into the padding (#117) (render).

## 26.10.83 "Giga Fly" — 2026-10-25

### Maintenance

- Describe the delegated cgroup subtree still to do (#116) (todo).

## 26.10.82 "Giga Fly" — 2026-10-25

### Maintenance

- Require a SAFETY comment on every unsafe block (#115).

## 26.10.81 "Giga Fly" — 2026-10-25

### Maintenance

- Plan a complete clean-room PTY layer replacing portable-pty (#114) (todo).

## 26.10.80 "Giga Fly" — 2026-10-25

### Added

- Run each shell in its own systemd cgroup scope (#112) (pty).
- Give the terminal a higher CPU weight than its shells (#113) (pty).

## 26.10.79 "Giga Fly" — 2026-10-25

### Added

- Draw color emoji from CBDT bitmap fonts (#111) (fonts).

## 26.10.78 "Giga Fly" — 2026-10-25

### Added

- Draw characters the configured fonts lack from installed fonts (#110) (fonts).

## 26.10.77 "Giga Fly" — 2026-10-25

### Added

- Hold kitty animations still with reduce_motion (#107) (term).

### Fixed

- Show the selection clearly on light themes (#108) (ui).
- Grow the tab and status bars with large fonts (#109) (ui).

## 26.10.76 "Giga Fly" — 2026-10-25

### Added

- Zoom the terminal font with ctrl+= ctrl+- and ctrl+0 (#106) (input).

### Fixed

- Keep dimmed and accented tab text readable in every theme (#105) (ui).

## 26.10.75 "Giga Fly" — 2026-10-25

### Maintenance

- Plan the ui overhaul: centered chrome and one title line on linux (#104) (todo).
- Lay out the grid and window size in a tested ui::layout (#103) (app).

## 26.10.74 "Giga Fly" — 2026-10-25

### Fixed

- Follow display scale changes and draw chrome at one whole scale (#102) (app).

## 26.10.73 "Giga Fly" — 2026-10-25

### Maintenance

- Let marked window glue in src/app count for neither side of the ratio (#101).

## 26.10.72 "Giga Fly" — 2026-10-25

### Added

- Select a rectangle by holding alt while dragging (#100) (ui).

## 26.10.71 "Giga Fly" — 2026-10-25

### Maintenance

- Name the canvas pixel tests so the ratio check counts them (#99) (render).

## 26.10.70 "Giga Fly" — 2026-10-24

### Fixed

- Keep the selection on its text when full history evicts lines (#98) (ui).

## 26.10.69 "Giga Fly" — 2026-10-24

### Fixed

- Select nothing on a plain click and keep selecting past the edges (#97) (ui).

## 26.10.68 "Giga Fly" — 2026-10-24

### Fixed

- Let the keypad type its labels while numlock is honored (#94) (input).
- Give the entry a description so tic stops warning (#93) (terminfo).
- Percent-encode zsh hook bytes without the locale on musl (#95) (shell).

### Maintenance

- Update dependencies (#96) (deps).

## 26.10.67 "Giga Fly" — 2026-10-21

### Maintenance

- Update dependencies (#92) (deps).

## 26.10.66 "Giga Fly" — 2026-10-21

### Added

- Add nord and rose pine variants (#91) (theme).

## 26.10.65 "Giga Fly" — 2026-10-21

### Maintenance

- No need (#90).

## 26.10.64 "Giga Fly" — 2026-10-21

### Added

- Use new poopterm logo (#88) (branding).
- Add a renderer boundary (#46) (render).

### Maintenance

- Enforce built-in theme contrast (#89) (theme).

## 26.10.63 "Giga Fly" — 2026-10-21

### Maintenance

- Add project skills and settings for claude code (#87) (claude).

## 26.10.62 "Giga Fly" — 2026-10-20

### Maintenance

- Add an accessibility statement and a pull request template (#86).

## 26.10.61 "Giga Fly" — 2026-10-20

### Added

- Add an arch linux pkgbuild built and installed in ci (#82) (release).

### Fixed

- Match the pkgbuild to the 26.10.60 release (#84) (release).

### Maintenance

- Add claude code mention and review workflows (#83) (claude).
- Run opus 5.5 for organization members only (#85) (claude).

## 26.10.60 "Giga Fly" — 2026-10-20

### Added

- Build and attach a fedora rpm package (#81) (release).

## 26.10.59 "Giga Fly" — 2026-10-20

### Fixed

- Link musl builds dynamically so winit can load wayland (#79) (build).

## 26.10.58 "Giga Fly" — 2026-10-20

### Fixed

- Reuse hyperlink slots and end the open link on rejected targets (#78) (parser).

### Performance

- Compile the parse loop for x86-64-v3 and pick it at runtime (#77) (parser).

## 26.10.57 "Giga Fly" — 2026-10-20

### Maintenance

- Record memory footprint findings and plan (#76) (todo).

## 26.10.56 "Giga Fly" — 2026-10-20

### Performance

- Bolt the pgo build on linux (#75) (release).

## 26.10.55 "Giga Fly" — 2026-10-20

### Performance

- Ship profile-guided builds (#74) (release).

## 26.10.54 "Giga Fly" — 2026-10-20

### Performance

- Track each grid row's used extent (#73) (term).

## 26.10.53 "Giga Fly" — 2026-10-20

### Performance

- Read sgr groups in place (#72) (parser).

## 26.10.52 "Giga Fly" — 2026-10-20

### Added

- Mark continuation prompts with osc 133 k=s (#66) (shell).

## 26.10.51 "Giga Fly" — 2026-10-20

### Added

- Store and draw the SGR 58 underline color (#64) (render).

## 26.10.50 "Giga Fly" — 2026-10-20

### Fixed

- Match rv, xr and xm to what poopterm sends (#71) (terminfo).

## 26.10.49 "Giga Fly" — 2026-10-20

### Fixed

- Leave prompt marks to fish 4 and mark fish 3 command input (#70) (shell).

## 26.10.48 "Giga Fly" — 2026-10-20

### Added

- Send prompt clicks to shells that ask with click_events (#69) (shell).

## 26.10.47 "Giga Fly" — 2026-10-20

### Added

- Add reverse screen video and advertise flash (#62) (render).
- Advertise smm and rmm for the meta modes (#63) (terminfo).
- Report bash command lines with osc 133 cmdline_url (#68) (shell).

### Fixed

- Keep other hosts' osc 7 directories out of the local cwd (#65) (shell).

### Maintenance

- Install zsh and fish so the shell hook tests run on linux (#67).

## 26.10.46 "Giga Fly" — 2026-10-20

### Added

- Add reverse wraparound and advertise bw (#61) (parser).

## 26.10.45 "Giga Fly" — 2026-10-20

### Added

- Add HP memory lock and advertise meml, memu and TS (#60) (parser).

## 26.10.44 "Giga Fly" — 2026-10-20

### Added

- Advertise cursor color, overline and single insert (#59) (terminfo).

### Maintenance

- Align the docs with the parser, scrollback, sixel and inflate work (#58).

## 26.10.43 "Giga Fly" — 2026-10-20

### Performance

- Decode zlib streams with our own SIMD inflate (#57) (inflate).

## 26.10.42 "Giga Fly" — 2026-10-20

### Performance

- Decode into one flat buffer with alpha resolved up front (#56) (sixel).

## 26.10.41 "Giga Fly" — 2026-10-20

### Performance

- Join marks to clusters without ending the print segment (#55) (parser).

## 26.10.40 "Giga Fly" — 2026-10-20

### Performance

- Stream history rows past the cache (#54) (term).

## 26.10.39 "Giga Fly" — 2026-10-20

### Performance

- Build narrow and wide cell words once per segment (#53) (parser).

## 26.10.38 "Giga Fly" — 2026-10-20

### Performance

- Print narrow multibyte runs sixteen bytes at a time (#52) (parser).

## 26.10.37 "Giga Fly" — 2026-10-20

### Performance

- Rotate the screen rows by one in a single move on line feed (#51) (term).

## 26.10.36 "Giga Fly" — 2026-10-20

### Performance

- Answer repeated marks without making the extras table unique (#50) (term).

## 26.10.35 "Giga Fly" — 2026-10-20

### Performance

- Look widths up in a table generated from the unicode data (#49) (parser).

## 26.10.34 "Giga Fly" — 2026-10-20

### Performance

- Fill cells with 32-byte avx2 stores when the cpu has them (#48) (term).

## 26.10.33 "Giga Fly" — 2026-10-20

### Performance

- Blank only the written prefix of rows scrolled into history (#47) (term).

## 26.10.32 "Giga Fly" — 2026-10-20

### Performance

- Validate utf-8 with simd table lookups (#45) (vt).

## 26.10.31 "Giga Fly" — 2026-10-20

### Performance

- Store scrollback as trimmed rows in one ring buffer (#44) (term).

## 26.10.30 "Giga Fly" — 2026-10-19

### Maintenance

- Plan build and memory layout optimizations (#43).

## 26.10.29 "Giga Fly" — 2026-10-19

### Added

- Add decarm, decbkm and the meta, numlock and delete modes (#19) (input).

### Maintenance

- Check todo and the issues before starting work (#31).

## 26.10.28 "Giga Fly" — 2026-10-19

### Added

- Add modifyotherkeys and the key modifier options (#18) (input).

## 26.10.27 "Giga Fly" — 2026-10-19

### Added

- Add xtsave, xtrestore and the ansi modes (#16) (parser).

## 26.10.26 "Giga Fly" — 2026-10-19

### Added

- Add keypad application mode (#14) (input).

### Maintenance

- Attest the build provenance of released packages (#17) (release).

## 26.10.25 "Giga Fly" — 2026-10-19

### Fixed

- Attach the package before publishing the release (#15) (release).

## 26.10.24 "Giga Fly" — 2026-10-19

### Added

- Add hpr, vpr, hpb, vpb and decaln (#13) (parser).

## 26.10.23 "Giga Fly" — 2026-10-19

### Fixed

- Push each release to main once so merges cannot race it (#12) (release).

## 26.10.22 "Giga Fly" — 2026-10-19

### Maintenance

- Run only what needs freebsd in the vm and drop duplicate release builds (#11).

## 26.10.21 "Giga Fly" — 2026-10-19

### Breaking changes

- Relicense under the GNU AGPL, version 3 or later (#10).

## 26.10.20 "Giga Fly" — 2026-10-19

### Added

- Compact tabs and add amoled theme (#2) (tabs).

### Fixed

- Package the release commit so the deb carries the new version (#5) (release).
- Install a python with tomllib for the release scripts (#8) (release).

### Maintenance

- Count only the pull request's own lines in the 3:1 check (#6).
- Bump actions/upload-artifact from 4 to 7 (#4) (deps).
- Upload the pull request's debian package as the deb itself (#7).
- Add issue forms for bugs, rendering, compatibility, performance and features (#9).

## 26.10.19 "Giga Fly" — 2026-10-19

### Maintenance

- Require pull requests and 3:1 test-driven development (#1).

## 26.10.18 "Giga Fly" — 2026-10-19

### Added

- Draw box drawing, blocks, braille and powerline in code (render).

### Fixed

- Let wide glyphs spill into a blank cell or shrink to fit (render).
- Collapse the headers that old releases stacked up on save (config).

## 26.10.17 "Giga Fly" — 2026-10-19

### Added

- Add our own font engine, checked against fontdue (fonts).
- Draw glyphs with our own font engine instead of fontdue (fonts).

### Fixed

- Leave one-point contours out of glyph bounds (fonts).

### Performance

- Avoid floor and ceil library calls in the rasterizer (fonts).
- Solve for curve extremes only when a control point sticks out (fonts).
- Walk rows incrementally and drop NaN handling in line drawing (fonts).
- Decode TrueType points into one buffer (fonts).

### Maintenance

- Account for fontdue's own bugs in the installed-font sweep (fonts).
- Compare the font engine's speed with fontdue (fonts).

## 26.10.16 "Giga Fly" — 2026-10-19

### Maintenance

- Fix typo in Debian package description.

## 26.10.15 "Giga Fly" — 2026-10-19

### Added

- Add Debian APT package release (packaging).

### Fixed

- Provide control metadata for dependency scan (packaging).

## 26.10.14 "Giga Fly" — 2026-10-19

### Added

- Fill the window with the grid and extend edge colors (render).

## 26.10.13 "Giga Fly" — 2026-10-19

### Added

- Choose the terminal font from a list of installed fonts (settings).

### Fixed

- Count only text fonts with Latin letters as monospace (fonts).

### Maintenance

- Pin the third-party FreeBSD VM action to a commit.

## 26.10.12 "Giga Fly" — 2026-10-19

### Added

- Select the terminal font by family from a cached font database (fonts).

## 26.10.11 "Giga Fly" — 2026-10-19

### Fixed

- Fit the settings window on small screens again (ui).
- Parse XTVERSION replies in linear time (bench).

### Performance

- Redraw only changed rows with vertical tabs (render).

### Maintenance

- Run the release codename parser's tests (build).
- Switch to a project-tuned CodeQL setup (codeql).
- Add contributing guide, code of conduct and security policy.

## 26.10.10 "Giga Fly" — 2026-10-19

### Added

- Add configurable tabs and appearance controls.

### Fixed

- Move draw tests after implementation (ui).

## 26.10.9 "Giga Fly" — 2026-10-19

### Maintenance

- Create dependabot.yml.

## 26.10.8 "Giga Fly" — 2026-10-19

### Added

- Add a transparent huge page hint for large buffers (hugepages).

### Maintenance

- Drop the completed first-release item (todo).

## 26.10.7 "Giga Fly" — 2026-10-19

### Fixed

- Scroll back to the bottom when a key is typed (input).

## 26.10.6 "Giga Fly" — 2026-10-19

### Fixed

- Put the terminfo entry where ncurses looks for it (install).

### Performance

- Use mimalloc as the global allocator.

## 26.10.5 "Giga Fly" — 2026-10-19

### Performance

- Reuse the frozen frame's buffers across synchronized blocks (term).

### Maintenance

- Plan migrating the global allocator to mimalloc (todo).

## 26.10.4 "Giga Fly" — 2026-10-19

### Fixed

- Write changelog notes from the commits since the last tag (release).

### Performance

- Freeze a frame for synchronized output instead of cloning the terminal (term).
- Cache recent combining-mark lookups in front of the interner (term).

### Maintenance

- Start headless runs with a full scrollback.
- Fill in 26.10.1 to 26.10.3 from their commits (changelog).
- Replace outdated performance numbers with current measurements.

## 26.10.3 "Giga Fly" — 2026-10-19

### Maintenance

- Add profile-guided optimization to the Makefile.

## 26.10.2 "Giga Fly" — 2026-10-19

### Breaking changes

- Install system-wide only (install). scripts/install.sh no longer installs to ~/.local or honors XDG_DATA_HOME; remove an earlier per-user copy by hand.

### Added

- Support every xterm and kitty color sequence (parser).
- Support kitty's clipboard protocol and every OSC 52 selection (parser).
- Show OSC 9, OSC 777 and kitty OSC 99 desktop notifications (notifier).
- Track OSC 7501 program status and OSC 9;4 progress on tabs (parser).
- Support OSC 22 pointer shapes (parser).
- Support every OSC 133 marker and option (shell_integration).
- Support VS Code's OSC 633 and OSC 3008 contexts (parser).
- Support iTerm2's OSC 1337 commands besides images (parser).
- Support ConEmu's OSC 9 commands and xterm's icon name (parser).
- Support iTerm2's tab color and session status (parser).
- Show iTerm2 inline images (parser).
- Answer XTWINOPS size reports and keep a title stack (parser).
- Answer DECRQSS (parser).
- Answer XTGETTCAP from poopterm's terminfo entry (parser).
- Support kitty's text sizing protocol (parser).

### Performance

- Intern cell extras with one hash write and one lookup (term).
- Copy short ASCII titles without filtering each character (parser).

### Maintenance

- Forbid new crates and require complete escape sequence support.
- Describe the new escape sequences and the modules behind them.
- Add debugging and profiling profiles on top of release.

## 26.10.1 "Giga Fly" — 2026-10-19

### Added

- Finish desktop TODO follow-ups.
- XDG install and desktop integration.
- Replace vte with an in-house SIMD tokenizer (vt).
- Implement the kitty graphics protocol core (kitty).
- Layer images by z-index and keep partial redraws with images (render).
- Support unicode placeholders (kitty).
- Support animation frames, composition and playback (kitty).

### Fixed

- Leave exit-status colors to the shell.
- Use TERM=xterm-poopterm only when installed system-wide.
- Stop shell tests hanging the FreeBSD job (ci).
- Skip underline color arguments instead of applying them (sgr).
- Abort a chunked transmission when a delete command arrives (kitty).
- Keep images in the scrollback when text is written on screen (sixel).

### Performance

- Repair wide characters only at text segment edges (parser).
- Decode base64 payloads 16 characters at a time with SIMD (kitty).
- Append DCS payloads in bulk (sixel).

### Maintenance

- Keep kitty runs valid and name terminals reliably.
- TODO for 200 MB/s text, gigabit images and an own parser.
- Design for replacing vte with an in-house SIMD parser.
- One corpus of real-world workloads, headless and end to end.
- Adopt conventional commits.
- Make 200 MB/s a floor and images unbounded.
- Share bitmaps and placements between image protocols (graphics).
- Plan hand-written Vulkan and Metal renderers (todo).
- Plan replacing pty, width, inflate, font and present crates (todo).
- Plan automatic cgroups v2 per tab and huge pages (todo).
- Describe kitty graphics support, image tests and numbers.
- Keep interactive bash from stopping itself on FreeBSD (shell).
- Fill shared memory through a mapping (kitty).

## 26.10.0 "Giga Fly" — 2026-10-18

Poopterm now numbers releases `YEAR.MONTH.PATCH`, and each release gets a
codename.

### Performance

- Each tab parses its output on its own thread, and frames render from a snapshot, so the window stays responsive during floods: on a Unicode flood it now draws 29 frames per second instead of 2.
- Damage tracking: only changed rows are redrawn, scrolled lines are shifted instead of redrawn, and only changed pixels are copied to the window. Typing and small updates no longer repaint the whole window.
- While output arrives faster than it can be parsed, frames are capped at 30 per second, so rendering doesn't slow parsing down.
- End-to-end output throughput rose from 0.3 MB/s to about 100 MB/s for plain text (65 MB/s Unicode, 112 MB/s escape-heavy) on an i3-N305: a non-blocking PTY reader with backpressure, display-paced redraws, a row-based grid with 16-byte cells, batched ASCII printing and a portable-SIMD parser fast path.
- Glyph lookups use one fast hash per cell; shortcuts are no longer read from disk on every key press.

### Security

- Ctrl/Cmd-clicking a `file://` link no longer opens executables or launcher files (`.desktop`, `.command`, …); their paths are copied instead. Hovering a hyperlink shows its real target in the status bar.
- The shell hooks percent-encode every unsafe byte in directory names; a crafted directory name could inject terminal sequences before.

### Fixed

- Characters split across PTY reads could drop up to two following bytes (worked around a vte 0.15 bug).
- Pasting into a program that is busy writing output could freeze the window.
- Legacy (X10) mouse reports sent decimal digits instead of bytes; motion reported the wrong button.
- Alt+key now sends an ESC prefix, and Ctrl/Alt/Shift with arrows, Home/End and function keys use xterm modifier codes; Home/End honor application cursor mode.
- Pasted text can no longer end a bracketed paste early and run commands.
- Touchpad scrolling accumulates small movements; the wheel scrolls `less`, `man` and other alternate-screen programs.
- The zsh hooks failed on every prompt (`status` is read-only) and prefixed paths with `%23`; the bash command marker was placed before the prompt.
- The Settings "About" back button responded to clicks offset 24 px from where it is drawn.

### Added

- An `xterm-poopterm` terminfo entry, used as `TERM`. When it isn't installed, poopterm compiles a private copy with `tic` on first launch and falls back to `xterm-256color` without `tic`. `poopterm --print-terminfo` prints it, `make install` installs it, and the `term` config key overrides the choice.
- zsh and fish load the shell hooks automatically (`shell_integration = "off"` disables this). `ssh` from those shells uses `TERM=xterm-256color`.
- Jump to the previous or next prompt (Ctrl+Shift+Up/Down, Cmd+Up/Down on macOS; `shortcut_previous_prompt` and `shortcut_next_prompt`), "Copy last command output" in the command palette, exit-status marks beside prompts, and a tab marker plus attention request when a long command finishes unseen.
- Repeat character (REP), cursor shapes (DECSCUSR), focus reporting (mode 1004), XTVERSION and soft reset (DECSTR).
- Secondary device attributes (`CSI > c`) and DECRQM replies for supported modes.
- `scripts/bench-throughput.py`, a terminal-agnostic throughput benchmark.
- `AGENTS.md` and `docs/` for contributors and coding agents.

### Maintenance

- `main.rs` was split into small modules (`app`, `term`, `parser`, `pty`, `render`, `input`, `ui`, …) with unit tests beside the code.

## 0.43.0 — 2026-10-17

### Added

- Added selectable PNG, JPEG, and WebP terminal wallpapers with an adjustable strength control in Settings.
- Added optional zsh, Bash, and fish shell hooks for command markers and working-directory tracking.
- Added OSC 52 clipboard writes while leaving clipboard read requests unanswered.
- Added system Nerd Font and symbol-font fallback discovery for missing glyphs.

### Improved

- Cached resized wallpaper pixels and reused PTY reader buffers to reduce redraw and output-processing overhead.
- Optimized common SGR parsing and opaque Sixel image rendering.
- Preserved session startup when a previously saved working directory no longer exists.

## 0.42.0 — 2026-10-17

### Added

- Added a Custom theme with foreground, background, border, and ANSI color overrides; user-selected TrueType fonts with bundled glyph fallback.
- Added a searchable command palette, tab renaming, configurable keyboard shortcuts, and the About poopterm page in Settings.
- Added OSC 8 hyperlinks, local `file://` links, basic Unicode cluster retention, and initial Kitty keyboard protocol support.
- Added saved main-window opacity controls on macOS.
- Bundled Catppuccin's MIT license notice in `THIRD_PARTY_NOTICES`.

### Fixed

- Replaced the incomplete hand-rolled ANSI byte parser with vte's incremental parser and expanded SGR, OSC, and terminal mode handling.
- Improved terminal resize, alternate-screen, cursor, and color handling.
- Corrected Light/Dark theme labels and checked Catppuccin palette values against upstream.

## 0.4.0 — 2026-10-16

### Added

- Settings controls for font size (10–32), scrollback (0–100,000 lines), and session restore.
- Synchronized output (`CSI ? 2026 h/l`) with atomic state commits, mode queries, and a 250 ms recovery timeout.
- OSC 133 prompt, command, output, and exit-status tracking; the status bar reports running commands and exit codes when the shell emits these markers.
- Bounded Sixel decoding and rendering: RGB/HLS registers, repeats, transparency, raster attributes, aspect ratios, and cursor advancement.
- Colon-separated TrueColor, italic simulation, dim, underline, conceal, strikethrough, programmable tabs, and DEC line drawing.
- `--version` and `--help` without opening a GUI.
- macOS/Linux CI and immutable version tags/releases after successful checks on main.

### Fixed

- DEC private modes were incorrectly reading vte's ignore flag, breaking alternate screens, mouse tracking, bracketed paste, and cursor visibility.
- Deferred wrapping at the right margin, erase backgrounds, scroll regions, saved cursor attributes, and wide-character rendering/overwriting.
- Settings preserve unknown keys and comments, save atomically, and no longer duplicate headers.
- Terminal font changes no longer change toolbar typography.
- Search retains its selected match during output and accepts clipboard paste.
- Percent-encoded working directories and missing restored directories.

### Performance and maintenance

- Split terminal state, escape protocols, shell integration, Sixel, and configuration into modules.
- Bound pending PTY output and glyph caching; share scrollback and bitmap data across synchronized snapshots.
- Refresh search once per drawn frame; avoid redundant PTY flushes and reap closed child processes.
- Preserve user app icons and keep AUR packaging deferred.

### Limits

This is a growing emulator, not complete xterm compliance. Combining marks and basic ZWJ sequences stay with their base cell, but full grapheme shaping and complex-script shaping are not implemented. Kitty keyboard support covers the basic disambiguation mode rather than every progressive enhancement. Terminal image protocols other than Sixel remain unsupported. Sixel images are limited to 2,048 × 2,048 pixels, 1 MiB encoded data, 256 color registers, and 16 retained images within a 4-megapixel budget per screen. Images are discarded when their cells are overwritten or they scroll out of the visible region; image scrollback and partial bitmap erasure are not supported. Sixel aspect ratios are integer-rounded (1–10). The standard sixel display/scrolling mode 80 is supported. Shell integration requires shell-emitted OSC 133 markers; shell startup files are never modified automatically.
