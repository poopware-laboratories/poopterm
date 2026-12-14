# `nix develop`: the pinned nightly with clippy, rustfmt, rust-analyzer and
# the FreeBSD and macOS targets AGENTS.md checks with clippy, and the tools
# the checks and scripts run.
{
  pkgs,
  toolchain,
  package,
}:
pkgs.mkShell {
  packages = [
    toolchain
    pkgs.pkg-config
    # tic, for the terminfo tests and scripts/install.sh.
    pkgs.ncurses
    # glslc, for scripts/shaders.sh.
    pkgs.shaderc
    # The Python suite (tests/parallel.py) and scripts/pr_check.py.
    pkgs.python3
    # The Makefile, which the Python suite runs too.
    pkgs.gnumake
    # The lint job: shell scripts, Python and workflows.
    pkgs.shellcheck
    pkgs.ruff
    pkgs.actionlint
    pkgs.nixfmt
    # The shell integration tests run nushell, and skip without it.
    pkgs.nushell
  ];

  # cargo run and the tests open the display libraries the package puts on
  # its run path; a debug build has no such run path.
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath package.passthru.runtimeLibraries;
}
