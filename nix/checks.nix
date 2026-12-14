# What `nix flake check` builds: the package (with its install check), the
# test suite, clippy, rustfmt and the formatting of the Nix files.
{
  pkgs,
  package,
  # The pinned nightly with clippy and rustfmt.
  toolchain,
}:
let
  inherit (pkgs) lib;
  # The package's crates, with the build and install steps replaced: each
  # check runs one cargo command over the vendored crates. The source is
  # the whole tracked tree, not the package's: the tests read the docs,
  # the Python tests and more (include_str!, fixtures).
  cargoCheck =
    name: nativeBuildInputs: command:
    package.overrideAttrs (old: {
      pname = "poopterm-${name}";
      src = lib.cleanSource ../.;
      # First on PATH, ahead of the package's minimal toolchain.
      nativeBuildInputs = [ toolchain ] ++ old.nativeBuildInputs ++ nativeBuildInputs;
      dontCargoBuild = true;
      buildPhase = ''
        runHook preBuild
        ${command}
        runHook postBuild
      '';
      doCheck = false;
      dontCargoInstall = true;
      installPhase = "touch $out";
      dontFixup = true;
      doInstallCheck = false;
    });
in
{
  inherit package;

  # The `fast` profile: release speed for the tests that need it, without
  # the release profile's fat LTO. The tests compile terminfo with tic and
  # spawn shells in a PTY; the memory benchmark's tests compare with ps, and
  # the command-line tests run poopterm without a terminal through setsid.
  #
  # Three tests need what only a regular system has, and run in CI's other
  # jobs: two run commands through PATH=/bin:/usr/bin, which in the sandbox
  # holds sh alone; and in the sandbox's PID namespace the build itself is
  # PID 1, which it may signal.
  tests =
    cargoCheck "tests"
      [
        pkgs.bashInteractive
        pkgs.nushell
        pkgs.procps
        pkgs.util-linux
      ]
      ''
        export HOME="$TMPDIR/home"
        mkdir -p "$HOME"
        cargo test --profile fast --frozen -j "$NIX_BUILD_CORES" -- \
          --skip pty::tests::a_shell_named_without_a_path_is_found_in_the_tabs_path \
          --skip sys::spawn::tests::a_script_in_the_commands_path_runs_with_its_arguments \
          --skip sys::process::tests::a_process_we_may_not_signal_does_not_count_as_existing
      '';

  clippy = cargoCheck "clippy" [ ] ''
    cargo clippy --frozen --all-targets -j "$NIX_BUILD_CORES" -- -D warnings
  '';

  rustfmt = cargoCheck "rustfmt" [ ] ''
    cargo fmt --check
  '';

  nixfmt = pkgs.runCommandLocal "poopterm-nixfmt" { nativeBuildInputs = [ pkgs.nixfmt ]; } ''
    nixfmt --check ${
      lib.escapeShellArgs [
        ../flake.nix
        ./package.nix
        ./checks.nix
        ./shell.nix
      ]
    }
    touch $out
  '';
}
