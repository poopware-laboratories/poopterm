"""What a build can do on each system, the compiler flags it gets, and the
LLVM tools around it: where they are, which version, and what they say about
a binary. scripts/pgo.py builds with it. Nothing here installs anything.

The tools that read rustc's own output (llvm-profdata above all) come from
the toolchain's llvm-tools component, whose LLVM is rustc's. BOLT is not in
it, so that comes from the PATH, or from LLVM_BOLT and MERGE_FDATA."""
import os
import re
import shutil
import subprocess
from pathlib import Path
from typing import NamedTuple

COMPONENTS = ['llvm-profdata', 'llvm-readobj', 'llvm-strip', 'llvm-size', 'llvm-nm']
EXTERNAL = {'llvm-bolt': 'LLVM_BOLT', 'merge-fdata': 'MERGE_FDATA', 'perf2bolt': 'PERF2BOLT'}
# `pgo.py audit` and curious people; no build needs them.
OPTIONAL = ['llvm-objdump', 'llvm-symbolizer', 'llvm-cov', 'llvm-bolt-heatmap', 'llvm-ar', 'llvm-ranlib',
            'opt', 'ld.lld']
# As in .cargo/config.toml, which these flags replace, and scripts/build.sh.
X86_64_V2 = '-Ctarget-feature=+sse3,+ssse3,+sse4.1,+sse4.2,+popcnt,+cmpxchg16b'
SYSTEMS = {'-linux-': ('linux', 'elf'), '-apple-darwin': ('macos', 'mach-o'),
           '-freebsd': ('freebsd', 'elf'), '-windows-': ('windows', 'coff')}


class BuildError(Exception):
    """A step that failed, or cannot run here."""


class MissingComponent(BuildError):
    """The toolchain lacks its llvm-tools."""


def run(args, env=None, log=None, show=False):
    """Runs a tool and returns what it printed; with `log`, everything it
    prints goes to that open file instead, and with `show`, to the screen.
    A failure is a BuildError."""
    args = [str(arg) for arg in args]
    try:
        result = subprocess.run(args, env=env, stdout=None if show else log or subprocess.PIPE,
                                stderr=subprocess.STDOUT if log else None, check=False)
    except OSError as error:
        raise BuildError(f'{args[0]}: {error.strerror}') from error
    if result.returncode != 0:
        raise BuildError(f'{Path(args[0]).name} failed (exit status {result.returncode})')
    return '' if log or show else result.stdout.decode(errors='replace')


class Target:
    """A target triple and what its binaries allow."""

    def __init__(self, triple):
        self.triple = triple
        self.arch = triple.split('-', 1)[0]
        for part, (system, form) in SYSTEMS.items():
            if part in triple:
                self.system, self.format = system, form
                break
        else:
            raise BuildError(f'{triple} is not a system Poopterm builds for')
        # BOLT rewrites Linux ELF binaries only, and 64-bit ones.
        self.bolt = self.system == 'linux' and self.arch in ('x86_64', 'aarch64')
        # Linkers work around a bug of Cortex-A53 CPUs (erratum 843419), and
        # BOLT, which moves the code again, does not. The arm64 package is for
        # phones and boards, many of which have one.
        self.ships_bolt = self.bolt and self.arch == 'x86_64'
        self.binary = 'poopterm.exe' if self.system == 'windows' else 'poopterm'


def tuning(env, target, shipping):
    """`native` or `portable`. What ships is portable unless told otherwise;
    local macOS builds tune to this machine, as scripts/build.sh does."""
    choice = env.get('TUNE', '')
    if choice not in ('', 'native', 'portable'):
        raise BuildError(f'TUNE is {choice!r}; use native or portable')
    portable = env.get('POOPTERM_PORTABLE', '1' if shipping and not choice else '0')
    if portable == '1':
        return 'portable'
    local = target.system == 'macos' and not env.get('CI') and not env.get('DESTDIR')
    return choice or ('native' if local else 'portable')


def rustflags(env, target, level, extra=()):
    """The compiler flags, as a list, so a path may hold spaces. They replace
    .cargo/config.toml's, whose CPU level and musl linking are added back."""
    if 'CARGO_ENCODED_RUSTFLAGS' in env:
        flags = [flag for flag in env['CARGO_ENCODED_RUSTFLAGS'].split('\x1f') if flag]
    else:
        flags = env.get('RUSTFLAGS', '').split()
    if not any('target-cpu' in flag for flag in flags):
        if level == 'native':
            flags.append('-Ctarget-cpu=native')
        elif target.arch == 'x86_64':
            flags.append(X86_64_V2)
    if target.triple.endswith('-musl'):
        flags.append('-Ctarget-feature=-crt-static')
    return flags + list(extra)


class Binary(NamedTuple):
    """What llvm-readobj says about a binary."""
    format: str
    arch: str
    sections: frozenset

    @property
    def has_symbols(self):
        return bool(self.sections & {'.symtab', '.debug_info'})

    @property
    def has_relocations(self):
        return '.rela.text' in self.sections

    @property
    def bolted(self):
        return '.note.bolt_info' in self.sections


class Tools:
    """The compiler and LLVM tools of this machine, found through `env`."""

    def __init__(self, env=None, run=run):
        self.env = os.environ if env is None else env
        self.run = run
        lines = run(['rustc', '-vV']).splitlines()
        about = dict(line.split(': ', 1) for line in lines if ': ' in line)
        self.target = Target(about['host'])
        self.rustc = lines[0].removeprefix('rustc ')
        self.llvm = about['LLVM version']
        self.bin = Path(run(['rustc', '--print', 'sysroot']).strip()) / 'lib/rustlib' / self.target.triple / 'bin'

    def component(self, name):
        """A tool of the toolchain's llvm-tools component."""
        path = self.bin / (f'{name}.exe' if self.target.system == 'windows' else name)
        if not path.exists():
            raise MissingComponent(f'no {name}; run: rustup component add llvm-tools')
        return path

    def name(self, tool):
        return self.env.get(EXTERNAL[tool]) or tool

    def external(self, tool):
        """BOLT's tools, or None."""
        return shutil.which(self.name(tool), path=self.env.get('PATH'))

    def version(self, path):
        found = re.search(r'(?:LLVM version|LLD) (\S+)', self.run([path, '--version']))
        return found[1] if found else 'unknown version'

    def bolt_problem(self):
        """Why BOLT cannot run, or None."""
        for tool in ('llvm-bolt', 'merge-fdata'):
            if not self.external(tool):
                return f'no {self.name(tool)}'
        version = self.version(self.external('llvm-bolt'))
        if version.split('.')[0] != self.llvm.split('.')[0]:
            return f"llvm-bolt is LLVM {version}, but rustc's is {self.llvm}"
        return None

    def inspect(self, path):
        """Reads any system's binary; llvm-readobj words them all alike."""
        text = self.run([self.component('llvm-readobj'), '--file-headers', '--sections', path])
        form = re.search(r'(?m)^Format: (elf|mach-o|coff)', text, re.IGNORECASE)
        arch = re.search(r'(?m)^Arch: (\S+)', text)
        if not form or not arch:
            raise BuildError(f'{path} is not a binary llvm-readobj can read')
        return Binary(form[1].lower(), arch[1], frozenset(re.findall(r'(?m)^ +Name: (\S+) \(', text)))

    def versions(self):
        """The version of every tool a build here may use, None if missing."""
        found = {}
        for name in COMPONENTS:
            try:
                found[name] = self.version(self.component(name))
            except BuildError:
                found[name] = None
        for name in EXTERNAL if self.target.bolt else ():
            path = self.external(name)
            found[name] = self.version(path) if path else None
        return found

    def doctor(self, out=print):
        """Reports on the tools; returns whether a PGO build can run."""
        out(f'target             {self.target.triple}')
        out(f'rustc              {self.rustc}, LLVM {self.llvm}')
        versions = self.versions()
        for name, version in versions.items():
            missing = 'missing' if name in COMPONENTS else f"not installed{' (optional)' * (name == 'perf2bolt')}"
            out(f'{name:<18} {version or missing}')
        problem = self.bolt_problem() if self.target.bolt else None
        state = f'{problem}; builds stop at PGO' if problem else 'ready'
        out(f"{'BOLT':<18} {state if self.target.bolt else 'not available here: it rewrites 64-bit Linux binaries'}")
        for name in OPTIONAL:
            path = shutil.which(name, path=self.env.get('PATH'))
            out(f"{name:<18} {self.version(path) if path else 'not installed (optional)'}")
        healthy = all(versions[name] for name in COMPONENTS)
        if not healthy:
            out('A PGO build needs the missing tools; run: rustup component add llvm-tools')
        return healthy
