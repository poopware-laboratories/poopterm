# Poopterm as a Nix flake: the package, an overlay, an app, a development
# shell and the checks CI runs (`nix flake check`).
#
#   nix run github:poopware-laboratories/poopterm
#   nix profile install github:poopware-laboratories/poopterm
#   nix develop            # the pinned nightly, the display libraries, the CI tools
#
# The compiler is the dated nightly rust-toolchain.toml pins, from
# rust-overlay; moving the pin needs a rust-overlay new enough to know the
# date (`nix flake update rust-overlay`). The version is read from
# Cargo.toml and the crates from Cargo.lock, so releases change nothing here.
{
  description = "Poopterm, a hardware-accelerated terminal emulator";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      inherit (nixpkgs) lib;
      # Linux only: the macOS build is an app bundle with a Metal
      # renderer, packaged by the Homebrew formula.
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forEachSystem =
        f:
        lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
      # The pinned nightly: rust-toolchain.toml names `nightly-YYYY-MM-DD`.
      nightly = lib.removePrefix "nightly-" (lib.importTOML ./rust-toolchain.toml).toolchain.channel;
      # The package needs rustc and cargo, and llvm-profdata for PGO.
      toolchainFor =
        pkgs: pkgs.rust-bin.nightly.${nightly}.minimal.override { extensions = [ "llvm-tools" ]; };
      # The checks and development: clippy and rustfmt too.
      fullToolchainFor =
        pkgs:
        pkgs.rust-bin.nightly.${nightly}.minimal.override {
          extensions = [
            "clippy"
            "rustfmt"
          ];
        };
      packageFor =
        pkgs:
        pkgs.callPackage ./nix/package.nix {
          toolchain = toolchainFor pkgs;
        };
    in
    {
      packages = forEachSystem (pkgs: rec {
        poopterm = packageFor pkgs;
        # The plain release build (fat LTO, no PGO or BOLT): one build
        # instead of the default's three builds and two training runs.
        poopterm-plain = poopterm.override { enablePgo = false; };
        default = poopterm;
      });

      # Adds `poopterm` to a nixpkgs, built with the pinned nightly
      # whatever overlays that nixpkgs already has.
      overlays.default =
        final: prev:
        let
          pkgs = prev.extend rust-overlay.overlays.default;
        in
        {
          poopterm = packageFor pkgs;
        };

      apps = forEachSystem (pkgs: rec {
        poopterm = {
          type = "app";
          program = lib.getExe self.packages.${pkgs.stdenv.hostPlatform.system}.poopterm;
          meta.description = "Run Poopterm";
        };
        default = poopterm;
      });

      devShells = forEachSystem (pkgs: {
        default = import ./nix/shell.nix {
          inherit pkgs;
          toolchain = (fullToolchainFor pkgs).override {
            extensions = [
              "rust-src"
              "rust-analyzer"
              "clippy"
              "rustfmt"
              "llvm-tools"
            ];
            targets = [
              "x86_64-unknown-freebsd"
              "aarch64-apple-darwin"
            ];
          };
          package = self.packages.${pkgs.stdenv.hostPlatform.system}.poopterm;
        };
      });

      checks = forEachSystem (
        pkgs:
        import ./nix/checks.nix {
          inherit pkgs;
          toolchain = fullToolchainFor pkgs;
          package = self.packages.${pkgs.stdenv.hostPlatform.system}.poopterm;
        }
      );

      formatter = forEachSystem (pkgs: pkgs.nixfmt);
    };
}
