"""scripts/package-deb-container.sh, run against a fake docker, and the BOLT it fetches."""
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SOURCE = Path(__file__).parents[1]


class Package(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / 'scripts').mkdir()
        (self.root / 'dist').mkdir()
        shutil.copy(SOURCE / 'scripts/package-deb-container.sh', self.root / 'scripts')
        docker = self.root / 'docker'
        # The first container builds $FAKE_DEBS; the Debian 13 one may refuse them.
        docker.write_text('''#!/bin/sh
echo "$*" | tr '\\n' ' ' >> docker.log
echo >> docker.log
case "$*" in
*--inside*) for deb in $FAKE_DEBS; do echo built > "dist/$deb"; done ;;
*) exit "${FAKE_TRIAL:-0}" ;;
esac
''')
        docker.chmod(0o755)

    def run_script(self, *args, arch='arm64', debs='poopterm_26.12.1-1_arm64.deb', **env):
        return subprocess.run(['bash', 'scripts/package-deb-container.sh', arch, *args], cwd=self.root, capture_output=True,
                              text=True, check=False,
                              env=dict(os.environ, DOCKER=str(self.root / 'docker'), FAKE_DEBS=debs, **env))

    def containers(self):
        log = self.root / 'docker.log'
        return log.read_text().splitlines() if log.exists() else []

    def test_only_the_trained_build_installs_what_a_window_needs(self):
        script = (SOURCE / 'scripts/package-deb-container.sh').read_text()
        before, trained = script.split('if [[ ${2:-release} == dist ]]; then', 1)
        trained, plain = trained.split('\n\telse\n', 1)
        for package in ['xvfb', 'libxtst6', 'mesa-vulkan-drivers', 'libxkbcommon-x11-0']:
            self.assertRegex(trained.split('scripts/pgo.py dist')[0], rf'[\s]{package}\b')
            self.assertNotIn(package, before + plain)

    def test_it_builds_on_the_old_glibc_then_tries_the_package_on_debian_13(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        build, trial = self.containers()
        self.assertIn(' ubuntu:22.04 ', build)
        self.assertTrue(build.rstrip().endswith('--inside release'), build)
        self.assertIn(' debian:13 ', trial)
        self.assertTrue(trial.rstrip().endswith('dist/poopterm_26.12.1-1_arm64.deb'), trial)

    def test_both_containers_are_of_the_packages_architecture(self):
        for arch in ['arm64', 'amd64']:
            with self.subTest(arch):
                (self.root / 'docker.log').unlink(missing_ok=True)
                for old in (self.root / 'dist').iterdir():
                    old.unlink()
                result = self.run_script(arch=arch, debs=f'poopterm_26.12.1-1_{arch}.deb')
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(len(self.containers()), 2)
                for container in self.containers():
                    self.assertIn(f'--platform linux/{arch} ', container)

    def test_an_unknown_architecture_starts_no_container(self):
        for arch in ['', 'armhf', 'x86_64']:
            result = self.run_script(arch=arch)
            self.assertEqual(result.returncode, 2)
            self.assertIn(f'unknown architecture: {arch} (amd64 or arm64)', result.stderr)
        self.assertEqual(self.containers(), [])

    def test_dist_belongs_to_the_caller_not_the_containers_root(self):
        # The RPM is written there next, outside the container.
        (self.root / 'dist').rmdir()
        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual((self.root / 'dist').stat().st_uid, os.getuid())

    def test_the_trial_cannot_change_the_package(self):
        self.run_script()
        self.assertIn('/dist:/dist:ro', self.containers()[1])

    def test_releases_ask_for_the_pgo_build(self):
        self.assertEqual(self.run_script('dist').returncode, 0)
        self.assertTrue(self.containers()[0].rstrip().endswith('--inside dist'))

    def test_a_package_debian_13_refuses_fails_the_script(self):
        result = self.run_script(FAKE_TRIAL='100')
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('installs and runs', result.stdout)

    def test_anything_but_one_arm64_package_is_refused_before_the_trial(self):
        for debs in ['', 'poopterm_26.12.1-1_amd64.deb', 'poopterm_1.0.0-1_arm64.deb poopterm_1.0.1-1_arm64.deb']:
            with self.subTest(debs=debs):
                for old in [*(self.root / 'dist').iterdir(), self.root / 'docker.log']:
                    old.unlink(missing_ok=True)
                result = self.run_script(debs=debs)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('expected one arm64 package', result.stderr)
                self.assertEqual(len(self.containers()), 1)

    def test_an_unknown_build_starts_no_container(self):
        result = self.run_script('debug')
        self.assertEqual(result.returncode, 2)
        self.assertIn('unknown build: debug', result.stderr)
        self.assertEqual(self.containers(), [])


class InsideTheContainer(unittest.TestCase):
    """The build itself, with stand-ins for everything it installs and runs."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        # macOS reaches its temporary directory through a link.
        self.root = Path(temp.name).resolve()
        (self.root / 'scripts').mkdir()
        shutil.copy(SOURCE / 'scripts/package-deb-container.sh', self.root / 'scripts')
        home = self.root / 'home/.cargo'
        home.mkdir(parents=True)
        (home / 'env').write_text('')
        self.bin = self.root / 'bin'
        self.bin.mkdir()
        for name in ['apt-get', 'curl', 'sh', 'rustup', 'cargo']:
            self.stub(self.bin / name, f'echo "{name} $*" >> "$LOG"')
        self.stub(self.bin / 'python3', 'echo "python3 $* bolt=$(command -v llvm-bolt || echo none)" >> "$LOG"')
        self.stub(self.root / 'scripts/package-deb.sh', 'echo package >> "$LOG"')
        self.stub(self.root / 'scripts/fetch-bolt.sh', '[ -z "$NO_BOLT" ] && mkdir -p "$1/bin" && '
                  'printf "#!/bin/bash\\n" > "$1/bin/llvm-bolt" && chmod +x "$1/bin/llvm-bolt"')

    def stub(self, path, body):
        path.write_text(f'#!/bin/bash\n{body}\n')
        path.chmod(0o755)

    def build(self, kind, no_bolt='', machine='x86_64'):
        self.stub(self.bin / 'uname', f'echo {machine}')
        log = self.root / 'log'
        log.unlink(missing_ok=True)
        env = {'PATH': f'{self.bin}:/usr/bin:/bin', 'HOME': str(self.root / 'home'), 'LOG': str(log), 'NO_BOLT': no_bolt}
        result = subprocess.run(['bash', 'scripts/package-deb-container.sh', '--inside', kind], cwd=self.root, env=env,
                                capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        return log.read_text().splitlines()

    def test_a_release_package_is_built_with_the_fetched_bolt(self):
        log = self.build('dist')
        self.assertIn('rustup component add llvm-tools', log)
        self.assertEqual(log[-2], f'python3 scripts/pgo.py dist bolt={self.root}/target/bolt-tools/bin/llvm-bolt')
        self.assertEqual(log[-1], 'package')

    def test_a_failed_download_still_builds_and_dist_says_what_it_shipped(self):
        log = self.build('dist', no_bolt='1')
        self.assertTrue(log[-2].startswith('python3 scripts/pgo.py dist bolt='), log)
        self.assertNotIn('bolt-tools', log[-2])
        self.assertEqual(log[-1], 'package')

    def test_arm64_fetches_no_bolt_because_dist_does_not_use_it(self):
        log = self.build('dist', machine='aarch64')
        self.assertIn('rustup component add llvm-tools', log)
        self.assertTrue(log[-2].startswith('python3 scripts/pgo.py dist'), log)
        self.assertFalse((self.root / 'target/bolt-tools').exists())

    def test_a_pull_requests_package_is_one_plain_build(self):
        log = self.build('release')
        self.assertEqual(log[-2:], ['cargo build --release --locked', 'package'])
        self.assertFalse([line for line in log if 'llvm-tools' in line])


@unittest.skipUnless(sys.platform == 'linux', 'runs in Linux containers, and uses sha256sum')
class FetchBolt(unittest.TestCase):
    """scripts/fetch-bolt.sh, with a small archive instead of LLVM's gigabyte."""
    SCRIPT = (SOURCE / 'scripts/fetch-bolt.sh').read_text()

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.bin = self.root / 'bin'
        self.bin.mkdir()
        self.into = self.root / 'bolt tools'
        version = re.search(r'(?m)^version=(.*)$', self.SCRIPT)[1]
        self.name = f'LLVM-{version}-Linux-X64'
        tree = self.root / self.name
        for path in ['bin/llvm-bolt', 'bin/merge-fdata', 'bin/clang', 'lib/libbolt_rt_instr.a', 'lib/libbolt_rt_hugify.a']:
            (tree / path).parent.mkdir(parents=True, exist_ok=True)
            (tree / path).write_text('#!/bin/sh\necho LLVM\n')
            (tree / path).chmod(0o755)
        self.archive = self.root / 'archive'
        subprocess.run(['tar', '-cf', str(self.archive), '-C', str(self.root), self.name], check=True)
        # curl copies the archive; zstd passes it through.
        self.stub('curl', 'echo "$*" >> "$ROOT/curl.log"\nwhile [ "$1" != -o ]; do shift; done\ncp "$ROOT/archive" "$2"')
        self.stub('zstd', 'cat "${!#}"')
        self.stub('uname', 'echo "${MACHINE:-x86_64}"')

    def stub(self, name, body):
        (self.bin / name).write_text(f'#!/bin/bash\n{body}\n')
        (self.bin / name).chmod(0o755)

    def fetch(self, good_sum=True, **env):
        script = self.SCRIPT
        if good_sum:
            digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
            script = re.sub(r'(?m)^sum=[0-9a-f]{64}$', f'sum={digest}', script)
        path = self.root / 'fetch-bolt.sh'
        path.write_text(script)
        return subprocess.run(['bash', str(path), str(self.into)], capture_output=True, text=True, check=False,
                              env=dict({'PATH': f'{self.bin}:/usr/bin:/bin', 'ROOT': str(self.root)}, **env))

    def downloads(self):
        log = self.root / 'curl.log'
        return log.read_text().splitlines() if log.exists() else []

    def test_it_takes_bolt_and_leaves_the_rest_of_llvm(self):
        result = self.fetch()
        self.assertEqual(result.returncode, 0, result.stderr)
        found = sorted(str(path.relative_to(self.into)) for path in self.into.rglob('*') if path.is_file())
        self.assertEqual(found, ['bin/llvm-bolt', 'bin/merge-fdata', 'lib/libbolt_rt_hugify.a',
                                 'lib/libbolt_rt_instr.a', 'version'])

    def test_a_second_run_downloads_nothing(self):
        self.assertEqual(self.fetch().returncode, 0)
        self.assertIn('already in', self.fetch().stdout)
        self.assertEqual(len(self.downloads()), 1)

    def test_an_archive_that_is_not_the_pinned_one_is_not_unpacked(self):
        self.assertNotEqual(self.fetch(good_sum=False).returncode, 0)
        self.assertFalse(self.into.exists())

    def test_it_deletes_nothing_it_did_not_put_there(self):
        self.into.mkdir()
        (self.into / 'mine').write_text('kept')
        self.assertEqual(self.fetch().returncode, 0)
        self.assertEqual((self.into / 'mine').read_text(), 'kept')

    def test_other_machines_than_x86_64_are_refused_before_a_download(self):
        for machine in ['armv7l', 'aarch64']:
            result = self.fetch(MACHINE=machine)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(f'only for x86-64, not {machine}', result.stderr)
        self.assertEqual(self.downloads(), [])

    @unittest.skipUnless(shutil.which('rustc'), 'needs rustc')
    def test_it_is_the_llvm_of_the_pinned_rustc(self):
        # Another major version would make every release fall back to PGO alone.
        about = subprocess.run(['rustc', '-vV'], cwd=SOURCE, capture_output=True, text=True, check=False).stdout
        major = re.search(r'LLVM version: (\d+)', about)
        if not major:
            self.skipTest('the pinned toolchain is not installed')
        self.assertEqual(re.search(r'(?m)^version=(\d+)', self.SCRIPT)[1], major[1])


if __name__ == '__main__':
    unittest.main()
