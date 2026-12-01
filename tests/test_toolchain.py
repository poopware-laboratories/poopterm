"""One compiler everywhere: rust-toolchain.toml pins a dated nightly, and CI,
the packages and the Homebrew formula build with that one, never with
whatever nightly is newest that day."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).parents[1]
TOOLCHAIN = (ROOT / 'rust-toolchain.toml').read_text()
WORKFLOWS = {path.name: path.read_text() for path in (ROOT / '.github/workflows').glob('*.yml')}
BUILDERS = {
    **WORKFLOWS,
    'PKGBUILD': (ROOT / 'packaging/arch/PKGBUILD').read_text(),
    'poopterm.rb': (ROOT / 'Formula/poopterm.rb').read_text(),
}


def channel():
    match = re.search(r'(?m)^channel = "([^"]+)"$', TOOLCHAIN)
    if not match:
        raise AssertionError('rust-toolchain.toml names no channel')
    return match[1]


class Pin(unittest.TestCase):
    def test_the_toolchain_is_a_dated_nightly(self):
        # A bare `nightly` changes every day: CI breaks when nightly does,
        # and a cache built yesterday is rebuilt from scratch today.
        self.assertRegex(channel(), r'^nightly-\d{4}-\d{2}-\d{2}$')

    def test_the_date_is_a_real_day(self):
        year, month, day = map(int, channel().removeprefix('nightly-').split('-'))
        self.assertGreaterEqual(year, 2026)
        self.assertTrue(1 <= month <= 12, month)
        self.assertTrue(1 <= day <= 31, day)

    def test_the_file_holds_only_the_channel(self):
        # Components belong to the jobs that need them: packages would
        # otherwise download clippy and rustfmt for nothing.
        keys = re.findall(r'(?m)^(\w+) =', TOOLCHAIN)
        self.assertEqual(keys, ['channel'])
        self.assertTrue(TOOLCHAIN.startswith('[toolchain]\n'))

    def test_the_channel_lookup_rejects_a_file_without_one(self):
        global TOOLCHAIN
        kept = TOOLCHAIN
        TOOLCHAIN = '[toolchain]\n'
        try:
            with self.assertRaises(AssertionError):
                channel()
        finally:
            TOOLCHAIN = kept


class NoFloatingNightly(unittest.TestCase):
    def test_nothing_overrides_the_pin_with_plus_nightly(self):
        # `cargo +nightly` takes the newest nightly instead of the pinned one.
        for name, text in BUILDERS.items():
            self.assertNotIn('+nightly', text, name)

    def test_nothing_installs_or_runs_a_toolchain_by_the_bare_name(self):
        for name, text in BUILDERS.items():
            self.assertIsNone(re.search(r'(install|run|default-toolchain) nightly\b', text), name)
            self.assertNotRegex(text, r'"(install|run)", "nightly"', name)

    def test_rustup_installs_set_up_no_default_toolchain_of_their_own(self):
        # The containers and the FreeBSD VM install rustup itself; the pinned
        # toolchain is installed from the checkout afterwards.
        for name, text in WORKFLOWS.items():
            for line in re.findall(r'.*rustup\.sh -y.*', text):
                self.assertIn('--default-toolchain none', line, name)


class Installs(unittest.TestCase):
    def test_every_ci_install_reads_the_pin_from_the_checkout(self):
        # `rustup toolchain install` without a name installs the toolchain
        # that rust-toolchain.toml names.
        for name in ['ci.yml', 'claude.yml']:
            installs = re.findall(r'rustup toolchain install[^\n]*', WORKFLOWS[name])
            self.assertTrue(installs, name)
            for install in installs:
                self.assertEqual(install, 'rustup toolchain install --profile minimal', name)

    def test_components_and_targets_are_added_to_the_pin_afterwards(self):
        # rustup 1.29 ignores --component and --target on an install without
        # a name: rustfmt and clippy went missing. `rustup component add` and
        # `rustup target add` act on the pinned toolchain.
        for name, text in WORKFLOWS.items():
            for line in re.findall(r'rustup toolchain install.*', text):
                self.assertNotIn('--component', line, name)
                self.assertNotIn('--target', line, name)
        ci = WORKFLOWS['ci.yml']
        for added in ['rustup component add rustfmt clippy', 'rustup target add x86_64-unknown-freebsd',
                      'rustup component add clippy', 'rustup target add aarch64-apple-ios',
                      'rustup component add llvm-tools']:
            self.assertIn(added, ci)
        self.assertIn('rustup component add rustfmt clippy', WORKFLOWS['claude.yml'])

    def test_each_addition_follows_its_install(self):
        for name, text in WORKFLOWS.items():
            for match in re.finditer(r'rustup (component|target) add', text):
                before = text[:match.start()]
                self.assertIn('rustup toolchain install --profile minimal', before[-200:], name)

    def test_the_pkgbuild_builds_with_the_tags_own_pin(self):
        pkgbuild = BUILDERS['PKGBUILD']
        prepare = pkgbuild.split('prepare() {', 1)[1].split('\n}', 1)[0]
        self.assertLess(prepare.index('cd "$pkgname"'), prepare.index('rustup toolchain install --profile minimal\n'))
        self.assertTrue(prepare.endswith('\n\tcargo fetch --locked'), prepare)
        build = pkgbuild.split('build() {', 1)[1].split('\n}', 1)[0]
        self.assertTrue(build.endswith('\n\tsh scripts/build.sh --release --frozen'), build)

    def test_the_formula_reads_the_channel_its_tag_pins(self):
        formula = BUILDERS['poopterm.rb']
        pattern = re.search(r'\.read\[/(.+)/, 1\]', formula)
        self.assertIsNotNone(pattern, 'the formula does not read rust-toolchain.toml')
        self.assertIn('(buildpath/"rust-toolchain.toml").read[', formula)
        # The Ruby pattern finds the channel in this file and in a tag's
        # older, unpinned one.
        ruby = pattern[1].replace('^', '(?m)^', 1)
        self.assertEqual(re.search(ruby, TOOLCHAIN)[1], channel())
        self.assertEqual(re.search(ruby, '[toolchain]\nchannel = "nightly"\n')[1], 'nightly')
        self.assertIn('system "rustup", "toolchain", "install", toolchain, "--profile", "minimal"', formula)
        self.assertIn('system "rustup", "run", toolchain, "cargo", "build", "--release", "--locked"', formula)

    def test_the_formula_reads_the_channel_before_it_installs(self):
        formula = BUILDERS['poopterm.rb']
        self.assertLess(formula.index('toolchain = '), formula.index('"toolchain", "install"'))


if __name__ == '__main__':
    unittest.main()
