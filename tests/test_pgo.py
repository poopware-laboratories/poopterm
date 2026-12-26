"""Profile-guided and BOLT builds: training runs, the shipped binary, the
fallbacks on each system, and installing only what was checked.

cargo, the LLVM tools and poopterm itself are played by `Machine`, inside
this process: no shell scripts, so the tests run on Windows too."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SOURCE = Path(__file__).parents[1]
sys.path.insert(0, str(SOURCE / 'scripts'))
import llvm_tools  # noqa: E402 -- scripts/ is not a package
import pgo  # noqa: E402 -- the same
import window_training  # noqa: E402 -- the same
from llvm_tools import BuildError  # noqa: E402

LINUX = 'x86_64-unknown-linux-gnu'
OTHERS = ['aarch64-apple-darwin', 'x86_64-unknown-freebsd', 'x86_64-pc-windows-msvc']
FORMATS = {'linux': 'elf64-x86-64', 'darwin': 'Mach-O arm64', 'freebsd': 'elf64-x86-64', 'windows': 'COFF-x86-64'}
LAYOUT = ['-reorder-blocks=ext-tsp', '-reorder-functions=cdsort', '-split-functions', '-split-all-cold', '-split-eh',
          '-icf', '-use-gnu-stack', '-no-huge-pages', '-use-old-text']


class Machine:
    """Plays every program the runner starts. A built binary is a JSON file
    that says how it was made; `fail` names the steps that fail."""

    def __init__(self, base, host=LINUX):
        self.base, self.host = base, host
        self.calls, self.builds, self.fail = [], [], set()
        self.bolt_version = '23.1.7'
        self.reported = 'poopterm 26.12.4'
        self.profiles = 0
        self.trained = None
        # Functions of ours that the profile does not name.
        self.unknown = 0

    def crate(self, env):
        """The hash rustc puts in every symbol: cargo makes it from the
        profile settings, and not from the flags."""
        settings = sorted((name, value) for name, value in env.items() if name.startswith('CARGO_PROFILE_'))
        return 'Cs' + hashlib.sha256(repr(settings).encode()).hexdigest()[:11]

    def __call__(self, args, env=None, log=None, show=False):
        args = [str(arg) for arg in args]
        # Windows finds llvm-bolt.exe as llvm-bolt.EXE, as PATHEXT spells it.
        name = re.sub(r'(?i)\.exe$', '', Path(args[0]).name)
        self.calls.append([name, *args[1:]])
        play = {'rustc': self.rustc, 'cargo': self.cargo, 'llvm-profdata': self.profdata, 'llvm-strip': self.strip,
                'llvm-readobj': self.readobj, 'llvm-bolt': self.bolt, 'merge-fdata': self.merge_fdata,
                'perf': self.perf, 'perf2bolt': self.perf2bolt, 'sh': self.sh, 'llvm-size': self.size,
                'llvm-nm': self.nm, 'llvm-bolt-heatmap': lambda *_: ''}
        if '--version' in args and name.startswith(('llvm-', 'merge-', 'perf2')):
            return f'  LLVM version {self.bolt_version if name == "llvm-bolt" else "23.1.7"}\n'
        output = play.get(name, self.poopterm)(args, env or {})
        if log:
            log.write(output)
            return ''
        return output

    def failing(self, step):
        if step in self.fail:
            raise BuildError(f'{step} failed (exit status 1)')

    def write(self, path, **made):
        path = Path(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(made))
        path.chmod(0o755)

    def rustc(self, args, env):
        if args[1] == '-vV':
            return f'rustc 1.102.0-nightly (3839a756d 2026-12-08)\nhost: {self.host}\nLLVM version: 23.1.7\n'
        return f'{self.base}/sysroot\n'

    def cargo(self, args, env):
        flags = env['CARGO_ENCODED_RUSTFLAGS'].split('\x1f')
        self.builds.append({'args': args[1:], 'flags': flags, 'env': env})
        self.failing('cargo')
        generate = next((flag for flag in flags if flag.startswith('-Cprofile-generate=')), None)
        use = next((flag.split('=', 1)[1] for flag in flags if flag.startswith('-Cprofile-use=')), None)
        kind = 'instrumented' if generate else 'pgo' if use else 'plain'
        self.failing(kind)
        symbols = env.get('CARGO_PROFILE_RELEASE_STRIP') == 'false'
        made = {'kind': kind, 'crate': self.crate(env), 'symbols': symbols, 'relocations': '-Clink-arg=-Wl,--emit-relocs' in flags,
                'profile': Path(use).read_text() if use else None,
                'writes': generate and generate.split('=', 1)[1]}
        if 'relocations' in self.fail:
            made['relocations'] = False
        name = 'poopterm.exe' if 'windows' in self.host else 'poopterm'
        self.write(Path(args[args.index('--target-dir') + 1]) / self.host / 'release' / name, **made)
        return ''

    def poopterm(self, args, env):
        made = json.loads(Path(args[0]).read_text())
        if '--version' in args:
            self.failing(f"start {made['kind']}")
            return f'{self.reported}\n'
        self.profiles += 1
        if made['kind'] == 'instrumented':
            self.failing('train')
            self.trained = made['crate']
            pattern = env.get('LLVM_PROFILE_FILE') or f"{made['writes']}/default_%p.profraw"
            Path(pattern.replace('%m', 'm').replace('%p', str(self.profiles))).write_text(f'run{self.profiles}')
        if made['kind'] == 'bolt-instrumented':
            self.failing('bolt-train')
            Path(f"{made['writes']}.{self.profiles}.fdata").write_text(f'layout{self.profiles}')
        speed = {'plain': 100, 'pgo': 110, 'bolted': 121}.get(made['kind'], 10)
        return f'workload  parse  +render\nlog   {speed}.0 (1.0–2.0)  50.0 (1.0–2.0)\noverall  {speed}.0  50.0\n'

    def profdata(self, args, env):
        self.failing('profdata')
        if args[1] == 'show':
            functions = ''.join(f'  {file}{name}:\n    Hash: 0x1\n    Counters: 2\n' for file, name in [
                ('', f'_RNv{self.trained}_8poopterm5print'), ('poopterm.1-cgu.0;', f'_RNv{self.trained}_8poopterm4draw'),
                ('', '_RNvCsstd_3std4read')])
            return f"Counters:\n{functions if '--all-functions' in args else ''}Total functions: 3\n"
        output = args.index('-o') + 1
        Path(args[output]).write_text('+'.join(sorted(Path(raw).read_text() for raw in args[output + 1:])))
        return ''

    def nm(self, args, env):
        if '--size-sort' in args:
            return '00 40 T print_ascii\n'
        crate = json.loads(Path(args[-1]).read_text())['crate']
        strange = [f'20 t _RNv{crate}_8poopterm{index}new' for index in range(self.unknown)]
        return '\n'.join([f'00 T _RNv{crate}_8poopterm5print', f'10 t _RNv{crate}_8poopterm4draw',
                          '                 U malloc', '30 t _RNvCsstd_3std5write', *strange]) + '\n'

    def strip(self, args, env):
        source, output = (args[3], args[2]) if args[1] == '-o' else (args[-1], args[-1])
        # Unlike GNU strip, it drops BOLT's note unless told to keep it.
        self.write(output, **dict(json.loads(Path(source).read_text()), symbols='strip' in self.fail,
                                  relocations=False, note='--keep-section=.note.bolt_info' in args))
        return ''

    def readobj(self, args, env):
        made = json.loads(Path(args[-1]).read_text())
        form = next(form for system, form in FORMATS.items() if system in self.host)
        sections = ['.text', *['.symtab'] * made.get('symbols', False),
                    *['.rela.text'] * made.get('relocations', False), *['.note.bolt_info'] * made.get('note', made['kind'] == 'bolted')]
        arch = made.get('arch', self.host.split('-')[0])
        return f'Format: {form}\nArch: {arch}\n' + ''.join(f'    Name: {name} (1)\n' for name in sections)

    def bolt(self, args, env):
        self.failing('bolt')
        output = args[args.index('-o') + 1]
        if '-instrument' in args:
            profile = next(arg.split('=', 1)[1] for arg in args if arg.startswith('-instrumentation-file='))
            self.write(output, kind='bolt-instrumented', writes=profile)
        else:
            data = next(arg.split('=', 1)[1] for arg in args if arg.startswith('-data='))
            self.write(output, kind='bolted', symbols=True, profile=Path(data).read_text())
        return ''

    def merge_fdata(self, args, env):
        return '+'.join(sorted(Path(part).read_text() for part in args[1:]))

    def perf(self, args, env):
        self.failing('perf')
        Path(args[args.index('-o') + 1]).write_text('samples')
        return ''

    def perf2bolt(self, args, env):
        Path(args[args.index('-o') + 1]).write_text('sampled')
        return ''

    def size(self, args, env):
        return '   text\t   data\t    bss\t    dec\t    hex\tfilename\n6806026\t 175576\t  39464\t7021066\t 6b220a\tx\n'

    def sh(self, args, env):
        self.failing('install')
        target = Path(env.get('DESTDIR', '') + env['PREFIX']) / 'bin/poopterm'
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(env['POOPTERM_BIN'], target)
        if 'install-other' in self.fail:
            self.write(target, kind='plain', other=True)
        return 'Installed\n'


class Window:
    """Plays the training in a real window."""

    def __init__(self):
        self.lacks, self.fails, self.trained = None, False, []

    def missing(self, env):
        return self.lacks

    def train(self, binary, env, log):
        if self.fails:
            raise window_training.WindowError('poopterm ended with status 101')
        made = json.loads(Path(binary).read_text())
        self.trained.append((made['kind'], env.get('LLVM_PROFILE_FILE')))
        log.write('window\n')
        return ['software', 'gpu']


class Runner(unittest.TestCase):
    host = LINUX

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        # A space, as in many a home directory.
        self.base = Path(temporary.name).resolve() / 'my code'
        self.root = self.base / 'repo'
        self.root.mkdir(parents=True)
        (self.root / 'Cargo.toml').write_text('[package]\nname = "poopterm"\nversion = "26.12.4"\n')
        self.output, self.errors = [], []
        self.window = Window()
        self.use(self.host)

    def use(self, host):
        self.machine = Machine(self.base, host)
        exe = '.exe' if 'windows' in host else ''
        for name in ['llvm-profdata', 'llvm-readobj', 'llvm-strip', 'llvm-size', 'llvm-nm']:
            self.program(self.base / f'sysroot/lib/rustlib/{host}/bin/{name}{exe}')
        for name in ['llvm-bolt', 'merge-fdata', 'perf2bolt']:
            self.program(self.base / f'path/{name}{".exe" if os.name == "nt" else ""}')

    def program(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('')
        path.chmod(0o755)

    def runner(self, **env):
        env = dict({'PATH': str(self.base / 'path')}, **env)
        return pgo.Runner(self.root, env, self.machine, self.output.append, self.errors.append, self.window)

    def calls(self, *names):
        return [call for call in self.machine.calls if call[0] in names]

    def trainings(self):
        return [call[1:] for call in self.machine.calls if '--benchmark' in call]

    def shipped(self):
        name = 'poopterm.exe' if 'windows' in self.machine.host else 'poopterm'
        return json.loads((self.root / 'target/release' / name).read_text())

    def manifest(self):
        return json.loads((self.root / 'target/pgo/manifest.json').read_text())

    def printed(self):
        return '\n'.join(self.output)

    def warned(self):
        return '\n'.join(self.errors)


class Training(Runner):
    def test_training_covers_floods_and_small_interactive_writes(self):
        self.runner().train(2)
        self.assertEqual(self.trainings(), [['--benchmark', '--repeat', '1', '--mib', '2'],
                                            ['--benchmark', '--repeat', '1', '--kib', '64', '--read', '16',
                                             '--frame-every', '64']])

    def test_training_tables_go_to_a_log_instead_of_the_screen(self):
        # Instrumented builds run several times slower than the real one, so
        # their benchmark tables read like a regression if printed.
        self.runner().train(2)
        self.assertNotIn('overall', self.printed() + self.warned())
        self.assertIn('slower than the optimized build', self.printed())
        log = self.root / 'target/pgo/training.log'
        self.assertIn(str(log), self.printed())
        self.assertEqual(log.read_text().count('overall'), 2)

    def test_every_training_uses_a_real_window_too(self):
        # Code no training reaches is not laid out or inlined as used.
        runner = self.runner()
        runner.train(2)
        runner.dist(2)
        dist = self.root / 'target/pgo/dist/poopterm-%m-%p.profraw'
        self.assertEqual(self.window.trained, [('instrumented', None), ('instrumented', str(dist)), ('bolt-instrumented', None)])
        self.assertIn('window: software, gpu', self.printed())
        self.assertIn('window', (self.root / 'target/pgo/training.log').read_text())

    def test_without_a_display_server_training_goes_on_and_says_so(self):
        self.window.lacks = 'no Xvfb'
        self.runner().dist(2)
        self.assertEqual(self.window.trained, [])
        self.assertIn('no training in a window: no Xvfb', self.warned())
        self.assertEqual(self.manifest()['tier'], 'pgo+bolt')

    def test_a_window_that_fails_costs_only_its_own_training(self):
        self.window.fails = True
        self.runner().dist(2)
        self.assertIn('no training in a window: poopterm ended with status 101', self.warned())
        self.assertEqual(self.manifest()['tier'], 'pgo+bolt')

    def test_a_window_that_cannot_even_start_is_no_failure_either(self):
        def train(binary, env, log):
            raise PermissionError(13, 'Permission denied', 'Xvfb')
        self.window.train = train
        self.runner().train(2)
        self.assertIn("no training in a window: [Errno 13] Permission denied: 'Xvfb'", self.warned())
        self.assertEqual(len(self.trainings()), 2)

    def test_systems_without_xvfb_are_not_searched_for_it(self):
        for host, windows in [('aarch64-apple-darwin', 0), ('x86_64-pc-windows-msvc', 0), ('x86_64-unknown-freebsd', 1)]:
            with self.subTest(host):
                self.use(host)
                self.window, self.errors = Window(), []
                self.runner().dist(2)
                self.assertEqual((len(self.window.trained), self.errors), (windows, []))

    def test_functions_that_never_ran_are_left_out_of_the_profile(self):
        # The compiler takes a function counted zero times for useless and
        # leaves it slow; one it knows nothing about it optimizes as usual.
        self.runner().dist(2)
        merges = [call for call in self.calls('llvm-profdata') if call[1] == 'merge']
        self.assertEqual([call[2] for call in merges], ['--sparse'])

    def test_each_training_starts_a_fresh_log(self):
        self.runner().train(2)
        self.runner().train(2)
        self.assertEqual((self.root / 'target/pgo/training.log').read_text().count('overall'), 2)

    def test_a_failed_run_stops_there_and_shows_its_log(self):
        self.machine.fail.add('train')
        with self.assertRaises(BuildError):
            self.runner().train(8)
        self.assertEqual(len(self.trainings()), 1)
        self.assertIn('training log', self.warned())

    def test_training_reuses_the_instrumented_build(self):
        self.runner().train(2)
        self.runner().train(2)
        self.assertEqual(len(self.machine.builds), 1)

    def test_sessions_and_training_add_up_until_the_next_clean(self):
        runner = self.runner()
        runner.train(2)
        runner.use()
        runner.build()
        self.assertEqual(json.loads(runner.optimized.read_text())['profile'], 'run1+run2+run3')

    def test_building_without_profiles_says_what_to_do(self):
        with self.assertRaisesRegex(BuildError, r'no profiles yet; run .*pgo\.py train'):
            self.runner().build()


class Builds(Runner):
    def flags(self, kind):
        return next(build['flags'] for build in self.machine.builds if any(kind in flag for flag in build['flags']))

    def test_every_build_names_the_target_so_build_scripts_are_not_instrumented(self):
        self.runner().dist(2)
        for build in self.machine.builds:
            self.assertEqual(build['args'][:5], ['build', '--release', '--locked', '--target', LINUX])

    def test_the_three_kinds_of_build_never_share_a_directory(self):
        runner = self.runner()
        runner.dist(2)
        runner.plain()
        directories = [build['args'][-1] for build in self.machine.builds]
        self.assertEqual(directories, [str(self.root / 'target/pgo' / name)
                                       for name in ['instrumented', 'optimized', 'plain']])

    def test_paths_with_spaces_stay_one_flag(self):
        self.runner().dist(2)
        self.assertIn(f"-Cprofile-generate={self.root / 'target/pgo/profiles'}", self.flags('generate'))
        self.assertIn(' ', str(self.root))

    def test_flags_from_the_environment_do_not_replace_the_profile(self):
        # Cargo ignores RUSTFLAGS once CARGO_ENCODED_RUSTFLAGS is set.
        self.runner(CARGO_ENCODED_RUSTFLAGS='-Cdebuginfo=0', RUSTFLAGS='-Cignored').dist(2)
        for kind in ['profile-generate', 'profile-use']:
            self.assertEqual(self.flags(kind)[0], '-Cdebuginfo=0')
        for build in self.machine.builds:
            self.assertNotIn('RUSTFLAGS', build['env'])

    def test_only_the_builds_before_bolt_keep_their_symbols(self):
        # Even with an override left in the environment.
        runner = self.runner(CARGO_PROFILE_RELEASE_STRIP='false')
        runner.dist(2)
        runner.plain()
        kept = [build['env'].get('CARGO_PROFILE_RELEASE_STRIP') for build in self.machine.builds]
        self.assertEqual(kept, ['false', 'false', None])

    def test_the_trained_and_the_optimized_build_share_every_cargo_setting(self):
        # One that differs renames every function, and the compiler ignores
        # a profile of other names without a word.
        for host in [LINUX, 'aarch64-unknown-linux-gnu', *OTHERS]:
            with self.subTest(host):
                self.use(host)
                self.runner(CARGO_PROFILE_RELEASE_LTO='thin', CARGO_PROFILE_RELEASE_STRIP='debuginfo').dist(2)
                settings = [{name: value for name, value in build['env'].items() if name.startswith('CARGO_PROFILE_')}
                            for build in self.machine.builds]
                self.assertEqual(len(settings), 2)
                self.assertEqual(settings[0], settings[1])
                self.assertEqual(settings[0]['CARGO_PROFILE_RELEASE_LTO'], 'thin')

    def renamed(self):
        """A toolchain that names functions anew in every build."""
        self.machine.crate = lambda env: f'Cs{len(self.machine.builds)}'

    def test_a_profile_of_other_functions_is_refused(self):
        self.renamed()
        runner = self.runner()
        runner.train(2)
        with self.assertRaisesRegex(BuildError, r'knows none of the 2 poopterm functions'):
            runner.build()

    def test_a_release_whose_profile_does_not_match_ships_plain_and_says_so(self):
        self.renamed()
        self.runner().dist(2)
        self.assertEqual(self.shipped()['kind'], 'plain')
        self.assertEqual(self.manifest()['tier'], 'release')
        self.assertIn('knows none of the 2 poopterm functions', self.warned())
        self.assertIn('failed', self.manifest()['stages']['pgo'])

    def test_functions_without_training_are_no_reason_to_refuse(self):
        self.machine.unknown = 40
        runner = self.runner()
        runner.train(2)
        runner.build()
        self.assertIn('covers 2 of the 42 poopterm functions', self.printed())

    def test_a_build_without_symbols_is_not_searched_for_them(self):
        for host in OTHERS:
            with self.subTest(host):
                self.use(host)
                self.runner().dist(2)
                self.assertEqual([call for call in self.calls('llvm-nm') if '--version' not in call], [])
                self.assertEqual(self.shipped()['kind'], 'pgo')

    def test_linux_keeps_relocations_for_bolt_and_no_other_system_does(self):
        self.runner().dist(2)
        self.assertIn('-Clink-arg=-Wl,--emit-relocs', self.flags('profile-use'))
        for host in OTHERS:
            with self.subTest(host):
                self.use(host)
                self.runner().dist(2)
                self.assertFalse([flag for flag in self.flags('profile-use') if 'link-arg' in flag])
                self.assertNotIn('CARGO_PROFILE_RELEASE_STRIP', self.machine.builds[-1]['env'])

    def test_a_new_profile_has_a_new_name_so_cargo_rebuilds_every_crate(self):
        # Cargo compares flags, not the profile's contents, for dependencies.
        runner = self.runner()
        runner.train(2)
        runner.build()
        runner.train(2)
        runner.build()
        first, second = (next(flag for flag in build['flags'] if 'profile-use' in flag)
                         for build in self.machine.builds[1:])
        self.assertNotEqual(first, second)
        # And the old one is gone.
        self.assertEqual(len(list((self.root / 'target/pgo').glob('merged-*.profdata'))), 1)

    def test_an_unchanged_profile_keeps_its_name(self):
        runner = self.runner()
        runner.train(2)
        runner.build()
        runner.build()
        self.assertEqual(*(build['flags'] for build in self.machine.builds[1:]))


class Bolt(Runner):
    def optimized(self):
        runner = self.runner()
        runner.train(2)
        runner.build()
        self.machine.calls.clear()
        return runner

    def test_it_profiles_the_pgo_build_and_lays_it_out_again(self):
        runner = self.optimized()
        bolted = runner.bolt(2)
        directory = self.root / 'target/pgo/bolt'
        self.assertEqual(bolted, directory / 'poopterm')
        first, second = (call for call in self.calls('llvm-bolt') if '-o' in call)
        self.assertEqual(first[1:], [str(runner.optimized), '-o', str(directory / 'instrumented'), '-instrument',
                                     f"-instrumentation-file={directory / 'profile'}",
                                     '-instrumentation-file-append-pid'])
        self.assertEqual(second[1:], [str(runner.optimized), '-o', str(bolted),
                                      f"-data={directory / 'merged.fdata'}", *LAYOUT])
        self.assertEqual(len(self.trainings()), 2)
        made = json.loads(bolted.read_text())
        self.assertEqual(made['profile'], 'layout3+layout4')
        self.assertFalse(made['symbols'])

    def test_it_forgets_the_profiles_of_earlier_runs(self):
        runner = self.optimized()
        runner.bolt(2)
        runner.bolt(2)
        self.assertEqual([len(call) for call in self.calls('merge-fdata') if '--version' not in call], [3, 3])

    def test_it_builds_the_pgo_binary_when_there_is_none(self):
        runner = self.runner()
        runner.train(2)
        runner.bolt(2)
        self.assertTrue(runner.optimized.exists())

    def test_a_build_without_relocations_is_refused_before_anything_is_deleted(self):
        runner = self.optimized()
        runner.bolt(2)
        kept = sorted(path.name for path in (self.root / 'target/pgo/bolt').iterdir())
        self.machine.write(runner.optimized, kind='pgo', symbols=True, relocations=False)
        with self.assertRaisesRegex(BuildError, 'relocations'):
            runner.bolt(2)
        self.assertEqual(sorted(path.name for path in (self.root / 'target/pgo/bolt').iterdir()), kept)

    def test_a_stripped_build_is_refused_too(self):
        runner = self.optimized()
        self.machine.write(runner.optimized, kind='pgo', symbols=False, relocations=True)
        with self.assertRaisesRegex(BuildError, 'symbols'):
            runner.bolt(2)

    def test_another_llvm_version_only_warns_when_bolt_is_asked_for(self):
        # Nix lays out the package with the BOLT its nixpkgs has.
        self.machine.bolt_version = '21.1.8'
        self.assertTrue(self.optimized().bolt(2).exists())
        self.assertIn('llvm-bolt is LLVM 21.1.8', self.warned())

    def test_a_bolted_binary_that_does_not_start_is_a_failure(self):
        self.machine.fail.add('start bolted')
        with self.assertRaises(BuildError):
            self.optimized().bolt(2)

    def test_a_bolted_binary_without_its_marker_is_a_failure(self):
        # llvm-strip once dropped it, and nothing could tell the build apart.
        runner = self.optimized()
        strip = self.machine.strip
        self.machine.strip = lambda args, env: strip([arg for arg in args if 'keep-section' not in arg], env)
        with self.assertRaisesRegex(BuildError, 'was not laid out by BOLT'):
            runner.bolt(2)

    def test_asked_for_without_its_tools_it_fails_and_keeps_the_last_result(self):
        runner = self.optimized()
        bolted = runner.bolt(2)
        for tool in ['merge-fdata', 'llvm-bolt']:
            next((self.base / 'path').glob(f'{tool}*')).unlink()
            with self.assertRaisesRegex(BuildError, f'^no {tool}$'):
                runner.bolt(2)
        self.assertEqual(json.loads(bolted.read_text())['kind'], 'bolted')

    def test_other_systems_refuse_it_by_name(self):
        for host in OTHERS:
            self.use(host)
            with self.assertRaisesRegex(BuildError, f'BOLT is not available on {host}'):
                self.runner().bolt(2)

    def test_branch_records_are_opt_in(self):
        runner = self.optimized()
        runner.bolt(2)
        self.assertFalse(self.calls('perf', 'perf2bolt'))
        bolted = runner.bolt(2, lbr=True)
        [record] = self.calls('perf')
        self.assertEqual(record[1:6], ['record', '-e', 'cycles:u', '-j', 'any,u'])
        self.assertEqual(json.loads(bolted.read_text())['profile'], 'sampled')

    def test_a_cpu_without_branch_records_says_so(self):
        self.machine.fail.add('perf')
        with self.assertRaisesRegex(BuildError, 'needs a CPU with branch records'):
            self.optimized().bolt(2, lbr=True)


class Dist(Runner):
    def test_linux_ships_the_bolted_pgo_build(self):
        self.runner().dist(3)
        self.assertEqual(self.shipped()['kind'], 'bolted')
        self.assertIn(['--benchmark', '--repeat', '1', '--mib', '3'], self.trainings())
        self.assertEqual(self.manifest()['tier'], 'pgo+bolt')
        self.assertEqual(self.errors, [])

    def test_other_systems_ship_the_pgo_build_without_a_warning(self):
        for host in OTHERS:
            with self.subTest(host):
                self.use(host)
                self.runner().dist(2)
                self.assertEqual(self.shipped()['kind'], 'pgo')
                self.assertEqual(self.manifest()['stages'], {'pgo': 'ran', 'bolt': 'not available here'})
                self.assertEqual(self.calls('llvm-bolt', 'merge-fdata', 'llvm-strip'), [['llvm-strip', '--version']])
                self.assertEqual(self.errors, [])

    def test_arm64_ships_the_pgo_build_by_design(self):
        # BOLT would undo the linker's fix for Cortex-A53 CPUs, which the
        # arm64 package runs on.
        self.use('aarch64-unknown-linux-gnu')
        self.runner().dist(2)
        self.assertEqual((self.shipped()['kind'], self.shipped()['symbols']), ('pgo', False))
        self.assertEqual(self.manifest()['tier'], 'pgo')
        self.assertIn('Cortex-A53', self.manifest()['stages']['bolt'])
        self.assertEqual([call for call in self.calls('llvm-bolt') if '-o' in call], [])
        # Nothing failed, so nothing is warned about.
        self.assertEqual(self.errors, [])

    def test_arm64_can_still_be_laid_out_when_asked(self):
        # Nix does, with a linker that adds no such fix.
        self.use('aarch64-unknown-linux-gnu')
        runner = self.runner()
        runner.train(2)
        runner.build()
        self.assertEqual(json.loads(runner.bolt(2).read_text())['kind'], 'bolted')

    def test_without_bolt_linux_ships_the_stripped_pgo_build(self):
        self.runner(LLVM_BOLT='llvm-bolt-99').dist(2)
        self.assertEqual((self.shipped()['kind'], self.shipped()['symbols']), ('pgo', False))
        self.assertIn('::warning::pgo: no llvm-bolt-99; shipping the PGO build', self.warned())
        self.assertEqual(self.manifest()['stages']['bolt'], 'skipped: no llvm-bolt-99')

    def test_bolt_from_another_llvm_is_not_used_for_what_ships(self):
        self.machine.bolt_version = '21.1.8'
        self.runner().dist(2)
        self.assertEqual(self.shipped()['kind'], 'pgo')
        self.assertIn('llvm-bolt is LLVM 21.1.8', self.manifest()['stages']['bolt'])

    def test_each_way_bolt_can_fail_ships_the_stripped_pgo_build(self):
        for step in ['bolt', 'bolt-train', 'relocations', 'start bolted']:
            with self.subTest(step):
                self.machine.fail = {step}
                self.runner().dist(2)
                self.assertEqual((self.shipped()['kind'], self.shipped()['symbols']), ('pgo', False))
                self.assertIn('BOLT failed', self.errors[-1])
                self.assertEqual(self.manifest()['tier'], 'pgo')
                self.assertTrue(self.manifest()['stages']['bolt'].startswith('failed: '))

    def test_each_way_pgo_can_fail_ships_a_plain_build_on_every_system(self):
        for host in [LINUX, *OTHERS]:
            for step in ['instrumented', 'train', 'profdata', 'pgo']:
                with self.subTest(host=host, step=step):
                    self.use(host)
                    self.machine.fail = {step}
                    self.runner().dist(2)
                    self.assertEqual((self.shipped()['kind'], self.shipped()['symbols']), ('plain', False))
                    self.assertIn('PGO failed', self.warned())
                    self.assertEqual(self.manifest()['tier'], 'release')

    def test_missing_llvm_tools_ship_a_plain_build_and_name_the_command(self):
        (self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-profdata').unlink()
        self.runner().dist(2)
        self.assertEqual(self.shipped()['kind'], 'plain')
        self.assertIn('rustup component add llvm-tools', self.warned())
        # Found out before the slow instrumented build, not after.
        self.assertEqual(len(self.machine.builds), 1)

    def test_without_any_llvm_tools_a_plain_build_still_ships_uninspected(self):
        # A distribution's Rust has no llvm-tools component at all.
        shutil.rmtree(self.base / 'sysroot/lib/rustlib')
        self.runner().dist(2)
        self.assertEqual((self.shipped()['kind'], self.manifest()['tier']), ('plain', 'release'))
        self.assertIn('poopterm was not inspected: no llvm-readobj', self.warned())
        # It must still be the right version and start.
        self.machine.reported = 'poopterm 26.12.3'
        with self.assertRaisesRegex(BuildError, 'not version 26.12.4'):
            self.runner().dist(2)

    def test_portable_beats_native_in_every_build_that_ships(self):
        self.runner(TUNE='native', POOPTERM_PORTABLE='1').dist(2)
        self.assertEqual(self.manifest()['tuning'], 'portable')
        self.assertEqual(len(self.machine.builds), 2)
        for build in self.machine.builds:
            self.assertNotIn('-Ctarget-cpu=native', build['flags'])
            self.assertIn('-Ctarget-feature=+sse3,+ssse3,+sse4.1,+sse4.2,+popcnt,+cmpxchg16b', build['flags'])

    def test_a_failed_plain_build_fails_and_leaves_nothing_to_install(self):
        self.runner().dist(2)
        self.machine.fail = {'cargo'}
        with self.assertRaises(BuildError):
            self.runner().dist(2)
        self.assertFalse((self.root / 'target/pgo/manifest.json').exists())

    def test_old_profiles_and_sessions_do_not_reach_what_ships(self):
        runner = self.runner()
        runner.train(2)
        runner.use()
        for _ in range(2):
            self.machine.profiles = 10
            runner.dist(2)
            self.assertIn('run11+run12', {json.loads(runner.optimized.read_text())['profile']})
        # The sessions are still there for `build`.
        self.assertEqual(len(list((self.root / 'target/pgo/profiles').glob('*.profraw'))), 3)

    def test_sessions_join_when_asked(self):
        runner = self.runner(SESSIONS='1')
        runner.use()
        runner.dist(2)
        self.assertEqual(json.loads(runner.optimized.read_text())['profile'], 'run1+run2+run3')

    def test_the_binary_is_replaced_not_written_through_cargos_hard_link(self):
        # Cargo links target/release/poopterm to its own copy, which a plain
        # copy would overwrite too.
        cargos = self.root / 'target/release/deps-poopterm'
        self.machine.write(cargos, kind='plain')
        os.link(cargos, self.root / 'target/release/poopterm')
        self.runner().dist(2)
        self.assertEqual(json.loads(cargos.read_text())['kind'], 'plain')
        self.assertEqual(self.shipped()['kind'], 'bolted')
        self.assertEqual(sorted(path.name for path in cargos.parent.iterdir()), ['deps-poopterm', 'poopterm'])

    def test_a_binary_that_cannot_ship_fails(self):
        for step, reason in [('strip', 'still holds symbols'), ('version', 'says')]:
            with self.subTest(step):
                self.machine.fail = {step, 'bolt'}
                self.machine.reported = 'poopterm 26.12.3' if step == 'version' else 'poopterm 26.12.4'
                with self.assertRaisesRegex(BuildError, reason):
                    self.runner().dist(2)
                self.assertFalse((self.root / 'target/pgo/manifest.json').exists())

    def test_the_manifest_says_what_was_built_with_what(self):
        self.runner(TUNE='native').dist(2)
        manifest = self.manifest()
        self.assertEqual((manifest['target'], manifest['version'], manifest['tuning']), (LINUX, '26.12.4', 'native'))
        self.assertEqual(manifest['llvm'], '23.1.7')
        self.assertEqual(set(manifest['tools']), {'llvm-profdata', 'llvm-readobj', 'llvm-strip', 'llvm-size', 'llvm-nm',
                                                  'llvm-bolt', 'merge-fdata', 'perf2bolt'})
        self.assertEqual(manifest['sha256'], pgo.sha256(self.root / 'target/release/poopterm'))
        for shown in ['pgo+bolt', 'native', 'stripped']:
            self.assertIn(shown, self.printed())

    def test_release_notes_get_one_line_on_how_it_was_built(self):
        runner = self.runner()
        runner.dist(2)
        self.assertEqual(pgo.describe(self.root), 'Built with profile-guided optimization and BOLT (rustc 1.102.0-nightly '
                                            '(3839a756d 2026-12-08), LLVM 23.1.7).')
        self.machine.fail = {'bolt'}
        runner.dist(2)
        self.assertIn('Built with profile-guided optimization (rustc', pgo.describe(self.root))
        self.machine.fail = {'train'}
        runner.dist(2)
        self.assertIn('Built as a plain release build (rustc', pgo.describe(self.root))


class Install(Runner):
    def setUp(self):
        super().setUp()
        self.prefix = self.base / 'prefix'
        self.prefix.mkdir()

    def installer(self, **env):
        return self.runner(PREFIX=str(self.prefix), **env)

    def test_it_installs_what_dist_built_and_checks_it_starts(self):
        runner = self.installer()
        runner.dist(2)
        runner.install()
        self.assertEqual(json.loads((self.prefix / 'bin/poopterm').read_text())['kind'], 'bolted')
        self.assertEqual(self.calls('sh')[0][2:], ['--no-build'])
        self.assertIn('Installed and checked', self.printed())

    def test_a_staged_install_is_checked_in_the_stage(self):
        stage = self.base / 'stage'
        runner = self.runner(PREFIX='/usr', DESTDIR=str(stage))
        runner.dist(2)
        runner.install()
        self.assertTrue((stage / 'usr/bin/poopterm').exists())

    def test_it_refuses_without_a_finished_build(self):
        with self.assertRaisesRegex(BuildError, r'no finished build; run .*pgo\.py dist'):
            self.installer().install()

    def test_it_refuses_a_binary_that_is_not_the_one_dist_checked(self):
        # `make` or cargo has rebuilt target/release since.
        runner = self.installer()
        runner.dist(2)
        self.machine.write(self.root / 'target/release/poopterm', kind='plain')
        with self.assertRaisesRegex(BuildError, 'changed since'):
            runner.install()
        self.assertFalse(self.calls('sh'))

    def test_it_refuses_a_binary_for_another_architecture(self):
        runner = self.installer()
        runner.dist(2)
        release = self.root / 'target/release/poopterm'
        self.machine.write(release, kind='bolted', arch='aarch64')
        manifest = dict(self.manifest(), sha256=pgo.sha256(release))
        (self.root / 'target/pgo/manifest.json').write_text(json.dumps(manifest))
        with self.assertRaisesRegex(BuildError, 'is for aarch64, not x86_64'):
            runner.install()

    def test_an_installed_file_that_differs_is_an_error(self):
        runner = self.installer()
        runner.dist(2)
        self.machine.fail = {'install-other'}
        with self.assertRaisesRegex(BuildError, 'is not the binary just built'):
            runner.install()

    def test_a_failed_installer_is_an_error(self):
        runner = self.installer()
        runner.dist(2)
        self.machine.fail = {'install'}
        with self.assertRaises(BuildError):
            runner.install()

    def test_windows_has_no_installer_and_names_the_binary(self):
        self.use('x86_64-pc-windows-msvc')
        with self.assertRaisesRegex(BuildError, r'no installer for Windows.*poopterm\.exe'):
            self.installer().install()

    @unittest.skipIf(os.name == 'nt' or (hasattr(os, 'geteuid') and os.geteuid() == 0), 'needs file permissions')
    def test_the_check_before_the_build_finds_a_prefix_it_can_never_write(self):
        self.prefix.chmod(0o555)
        self.addCleanup(self.prefix.chmod, 0o755)
        with self.assertRaisesRegex(BuildError, 'not writable, and there is no sudo or doas'):
            self.installer().check_install()
        self.program(self.base / 'path/doas')
        self.installer().check_install()

    def test_the_check_before_the_build_accepts_a_prefix_yet_to_be_made(self):
        self.runner(PREFIX=str(self.prefix / 'not/yet')).check_install()
        self.assertFalse(self.machine.builds)

    def test_the_check_before_the_build_wants_the_llvm_tools(self):
        # `make install` should not train nothing and install a plain build.
        (self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-profdata').unlink()
        with self.assertRaisesRegex(BuildError, 'rustup component add llvm-tools'):
            self.installer().check_install()


class BeforeInstalling(Runner):
    """`make install` says what this system gets, and stops over anything it
    can know now rather than minutes later."""

    # What each system can have, and the reason BOLT is left out.
    SYSTEMS = (('x86_64-unknown-linux-gnu', 'LTO, PGO and BOLT', None),
               ('x86_64-unknown-linux-musl', 'LTO, PGO and BOLT', None),
               ('aarch64-unknown-linux-gnu', 'LTO and PGO', 'Cortex-A53'),
               ('armv7-unknown-linux-gnueabihf', 'LTO and PGO', 'not available here'),
               ('aarch64-apple-darwin', 'LTO and PGO', 'not available here'),
               ('x86_64-apple-darwin', 'LTO and PGO', 'not available here'),
               ('x86_64-unknown-freebsd', 'LTO and PGO', 'not available here'))

    def setUp(self):
        super().setUp()
        self.prefix = self.base / 'prefix'
        self.prefix.mkdir()

    def said(self, **env):
        self.output.clear()
        self.runner(PREFIX=str(self.prefix), **env).prepare()
        return self.printed()

    def test_it_says_what_each_system_gets(self):
        for host, build, without_bolt in self.SYSTEMS:
            with self.subTest(host=host):
                self.use(host)
                said = self.said()
                self.assertIn(f'{host}: {build},', said)
                if without_bolt:
                    self.assertRegex(said, rf'without BOLT: .*{without_bolt}')
                else:
                    self.assertNotIn('without BOLT', said)
        self.assertEqual(self.machine.builds, [])

    def test_what_it_says_is_what_gets_built(self):
        for host in [LINUX, 'aarch64-apple-darwin', 'x86_64-unknown-freebsd']:
            for env in [{}, {'POOPTERM_PORTABLE': '0'}, {'TUNE': 'native'}, {'LLVM_BOLT': 'llvm-bolt-99'}]:
                with self.subTest(host=host, env=env):
                    self.use(host)
                    said = self.said(**env)
                    self.runner(PREFIX=str(self.prefix), **env).dist(2)
                    self.assertEqual('PGO and BOLT' in said, self.manifest()['tier'] == 'pgo+bolt')
                    self.assertEqual('for this CPU' in said, self.manifest()['tuning'] == 'native')

    def test_the_cpu_it_builds_for_is_named(self):
        self.assertIn('for any x86_64 CPU', self.said())
        self.assertIn('for this CPU only', self.said(TUNE='native'))
        self.assertIn('for the CPU in RUSTFLAGS', self.said(RUSTFLAGS='-Ctarget-cpu=haswell'))
        self.use('aarch64-apple-darwin')
        # What the Makefile passes: a local build, tuned to the Mac it is on.
        self.assertIn('for this CPU only', self.said(POOPTERM_PORTABLE='0'))
        self.assertIn('for any aarch64 CPU', self.said(POOPTERM_PORTABLE='1'))

    def test_a_missing_or_old_bolt_is_said_before_the_build_not_after(self):
        said = self.said(LLVM_BOLT='llvm-bolt-99')
        self.assertIn('LTO and PGO,', said)
        self.assertRegex(said, 'without BOLT: .*no llvm-bolt-99')
        self.machine.bolt_version = '19.1.0'
        self.assertRegex(self.said(), "without BOLT: .*llvm-bolt is LLVM 19.1.0, but rustc's is 23.1.7")

    def test_without_the_llvm_tools_it_names_both_ways_on(self):
        (self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-profdata').unlink()
        with self.assertRaisesRegex(BuildError, r'rustup component add llvm-tools.*scripts/install\.sh'):
            self.said()

    def test_a_missing_part_of_bolt_counts_as_missing(self):
        # Debian's packages install llvm-bolt and merge-fdata with a version.
        said = self.said(MERGE_FDATA='merge-fdata-99')
        self.assertIn('LTO and PGO,', said)
        self.assertRegex(said, 'without BOLT: .*no merge-fdata-99')

    def test_nobody_is_sent_to_install_a_bolt_that_would_not_be_used(self):
        for host in ['aarch64-unknown-linux-gnu', 'aarch64-apple-darwin', 'x86_64-unknown-freebsd']:
            with self.subTest(host=host):
                self.use(host)
                self.assertNotIn('llvm-bolt-99', self.said(LLVM_BOLT='llvm-bolt-99'))

    def test_tuning_for_this_cpu_keeps_bolt(self):
        self.assertIn('LTO, PGO and BOLT, for this CPU only', self.said(TUNE='native'))

    def test_a_mistyped_choice_stops_it_before_the_build(self):
        with self.assertRaisesRegex(BuildError, "TUNE is 'fast'; use native or portable"):
            self.said(TUNE='fast')
        self.assertEqual((self.output, self.machine.builds), ([], []))

    def test_what_ships_after_a_failed_pgo_build_says_why_there_is_no_bolt(self):
        for host, reason in [(LINUX, 'skipped: no PGO build'), ('aarch64-unknown-linux-gnu', 'Cortex-A53'),
                             ('aarch64-apple-darwin', 'not available here'), ('x86_64-unknown-freebsd', 'not available here')]:
            with self.subTest(host=host):
                self.use(host)
                self.machine.fail = {'pgo'}
                self.runner(PREFIX=str(self.prefix)).dist(2)
                self.assertEqual(self.manifest()['tier'], 'release')
                self.assertIn(reason, self.manifest()['stages']['bolt'])

    @unittest.skipIf(os.name == 'nt' or (hasattr(os, 'geteuid') and os.geteuid() == 0), 'needs file permissions')
    def test_only_missing_tools_are_answered_with_the_plain_build(self):
        # A plain build could not be installed there either.
        self.prefix.chmod(0o555)
        self.addCleanup(self.prefix.chmod, 0o755)
        with self.assertRaisesRegex(BuildError, 'not writable') as refused:
            self.said()
        self.assertNotIn('scripts/install.sh', str(refused.exception))

    def test_the_readme_promises_bolt_where_it_ships(self):
        table = re.findall(r'(?m)^\| (.+?) \| (LTO and PGO.*?) \|$', (SOURCE / 'README.md').read_text())
        promised = {system: 'BOLT' in build for system, build in table}
        self.assertEqual(promised, {'Linux on x86-64': True, 'Linux on arm64, FreeBSD, macOS': False})
        for host, build, _ in self.SYSTEMS:
            name = 'Linux on x86-64' if host.startswith('x86_64-unknown-linux') else 'Linux on arm64, FreeBSD, macOS'
            self.assertEqual('BOLT' in build, promised[name], host)

    def test_only_sudo_in_someone_elses_checkout_is_turned_away(self):
        sudo, doas = {'SUDO_USER': 'me'}, {'DOAS_USER': 'me'}
        for env, euid, owner, turned_away in [
                (sudo, 0, 1000, True), (doas, 0, 1000, True),
                # Yourself; a shell that sudo -u started for another user.
                ({}, 1000, 1000, False), (sudo, 1001, 1000, False),
                # root's own checkout, and a container, where root is all there is.
                (sudo, 0, 0, False), ({}, 0, 0, False), ({}, 0, 1000, False)]:
            with self.subTest(env=env, euid=euid, owner=owner):
                self.assertEqual(pgo.borrowed_root(env, euid, owner), turned_away)

    @unittest.skipIf(os.name == 'nt' or (hasattr(os, 'geteuid') and os.geteuid() == 0), 'needs a checkout that is not root\'s')
    def test_sudo_make_install_stops_before_root_builds_anything(self):
        with mock.patch.object(os, 'geteuid', return_value=0):
            with self.assertRaisesRegex(BuildError, 'without sudo'):
                self.said(SUDO_USER='me')
            self.assertEqual(self.machine.builds, [])
            # Copying a finished build as root is what root is for.
            runner = self.runner(PREFIX=str(self.prefix), SUDO_USER='me')
            runner.dist(2)
            runner.install()
        self.assertEqual(json.loads((self.prefix / 'bin/poopterm').read_text())['kind'], 'bolted')


class Housekeeping(Runner):
    def names(self):
        return sorted(path.name for path in (self.root / 'target/pgo').iterdir())

    def test_clean_forgets_profiles_and_keeps_the_builds(self):
        runner = self.runner()
        runner.train(2)
        runner.build()
        runner.dist(2)
        runner.clean()
        self.assertEqual(self.names(), ['instrumented', 'optimized'])

    def test_clean_all_forgets_the_builds_too_and_nothing_else(self):
        runner = self.runner()
        runner.dist(2)
        runner.clean_all()
        self.assertFalse((self.root / 'target/pgo').exists())
        self.assertTrue((self.root / 'target/release/poopterm').exists())
        # And has nothing to say the second time.
        runner.clean_all()

    def test_compare_reports_size_and_speed_against_the_plain_build(self):
        runner = self.runner()
        runner.dist(2)
        runner.compare(4)
        rows = [line.split() for line in self.output[-1].splitlines()]
        self.assertEqual([row[0] for row in rows[1:]], ['plain', 'pgo', 'pgo+bolt'])
        self.assertEqual([row[1] for row in rows[1:]], ['100.0', '110.0', '121.0'])
        self.assertEqual([row[2] for row in rows[1:]], ['+0.0%', '+10.0%', '+21.0%'])
        self.assertIn('6806026', rows[1])

    def test_compare_leaves_out_bolt_where_there_is_none(self):
        self.use('aarch64-apple-darwin')
        runner = self.runner()
        runner.dist(2)
        runner.compare(4)
        self.assertEqual([line.split()[0] for line in self.output[-1].splitlines()[1:]], ['plain', 'pgo'])

    def test_compare_leaves_the_shipped_binary_alone(self):
        runner = self.runner()
        runner.dist(2)
        runner.compare(4)
        self.assertEqual(self.shipped()['kind'], 'bolted')
        runner.verify_shipped()

    def test_audit_reads_the_build_and_its_profiles_and_changes_nothing(self):
        self.program(self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-nm')
        runner = self.runner()
        runner.dist(2)
        before = self.manifest()
        self.output.clear()
        runner.audit()
        self.assertIn('Largest symbols:\n00 40 T print_ascii', self.printed())
        self.assertIn('dist/merged-', self.printed().replace(os.sep, '/'))
        self.assertIn('Total functions: 3', self.printed())
        self.assertEqual(self.manifest(), before)
        # No heat map without samples from the CPU.
        self.assertFalse(self.calls('llvm-bolt-heatmap'))

    def test_audit_needs_an_optimized_build(self):
        with self.assertRaisesRegex(BuildError, 'no optimized build'):
            self.runner().audit()
        self.assertFalse(self.calls('llvm-nm', 'llvm-size'))

    def test_audit_draws_a_heat_map_of_sampled_branches(self):
        self.program(self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-nm')
        runner = self.runner()
        runner.train(2)
        runner.build()
        runner.bolt(2, lbr=True)
        runner.audit()
        self.assertEqual(len(self.calls('llvm-bolt-heatmap')), 1)

    def test_compare_needs_an_optimized_build(self):
        with self.assertRaisesRegex(BuildError, 'no optimized build'):
            self.runner().compare(4)


def have_the_real_tools():
    try:
        tools = llvm_tools.Tools()
        for name in llvm_tools.COMPONENTS:
            tools.component(name)
    except BuildError:
        return False
    return shutil.which('cargo') is not None


@unittest.skipUnless(have_the_real_tools(), "needs cargo and rustup's llvm-tools")
class RealToolchain(unittest.TestCase):
    """The runner with the real compiler, on a poopterm of a few lines: what
    the fakes say about names, profiles and cargo is true."""
    MAIN = """use std::hint::black_box;
#[inline(never)] fn trained(n: u64) -> u64 { (0..n).map(|x| black_box(x) % 7).sum() }
#[inline(never)] fn untrained(n: u64) -> u64 { (0..n).map(|x| black_box(x) % 5).sum() }
fn main() {
    let rare = std::env::args().any(|argument| argument == "--rare");
    println!("{}", if rare { untrained(1000) } else { trained(1000) });
}
"""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        (self.root / 'src').mkdir()
        (self.root / 'src/main.rs').write_text(self.MAIN)
        # The compiler this repository pins, and not the machine's default.
        shutil.copy(SOURCE / 'rust-toolchain.toml', self.root)
        (self.root / 'Cargo.toml').write_text(
            '[package]\nname = "poopterm"\nversion = "1.0.0"\nedition = "2021"\n[workspace]\n'
            '[profile.release]\nlto = "fat"\ncodegen-units = 1\nstrip = true\npanic = "abort"\n')
        (self.root / 'Cargo.lock').write_text('version = 4\n\n[[package]]\nname = "poopterm"\nversion = "1.0.0"\n')
        self.output, self.errors = [], []
        # As `main` does: cargo builds the project of the current folder.
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(self.root)
        window = Window()
        window.lacks = 'not in this test'
        env = {name: value for name, value in os.environ.items() if not name.startswith(('CARGO_', 'RUSTFLAGS'))}
        self.runner = pgo.Runner(self.root, env, llvm_tools.run, self.output.append, self.errors.append, window)

    def functions(self, *flags):
        profile = next(self.runner.pgo.glob('merged-*.profdata'))
        return self.runner.run([self.runner.tools.component('llvm-profdata'), 'show', '--all-functions', *flags, profile])

    def test_the_profile_names_the_functions_of_the_optimized_build(self):
        self.runner.train(1)
        self.runner.build()
        self.assertTrue(self.runner.optimized.exists())
        if self.runner.target.bolt:
            self.assertRegex('\n'.join(self.output), r'the profile covers [1-9]\d* of the [1-9]\d* poopterm functions')

    def test_only_what_ran_is_in_the_profile(self):
        self.runner.train(1)
        self.runner.build()
        named = self.functions()
        self.assertRegex(named, r'poopterm7trained')
        self.assertNotRegex(named, r'poopterm9untrained')

    @unittest.skipUnless(sys.platform == 'linux', 'only builds for BOLT keep the symbols this looks at')
    def test_another_cargo_setting_in_training_is_caught(self):
        # What happened from #75 on: the names differ, and rustc says nothing.
        runner = self.runner
        instrument = runner.cargo
        runner.cargo = lambda kind, *flags, **how: instrument(kind, *flags, **dict(how, symbols=kind == 'optimized'))
        runner.train(1)
        with self.assertRaisesRegex(BuildError, 'knows none of the'):
            runner.build()


class CommandLine(Runner):
    def main(self, *args, **env):
        return pgo.main(args, self.runner(**env))

    def test_the_default_trains_and_builds(self):
        self.assertEqual(self.main(), 0)
        self.assertEqual([build['args'][-1].rsplit(os.sep, 1)[1] for build in self.machine.builds],
                         ['instrumented', 'optimized'])
        self.assertIn(['--benchmark', '--repeat', '1', '--mib', '8'], self.trainings())

    def test_the_training_size_is_passed_on(self):
        self.assertEqual(self.main('dist', '3'), 0)
        self.assertEqual([run for run in self.trainings() if run[4] == '3'], [['--benchmark', '--repeat', '1',
                                                                             '--mib', '3']] * 2)

    def test_path_prints_the_optimized_binary(self):
        self.assertEqual(self.main('path'), 0)
        self.assertEqual(self.output, [str(self.root / f'target/pgo/optimized/{LINUX}/release/poopterm')])

    def test_a_failure_is_one_line_and_an_exit_status(self):
        self.assertEqual(self.main('build'), 1)
        self.assertEqual(len(self.errors), 1)
        self.assertTrue(self.errors[0].startswith('pgo: no profiles yet'))

    def test_describe_needs_no_compiler(self):
        # The release job packages what a container built, and has no Rust.
        self.runner().dist(2)
        with tempfile.TemporaryDirectory() as empty:
            (self.root / 'scripts').mkdir()
            for name in ['pgo.py', 'llvm_tools.py', 'window_training.py']:
                shutil.copy(SOURCE / 'scripts' / name, self.root / 'scripts')
            result = subprocess.run([sys.executable, str(self.root / 'scripts/pgo.py'), 'describe'],
                                    env=dict(os.environ, PATH=empty), capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(result.stdout.startswith('Built with profile-guided optimization and BOLT'), result.stdout)

    def test_describe_without_a_build_fails_so_the_notes_go_without_it(self):
        self.assertEqual(self.main('describe'), 1)
        self.assertEqual(self.output, [])
        self.assertIn('manifest.json', self.warned())

    def test_bolt_takes_the_size_and_the_way_to_profile(self):
        self.assertEqual(self.main('all', '3'), 0)
        self.machine.calls.clear()
        self.assertEqual(self.main('bolt', '3'), 0)
        self.assertEqual((len(self.trainings()), self.calls('perf')), (2, []))
        self.machine.calls.clear()
        self.assertEqual(self.main('bolt', '3', '--lbr'), 0)
        self.assertEqual(self.calls('perf')[0][-2:], ['--mib', '3'])

    def test_install_check_answers_by_its_exit_status_and_builds_nothing(self):
        stage = str(self.base / 'stage')
        self.assertEqual(self.main('install-check', DESTDIR=stage), 0)
        self.use('x86_64-pc-windows-msvc')
        self.assertEqual(self.main('install-check', DESTDIR=stage), 1)
        self.assertIn('no installer for Windows', self.warned())
        self.assertEqual(self.machine.builds, [])

    def test_the_command_make_runs_announces_the_build_or_fails(self):
        self.assertEqual(self.main('install-check', PREFIX=str(self.base / 'prefix')), 0)
        self.assertIn(f'{LINUX}: LTO, PGO and BOLT, for any x86_64 CPU', self.printed())
        self.output.clear()
        (self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-profdata').unlink()
        self.assertEqual(self.main('install-check', PREFIX=str(self.base / 'prefix')), 1)
        self.assertIn('scripts/install.sh', self.warned())
        self.assertEqual((self.output, self.machine.builds), ([], []))

    def test_doctor_fails_when_a_needed_tool_is_missing(self):
        self.assertEqual(self.main('doctor'), 0)
        (self.base / f'sysroot/lib/rustlib/{LINUX}/bin/llvm-strip').unlink()
        self.assertEqual(self.main('doctor'), 1)

    def test_every_command_is_in_the_help(self):
        for command in pgo.COMMANDS:
            self.assertRegex(pgo.__doc__, rf'(?m)^  {command}\b', command)


@unittest.skipIf(os.name == 'nt', 'make and sh')
class Entrances(unittest.TestCase):
    def make(self, *args):
        return subprocess.check_output(['make', '-n', *args], cwd=SOURCE, text=True).splitlines()

    def test_make_checks_builds_then_installs(self):
        env = 'POOPTERM_PORTABLE=0 TUNE= SESSIONS=0'
        # pgo-install is the older name.
        for target in ['install', 'pgo-install']:
            self.assertEqual(self.make(target, 'PGO_MIB=3'), [
                'PREFIX=/usr/local POOPTERM_PORTABLE=0 TUNE= DESTDIR= sh scripts/pgo.sh install-check',
                f'{env} DESTDIR= sh scripts/pgo.sh dist 3',
                'PREFIX=/usr/local DESTDIR= sh scripts/pgo.sh install'])

    def test_make_stops_at_the_first_step_that_fails(self):
        # Never a build after a failed check, nor a copy of a failed build.
        steps = ['install-check', 'dist', 'install']
        for failing in [*steps, None]:
            with self.subTest(failing=failing), tempfile.TemporaryDirectory() as directory:
                (Path(directory) / 'scripts').mkdir()
                shutil.copy(SOURCE / 'Makefile', directory)
                (Path(directory) / 'scripts/pgo.sh').write_text(f'echo "$1" >> log\n[ "$1" != "{failing}" ]\n')
                made = subprocess.run(['make', 'install'], cwd=directory, capture_output=True, check=False)
                self.assertEqual(made.returncode == 0, failing is None)
                ran = (Path(directory) / 'log').read_text().split()
                self.assertEqual(ran, steps[:steps.index(failing) + 1] if failing else steps)

    def test_make_alone_stays_the_quick_plain_build(self):
        for target in [[], ['all']]:
            self.assertEqual(self.make(*target), ['sh scripts/build.sh --release --locked'])

    def test_make_passes_the_choices_on(self):
        lines = self.make('install', 'TUNE=native', 'SESSIONS=1', 'POOPTERM_PORTABLE=1', 'DESTDIR=/s', 'PREFIX=/usr')
        # What it announces is decided by the same choices as the build.
        self.assertIn('PREFIX=/usr POOPTERM_PORTABLE=1 TUNE=native DESTDIR=/s sh', lines[0])
        self.assertIn('POOPTERM_PORTABLE=1 TUNE=native SESSIONS=1 DESTDIR=/s sh', lines[1])
        self.assertIn('PREFIX=/usr DESTDIR=/s', lines[2])

    def test_make_targets_reach_their_commands(self):
        for target, command in [('pgo', 'all 8'), ('pgo-use', 'use'), ('pgo-build', 'build'), ('bolt', 'bolt 8'),
                                ('pgo-compare', 'compare'), ('pgo-clean', 'clean'), ('pgo-clean-all', 'clean-all'),
                                ('doctor', 'doctor')]:
            self.assertEqual(self.make(target), [f'sh scripts/pgo.sh {command}'])

    def test_the_makefile_keeps_to_what_every_make_reads(self):
        # FreeBSD's make knows no $(shell ...), ifeq or := conditionals of GNU's.
        makefile = (SOURCE / 'Makefile').read_text()
        self.assertNotRegex(makefile, r'(?m)^(ifeq|ifneq|ifdef|ifndef|else|endif|define|export)\b|\$\((shell|if|wildcard) ')

    def shim(self, pythons, *args):
        with tempfile.TemporaryDirectory() as directory:
            for name in pythons:
                path = Path(directory) / name
                path.write_text(f'#!/bin/sh\necho {name} "$@"\n')
                path.chmod(0o755)
            for name in ['dirname', 'sh']:
                (Path(directory) / name).symlink_to(shutil.which(name))
            return subprocess.run([shutil.which('sh'), str(SOURCE / 'scripts/pgo.sh'), *args], env={'PATH': directory},
                                  capture_output=True, text=True, check=False)

    def test_the_old_script_hands_everything_to_the_runner(self):
        result = self.shim(['python3'], 'dist', '3')
        self.assertEqual(result.stdout.split(), ['python3', str(SOURCE / 'scripts/pgo.py'), 'dist', '3'])

    def test_a_python_without_a_plain_name_is_found(self):
        # FreeBSD's python311 package installs python3.11 only.
        self.assertTrue(self.shim(['python3.11']).stdout.startswith('python3.11 '))

    def test_no_python_is_said_plainly(self):
        result = self.shim([])
        self.assertEqual(result.returncode, 1)
        self.assertIn('pgo.sh: needs Python 3.10 or newer', result.stderr)


if __name__ == '__main__':
    unittest.main()
