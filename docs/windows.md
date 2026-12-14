# Windows port

Status: **in progress**. The build skeleton, the `sys` contract, ConPTY,
memory mappings, the window and software presenter, clipboard and links,
desktop paths and font discovery have landed. Windows CI, the startup and CPU
checks, `sys::dl` and the optional Vulkan surface (workstreams 9–11) remain.
This page is the plan and the contract. Each workstream below lands as its own
pull request, and none of them change the POSIX builds.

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
   POSIX-only today, stubs behind the `sys` contract, and a `windows-latest`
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
   presenters and is not needed by the first port.
4. **ConPTY.** Pairs, spawning, resize, close and reaping:
   `CreatePseudoConsole`, `STARTUPINFOEX` with the pseudo-console attribute,
   `ResizePseudoConsole`, `ClosePseudoConsole`, `GetExitCodeProcess`, and a
   reaper built on `RegisterWaitForSingleObject` or one thread waiting on
   process handles. The child command line, environment block, working
   directory and `argv[0]` are built before spawning, as on POSIX.
5. **Window and software presenter.** winit 0.30 draws the window; softbuffer
   (already a dependency) shows the software frames. `present::x11`,
   `present::wayland` and `app::wayland` are `cfg`'d out. `platform::identify`
   sets an AppUserModelID, and `held_mouse_buttons` keeps returning `None`.
   Our own presenter for Windows can come later if softbuffer's latency is not
   enough.
6. **Clipboard and links.** There is no helper program to spawn, so
   `clipboard.rs` gets a Windows path over `OpenClipboard`,
   `GetClipboardData(CF_UNICODETEXT)` and `SetClipboardData`. Opening a link is
   `ShellExecuteW`, after the same check of what the target resolves to.
7. **Desktop paths.** Config and session files go under `%APPDATA%\poopterm`
   and `%LOCALAPPDATA%\poopterm` through a hand-written
   `SHGetKnownFolderPath`, not `$HOME`. `sys::user::uid`, which names runtime
   files, becomes the user's SID or `GetUserNameW`. `dbus`, `portal`,
   `notifier` and `cgroup*` are `cfg`'d out; notifications and attention
   follow later.
8. **Fonts.** `fonts::roots` hard-codes XDG and macOS paths. Windows scans
   `%WINDIR%\Fonts` and `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, and the
   database cache moves to `%LOCALAPPDATA%\poopterm`.
9. **Startup and CPU.** `cpu_baseline` places its check in `.init_array`,
   which is ELF. On Windows it becomes a CRT initializer in the `.CRT$XI*`
   range, so it still runs before mimalloc's; a check at the top of `main` is not enough,
   because mimalloc's own initializer runs first. `sys::dl` uses
   `LoadLibraryW`/`GetProcAddress`/`FreeLibrary` instead of `dlopen`.
   `.cargo/config.toml` gets the Windows `target_arch = "x86_64"` entry.
10. **GPU (optional).** `gpu::vk` loads `vulkan-1.dll` through the Windows
    loader and builds a `VkWin32SurfaceCreateInfoKHR` from winit's
    `RawWindowHandle::Win32`. `gpu::mtl` and `objc` are `cfg`'d out. Until
    this lands, Windows runs `renderer = "software"`.
11. **CI and tests.** `windows-latest` runs `cargo test`, a release build and
    `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D
    warnings`. The pure suites (`vt`, `inflate`, `fonts`, `width`, `parser`)
    must pass unchanged: they are the differential oracles. Tests that need
    POSIX tools (`zsh`, `bash`, `dbus-daemon`, cgroups, `wl-copy`, `xclip`)
    skip when the program is missing, as they already do.

## Tests for the ConPTY layer

The PTY tests run against a real ConPTY, next to the POSIX ones:

- a window size and console modes, printed by a small console helper through
  `GetConsoleScreenBufferInfo` and `GetConsoleMode`, against the size sent
  with `ResizePseudoConsole`;
- exit codes (`cmd.exe /d /c exit 3`), a killed child, and a closed output
  pipe;
- Ctrl-C as `0x03`, and closing a pane while a program runs;
- a flood through a generated file (`cmd /d /c type`) for backpressure and
  throughput, and the same corpus through the benchmark's PTY stage.

## Non-goals for the first port

- No WSL mode: WSL is a client program inside ConPTY, so it works without
  special code. The port is for native shells.
- No requirement for the GPU; software first.
- No new crates. The Win32 surface is hand-written `extern "system"`
  bindings in `sys/windows/`, with one `unsafe` block per operation and an
  entry in `docs/unsafe.md`, as the PR check requires.
- No PowerShell or `cmd.exe` shell integration in the first port; the POSIX
  hooks stay POSIX, and a PowerShell profile follows.
- No packaging (MSI, winget, Scoop) in the first port.

## Acceptance

- `cargo test` on `windows-latest` runs the pure suites and a real ConPTY
  session, including resize, exit codes and Ctrl-C.
- A window opens and draws the grid, images and chrome through the software
  renderer; a resize and a font change redraw correctly.
- The POSIX suites and the package jobs are unchanged.
- No new dependency in the shipped binary, and every new `unsafe` block is
  in the allow-list and documented.
