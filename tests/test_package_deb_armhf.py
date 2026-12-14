"""scripts/package-deb-armhf.sh, run against a fake docker."""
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
        shutil.copy(SOURCE / 'scripts/package-deb-armhf.sh', self.root / 'scripts')
        docker = self.root / 'docker'
        # The first container compiles, the second packs $FAKE_DEBS, and the
        # Debian 13 one tries them; $FAKE_FAIL names one that fails.
        docker.write_text('''#!/bin/sh
echo "$*" | tr '\\n' ' ' >> docker.log
echo >> docker.log
case "$*" in
*--inside*) stage=build ;;
*--pack*) stage=pack; for deb in $FAKE_DEBS; do echo built > "dist/$deb"; done ;;
*) stage=trial ;;
esac
[ "$stage" != "${FAKE_FAIL:-}" ]
''')
        docker.chmod(0o755)

    def run_script(self, *args, debs='poopterm_26.12.1-1_armhf.deb', **env):
        return subprocess.run(['bash', 'scripts/package-deb-armhf.sh', *args], cwd=self.root, capture_output=True,
                              text=True, check=False,
                              env=dict(os.environ, DOCKER=str(self.root / 'docker'), FAKE_DEBS=debs, **env))

    def containers(self):
        log = self.root / 'docker.log'
        return log.read_text().splitlines() if log.exists() else []

    def test_it_compiles_then_packs_then_tries_the_package_on_debian_13(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        build, pack, trial = self.containers()
        self.assertTrue(build.rstrip().endswith('--inside'), build)
        self.assertTrue(pack.rstrip().endswith('--pack'), pack)
        self.assertIn(' debian:13 ', trial)
        self.assertTrue(trial.rstrip().endswith('dist/poopterm_26.12.1-1_armhf.deb'), trial)

    def test_only_the_compiler_runs_as_a_64_bit_program(self):
        # rustc under qemu would take hours; dpkg's architecture, and what
        # the package is tried on, must be armhf.
        self.run_script()
        build, pack, trial = self.containers()
        self.assertIn('--platform linux/arm64 ', build)
        self.assertIn('--platform linux/arm/v7 ', pack)
        self.assertIn('--platform linux/arm/v7 ', trial)

    def test_the_trial_has_no_neon_and_cannot_change_the_package(self):
        self.run_script()
        trial = self.containers()[2]
        self.assertIn('-e QEMU_CPU=cortex-a9,neon=off,vfp-d32=off ', trial)
        self.assertIn('/dist:/dist:ro', trial)

    def test_a_failed_stage_stops_the_script(self):
        for count, stage in enumerate(['build', 'pack', 'trial'], 1):
            with self.subTest(stage=stage):
                (self.root / 'docker.log').unlink(missing_ok=True)
                result = self.run_script(FAKE_FAIL=stage)
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn('installs and runs', result.stdout)
                self.assertEqual(len(self.containers()), count)

    def test_anything_but_one_armhf_package_is_refused_before_the_trial(self):
        for debs in ['', 'poopterm_26.12.1-1_arm64.deb', 'poopterm_1.0.0-1_armhf.deb poopterm_1.0.1-1_armhf.deb']:
            with self.subTest(debs=debs):
                for old in [*(self.root / 'dist').iterdir(), self.root / 'docker.log']:
                    old.unlink(missing_ok=True)
                result = self.run_script(debs=debs)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('expected one armhf package', result.stderr)
                self.assertEqual(len(self.containers()), 2)

    def test_an_unknown_argument_starts_no_container(self):
        result = self.run_script('dist')
        self.assertEqual(result.returncode, 2)
        self.assertIn('unknown argument: dist', result.stderr)
        self.assertEqual(self.containers(), [])


if __name__ == '__main__':
    unittest.main()
