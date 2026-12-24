# Poopterm's Nix package, called by flake.nix with the pinned nightly.
#
# Built from Cargo.lock, so no vendor hash needs bumping; installed by
# scripts/install.sh like every other package (desktop entry, icons, the
# terminfo entry). winit and our own presenters and renderer dlopen the
# display libraries at run time, and NixOS has no global library path, so
# they go on the binary's run path.
#
# By default it ships what the releases ship: the release profile's fat LTO,
# then scripts/pgo.py trains an instrumented build on the benchmark corpus
# (headless, so it runs in the sandbox), rebuilds it with the profile and,
# with llvm-bolt, lays it out again. `enablePgo = false` is the plain release
# build, quicker for development; `enableBolt = false` stops after PGO.
{
  lib,
  stdenv,
  makeRustPlatform,
  # The pinned nightly; PGO needs its llvm-tools (llvm-profdata).
  toolchain,
  enablePgo ? true,
  enableBolt ? enablePgo,
  llvmPackages,
  ncurses,
  patchelf,
  python3,
  vulkan-loader,
  wayland,
  libxkbcommon,
  libx11,
  libxcb,
  libxcursor,
  libxi,
  libxrandr,
}:
let
  rustPlatform = makeRustPlatform {
    cargo = toolchain;
    rustc = toolchain;
  };
  manifest = lib.importTOML ../Cargo.toml;
  # Loaded with dlopen, never linked: Vulkan (src/gpu/vk), Wayland
  # (winit, src/present/wayland), X11 and XCB (winit, src/present/x11),
  # and xkbcommon for keyboards on both.
  runtimeLibraries = [
    vulkan-loader
    wayland
    libxkbcommon
    libx11
    libxcb
    libxcursor
    libxi
    libxrandr
  ];
  # scripts/pgo.py's outputs; the plain build is cargo's own.
  binary =
    if enableBolt then
      "target/pgo/bolt/poopterm"
    else if enablePgo then
      "target/pgo/optimized/${stdenv.hostPlatform.rust.rustcTarget}/release/poopterm"
    else
      "target/${stdenv.hostPlatform.rust.cargoShortTarget}/release/poopterm";
in
assert lib.assertMsg (
  enableBolt -> enablePgo
) "poopterm: BOLT lays out the PGO build; it needs enablePgo = true";
rustPlatform.buildRustPackage {
  pname = manifest.package.name;
  inherit (manifest.package) version;

  # Only what the build reads: edits to docs, CI or packaging for other
  # systems keep the same derivation.
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      # For checks.rustfmt: hard tabs, width 100.
      ../rustfmt.toml
      ../build.rs
      ../build
      ../.cargo
      ../src
      ../assets
      ../shaders
      ../shell-integration
      ../terminfo
      ../packaging/poopterm.desktop
      ../scripts/install.sh
      ../scripts/pgo.py
      ../scripts/llvm_tools.py
      ../scripts/window_training.py
      ../scripts/build.sh
      ../LICENSE
      ../THIRD_PARTY_NOTICES
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  # tic compiles the terminfo entry in scripts/install.sh.
  nativeBuildInputs = [
    ncurses
    patchelf
  ]
  ++ lib.optional enablePgo python3
  ++ lib.optional enableBolt llvmPackages.bolt;

  # Each step on its own rather than `pgo.py dist`, which falls back to a
  # plain build when one fails: here a failure fails the build, so the
  # package never ships less optimized than it says.
  buildPhase = lib.optionalString enablePgo ''
    runHook preBuild
    # The benchmark reads the configuration and writes the font cache.
    export HOME="$TMPDIR/home" XDG_CACHE_HOME="$TMPDIR/cache"
    mkdir -p "$HOME"
    # Never tuned to the builder's CPU: the x86-64-v2 baseline, as releases.
    export POOPTERM_PORTABLE=1
    python3 scripts/pgo.py all
    ${lib.optionalString enableBolt "python3 scripts/pgo.py bolt"}
    runHook postBuild
  '';
  dontCargoBuild = enablePgo;

  # The suite runs in checks.tests, in the quick `fast` profile; the
  # release profile's fat LTO would build every test binary again here.
  doCheck = false;

  # scripts/install.sh installs the binary with everything else.
  dontCargoInstall = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out"
    PREFIX="$out" DESTDIR= \
      POOPTERM_BIN="${binary}" \
      sh scripts/install.sh --no-build
    install -Dm644 LICENSE "$out/share/licenses/poopterm/LICENSE"
    install -Dm644 THIRD_PARTY_NOTICES "$out/share/doc/poopterm/THIRD_PARTY_NOTICES"
    runHook postInstall
  '';

  # After fixupPhase's shrinking of the run path, which would drop these:
  # nothing in the binary names them as needed.
  postFixup = ''
    patchelf --add-rpath "${lib.makeLibraryPath runtimeLibraries}" "$out/bin/poopterm"
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    "$out/bin/poopterm" --version | grep -qx "poopterm ${manifest.package.version}"
    test -f "$out/share/terminfo/x/xterm-poopterm"
    grep -qx "Exec=$out/bin/poopterm" "$out/share/applications/poopterm.desktop"
    runHook postInstallCheck
  '';

  passthru = {
    inherit
      runtimeLibraries
      toolchain
      enablePgo
      enableBolt
      ;
  };

  meta = {
    description = "Hardware-accelerated terminal emulator";
    homepage = "https://github.com/poopware-laboratories/poopterm";
    changelog = "https://github.com/poopware-laboratories/poopterm/blob/main/CHANGELOG.md";
    license = lib.licenses.agpl3Plus;
    mainProgram = "poopterm";
    platforms = lib.platforms.linux;
  };
}
