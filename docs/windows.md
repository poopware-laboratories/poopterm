# Windows port

Status: **supported, built from source and released as a portable exe.**
The port is merged (workstreams 1–11 below), and CI tests, lints and builds
it on Windows for every pull request. The Vulkan path is opt-in
(`renderer = "gpu"`) and has drawn a real window on one machine (an NVIDIA
device); `Auto` stays on the software renderer there. Release builds use the
GUI subsystem so launching the executable does not open a console window;
debug builds keep the console for development. Started from a prompt with
options that print (`--version`, `--help`, `--benchmark`, …), a release prints
to that console (`sys::console`); the prompt does not wait for it, so pipe the
output (`poopterm --version | more`) or use `start /wait` in scripts. New tabs start in the user's
profile folder (`FOLDERID_Profile`) unless a saved session names another.
Releases attach `poopterm.exe` and `poopterm-<version>-windows-x64.zip`; run
`scripts/winget-manifest.sh VERSION ZIP` to generate the winget manifests
for the release. What is still missing is under "Known gaps".

For an optimized binary, `python scripts/pgo.py dist` makes a profile-guided
build at `target\release\poopterm.exe` (after `rustup component add
llvm-tools`); BOLT does not exist for Windows.

## The shape of the port

Poopterm already separates the platform-neutral core from the platform layer:
`term`, `parser`, `vt`, `render`, `input`, `ui`, `graphics`, `inflate` and
`fonts` are plain Rust; `sys` holds the calls `std` lacks. A Windows backend
therefore implements the `sys` contract and a presenter, and everything above
`pty::OutputQueue` should need no change.

The one part that is not a port is the PTY. ConPTY is not a PTY:

- The shell is started with `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE`. The
  terminal keeps an input pipe, an output pipe and an `HPCON`; what it reads
  is ConPTY's VT rendering of the console, not the program's raw bytes.
- There is no termios, no `TIOCSCTTY`, no foreground process group and no
  `SIGWINCH`. Resize is `ResizePseudoConsole`; Ctrl-C is the byte `0x03` that
  the console handles; there is no `kill` of a job.
- Closing is `ClosePseudoConsole`, closing both pipe ends and waiting on the
  process handle. Exit status is `GetExitCodeProcess`; reaping is waiting on
  process handles, not `waitpid`.
- ConPTY may normalize or add sequences while it renders. The emulation tests
  that run on Windows must separate what the program sent from what ConPTY
  produced, and the differences belong in `docs/protocols.md`.
- `TERM` is `xterm-256color` by default. Native Windows programs ignore
  terminfo; MSYS2 and Cygwin programs do not, and can use our entry if it is
  installed.
- A new tab runs `$SHELL` when it names one that exists, else PowerShell
  when installed (there both `ls` and `dir` list a directory; `cmd.exe`
  knows only `dir`), else `%COMSPEC%`. PowerShell and `cmd.exe` start with
  no arguments: neither has a login-shell flag, and PowerShell reads `-l`
  as a command name and exits.

## Workstreams

Each is one pull request, in this order; the later ones assume the earlier
ones are green.

1. **Build skeleton.** `#[cfg(windows)]` paths for the modules that are
   POSIX-only today, stubs behind the `sys` contract, and a Windows
   `cargo check` job in CI. No behavior yet; the job proves the core compiles.
2. **`sys` contract.** Write down what the rest of the program asks the
   platform for, and make the POSIX backend satisfy it without changing
   behavior. The interesting type is the PTY handle: `pty::Session` holds an
   `OwnedFd`, which becomes a `sys::Handle` alias (`OwnedFd` on Unix,
   `OwnedHandle` on Windows). `std::fs::File` can wrap either, so
   `OutputQueue` and `PtyWriter` stay generic over `Read + Write`.
3. **Memory and files.** `sys::mem` and `mapped.rs` through
   `CreateFileMappingW`/`MapViewOfFile`/`UnmapViewOfFile`, so font files stay
   mapped instead of copied. `sys::mem` shared memory is only used by our
   presenters and is not needed by the first port. On Windows, `Mapped` is a
   real read-only section view; the file is not copied into the heap.
4. **ConPTY.** Pairs, spawning, resize, close and reaping:
   `CreatePseudoConsole`, `STARTUPINFOEX` with the pseudo-console attribute,
   `ResizePseudoConsole`, `ClosePseudoConsole`, `GetExitCodeProcess`, and a
   reaper thread waiting on the process handle. Pipe ends are created
   non-inheritable; a child cannot inherit an end and starve the reader.
   The reader drains the pipe until it stays empty briefly after the child
   has ended, then reports end of file, so a fast program does not lose its
   last output. The child command line and environment block (case-insensitive
   overrides, case-insensitive `PATH`-style sort, per-drive `=C:` entries
   preserved) are built before spawning, as on POSIX.
5. **Window and software presenter.** winit 0.30 draws the window; softbuffer
   (already a dependency) shows the software frames. `present::x11`,
   `present::wayland` and `app::wayland` are `cfg`'d out. `platform::identify`
   sets an AppUserModelID, and `held_mouse_buttons` keeps returning `None`.
   Our own presenter for Windows can come later if softbuffer's latency is not
   enough.
6. **Clipboard and links.** There is no helper program to spawn, so
   `clipboard.rs` has a Windows path over `OpenClipboard`,
   `GetClipboardData(CF_UNICODETEXT)` and `SetClipboardData`; CF reads are
   bounded by `GlobalSize`. Opening a link is `ShellExecuteW` on
   `open`, never through `cmd.exe`, and only after the same check of what
   the target resolves to. Targets that are launchable (`LAUNCHABLE` plus
   `PATHEXT`) are copied, not opened. UNC and device paths
   (`\\server\share`, `\\?\…`, `\\.\…`, reserved DOS names such as `CON`) are
   never resolved: they are copied as text or refused without touching the
   network or the device.
7. **Desktop paths.** Config lives under roaming `poopterm`, data, state
   and cache live under local `poopterm`, `poopterm-state` and
   `poopterm-cache`, each resolved with `SHGetKnownFolderPath`
   (`FOLDERID_RoamingAppData` / `FOLDERID_LocalAppData`) with
   `%APPDATA%`/`%LOCALAPPDATA%` as a fallback only. The account lookup
   (`sys::user::uid`/`shell`/`login`) is Unix-only; Windows runtime paths
   do not use POSIX user ids. `dbus`, `portal` and `cgroup*` are `cfg`'d
   out; notifications use a balloon from a notification-area icon on a
   hidden message-only window, and attention goes through winit.
8. **Fonts.** `fonts::roots` hard-codes XDG and macOS paths. Windows scans
   `%WINDIR%\Fonts` and `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, and the
   database cache moves to `%LOCALAPPDATA%\poopterm`.
9. **Startup and CPU.** `cpu_baseline` places its check in `.init_array`,
   which is ELF. On Windows it is a CRT initializer in `.CRT$XIB` between
   the CRT's own `__xi_a` and `__xi_z` markers, returning 0 (`_PIFV`). A
   check at the top of `main` is not enough: mimalloc runs before it.
   `sys::dl` uses `LoadLibraryW`/`GetProcAddress`/`FreeLibrary` instead of
   `dlopen`.
10. **GPU (optional).** `gpu::vk` loads `vulkan-1.dll` through the Windows
    loader and builds a `VkWin32SurfaceCreateInfoKHR` from winit's
    `RawWindowHandle::Win32`. `gpu::mtl` and `objc` are `cfg`'d out. On
    Windows `renderer = "auto"` (the default) picks the software renderer;
    only `renderer = "gpu"` (or `POOPTERM_RENDERER=gpu`) tries Vulkan,
    because the headless Vulkan tests are not a substitute for a real
    window and loader check.
11. **CI and tests.** The Windows runner runs `cargo test`, a release build and
    `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D
    warnings`. The pure suites (`vt`, `inflate`, `fonts`, `width`, `parser`)
    must pass unchanged: they are the differential oracles. Tests that need
    POSIX tools (`zsh`, `bash`, `dbus-daemon`, cgroups, `wl-copy`, `xclip`)
    skip when the program is missing, as they already do.

## Tests for the ConPTY layer

The PTY tests run against a real ConPTY, next to the POSIX ones:

- `sys/pty_windows_tests.rs` is the console itself: a program runs and its
  output arrives, exit codes, resize (also while a program runs, read back
  through `GetConsoleScreenBufferInfo` and `GetConsoleMode`), pipe ends no
  child inherits, reader and writer handed out once, and the drain after the
  child ends (a late reader, a hung-up reader, a zero-length read, a small
  read buffer). Two consoles side by side, an interactive shell answering
  each typed command, stderr, non-ASCII text, a flood, Ctrl-C as a key when a
  program asks for one, spawn failures, and the foreground heuristic.
- `pty/session_windows_tests.rs` runs whole sessions through
  `spawn_session`: the shell's environment and directory, a resize reaching
  it, the foreground program, dropping a session ending its shell, and the
  reader's output through `OutputQueue` and `pump` into `Term` (a small
  queue under a flood, colors, bell, a screen clear, and the shipped shell
  hooks reporting prompts, exit codes and the working directory with OSC
  133 and 7).
- `pty/session_windows_work_tests.rs` does real file work in one session:
  PowerShell's `mkdir`, `dir`, `ls`, `type`, `copy`, `del` and `rmdir`,
  cmd.exe's redirection, `findstr` and `dir /b`, `rg` and `grep` where they
  are installed, and `where`, checked on screen and on disk.
- `pty/reap_windows_tests.rs`, `mapped_windows_tests.rs`,
  `sys/dl_windows_tests.rs` and `pty/login_shell_windows_tests.rs` cover the
  reaper, file mappings, the runtime loader and the shell choice.

The benchmark's PTY stage is not wired to ConPTY yet: it refuses to measure
on Windows instead of reporting a made-up number.

## Security boundaries

The port treats terminal output and the environment as untrusted where they
reach the desktop:

- A link opens only `http(s)` URLs, or an existing local document after
  canonicalization. Launchable extensions (PE images, scripts, packages,
  `.lnk`/`.url`/`.msc`, and every extension in `PATHEXT`) are copied instead;
  a PE header is detected even when the file is named `notes.txt`. UNC and
  device paths are copied or refused before any file or directory metadata
  is read, so a link cannot make Windows contact an SMB server or open a
  console device by accident.
- The shell is resolved to an absolute local path before `CreateProcessW`.
  `$SHELL` and `%COMSPEC%` are looked up only in absolute `PATH` entries;
  PowerShell prefers `%SystemRoot%\System32\WindowsPowerShell\v1.0`, the
  `cmd.exe` fallback is `%SystemRoot%\System32\cmd.exe`, and UNC/device
  candidates are rejected. The Vulkan loader likewise comes from
  `LOAD_LIBRARY_SEARCH_SYSTEM32`, not the application or current directory.
- Windows config, data, state and cache directories must be absolute;
  relative `%APPDATA%`/`%LOCALAPPDATA%` values are ignored. Restored tab
  directories refuse UNC and device paths. Clipboard reads and writes are
  bounded, and an external target containing a NUL is refused rather than
  truncated.

## Known gaps

- **Foreground detection is a heuristic.** ConPTY has no foreground
  process group, so `sys::pty::foreground` names the newest process
  descended from the shell (or the shell itself at a prompt). A program
  that spawns helpers may be named by a helper instead, and a child that
  detaches from the shell is not seen; closing still hangs up and reaps
  the shell either way.
- **Alt+Tab.** Windows owns the switch. A Tab that completes an Alt+Tab
  back into the window is swallowed once; ordinary Alt+Tab is not forwarded
  as input.
- **Ctrl-C as `0x03`** is implemented by writing the byte, not by a console
  control event; programs that expect a real `CTRL_C_EVENT` (rare in a
  PTY host) are not sent one.
- **`ClosePseudoConsole` does not wait for the child.** The port keeps the
  pseudoconsole alive while the reader drains; the child is reaped when it
  exits. Exiting `poopterm` while a shell is mid-write can still drop the
  tail of its output.
- **Notifications are balloons.** Title, body and urgency reach the
  notification area, and a click focuses the session, but the balloon has
  no buttons, icons or expiry of its own, and the app name is the icon's.
- **The GPU path is verified on one machine only.** `renderer = "gpu"` is
  opt-in; it drew the real window on an NVIDIA machine, while
  the Windows runner has no GPU, so CI only checks that it builds.

## Non-goals for the first port

- No WSL mode: WSL is a client program inside ConPTY, so it works without
  special code. The port is for native shells.
- No requirement for the GPU; software first.
- No new crates. The Win32 surface is hand-written `extern "system"`
  bindings in `sys/windows/`, with one `unsafe` block per operation and an
  entry in `docs/unsafe.md`, as the PR check requires.
- No `cmd.exe` shell integration in the first port: it has no hook
  mechanism. PowerShell loads the hooks through `-NoExit -Command` after
  the user's profile (the same file `--print-shell-integration
  powershell` prints).
- No MSI or Scoop installer in the first port. The portable exe and zip ship
  with each release; the winget manifests are generated from the release
  archive and submitted separately.

## Acceptance

- `cargo test` on the Windows runner runs the pure suites and a real ConPTY
  session, including resize, exit codes and Ctrl-C.
- A window opens and draws the grid, images and chrome through the software
  renderer; a resize and a font change redraw correctly.
- The POSIX suites and the package jobs are unchanged.
- No new dependency in the shipped binary, and every new `unsafe` block is
  in the allow-list and documented.
