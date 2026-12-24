"""The small scripts CI jobs share: deps-hash.sh, build-changed.sh and
prune-cache.sh."""
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SOURCE = Path(__file__).parents[1]
SCRIPTS = SOURCE / 'scripts'
LOCK = '''version = 4

[[package]]
name = "libc"
version = "0.2.1"

[[package]]
name = "poopterm"
version = "26.12.4"
dependencies = [
 "libc",
]
'''


@unittest.skipIf(os.name == 'nt', 'sh and git')
class Scripts(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def sh(self, script, *args, **env):
        result = subprocess.run(['sh', str(SCRIPTS / script), *args], cwd=self.root, capture_output=True, text=True,
                                env=dict(os.environ, **env), check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout


class DepsHash(Scripts):
    def digest(self, lock, name='Cargo.lock'):
        (self.root / name).write_text(lock)
        return self.sh('deps-hash.sh', *([] if name == 'Cargo.lock' else [name])).strip()

    def test_a_release_keeps_the_caches(self):
        self.assertRegex(self.digest(LOCK), r'^[0-9a-f]{40}$')
        self.assertEqual(self.digest(LOCK), self.digest(LOCK.replace('26.12.4', '27.1.0')))

    def test_another_dependency_or_version_starts_new_ones(self):
        self.assertNotEqual(self.digest(LOCK), self.digest(LOCK.replace('0.2.1', '0.2.2')))
        self.assertNotEqual(self.digest(LOCK), self.digest(LOCK.replace(' "libc",\n', '')))

    def test_another_lockfile_can_be_named(self):
        self.assertEqual(self.digest(LOCK), self.digest(LOCK, 'fuzz.lock'))
        self.assertNotEqual(self.digest(LOCK), self.digest(LOCK.replace('0.2.1', '0.2.2'), 'fuzz.lock'))

    def test_the_real_lockfiles_have_the_shape_it_expects(self):
        for name in ['Cargo.lock', 'fuzz/Cargo.lock']:
            self.assertRegex((SOURCE / name).read_text(), r'(?m)^name = "poopterm"\nversion = "', name)


class BuildChanged(Scripts):
    """Run in a clone as CI checks a pull request out: on a merge commit."""

    def git(self, *args):
        subprocess.run(['git', '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', *args],
                       cwd=self.root, check=True, capture_output=True)

    def merge(self, *changed, on_main=()):
        shutil.rmtree(self.root / '.git', ignore_errors=True)
        self.git('init', '-b', 'main')
        self.git('commit', '--allow-empty', '-m', 'base')
        self.git('switch', '-c', 'topic')
        self.commit(changed)
        self.git('switch', 'main')
        self.commit(on_main)
        self.git('merge', '--no-ff', '-m', 'merge', 'topic')

    def commit(self, paths):
        for path in paths:
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text('changed\n')
            self.git('add', path)
        self.git('commit', '--allow-empty', '-m', 'change')

    def answer(self, event='pull_request'):
        return self.sh('build-changed.sh', GITHUB_EVENT_NAME=event).strip()

    def test_most_pull_requests_skip_the_full_builds(self):
        self.merge('src/main.rs', 'docs/testing.md', 'tests/test_pgo.py')
        self.assertEqual(self.answer(), 'full=false')

    def test_a_change_to_the_build_gets_them(self):
        for path in ['Cargo.lock', 'rust-toolchain.toml', 'scripts/pgo.py', 'scripts/fetch-bolt.sh', 'nix/package.nix',
                     '.cargo/config.toml', '.github/workflows/ci.yml']:
            with self.subTest(path):
                self.merge(path, 'src/main.rs')
                self.assertEqual(self.answer(), 'full=true')

    def test_what_main_changed_meanwhile_does_not_count(self):
        self.merge('src/main.rs', on_main=['Cargo.toml'])
        self.assertEqual(self.answer(), 'full=false')

    def test_every_other_run_gets_them(self):
        self.merge('src/main.rs')
        for event in ['push', 'schedule', 'workflow_dispatch']:
            self.assertEqual(self.answer(event), 'full=true')

    def test_a_checkout_without_the_base_makes_them_rather_than_skip(self):
        self.git('init', '-b', 'main')
        self.git('commit', '--allow-empty', '-m', 'only')
        self.assertEqual(self.answer(), 'full=true')

    def test_every_path_it_watches_exists(self):
        # A renamed file would silently stop counting.
        script = (SCRIPTS / 'build-changed.sh').read_text()
        paths = re.search(r'HEAD -- \\\n(.*?); then', script, re.DOTALL)[1].replace('\\\n', ' ').split()
        self.assertGreater(len(paths), 15)
        self.assertEqual([path for path in paths if not (SOURCE / path).exists()], [])


class PruneCache(Scripts):
    def files(self, *paths):
        for path in paths:
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text('')

    def left(self):
        return sorted(str(path.relative_to(self.root)) for path in self.root.rglob('*') if path.is_file())

    def test_dependencies_stay_and_poopterms_builds_go(self):
        kept = ['target/debug/.fingerprint/libc-1/lib', 'target/debug/deps/liblibc-1.rlib',
                'target/x86_64-unknown-freebsd/debug/deps/liblibc-2.rlib']
        self.files(*kept, 'target/debug/poopterm', 'target/debug/deps/poopterm-1', 'target/debug/build/poopterm-3/out/x',
                   'target/debug/incremental/a/b', 'target/x86_64-unknown-freebsd/debug/deps/libpoopterm-2.rmeta')
        self.sh('prune-cache.sh')
        self.assertEqual(self.left(), kept)

    def test_what_later_steps_read_or_the_cache_leaves_out_is_not_touched(self):
        kept = ['src/poopterm.rs', 'target/ios-ports-cache/poopterm-patches', 'target/pgo/poopterm']
        self.files(*kept)
        self.sh('prune-cache.sh')
        self.assertEqual(self.left(), kept)

    def test_no_target_directory_is_fine(self):
        self.sh('prune-cache.sh')
        self.assertEqual(self.left(), [])


if __name__ == '__main__':
    unittest.main()
