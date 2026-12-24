"""The Nix flake builds with the pinned nightly, from files it is given, and
CI requires it: pin the parts that break silently when something moves."""
import datetime
import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
LOCK = json.loads((ROOT / 'flake.lock').read_text())
PACKAGE = (ROOT / 'nix/package.nix').read_text()
FLAKE = (ROOT / 'flake.nix').read_text()
CI = (ROOT / '.github/workflows/ci.yml').read_text()
UPDATE = (ROOT / '.github/workflows/flake-update.yml').read_text()
INSTALL = (ROOT / 'scripts/install.sh').read_text()


def pinned_nightly():
    """The date rust-toolchain.toml pins, as a date."""
    channel = re.search(r'(?m)^channel = "nightly-(\d{4}-\d{2}-\d{2})"$',
                        (ROOT / 'rust-toolchain.toml').read_text())
    return datetime.date.fromisoformat(channel[1])


def locked_day(name):
    """The UTC day of the commit flake.lock pins for the input `name`."""
    node = LOCK['nodes'][LOCK['nodes']['root']['inputs'][name]]
    return datetime.datetime.fromtimestamp(node['locked']['lastModified'], datetime.UTC).date()


def fileset(text):
    """The paths, relative to the repository, that the package's source holds."""
    block = re.search(r'fileset = lib\.fileset\.unions \[(.*?)\];', text, re.DOTALL)
    if not block:
        raise AssertionError('no fileset in nix/package.nix')
    return [path.removeprefix('../') for path in block[1].split()]


def covered(path, entries):
    """Whether `path` is one of `entries` or lies inside one of them."""
    return any(path == entry or path.startswith(entry + '/') for entry in entries)


def install_reads(text):
    """The repository files scripts/install.sh reads, as `$root/...` paths;
    build outputs under target/ are not sources."""
    paths = {match.split('$', 1)[0].rstrip('/') for match in re.findall(r'\$root/([\w./-]+)', text)}
    return sorted(path for path in paths if not path.startswith('target/'))


class Toolchain(unittest.TestCase):
    def test_the_flake_reads_the_pin_rather_than_naming_its_own(self):
        self.assertIn('lib.importTOML ./rust-toolchain.toml', FLAKE)
        self.assertNotRegex(FLAKE, r'\d{4}-\d{2}-\d{2}')

    def test_the_locked_rust_overlay_knows_the_pinned_nightly(self):
        # rust-overlay lists a nightly from the day after its date at the
        # earliest: moving the pin past the lock fails every Nix build.
        # Move it with `nix flake update rust-overlay`.
        self.assertGreater(locked_day('rust-overlay'), pinned_nightly())

    def test_the_lock_day_is_read_from_the_named_input(self):
        with self.assertRaises(KeyError):
            locked_day('no-such-input')

    def test_rust_overlay_builds_against_the_locked_nixpkgs(self):
        overlay = LOCK['nodes'][LOCK['nodes']['root']['inputs']['rust-overlay']]
        self.assertEqual(overlay['inputs']['nixpkgs'], ['nixpkgs'])


class Package(unittest.TestCase):
    def test_the_version_comes_from_cargo_toml(self):
        # Releases bump Cargo.toml only; a version written here would lag.
        self.assertIn('lib.importTOML ../Cargo.toml', PACKAGE)
        self.assertIn('inherit (manifest.package) version;', PACKAGE)
        self.assertNotRegex(PACKAGE, r'version = "\d')

    def test_the_crates_come_from_cargo_lock_without_a_hash(self):
        self.assertIn('cargoLock.lockFile = ../Cargo.lock;', PACKAGE)
        self.assertNotIn('cargoHash', PACKAGE)

    def test_the_source_holds_every_file_install_sh_reads(self):
        reads = install_reads(INSTALL)
        self.assertIn('packaging/poopterm.desktop', reads)
        self.assertIn('assets/icon.linux', reads)
        entries = fileset(PACKAGE)
        for path in reads:
            self.assertTrue(covered(path, entries), path)

    def test_the_source_holds_what_the_build_pgo_and_checks_read(self):
        entries = fileset(PACKAGE)
        for path in ['Cargo.toml', 'Cargo.lock', 'build.rs', 'build/codename.rs', '.cargo/config.toml',
                     'src/main.rs', 'scripts/install.sh', 'scripts/pgo.py', 'scripts/llvm_tools.py', 'scripts/window_training.py',
                     'scripts/build.sh',
                     # checks.rustfmt formats with hard tabs only with it.
                     'rustfmt.toml']:
            self.assertTrue(covered(path, entries), path)
            self.assertTrue((ROOT / path).exists(), path)

    def test_coverage_needs_a_whole_path_component(self):
        self.assertTrue(covered('src/main.rs', ['src']))
        self.assertFalse(covered('srcs/main.rs', ['src']))
        self.assertFalse(covered('scripts/pgo.py', ['scripts/install.sh']))

    def test_install_reads_are_cut_at_the_first_variable(self):
        text = 'cp "$root/assets/icon.linux/${icon#*:}.png" "$root/terminfo/x.terminfo"'
        self.assertEqual(install_reads(text), ['assets/icon.linux', 'terminfo/x.terminfo'])

    def test_install_reads_leave_out_build_outputs(self):
        self.assertEqual(install_reads('binary=${POOPTERM_BIN:-$root/target/release/poopterm}'), [])

    def test_the_display_libraries_go_on_the_run_path_after_fixup(self):
        # fixupPhase shrinks the run path to what the binary links; dlopen'd
        # libraries are not linked, so they are added after it.
        fixup = PACKAGE.split('postFixup', 1)[1]
        self.assertIn('patchelf --add-rpath', fixup)
        for library in ['vulkan-loader', 'wayland', 'libxkbcommon', 'libx11', 'libxcb']:
            self.assertRegex(PACKAGE, rf'(?m)^    {library}$', library)

    def test_a_failed_pgo_step_fails_the_build_instead_of_falling_back(self):
        # `pgo.py dist` ships a plain build when PGO fails; the package
        # runs the steps itself so it never ships less than it says.
        self.assertNotIn('pgo.py dist', PACKAGE.replace('`pgo.py dist`', ''))
        self.assertIn('python3 scripts/pgo.py all', PACKAGE)
        self.assertIn('python3 scripts/pgo.py bolt', PACKAGE)


class Workflows(unittest.TestCase):
    def test_ci_passed_waits_for_the_nix_job(self):
        needs = re.search(r'(?m)^    needs: \[(.*)\]$', CI.split('\n  ci-passed:\n', 1)[1])[1]
        self.assertIn('nix', [name.strip() for name in needs.split(',')])

    def test_ci_builds_on_both_linux_architectures(self):
        nix = CI.split('\n  nix:\n', 1)[1].split('\n  lint:\n', 1)[0]
        self.assertIn('runner: [ubuntu-26.04, ubuntu-26.04-arm]', nix)

    def test_a_pull_request_that_leaves_the_build_alone_skips_only_the_pgo_package(self):
        nix = CI.split('\n  nix:\n', 1)[1].split('\n  lint:\n', 1)[0]
        listed = re.search(r'for check in (.*); do', nix)[1].split()
        checks = (ROOT / 'nix/checks.nix').read_text()
        # Every check there is, so a new one is not forgotten here.
        self.assertEqual(sorted(listed), sorted(set(re.findall(r'(?m)^  (\w+) =\s+(?:cargoCheck|pkgs\.runCommand)', checks))))
        self.assertIn("steps.changed.outputs.full == 'true' && 'poopterm' || 'poopterm-plain'", nix)
        self.assertIn("if: steps.changed.outputs.full == 'true'\n        run: nix flake check -L", nix)

    def test_ci_never_updates_the_lock_while_checking(self):
        for command in re.findall(r'(?m)^ +(?:run: )?(nix (?:flake check|build)\b.*)$', CI):
            self.assertIn('--no-update-lock-file', command)

    def test_the_weekly_update_checks_before_it_opens_a_pull_request(self):
        update = UPDATE.index('run: nix flake update')
        check = UPDATE.index('run: nix flake check')
        opened = UPDATE.index('create-pull-request@')
        self.assertLess(update, check)
        self.assertLess(check, opened)

    def test_the_weekly_update_commits_only_the_lock_with_a_conventional_title(self):
        self.assertIn('add-paths: flake.lock', UPDATE)
        self.assertIn('title: "build(nix): update flake.lock"', UPDATE)


if __name__ == '__main__':
    unittest.main()
