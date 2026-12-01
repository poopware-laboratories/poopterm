# Proposal: Poopterm for Android

A terminal for Android phones and tablets built from the iOS port
([`ios.md`](ios.md)): the same terminal core, the same touch and key bar
UI models, and the **same package manager** (`src/pkg`), its index format,
archive format, hosting and port recipes, with only the parts that differ
by operating system kept apart.

Android is closer to Linux than iOS is to macOS. Poopterm already runs on
Linux with Vulkan, so most of the port is packaging, the window and input
glue, and the rules Android sets on executing code an app downloads.

## What Android allows

| | iOS | Android (targetSdk ≥ 29, Play-compatible) |
|---|---|---|
| `fork`, `posix_spawn` | No | Yes |
| PTYs (`posix_openpt`) | No | Yes, inside the app's sandbox |
| `exec` of system programs (`/system/bin/sh`, toybox) | No | Yes |
| `exec` of a file the app wrote (its data directory) | No | **No** (SELinux W^X since Android 10) |
| `exec` of a file in the APK's native library directory | – | Yes (`android:extractNativeLibs="true"`) |
| `dlopen` of a library the app wrote | Only with JIT (StikDebug) | Yes, if it links only NDK-public libraries (check on each Android version, see Risks) |
| GPU | Metal | Vulkan 1.1+ on every device that ships with Android 10 or later |

What this means: on Android, Poopterm keeps its **real PTY path**
(`src/sys/pty.rs`, `src/pty`). Shells and system tools are real processes,
with job control and `SIGWINCH`. The one thing iOS's design is still needed
for is **running code that `pkg` downloaded**. That is what makes the
package manager worth sharing.

## The design

### What carries over

| Part | On Android |
|---|---|
| `src/vt`, `src/parser`, `src/term`, `src/graphics` | Unchanged. |
| `src/gpu/vk` (Vulkan renderer) | Unchanged, apart from a `VK_KHR_android_surface` surface beside Wayland's and X11's. |
| `src/present` (software fallback) | A third presenter: `ANativeWindow_lock`/`unlockAndPost`, like `wl_shm`. |
| `src/fonts` | `/system/fonts`, with fallback order from `/system/etc/fonts.xml` (parsed by our own reader). |
| `src/input/touch.rs`, the key bar, sheets, safe-area insets | Shared with iOS. Already `cfg`-free where possible; the `#[cfg(target_os = "ios")]` gates that are really about "a phone" become `cfg(mobile)` (see below). |
| `src/pty`, `src/sys` | Unchanged: real PTYs, `/system/bin/sh` (mksh) as the default shell, or one installed with `pkg`. |
| `src/inproc` | Not used by default. `POOPTERM_IN_PROCESS` still works, for testing. |
| `src/pkg` | Shared. Only `download.rs` and `root()` get an Android version (below). |
| `src/app` | winit's Android backend (`android-activity`, `NativeActivity`). A small amount of JNI for what winit lacks: showing the soft keyboard, the clipboard, notifications, insets. |

A new `cfg` alias, `mobile = any(target_os = "ios", target_os = "android")`,
set in `build.rs`, covers what only phone systems have (insets reported by
the system). The phone UI itself (key bar, tap to close a sheet, the
on-screen keyboard on a tap) is already decided at run time by
`ui::touch_ui`, for mobile Linux; Android only sets its `phone_os` from
`cfg!(mobile)` instead of `cfg!(target_os = "ios")`. The gates that are about
iOS itself (no processes, `UIKit`, StikDebug) stay `target_os = "ios"`.

### Rust targets and architectures

- `aarch64-linux-android`: phones and tablets; the only target published
  at first.
- `x86_64-linux-android`: the emulator and Chromebooks.
- `armv7-linux-androideabi`: later, for old 32-bit devices, if anyone asks.
  `pkg` already refuses it (`source::platform_of` returns `None`).

Built with the NDK's clang as the linker (`.cargo/config.toml`), API level
26 or newer (AAudio and `ANativeWindow` features we use, and the floor most
apps set today), and linked with `-z max-page-size=16384`. Devices with
16 KB pages (Android 15 and later) need it, and Play has required it since
November 2025.

### Packaging without Gradle

`android/build-apk.sh`, like `ios/bundle-ipa.sh`: `cargo build` for each
ABI, then `aapt2 link` with `android/AndroidManifest.xml` (a
`NativeActivity`, `hasCode="false"`), the native libraries under `lib/<abi>/`,
`zipalign`, `apksigner`. It writes no Java, so the build needs only the NDK
and the build tools. CI builds a debug APK on Linux and runs the unit tests
for `aarch64-linux-android` under the emulator's `x86_64` image, plus
`cargo clippy --target aarch64-linux-android`.

## The package manager, shared

The goal is one `pkg`, one index format, one archive format, one place
packages are published, and one way of porting a program. Each platform
gets its own builds of the programs.

### What is already shared

- `src/pkg/index.rs`: the index, one line per package.
- `src/pkg/tar.rs`, `sha256.rs`, `store.rs`: checking and unpacking an
  archive beside the old version, then swapping it in.
- `src/pkg/source.rs`: the default source is the `packages-index` branch,
  with one index per platform. `platform_of` already names
  `android-aarch64` and `android-x86_64`.
- `ios/packages/release.sh`: already says the Android indexes are published
  beside iOS's.

### What changes

1. **Where packages live.** `pkg::root(home)` becomes per-platform:
   `~/Library/poopterm/packages` on Apple, `$FILES_DIR/packages` on Android
   (the app's `filesDir`, passed in from the activity). `store.rs` does not
   change.
2. **Downloading.** `download.rs` is Foundation-only today. Android gets
   `download_android.rs`: `java.net.HttpURLConnection` through JNI, so it
   uses the system's certificates and proxy, as Foundation does on Apple.
   Same contract (`get(url, limit)`), same HTTPS-only rule, same size
   limit. Linux and the BSDs keep refusing until they have a downloader of
   their own (a follow-up, not part of this port).
3. **How a package's command runs.** This is the part that differs.

   | | iOS | Android |
   |---|---|---|
   | Archive contents | `bin/<cmd>.dylib`, a command library | `bin/<cmd>.so`, a command library |
   | Entry point | `poopterm_entry` (shim) | `poopterm_entry` (same shim, Android flavor) |
   | How it is started | The in-process shell calls it on a thread | **`poopterm-run`**, a real process (below) |
   | Needs | JIT on a device | Nothing |

   **`poopterm-run`** is a small executable shipped in the APK as
   `lib/<abi>/libpoopterm_run.so`, the one place Android lets an app
   execute its own file. `pkg` links each command into
   `$FILES_DIR/packages/bin/<cmd>` as a two-line `#!/system/bin/sh` script
   that runs `poopterm-run <library> "$@"`. `poopterm-run` `dlopen`s the
   library and calls `poopterm_entry` with its arguments. From then on the
   command is an ordinary process: its own PTY foreground group, signals,
   `exit`, pipes, `waitpid`.
4. **The shim.** `ios/commands/poopterm_cmd.h` splits into a common part
   (renaming `main` to `poopterm_main`, the entry point) and a per-platform
   part. On iOS it keeps standing in for `fork`, `exec`, `isatty` and
   termios. On Android almost all of that is real, so the Android part only
   wraps `execve`/`execvp`/`posix_spawn` so that a path into
   `packages/bin` runs through `poopterm-run` (needed because the
   shebang-script trick does not help programs that `exec` directly).
5. **Building ports.** `ios/packages/` becomes `packages/` (with a
   compatibility symlink while scripts and docs move). `cc.sh` takes the
   platform as it takes the SDK today: `iphoneos`, `iphonesimulator`,
   `macosx`, `android-aarch64`, `android-x86_64`. Each port's `build.sh`
   and hand-written `config.h` gain an Android branch where they need one
   (`config.h` values that differ between Darwin and Bionic: `/proc` is
   there, `getloadavg` is not, and so on). Ports that only build for one
   platform say so, and `build.sh` skips them on the other.
6. **Publishing.** `release.sh` takes the platform and publishes
   `android-aarch64-index` beside `ios-index` on the `packages-index`
   branch. The archives go in releases of their own, as iOS's do.
7. **Trust.** The planned Ed25519 signature on each index is one
   implementation for both: same key, same verification in `src/pkg`.

### `pkg` outside the in-process shell

On iOS `pkg` is a shell built-in. On Android the shell is a real one, so
`pkg` must be a command. The Poopterm library answers to it: `poopterm-run`
with no library argument and `argv[0]` of `pkg` runs `src/pkg/command.rs`'s
entry point. `pkg` is a link to it in `packages/bin`, on `$PATH` from the
first launch. The code is the same as the built-in, with standard output
instead of the in-process terminal.

### First ports

The ones already ported for iOS that rely least on Darwin: `jq`, `lua`,
`sqlite3`, `tree`, `nano`, `vim`, `ncurses`, `zstd`, `xz`, `bzip2`, `zip`,
`unzip`, `curl`, `git`, `make`, `figlet`, `sl`, `cmatrix`, `nyancat`,
`lolcat`. `fastfetch` and `cpufetch` need their own Android backends
(`/proc`, `/sys`, `getprop`) instead of the iOS Metal/UIKit files. Base
tools come from the system's toybox, so no coreutils port is needed.

## Outside the Play Store

A build with `targetSdk` 28, for F-Droid or sideloading, can `exec`
anything in its data directory, like Termux. Supporting it costs nothing
in this design: `poopterm-run` still works. That build could also accept
plain executables in archives later, but the index format and command
libraries stay the same, so one package set serves both builds.

## Where it stops

- Programs that need root, `ptrace` of other apps, or raw sockets.
- Background work: Android stops activities it does not show. A foreground
  service with a notification keeps tabs alive ("N sessions running"),
  as Termux does.
- Libraries a package links beyond the NDK's public ones (`libc`, `libm`,
  `libdl`, `liblog`, `libz`, `libandroid`, Vulkan…) must ship inside the
  package. `build.sh` checks with `readelf -d` and fails the build
  otherwise.

## Risks

- **`dlopen` from the data directory.** Android allows it today for apps
  targeting current SDKs, but Play's policy forbids downloading executable
  code for some app categories. A terminal whose purpose is to install
  software is the accepted case (Termux, UserLAnd). If Play refuses it, the
  Play build ships with `pkg` turned off and the F-Droid build is the full
  one. Check this on the oldest and newest supported Android releases
  before step 4.
- **The soft keyboard.** `NativeActivity` has no `InputConnection`, so IME
  composition (CJK, swipe typing) needs a small Java `View`. It would be
  the only Java in the app, kept to an `InputConnection` that forwards
  text to Rust.
- **winit on Android** brings `android-activity` in as a new transitive
  dependency of winit, an exception to "no new crates" that needs agreeing
  on, or our own `ANativeActivity` glue instead (about as much as
  `src/ios_scene.rs`).

## Steps

1. Build for `aarch64-linux-android` with clippy and tests in CI; the
   `mobile` cfg alias; `pkg::root` and `download` per platform (JNI
   downloader with tests against a local HTTPS server).
2. `android/build-apk.sh`: a `NativeActivity` APK with the Vulkan renderer,
   a real PTY and `/system/bin/sh`; touch and the key bar shared with iOS.
3. Soft keyboard (IME `View`), clipboard, insets, notifications, and the
   foreground service.
4. `poopterm-run`, the Android shim, `pkg` as a command; `packages/` moved
   and `cc.sh` with Android targets.
5. The first ports built for `android-aarch64` and published to the
   `packages-index` branch beside iOS's.
6. Ed25519-signed indexes for every platform.
