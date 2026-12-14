"""scripts/package-deb-arm64.sh, run against a fake docker."""
import os
import shutil
import subprocess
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
        shutil.copy(SOURCE / 'scripts/package-deb-arm64.sh', self.root / 'scripts')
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

    def run_script(self, *args, debs='poopterm_26.12.1-1_arm64.deb', **env):
        return subprocess.run(['bash', 'scripts/package-deb-arm64.sh', *args], cwd=self.root, capture_output=True,
                              text=True, check=False,
                              env=dict(os.environ, DOCKER=str(self.root / 'docker'), FAKE_DEBS=debs, **env))

    def containers(self):
        log = self.root / 'docker.log'
        return log.read_text().splitlines() if log.exists() else []

    def test_it_builds_on_the_old_glibc_then_tries_the_package_on_debian_13(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        build, trial = self.containers()
        self.assertIn(' ubuntu:22.04 ', build)
        self.assertTrue(build.rstrip().endswith('--inside release'), build)
        self.assertIn(' debian:13 ', trial)
        self.assertTrue(trial.rstrip().endswith('dist/poopterm_26.12.1-1_arm64.deb'), trial)

    def test_both_containers_are_arm64_whatever_the_host(self):
        self.run_script()
        for container in self.containers():
            self.assertIn('--platform linux/arm64', container)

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


if __name__ == '__main__':
    unittest.main()
