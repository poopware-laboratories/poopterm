"""What each system's build can do, the flags it gets, and the LLVM tools it
finds. Only RealTools starts real ones, so the rest runs on every system."""
import os
import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
import llvm_tools  # noqa: E402 -- scripts/ is not a package
from llvm_tools import BuildError  # noqa: E402

LINUX = 'x86_64-unknown-linux-gnu'
MACOS = 'aarch64-apple-darwin'
FREEBSD = 'x86_64-unknown-freebsd'
WINDOWS = 'x86_64-pc-windows-msvc'
V2 = '-Ctarget-feature=+sse3,+ssse3,+sse4.1,+sse4.2,+popcnt,+cmpxchg16b'
RUSTC = '''rustc 1.102.0-nightly (3839a756d 2026-12-08)
binary: rustc
host: {host}
release: 1.102.0-nightly
LLVM version: 23.1.7
'''
READOBJ = {
    'bolted': 'File: a\nFormat: elf64-x86-64\nArch: x86_64\nSections [\n  Section {\n    Name:  (0)\n  }\n'
              '    Name: .text (203)\n    Name: .text.cold (209)\n    Name: .note.bolt_info (369)\n',
    'optimized': 'Format: elf64-x86-64\nArch: x86_64\n    Name: .text (1)\n    Name: .rela.text (2)\n'
                 '    Name: .symtab (3)\n    Name: .debug_info (4)\n',
    'macos': 'Format: Mach-O arm64\nArch: aarch64\n    Name: __text (5F 5F 74 65)\n',
    'windows': 'Format: COFF-x86-64\nArch: x86_64\n    Name: .text (2E 74 65)\n',
}


class Running(unittest.TestCase):
    """The one function that starts real programs, with this Python as one."""

    def script(self, text, **kwargs):
        return llvm_tools.run([sys.executable, '-c', text], **kwargs)

    def test_it_returns_what_the_program_printed(self):
        self.assertEqual(self.script('print("made")').strip(), 'made')

    def test_a_failure_is_a_build_error_with_the_status(self):
        with self.assertRaisesRegex(BuildError, r'failed \(exit status 3\)'):
            self.script('raise SystemExit(3)')

    def test_a_program_that_is_not_there_is_a_build_error(self):
        with self.assertRaisesRegex(BuildError, 'no-such-tool'):
            llvm_tools.run(['no-such-tool'])

    def test_a_log_gets_both_streams_and_the_caller_nothing(self):
        with tempfile.TemporaryFile('w+') as log:
            self.assertEqual(self.script('import sys; print("out"); print("err", file=sys.stderr)', log=log), '')
            log.seek(0)
            self.assertEqual(sorted(log.read().split()), ['err', 'out'])

    def test_the_environment_is_the_one_given(self):
        env = dict(os.environ, POOPTERM_TEST='a b')
        self.assertEqual(self.script('import os; print(os.environ["POOPTERM_TEST"])', env=env).strip(), 'a b')

    def test_output_that_is_not_utf_8_does_not_stop_a_build(self):
        self.assertIn('ok', self.script('import sys; sys.stdout.buffer.write(b"\\xff ok")'))


class Targets(unittest.TestCase):
    def test_each_supported_system_is_told_apart(self):
        for target, system, form in [
                (LINUX, 'linux', 'elf'), ('aarch64-unknown-linux-gnu', 'linux', 'elf'),
                ('x86_64-unknown-linux-musl', 'linux', 'elf'), (MACOS, 'macos', 'mach-o'),
                (FREEBSD, 'freebsd', 'elf'), (WINDOWS, 'windows', 'coff')]:
            with self.subTest(target):
                found = llvm_tools.Target(target)
                self.assertEqual((found.system, found.format), (system, form))

    def test_a_system_we_do_not_support_is_refused_by_name(self):
        with self.assertRaisesRegex(BuildError, 'sparc-sun-solaris'):
            llvm_tools.Target('sparc-sun-solaris')

    def test_only_64_bit_linux_can_use_bolt(self):
        for target, bolt in [(LINUX, True), ('aarch64-unknown-linux-gnu', True),
                             ('armv7-unknown-linux-gnueabihf', False), ('i686-unknown-linux-gnu', False),
                             (MACOS, False), ('x86_64-apple-darwin', False), (FREEBSD, False),
                             ('aarch64-unknown-freebsd', False), (WINDOWS, False)]:
            with self.subTest(target):
                self.assertEqual(llvm_tools.Target(target).bolt, bolt)

    def test_only_windows_binaries_have_an_extension(self):
        self.assertEqual(llvm_tools.Target(WINDOWS).binary, 'poopterm.exe')
        for target in [LINUX, MACOS, FREEBSD]:
            self.assertEqual(llvm_tools.Target(target).binary, 'poopterm')


class Tuning(unittest.TestCase):
    def tuning(self, target, shipping=False, **env):
        return llvm_tools.tuning(env, llvm_tools.Target(target), shipping)

    def test_local_macos_builds_are_native_and_others_portable(self):
        self.assertEqual(self.tuning(MACOS), 'native')
        for target in [LINUX, FREEBSD, WINDOWS]:
            self.assertEqual(self.tuning(target), 'portable', target)

    def test_what_ships_is_portable_unless_asked_otherwise(self):
        self.assertEqual(self.tuning(MACOS, shipping=True), 'portable')
        # `make pgo-install` says 0: a local build, so the system's default.
        self.assertEqual(self.tuning(MACOS, shipping=True, POOPTERM_PORTABLE='0'), 'native')
        self.assertEqual(self.tuning(LINUX, shipping=True, POOPTERM_PORTABLE='0'), 'portable')

    def test_native_is_there_for_the_asking_everywhere(self):
        for target in [LINUX, MACOS, FREEBSD, WINDOWS]:
            self.assertEqual(self.tuning(target, shipping=True, TUNE='native'), 'native', target)

    def test_portable_always_wins(self):
        for target in [LINUX, MACOS]:
            self.assertEqual(self.tuning(target, TUNE='native', POOPTERM_PORTABLE='1'), 'portable')
        self.assertEqual(self.tuning(MACOS, TUNE='portable', POOPTERM_PORTABLE='0'), 'portable')

    def test_ci_and_staged_macos_builds_stay_portable(self):
        self.assertEqual(self.tuning(MACOS, CI='true'), 'portable')
        self.assertEqual(self.tuning(MACOS, DESTDIR='/tmp/stage'), 'portable')
        # What make passes when neither is set.
        self.assertEqual(self.tuning(MACOS, CI='', DESTDIR='', TUNE=''), 'native')

    def test_a_misspelled_choice_is_an_error_not_a_default(self):
        with self.assertRaisesRegex(BuildError, "TUNE is 'nativ'; use native or portable"):
            self.tuning(LINUX, TUNE='nativ')


class Flags(unittest.TestCase):
    def flags(self, target, level='portable', extra=(), **env):
        return llvm_tools.rustflags(env, llvm_tools.Target(target), level, extra)

    def test_portable_x86_64_builds_name_the_v2_features(self):
        for target in [LINUX, FREEBSD, WINDOWS, 'x86_64-apple-darwin']:
            self.assertEqual(self.flags(target), [V2], target)
        self.assertEqual(self.flags(MACOS), [])

    def test_the_features_are_those_of_the_cargo_config_and_build_sh(self):
        # These flags replace .cargo/config.toml's, as build.sh's do.
        self.assertIn(V2, (ROOT / 'scripts/build.sh').read_text())
        [features] = re.findall(r'"(target-feature=\+sse3[^"]*)"', (ROOT / '.cargo/config.toml').read_text())
        self.assertEqual(f'-C{features}', V2)

    def test_native_builds_name_the_cpu_and_nothing_else(self):
        for target in [LINUX, MACOS, WINDOWS]:
            self.assertEqual(self.flags(target, 'native'), ['-Ctarget-cpu=native'])

    def test_musl_builds_stay_dynamically_linked(self):
        # A static binary cannot dlopen the display libraries.
        self.assertEqual(self.flags('aarch64-unknown-linux-musl'), ['-Ctarget-feature=-crt-static'])
        self.assertEqual(self.flags('x86_64-unknown-linux-musl', 'native'),
                         ['-Ctarget-cpu=native', '-Ctarget-feature=-crt-static'])

    def test_flags_from_the_environment_are_kept_in_either_form(self):
        self.assertEqual(self.flags(MACOS, extra=['-Cx=1'], RUSTFLAGS='-Cdebuginfo=1  -Cy=2'),
                         ['-Cdebuginfo=1', '-Cy=2', '-Cx=1'])
        # Cargo reads the encoded form first and then ignores RUSTFLAGS.
        self.assertEqual(self.flags(MACOS, extra=['-Cx=1'], RUSTFLAGS='-Cignored',
                                    CARGO_ENCODED_RUSTFLAGS='--cfg\x1fname="a b"'),
                         ['--cfg', 'name="a b"', '-Cx=1'])
        self.assertEqual(self.flags(MACOS, CARGO_ENCODED_RUSTFLAGS='', RUSTFLAGS='-Cignored'), [])

    def test_an_explicit_cpu_replaces_ours(self):
        for level in ['native', 'portable']:
            self.assertEqual(self.flags(LINUX, level, RUSTFLAGS='-Ctarget-cpu=x86-64'), ['-Ctarget-cpu=x86-64'])
            self.assertEqual(self.flags(LINUX, level, RUSTFLAGS='-C target-cpu=znver3'), ['-C', 'target-cpu=znver3'])

    def test_an_extra_flag_may_hold_spaces(self):
        flag = '-Cprofile-use=/home/me/my code/merged.profdata'
        self.assertEqual(self.flags(LINUX, extra=[flag]), [V2, flag])


class FakeToolchain(unittest.TestCase):
    """A toolchain whose programs are looked up on a real, temporary disk,
    and whose output is made up."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.outputs, self.calls = {}, []
        self.bolt_version = '23.1.7'

    def program(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('')
        path.chmod(0o755)
        return path

    def run_tool(self, args, **_):
        self.calls.append([str(arg) for arg in args])
        name = Path(args[0]).stem
        if name == 'rustc':
            return RUSTC.format(host=self.host) if args[1] == '-vV' else f'{self.root}/sysroot\n'
        if name == 'llvm-readobj' and args[1] != '--version':
            return self.outputs[Path(args[-1]).name]
        if args[1] == '--version':
            version = self.bolt_version if 'bolt' in name else '23.1.7-rust-1.102.0-nightly'
            return f'LLVM (http://llvm.org/):\n  LLVM version {version}\n  Optimized build.\n'
        raise AssertionError(args)

    def tools(self, host=LINUX, components=tuple(llvm_tools.COMPONENTS), path=(), **env):
        self.host = host
        suffix = '.exe' if 'windows' in host else ''
        for name in components:
            self.program(self.root / f'sysroot/lib/rustlib/{host}/bin/{name}{suffix}')
        for name in path:
            self.program(self.root / f'path/{name}{".exe" if os.name == "nt" else ""}')
        return llvm_tools.Tools(dict(env, PATH=str(self.root / 'path')), self.run_tool)


class Tools(FakeToolchain):
    def test_it_reads_the_compiler_from_rustc(self):
        tools = self.tools()
        self.assertEqual(tools.target.triple, LINUX)
        self.assertEqual(tools.rustc, '1.102.0-nightly (3839a756d 2026-12-08)')
        self.assertEqual(tools.llvm, '23.1.7')

    def test_component_tools_come_from_the_toolchain_not_the_path(self):
        # Another LLVM's llvm-profdata may not read rustc's profiles.
        tools = self.tools(path=['llvm-profdata'])
        self.assertEqual(tools.component('llvm-profdata'),
                         self.root / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-profdata')

    def test_windows_tools_carry_their_extension(self):
        self.assertEqual(self.tools(WINDOWS).component('llvm-profdata').name, 'llvm-profdata.exe')

    def test_a_missing_component_says_what_to_run_and_runs_nothing(self):
        tools = self.tools(components=[], path=['llvm-profdata'])
        with self.assertRaisesRegex(BuildError, r'no llvm-profdata; run: rustup component add llvm-tools'):
            tools.component('llvm-profdata')
        self.assertFalse([call for call in self.calls if 'rustup' in call[0]])

    def test_bolt_comes_from_the_path_or_the_name_it_is_given(self):
        name = 'llvm-bolt'
        self.assertEqual(Path(self.tools(path=[name]).external(name)).stem, name)
        # Debian and Ubuntu install it as llvm-bolt-23.
        tools = self.tools(path=['llvm-bolt-23'], LLVM_BOLT='llvm-bolt-23')
        self.assertIn('llvm-bolt-23', tools.external(name))

    def test_a_missing_external_tool_is_none(self):
        self.assertIsNone(self.tools().external('llvm-bolt'))
        self.assertIsNone(self.tools(path=['llvm-bolt'], LLVM_BOLT='llvm-bolt-9').external('llvm-bolt'))

    def test_versions_are_read_from_the_tools(self):
        tools = self.tools(path=['llvm-bolt'])
        self.assertEqual(tools.version(tools.component('llvm-strip')), '23.1.7-rust-1.102.0-nightly')
        self.assertEqual(tools.version(tools.external('llvm-bolt')), '23.1.7')

    def test_bolt_is_ready_when_both_tools_match_rustc(self):
        self.assertIsNone(self.tools(path=['llvm-bolt', 'merge-fdata']).bolt_problem())

    def test_bolt_needs_both_tools(self):
        self.assertEqual(self.tools(path=['merge-fdata']).bolt_problem(), 'no llvm-bolt')
        self.assertEqual(self.tools(path=['llvm-bolt'], MERGE_FDATA='merge-fdata-9').bolt_problem(), 'no merge-fdata-9')

    def test_another_major_version_of_bolt_is_a_problem_but_a_patch_is_not(self):
        self.bolt_version = '21.1.8'
        problem = self.tools(path=['llvm-bolt', 'merge-fdata']).bolt_problem()
        self.assertEqual(problem, "llvm-bolt is LLVM 21.1.8, but rustc's is 23.1.7")
        self.bolt_version = '23.1.5'
        self.assertIsNone(self.tools(path=['llvm-bolt', 'merge-fdata']).bolt_problem())

    def test_binaries_are_read_the_same_way_on_every_system(self):
        self.outputs = READOBJ
        tools = self.tools()
        for name, form, arch in [('bolted', 'elf', 'x86_64'), ('macos', 'mach-o', 'aarch64'),
                                 ('windows', 'coff', 'x86_64')]:
            found = tools.inspect(Path(name))
            self.assertEqual((found.format, found.arch), (form, arch), name)

    def test_what_a_binary_still_holds_is_read_from_its_sections(self):
        self.outputs = READOBJ
        tools = self.tools()
        optimized, bolted = tools.inspect(Path('optimized')), tools.inspect(Path('bolted'))
        self.assertTrue(optimized.has_symbols)
        self.assertTrue(optimized.has_relocations)
        self.assertFalse(optimized.bolted)
        self.assertFalse(bolted.has_symbols)
        self.assertFalse(bolted.has_relocations)
        self.assertTrue(bolted.bolted)

    def test_unreadable_output_is_an_error_not_an_empty_binary(self):
        self.outputs = {'text': 'llvm-readobj: error\n'}
        with self.assertRaisesRegex(BuildError, 'text is not a binary llvm-readobj can read'):
            self.tools().inspect(Path('text'))


@unittest.skipUnless(sys.platform == 'linux' and shutil.which('rustc') and shutil.which('cc'), 'needs rustc on Linux')
class RealTools(unittest.TestCase):
    """The toolchain's own tools, on a binary marked as BOLT marks one."""
    SOURCE = """std::arch::global_asm!(".section .note.bolt_info,\\"\\",@note", ".long 0", ".text");
fn main() {}
"""

    def test_stripping_keeps_the_marker_and_drops_the_symbols(self):
        try:
            tools = llvm_tools.Tools()
            strip = tools.component('llvm-strip')
            tools.component('llvm-readobj')
        except llvm_tools.BuildError as error:
            self.skipTest(str(error))
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory) / 'main.rs').write_text(self.SOURCE)
            binary = Path(directory) / 'main'
            llvm_tools.run(['rustc', '-o', binary, Path(directory) / 'main.rs'])
            built = tools.inspect(binary)
            self.assertEqual((built.arch, built.format), (tools.target.arch, 'elf'))
            self.assertTrue(built.has_symbols and built.bolted)
            llvm_tools.run([strip, '--keep-section=.note.bolt_info', binary])
            kept = tools.inspect(binary)
            self.assertTrue(kept.bolted)
            self.assertFalse(kept.has_symbols)
            llvm_tools.run([binary])
            # Why the flag is there.
            llvm_tools.run([strip, binary])
            self.assertFalse(tools.inspect(binary).bolted)


class Doctor(FakeToolchain):
    """The report, and that it changes nothing."""

    def report(self, *args, **kwargs):
        lines = []
        healthy = self.tools(*args, **kwargs).doctor(lines.append)
        return healthy, '\n'.join(lines)

    def test_a_complete_linux_toolchain_is_healthy(self):
        healthy, report = self.report(path=['llvm-bolt', 'merge-fdata'])
        self.assertTrue(healthy)
        self.assertIn(LINUX, report)
        self.assertRegex(report, r'llvm-profdata +23\.1\.7-rust')
        self.assertRegex(report, r'BOLT +ready')

    def test_missing_bolt_is_reported_but_healthy(self):
        # PGO alone still builds.
        healthy, report = self.report()
        self.assertTrue(healthy)
        self.assertRegex(report, r'BOLT +no llvm-bolt; builds stop at PGO')

    def test_systems_without_bolt_say_so_and_do_not_look_for_it(self):
        for host in [MACOS, FREEBSD, WINDOWS]:
            healthy, report = self.report(host, path=['llvm-bolt'])
            self.assertTrue(healthy, host)
            self.assertRegex(report, r'BOLT +not available here', host)

    def test_a_missing_component_is_unhealthy_and_names_the_command(self):
        healthy, report = self.report(components=['llvm-readobj', 'llvm-strip', 'llvm-size'])
        self.assertFalse(healthy)
        self.assertRegex(report, r'llvm-profdata +missing')
        self.assertRegex(report, r'llvm-nm +missing')
        self.assertIn('rustup component add llvm-tools', report)

    def test_optional_tools_are_listed_and_never_needed(self):
        healthy, report = self.report(path=['llvm-symbolizer'])
        self.assertTrue(healthy)
        self.assertRegex(report, r'llvm-symbolizer +23\.1\.7')
        self.assertRegex(report, r'perf2bolt +not installed \(optional\)')


if __name__ == '__main__':
    unittest.main()
