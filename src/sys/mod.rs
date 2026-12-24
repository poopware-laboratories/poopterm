//! Safe wrappers over the operating system calls that `std` lacks: the one
//! place outside the C bindings (`gpu::vk`, `present::x11`, …) where calls
//! into the kernel are written, so the rest of the program stays safe code.
//!
//! The PTY and process modules have one implementation per platform: POSIX
//! `fork`/`exec` and a PTY pair on Unix, ConPTY and `CreateProcessW` on
//! Windows. Everything else here is either shared or Unix-only, except
//! `dl`, which has one implementation per platform too.
#[cfg(unix)]
pub(crate) mod command;
#[cfg(windows)]
pub(crate) mod console;
#[cfg(unix)]
pub(crate) mod dl;
#[cfg(windows)]
#[path = "dl_windows.rs"]
pub(crate) mod dl;
#[cfg(unix)]
pub(crate) mod exits;
#[cfg(unix)]
pub(crate) mod fd;
#[cfg(target_vendor = "apple")]
pub(crate) mod jit;
#[cfg(windows)]
pub(crate) mod known_folder;
#[cfg_attr(
	all(target_vendor = "apple", not(test)),
	expect(dead_code, reason = "no window buffers")
)]
#[cfg(unix)]
pub(crate) mod mem;
pub(crate) mod process;
#[cfg(unix)]
pub(crate) mod pty;
#[cfg(windows)]
#[path = "pty_windows.rs"]
pub(crate) mod pty;
#[cfg(unix)]
pub(crate) mod retry;
#[cfg(unix)]
pub(crate) mod signal;
#[cfg(unix)]
pub(crate) mod spawn;
#[cfg(windows)]
#[path = "spawn_windows.rs"]
pub(crate) mod spawn;
#[cfg(unix)]
pub(crate) mod sshd;
#[cfg(unix)]
pub(crate) mod termios;
pub(crate) mod user;
