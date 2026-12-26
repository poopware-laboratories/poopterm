#!/usr/bin/env python3
"""Profile-guided optimization: builds poopterm instrumented, trains it, and
rebuilds it optimized for what the training ran. On 64-bit Linux, BOLT then
lays that build out again from a profile of its own.

usage: scripts/pgo.py [COMMAND] [MIB]

  all [MIB]        instrument, train on the benchmark, build (the default)
  train [MIB]      run the benchmark corpus (default 8 MiB each), as floods
                   and as small interactive writes
  use              open the instrumented terminal and use it; closing it
                   saves what you did as training
  build            merge every profile so far and build optimized
  bolt [MIB]       Linux: profile the PGO build with llvm-bolt and lay it out
                   again; --lbr samples this CPU's branch records instead
                   (perf and perf2bolt, on real hardware only)
  dist [MIB]       what releases ship, at target/release/poopterm: PGO, and
                   BOLT on x86-64 Linux. If BOLT fails, the PGO build; if PGO does,
                   a plain one. Says so, and in target/pgo/manifest.json
  install-check    what `dist` would build here, and whether `install` could
                   work, before building for it
  install          install what `dist` built, and check it (not on Windows)
  describe         one line on how `dist` built its binary
  compare [MIB]    size and speed of the plain, PGO and BOLT builds
  audit            largest symbols and profile summary of the PGO build
  doctor           the tools found and their versions; changes nothing
  path             print the optimized binary's path
  clean            forget all profiles, keep the builds
  clean-all        forget the builds too

`dist` trains from scratch: profiles from `train` and `use` add up for
`build`, and join a `dist` only with SESSIONS=1. TUNE=native tunes for this
CPU, TUNE=portable for any; POOPTERM_PORTABLE=1 always means portable.
LLVM_BOLT, MERGE_FDATA and PERF2BOLT name BOLT's tools when they carry a
version suffix, as Debian's llvm-bolt-23 does."""
import argparse
import hashlib
import json
import os
import re
import shutil
import sys
from pathlib import Path

import llvm_tools
import window_training
from llvm_tools import BuildError

COMMANDS = ['all', 'train', 'use', 'build', 'bolt', 'dist', 'install-check', 'install', 'describe', 'compare', 'audit',
            'doctor', 'path', 'clean', 'clean-all']
# Interactive programs write a few bytes at a time (key echo, prompts) and
# get a frame for most writes, so the second run profiles that.
INTERACTIVE = ['--kib', '64', '--read', '16', '--frame-every', '64']
# Without huge-page alignment the new code fits the old text, so the binary
# keeps its size.
LAYOUT = ['-reorder-blocks=ext-tsp', '-reorder-functions=cdsort', '-split-functions', '-split-all-cold', '-split-eh',
          '-icf', '-use-gnu-stack', '-no-huge-pages', '-use-old-text']


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def describe(root):
    """One line for the release notes, from the manifest alone: the packages
    are built in a container, and the machine around it may have no Rust."""
    manifest = json.loads((Path(root) / 'target/pgo/manifest.json').read_text())
    how = {'pgo+bolt': 'with profile-guided optimization and BOLT', 'pgo': 'with profile-guided optimization',
           'release': 'as a plain release build'}[manifest['tier']]
    return f"Built {how} (rustc {manifest['rustc']}, LLVM {manifest['llvm']})."


def borrowed_root(env, euid, owner):
    """Whether sudo or doas runs this in a checkout of someone else's, where
    a build would leave files that are root's."""
    return euid == 0 and owner != 0 and bool(env.get('SUDO_USER') or env.get('DOAS_USER'))


class Runner:
    def __init__(self, root, env=None, run=llvm_tools.run, out=print, err=lambda text: print(text, file=sys.stderr),
                 window=window_training):
        self.root, self.run, self.out, self.err, self.window = Path(root), run, out, err, window
        self.env = dict(os.environ if env is None else env)
        self.tools = llvm_tools.Tools(self.env, run)
        self.target = self.tools.target
        self.pgo = self.root / 'target/pgo'
        # What `train` and `use` add to; `dist` has a directory of its own.
        self.profiles = self.pgo / 'profiles'
        self.instrumented = self.built('instrumented')
        self.optimized = self.built('optimized')
        self.bolt_dir = self.pgo / 'bolt'
        self.release = self.root / 'target/release' / self.target.binary
        self.manifest = self.pgo / 'manifest.json'

    def built(self, kind):
        return self.pgo / kind / self.target.triple / 'release' / self.target.binary

    def warn(self, text):
        # GitHub shows lines that start this way on the run's page.
        self.err(f'::warning::pgo: {text}')

    # Builds

    def cargo(self, kind, *flags, shipping=False, symbols=False):
        """Builds for the host by name, so the flags reach poopterm and its
        dependencies but not build scripts, in a directory of the kind's own."""
        level = llvm_tools.tuning(self.env, self.target, shipping)
        dropped = ('RUSTFLAGS', 'CARGO_PROFILE_RELEASE_STRIP')
        env = {name: value for name, value in self.env.items() if name not in dropped}
        env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(llvm_tools.rustflags(self.env, self.target, level, flags))
        if symbols:
            env['CARGO_PROFILE_RELEASE_STRIP'] = 'false'
        self.run(['cargo', 'build', '--release', '--locked', '--target', self.target.triple,
                  '--target-dir', self.pgo / kind], env=env)
        return self.built(kind)

    def instrument(self, shipping=False):
        self.profiles.mkdir(parents=True, exist_ok=True)
        return self.cargo('instrumented', f'-Cprofile-generate={self.profiles}', shipping=shipping,
                          symbols=self.target.bolt)

    def plain(self, shipping=False):
        return self.cargo('plain', shipping=shipping)

    def optimize(self, profile, shipping=False):
        """BOLT needs the relocations to move code, and the symbols; what
        ships is stripped afterwards. Other systems build as a release does.
        `instrument` must ask for the same: cargo's profile settings are part
        of the hash in every symbol, and a profile finds functions by symbol."""
        relocations = ['-Clink-arg=-Wl,--emit-relocs'] if self.target.bolt else []
        binary = self.cargo('optimized', *relocations, f'-Cprofile-use={profile}', shipping=shipping,
                            symbols=self.target.bolt)
        if self.target.bolt:
            self.check_profile(binary, profile)
        return binary

    def check_profile(self, binary, profile):
        """The compiler ignores a profile of other functions without a word."""
        listed = self.run([self.tools.component('llvm-profdata'), 'show', '--all-functions', profile])
        known = set(re.findall(r'^  (?:\S+;)?(\S+):$', listed, re.MULTILINE))
        symbols = [line.split() for line in self.run([self.tools.component('llvm-nm'), binary]).splitlines()]
        ours = {symbol[2] for symbol in symbols if len(symbol) == 3 and symbol[1] in 'tT' and 'poopterm' in symbol[2]}
        if not ours & known:
            raise BuildError(f"the profile knows none of the {len(ours)} poopterm functions, so it is another build's; "
                             'run scripts/pgo.py clean and train again')
        self.out(f'pgo: the profile covers {len(ours & known)} of the {len(ours)} poopterm functions')

    # Profiles

    def run_training(self, name, binary, log, mib, env=None):
        self.out(f'pgo: training the {name} build; it runs slower than the optimized build, so its numbers are not '
                 f'the real ones (log: {log})')
        log.parent.mkdir(parents=True, exist_ok=True)
        try:
            with log.open('w') as output:
                for size in (['--mib', str(mib)], INTERACTIVE):
                    self.run([binary, '--benchmark', '--repeat', '1', *size], env=env, log=output)
                self.train_window(binary, env or self.env, output)
        except BuildError:
            self.err(f'pgo: training log:\n{log.read_text()}')
            raise

    def train_window(self, binary, env, log):
        """The benchmark opens no window; a real one trains the rest: input,
        the UI, the shell's PTY and what puts frames on the screen."""
        if self.target.system not in ('linux', 'freebsd'):
            return
        try:
            if lacks := self.window.missing(env):
                raise window_training.WindowError(lacks)
            self.out(f"pgo: trained in a window: {', '.join(self.window.train(binary, env, log))}")
        except (window_training.WindowError, OSError) as error:
            self.warn(f'no training in a window: {error}')

    def train(self, mib):
        if not self.instrumented.exists():
            self.instrument()
        self.run_training('instrumented', self.instrumented, self.pgo / 'training.log', mib)

    def use(self):
        if not self.instrumented.exists():
            self.instrument()
        self.out('Use this terminal as usual; its profile is saved when you close it.')
        self.run([self.instrumented], show=True)

    def merge(self, raws, directory):
        """Merges profiles into a file named after its contents: cargo looks
        at its flags, not the file, to see whether dependencies are fresh.
        Functions that never ran are left out: counted zero times, they would
        be compiled as not worth optimizing, whatever training missed."""
        merged = directory / 'merged.tmp'
        self.run([self.tools.component('llvm-profdata'), 'merge', '--sparse', '-o', merged, *raws])
        final = directory / f'merged-{sha256(merged)[:12]}.profdata'
        for old in directory.glob('merged-*.profdata'):
            old.unlink()
        merged.replace(final)
        return final

    def build(self):
        raws = sorted(self.profiles.glob('*.profraw'))
        if not raws:
            raise BuildError('no profiles yet; run scripts/pgo.py train first')
        binary = self.optimize(self.merge(raws, self.pgo))
        self.out(f'Optimized build: {binary}')

    # BOLT

    def bolt(self, mib, lbr=False):
        """Lays the PGO build out again for the code its training runs: hot
        blocks and functions together, cold ones split off."""
        if not self.target.bolt:
            raise BuildError(f'BOLT is not available on {self.target.triple}')
        if problem := self.tools.bolt_problem():
            if problem.startswith('no '):
                raise BuildError(problem)
            self.warn(problem)
        if not self.optimized.exists():
            self.build()
        # Before the last run's results are deleted.
        found = self.tools.inspect(self.optimized)
        if not found.has_relocations or not found.has_symbols:
            lacks = 'symbols' if found.has_relocations else 'relocations'
            raise BuildError(f'{self.optimized} has no {lacks}, which BOLT needs; build it again')
        shutil.rmtree(self.bolt_dir, ignore_errors=True)
        self.bolt_dir.mkdir(parents=True)
        profile = self.sample(mib) if lbr else self.count(mib)
        bolted = self.bolt_dir / self.target.binary
        self.run([self.tools.external('llvm-bolt'), self.optimized, '-o', bolted, f'-data={profile}', *LAYOUT])
        # The note tells a bolted binary, and llvm-strip would drop it.
        self.run([self.tools.component('llvm-strip'), '--keep-section=.note.bolt_info', bolted])
        if not self.tools.inspect(bolted).bolted:
            raise BuildError(f'{bolted} was not laid out by BOLT')
        self.run([bolted, '--version'])
        self.out(f'Bolted build: {bolted}')
        return bolted

    def count(self, mib):
        """BOLT's profile by instrumentation, which works everywhere, CI's
        virtual machines included."""
        instrumented, merged = self.bolt_dir / 'instrumented', self.bolt_dir / 'merged.fdata'
        self.run([self.tools.external('llvm-bolt'), self.optimized, '-o', instrumented, '-instrument',
                  f"-instrumentation-file={self.bolt_dir / 'profile'}", '-instrumentation-file-append-pid'])
        self.run_training('BOLT-instrumented', instrumented, self.bolt_dir / 'training.log', mib)
        merged.write_text(self.run([self.tools.external('merge-fdata'), *sorted(self.bolt_dir.glob('profile.*.fdata'))]))
        return merged

    def sample(self, mib):
        """BOLT's profile from the CPU's own branch records."""
        samples, profile = self.bolt_dir / 'perf.data', self.bolt_dir / 'merged.fdata'
        try:
            self.run(['perf', 'record', '-e', 'cycles:u', '-j', 'any,u', '-o', samples, '--', self.optimized,
                      '--benchmark', '--repeat', '1', '--mib', str(mib)])
        except BuildError as error:
            raise BuildError(f'{error}; --lbr needs a CPU with branch records, and no virtual machine') from error
        self.run([self.tools.external('perf2bolt') or 'perf2bolt', '-p', samples, '-o', profile, self.optimized])
        return profile

    # What ships

    def dist(self, mib):
        self.manifest.unlink(missing_ok=True)
        without_bolt = self.without_bolt()
        stages = {'pgo': 'ran', 'bolt': without_bolt}
        try:
            binary, tier = self.optimize(self.fresh_profile(mib), shipping=True), 'pgo'
        except BuildError as error:
            self.warn(f'PGO failed ({error}); shipping a plain release build')
            stages['pgo'] = f'failed: {error}'
            if self.target.ships_bolt:
                stages['bolt'] = 'skipped: no PGO build'
            binary, tier = self.plain(shipping=True), 'release'
        if tier == 'pgo' and self.target.ships_bolt:
            try:
                if without_bolt:
                    self.warn(f"{without_bolt.removeprefix('skipped: ')}; shipping the PGO build")
                else:
                    binary, tier, stages['bolt'] = self.bolt(mib), 'pgo+bolt', 'ran'
            except BuildError as error:
                stages['bolt'] = f'failed: {error}'
                self.warn(f'BOLT failed ({error}); shipping the PGO build')
        self.place(binary, strip=tier == 'pgo' and self.target.bolt)
        self.verify(self.release)
        self.record(tier, stages)

    def without_bolt(self):
        """Why `dist` stops at PGO on this system, or None."""
        if not self.target.bolt:
            return 'not available here'
        if not self.target.ships_bolt:
            return "not used: it would undo the linker's fix for Cortex-A53 CPUs"
        return (problem := self.tools.bolt_problem()) and f'skipped: {problem}'

    def tuned(self):
        """What CPU `dist` builds for: RUSTFLAGS, native or portable."""
        flags = llvm_tools.rustflags(self.env, self.target, '')
        return ('RUSTFLAGS' if any('target-cpu' in flag for flag in flags)
                else llvm_tools.tuning(self.env, self.target, True))

    def fresh_profile(self, mib):
        """Trained by this run alone, plus the saved sessions if asked."""
        self.tools.component('llvm-profdata')
        directory = self.pgo / 'dist'
        shutil.rmtree(directory, ignore_errors=True)
        directory.mkdir(parents=True)
        binary = self.instrument(shipping=True)
        env = dict(self.env, LLVM_PROFILE_FILE=str(directory / 'poopterm-%m-%p.profraw'))
        self.run_training('instrumented', binary, directory / 'training.log', mib, env)
        sessions = self.profiles.glob('*.profraw') if self.env.get('SESSIONS') == '1' else ()
        return self.merge(sorted([*directory.glob('*.profraw'), *sessions]), directory)

    def place(self, binary, strip):
        """Puts the binary where packaging expects it, as a new file: cargo
        hard-links that path to its own copy, which must stay as it is."""
        self.release.parent.mkdir(parents=True, exist_ok=True)
        fresh = self.release.with_name(f'.{self.release.name}.new')
        if strip:
            self.run([self.tools.component('llvm-strip'), '-o', fresh, binary])
        else:
            shutil.copy2(binary, fresh)
        fresh.replace(self.release)

    def version(self):
        return re.search(r'(?m)^version = "(.*)"', (self.root / 'Cargo.toml').read_text())[1]

    def verify(self, path):
        """That a binary may ship: this machine's, stripped, and starting. A
        toolchain without llvm-tools can still build and start a plain one."""
        try:
            found = self.tools.inspect(path)
        except BuildError as error:
            self.warn(f'{path.name} was not inspected: {error}')
        else:
            if found.arch != self.target.arch or found.format != self.target.format:
                raise BuildError(f'{path} is for {found.arch}, not {self.target.arch}')
            if found.has_symbols:
                raise BuildError(f'{path} still holds symbols')
        said = self.run([path, '--version']).strip()
        if said != f'poopterm {self.version()}':
            raise BuildError(f'{path} says {said!r}, not version {self.version()}')

    def record(self, tier, stages):
        manifest = {
            'target': self.target.triple, 'version': self.version(), 'tier': tier, 'stages': stages,
            'tuning': self.tuned(),
            'rustc': self.tools.rustc, 'llvm': self.tools.llvm, 'tools': self.tools.versions(),
            'size': self.release.stat().st_size, 'sha256': sha256(self.release)}
        self.manifest.write_text(json.dumps(manifest, indent=2) + '\n')
        stripped = 'debug info in the .pdb' if self.target.system == 'windows' else 'stripped'
        self.out(f"pgo: {self.release}\n  build   {tier} (PGO {stages['pgo']}; BOLT {stages['bolt']})\n"
                 f"  tuning  {manifest['tuning']}, {self.target.triple}\n  size    {manifest['size']} bytes, {stripped}")

    def shipped(self):
        if not self.manifest.exists() or not self.release.exists():
            raise BuildError('no finished build; run scripts/pgo.py dist first')
        return json.loads(self.manifest.read_text())

    def verify_shipped(self):
        built = self.shipped()
        if sha256(self.release) != built['sha256']:
            raise BuildError(f'{self.release} has changed since dist built it; run scripts/pgo.py dist again')
        self.verify(self.release)

    # Installing

    def install_root(self):
        return Path(self.env.get('DESTDIR', '') + (self.env.get('PREFIX') or '/usr/local'))

    def prepare(self):
        """For `make install`, before its builds: says what they will be, and
        stops over what would only fail after them."""
        try:
            self.check_install()
        except llvm_tools.MissingComponent as error:
            raise BuildError(f'{error}; or install a plain release build with scripts/install.sh') from error
        if hasattr(os, 'geteuid') and borrowed_root(self.env, os.geteuid(), self.root.stat().st_uid):
            raise BuildError('run this without sudo: it builds as you, and asks for root itself to copy the files')
        without_bolt = self.without_bolt()
        cpu = {'RUSTFLAGS': 'the CPU in RUSTFLAGS', 'native': 'this CPU only',
               'portable': f'any {self.target.arch} CPU'}[self.tuned()]
        self.out(f"pgo: {self.target.triple}: {'LTO and PGO' if without_bolt else 'LTO, PGO and BOLT'}, for {cpu}")
        if without_bolt:
            self.out(f'pgo: without BOLT: {without_bolt}')
        self.out('pgo: this builds Poopterm twice and trains it in between, which takes minutes')

    def check_install(self):
        """What would only fail after three builds."""
        if self.target.system == 'windows':
            raise BuildError(f'there is no installer for Windows; copy {self.release} where you want it')
        self.tools.component('llvm-profdata')
        place = self.install_root()
        while not place.exists():
            place = place.parent
        helper = any(shutil.which(tool, path=self.env.get('PATH')) for tool in ('sudo', 'doas'))
        if not os.access(place, os.W_OK) and not helper:
            raise BuildError(f'{self.install_root()} is not writable, and there is no sudo or doas')

    def install(self):
        self.check_install()
        self.verify_shipped()
        env = dict(self.env, PREFIX=self.env.get('PREFIX') or '/usr/local', POOPTERM_BIN=str(self.release))
        self.run(['sh', self.root / 'scripts/install.sh', '--no-build'], env=env, show=True)
        installed = self.install_root() / 'bin/poopterm'
        if sha256(installed) != self.shipped()['sha256']:
            raise BuildError(f'{installed} is not the binary just built')
        self.verify(installed)
        self.out(f"Installed and checked {installed} ({self.shipped()['tier']}).")

    # Reports

    def compare(self, mib):
        if not self.optimized.exists():
            raise BuildError('no optimized build; run scripts/pgo.py all first')
        builds = [('plain', self.plain()), ('pgo', self.optimized), ('pgo+bolt', self.bolt_dir / self.target.binary)]
        rows, base = [f"{'build':<10}{'parse MB/s':>12}{'':>8}{'+render':>10}{'':>8}{'text':>12}"], None
        for name, binary in builds:
            if not binary.exists():
                continue
            table = self.run([binary, '--benchmark', '--mib', str(mib)])
            self.out(f'== {name}: {binary}\n{table}')
            speeds = [float(speed) for speed in re.search(r'(?m)^overall +(\S+) +(\S+)', table).groups()]
            base = base or speeds
            (parse, parsed), (render, rendered) = ((f'{speed:.1f}', f'{speed / first - 1:+.1%}')
                                                   for speed, first in zip(speeds, base, strict=True))
            text = self.run([self.tools.component('llvm-size'), binary]).splitlines()[1].split()[0]
            rows.append(f'{name:<10}{parse:>12}{parsed:>8}{render:>10}{rendered:>8}{text:>12}')
        self.out('\n'.join(rows))

    def audit(self):
        """What the build's own tools say about it; nothing depends on this."""
        if not self.optimized.exists():
            raise BuildError('no optimized build; run scripts/pgo.py all first')
        self.out(self.run([self.tools.component('llvm-size'), self.optimized]))
        symbols = self.run([self.tools.component('llvm-nm'), '--size-sort', '--reverse-sort', '--print-size',
                            '--demangle', self.optimized])
        self.out('Largest symbols:\n' + '\n'.join(symbols.splitlines()[:15]))
        for profile in [*self.pgo.glob('merged-*.profdata'), *self.pgo.glob('dist/merged-*.profdata')]:
            self.out(f'{profile}:\n' + self.run([self.tools.component('llvm-profdata'), 'show', '--topn=10', profile]))
        samples = self.bolt_dir / 'perf.data'
        if samples.exists():
            self.run(['llvm-bolt-heatmap', '-p', samples, '-o', self.bolt_dir / 'heatmap', self.optimized])
            self.out(f"Heat map: {self.bolt_dir / 'heatmap'}")

    def clean(self):
        for directory in (self.profiles, self.pgo / 'dist', self.bolt_dir):
            shutil.rmtree(directory, ignore_errors=True)
        for path in [self.pgo / 'training.log', self.manifest, *self.pgo.glob('merged*')]:
            path.unlink(missing_ok=True)

    def clean_all(self):
        shutil.rmtree(self.pgo, ignore_errors=True)


def main(argv=None, runner=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter,
                                     usage=argparse.SUPPRESS)
    parser.add_argument('command', nargs='?', default='all', choices=COMMANDS, help=argparse.SUPPRESS)
    parser.add_argument('mib', nargs='?', type=int, help=argparse.SUPPRESS)
    parser.add_argument('--lbr', action='store_true', help=argparse.SUPPRESS)
    options = parser.parse_args(argv)
    mib = options.mib or (16 if options.command == 'compare' else 8)
    root = Path(__file__).resolve().parents[1]
    try:
        if options.command == 'describe':
            print(describe(runner.root if runner else root))
            return 0
        runner = runner or Runner(root)
        if options.command == 'doctor':
            return 0 if runner.tools.doctor(runner.out) else 1
        if options.command == 'path':
            runner.out(str(runner.optimized))
        elif options.command == 'all':
            runner.instrument()
            runner.train(mib)
            runner.build()
        elif options.command == 'bolt':
            runner.bolt(mib, options.lbr)
        elif options.command in ('train', 'dist', 'compare'):
            getattr(runner, options.command)(mib)
        elif options.command == 'install-check':
            runner.prepare()
        else:
            getattr(runner, options.command.replace('-', '_'))()
    except (BuildError, OSError) as error:
        (runner.err if runner else lambda text: print(text, file=sys.stderr))(f'pgo: {error}')
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
