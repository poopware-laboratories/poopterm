"""Pin the parts of the CI workflow that other steps and people rely on."""
import re
import subprocess
import unittest
from pathlib import Path

WORKFLOW = (Path(__file__).parents[1] / '.github/workflows/ci.yml').read_text()
RELEASE = (Path(__file__).parents[1] / 'scripts/release.sh').read_text()


def step(name):
    """The lines of the workflow step called `name`, up to the next step or job."""
    lines = WORKFLOW.splitlines(keepends=True)
    for index, line in enumerate(lines):
        if line.strip() == f'- name: {name}':
            indent = len(line) - len(line.lstrip())
            body = []
            for rest in lines[index + 1:]:
                if rest.strip() and len(rest) - len(rest.lstrip()) <= indent:
                    break
                body.append(rest)
            return ''.join(body)
    raise AssertionError(f'no step {name!r}')


class DebianPackage(unittest.TestCase):
    def test_the_package_uploads_as_the_deb_itself_not_a_zip(self):
        # People trying a pull request's package download and install it as is.
        upload = step('Upload Debian package')
        self.assertIn('actions/upload-artifact@', upload)
        self.assertRegex(upload, r'archive: false\n')
        self.assertRegex(upload, r'path: dist/\*\.deb\n')

    def test_the_direct_upload_has_no_name_to_download_it_by(self):
        # A direct upload is named after its file, so a step downloading
        # `poopterm-deb` would fail; releases build their own package instead.
        self.assertNotIn('name: poopterm-deb', WORKFLOW)

    def test_only_the_fedora_job_downloads_and_never_a_release(self):
        # What ships is built in the release jobs, from the tag alone.
        self.assertEqual(WORKFLOW.count('actions/download-artifact@'), 1)
        self.assertIn('actions/download-artifact@', job('fedora-package'))

    def test_it_is_built_in_the_container_as_releases_are(self):
        build = step('Build the package and try it on Debian 13')
        self.assertIn("BUILD: ${{ steps.changed.outputs.full == 'true' && 'dist' || 'release' }}", build)
        self.assertIn('run: bash scripts/package-deb-container.sh amd64 "$BUILD"\n', build)
        self.assertIn('bash scripts/package-deb-container.sh amd64 dist\n', RELEASE)

    def test_a_full_build_that_fell_back_fails_here_not_in_a_release(self):
        for name, built in [('Check the full build kept every optimization', 'profile-guided optimization and BOLT'),
                            ('Check the full arm64 build kept every optimization', 'with profile-guided optimization')]:
            self.assertIn("if: steps.changed.outputs.full == 'true'", step(name))
            self.assertIn(f"grep '{built}'", step(name))
        for name in ['debian-package', 'debian-package-arm']:
            package = job(name)
            self.assertLess(package.index('run: bash scripts/package-deb-container.sh'),
                            package.index('scripts/pgo.py describe'), name)

    def test_a_missing_package_fails_the_job(self):
        self.assertRegex(step('Upload Debian package'), r'if-no-files-found: error\n')

    def test_the_step_lookup_rejects_unknown_steps(self):
        with self.assertRaises(AssertionError):
            step('No such step')

    def test_the_step_lookup_stops_at_the_next_step_or_job(self):
        self.assertNotIn('run:', step('Install nightly Rust').split('run:', 1)[1])
        self.assertNotIn('release:', step('Upload Debian package'))


def job(name):
    """The lines of the workflow job called `name`, up to the next job."""
    match = WORKFLOW.split(f'\n  {name}:\n', 1)
    if len(match) != 2:
        raise AssertionError(f'no job {name!r}')
    body = []
    for line in match[1].splitlines(keepends=True):
        if line.strip() and len(line) - len(line.lstrip()) <= 2:
            break
        body.append(line)
    return ''.join(body)


class ArmDebianPackage(unittest.TestCase):
    """The arm64 .deb: built natively for every pull request, on an older
    glibc than the runner's, and tried on Debian 13."""
    SCRIPT = (Path(__file__).parents[1] / 'scripts/package-deb-container.sh').read_text()

    def test_it_builds_on_a_native_arm64_runner(self):
        package = job('debian-package-arm')
        self.assertIn('runs-on: ubuntu-26.04-arm\n', package)
        self.assertIn('run: bash scripts/package-deb-container.sh arm64 "$BUILD"\n',
                      step('Build the arm64 package and try it on Debian 13'))
        self.assertNotIn('qemu', package)

    def test_it_uploads_as_the_deb_itself_and_must_exist(self):
        upload = step('Upload arm64 Debian package')
        self.assertIn('actions/upload-artifact@', upload)
        self.assertRegex(upload, r'archive: false\n')
        self.assertRegex(upload, r'path: dist/\*_arm64\.deb\n')
        self.assertRegex(upload, r'if-no-files-found: error\n')

    def test_the_pull_request_build_cannot_write_or_sign(self):
        package = job('debian-package-arm')
        self.assertNotIn('permissions:', package)
        self.assertIn('persist-credentials: false', package)

    def test_both_architectures_link_an_older_glibc_than_the_runners(self):
        # Debian 12, which the README promises, has glibc 2.36; Ubuntu 22.04
        # has 2.35, and the runners' own Ubuntu a newer one than either.
        self.assertIn('\tubuntu:22.04 bash scripts/package-deb-container.sh --inside', self.SCRIPT)

    def test_the_package_is_installed_and_run_on_a_clean_debian_13(self):
        built = self.SCRIPT.index('--inside "$build"')
        tried = self.SCRIPT.index(' debian:13 ')
        self.assertLess(built, tried)
        for check in ['apt-get install -qy --no-install-recommends "/$1"', 'poopterm --version',
                      'infocmp xterm-poopterm']:
            self.assertIn(check, self.SCRIPT[tried:])

    def test_the_release_attaches_it_between_the_draft_and_its_publication(self):
        release = job('release-arm')
        self.assertIn('runs-on: ubuntu-26.04-arm\n', release)
        self.assertIn("if: always() && needs.release.result == 'success' && needs.release.outputs.version != ''\n", release)
        self.assertIn('ref: v${{ needs.release.outputs.version }}', release)
        attach = step('Attach the arm64 package to the release')
        # Never interpolated into the shell command itself.
        self.assertIn('VERSION: ${{ needs.release.outputs.version }}', attach)
        self.assertIn('run: bash scripts/release-arm64.sh "$VERSION"', attach)
        self.assertIn('group: poopterm-release-arm\n', release)
        self.assertIn('cancel-in-progress: false', release)

    def test_the_released_package_gets_a_signed_build_provenance(self):
        release = job('release-arm')
        attest = step('Attest the released arm64 package')
        self.assertIn('uses: actions/attest-build-provenance@', attest)
        self.assertIn('subject-path: dist/poopterm_*_arm64.deb', attest)
        self.assertIn("if: hashFiles('dist/poopterm_*_arm64.deb') != ''", attest)
        self.assertLess(release.index('- name: Attach the arm64 package to the release'),
                        release.index('- name: Attest the released arm64 package'))


class ArmhfDebianPackage(unittest.TestCase):
    """The 32-bit ARM .deb: cross-compiled for every pull request, and
    tried on Debian 13 as a CPU without NEON."""
    SCRIPT = (Path(__file__).parents[1] / 'scripts/package-deb-armhf.sh').read_text()

    def test_the_runner_learns_to_run_32_bit_programs_first(self):
        # Its CPU cannot, and the armhf containers would not start.
        for name, build in [('debian-package-armhf', 'bash scripts/package-deb-armhf.sh\n'),
                            ('release-armhf', 'bash scripts/release-armhf.sh "$VERSION"\n')]:
            with self.subTest(job=name):
                package = job(name)
                self.assertIn('runs-on: ubuntu-26.04-arm\n', package)
                self.assertLess(package.index('run: bash scripts/qemu-arm.sh\n'), package.index(f'run: {build}'))

    def test_the_emulator_is_the_static_one_this_ubuntu_has(self):
        # Since Debian 13 and Ubuntu 26.04 qemu-user is static, as containers
        # need, and qemu-user-static is no package of its own.
        script = (Path(__file__).parents[1] / 'scripts/qemu-arm.sh').read_text()
        self.assertRegex(script, r'apt-get install .* qemu-user\n')
        self.assertIn(':/usr/bin/qemu-arm:OCF"', script)
        self.assertNotIn('-static', script)

    def test_it_uploads_as_the_deb_itself_and_must_exist(self):
        upload = step('Upload armhf Debian package')
        self.assertIn('actions/upload-artifact@', upload)
        self.assertRegex(upload, r'archive: false\n')
        self.assertRegex(upload, r'path: dist/\*_armhf\.deb\n')
        self.assertRegex(upload, r'if-no-files-found: error\n')

    def test_the_pull_request_build_cannot_write_or_sign(self):
        package = job('debian-package-armhf')
        self.assertNotIn('permissions:', package)
        self.assertIn('persist-credentials: false', package)

    def test_it_links_the_same_glibc_as_the_amd64_package(self):
        for stage in ['--inside', '--pack']:
            self.assertIn(f'\tubuntu:22.04 bash scripts/package-deb-armhf.sh {stage}\n', self.SCRIPT)

    def test_a_build_that_needs_neon_is_refused_before_it_is_packed(self):
        build = self.SCRIPT[self.SCRIPT.index('--inside)'):self.SCRIPT.index('--pack)')]
        self.assertIn("!= *'Tag_FP_arch: VFPv3-D16'*", build)
        self.assertIn('== *Tag_Advanced_SIMD_arch*', build)
        self.assertNotIn('target-feature', self.SCRIPT)

    def test_the_package_is_installed_and_run_on_a_clean_debian_13_without_neon(self):
        tried = self.SCRIPT.index(' debian:13 ')
        self.assertLess(self.SCRIPT.index('-armhf.sh --pack\n'), tried)
        self.assertIn('QEMU_CPU=cortex-a9,neon=off,vfp-d32=off', self.SCRIPT[:tried])
        for check in ['apt-get install -qy --no-install-recommends "/$1"', 'poopterm --version',
                      'poopterm --benchmark', 'infocmp xterm-poopterm']:
            self.assertIn(check, self.SCRIPT[tried:])

    def test_the_release_attaches_it_between_the_draft_and_its_publication(self):
        release = job('release-armhf')
        self.assertIn("if: always() && needs.release.result == 'success' && needs.release.outputs.version != ''\n", release)
        self.assertIn('ref: v${{ needs.release.outputs.version }}', release)
        # Never interpolated into the shell command itself.
        self.assertIn('VERSION: ${{ needs.release.outputs.version }}', step('Attach the armhf package to the release'))
        self.assertIn('group: poopterm-release-armhf\n', release)
        self.assertIn('cancel-in-progress: false', release)

    def test_the_released_package_gets_a_signed_build_provenance(self):
        release = job('release-armhf')
        attest = step('Attest the released armhf package')
        self.assertIn('uses: actions/attest-build-provenance@', attest)
        self.assertIn('subject-path: dist/poopterm_*_armhf.deb', attest)
        self.assertIn("if: hashFiles('dist/poopterm_*_armhf.deb') != ''", attest)
        self.assertLess(release.index('- name: Attach the armhf package to the release'),
                        release.index('- name: Attest the released armhf package'))


class Release(unittest.TestCase):
    def test_the_release_job_installs_a_python_with_tomllib(self):
        # The release scripts read Cargo.toml with tomllib, new in 3.11.
        setup = step('Install Python for the release scripts')
        self.assertIn('actions/setup-python@', setup)
        version = re.search(r"python-version: '3\.(\d+)'", setup)
        self.assertIsNotNone(version, setup)
        self.assertGreaterEqual(int(version[1]), 11)

    def test_python_is_installed_before_the_release_scripts_run(self):
        release = job('release')
        self.assertIn('- name: Install Python for the release scripts', release)
        self.assertLess(release.index('- name: Install Python for the release scripts'),
                        release.index('- name: Publish the checked main revision'))

    def test_the_release_scripts_need_tomllib(self):
        # If they stop needing it, the setup step above can go.
        scripts = Path(__file__).parents[1] / 'scripts'
        self.assertIn('import tomllib', (scripts / 'release.py').read_text())
        self.assertIn('import tomllib', (scripts / 'release.sh').read_text())

    def test_releases_have_the_tools_and_time_for_a_pgo_build(self):
        # Instrumented, trained, optimized, then profiled again for BOLT, all
        # in the container: the runner itself needs no Rust.
        release = job('release')
        self.assertNotIn('rustup', release)
        self.assertGreaterEqual(int(re.search(r'timeout-minutes: (\d+)', release)[1]), 60)

    def test_what_ships_comes_from_no_cache(self):
        # A pull request cannot write main's caches, but a release should not
        # have to rely on that.
        for name in ['release', 'release-arm', 'release-armhf']:
            self.assertNotIn('actions/cache', job(name), name)

    def test_the_job_lookup_stops_at_the_next_job(self):
        self.assertNotIn('release:', job('debian-package'))
        self.assertIn('scripts/release.sh', job('release'))
        with self.assertRaises(AssertionError):
            job('no-such-job')


class Provenance(unittest.TestCase):
    def test_released_packages_get_a_signed_build_provenance(self):
        # `gh attestation verify` then proves which workflow run and commit
        # built a downloaded package.
        attest = step('Attest the released package')
        self.assertIn('uses: actions/attest-build-provenance@', attest)
        self.assertRegex(attest, r'subject-path: \|\n +dist/poopterm_\*\.deb\n +dist/poopterm-\*\.rpm\n')

    def test_provenance_is_attested_after_the_release_built_the_package(self):
        release = job('release')
        self.assertLess(release.index('- name: Publish the checked main revision'),
                        release.index('- name: Attest the released package'))

    def test_runs_that_skip_the_release_attest_nothing(self):
        # A run that lost the race to a newer commit, or found the release
        # finished, builds no package.
        attest = step('Attest the released package')
        self.assertIn("if: hashFiles('dist/poopterm_*.deb') != ''", attest)

    def test_only_the_release_jobs_may_sign(self):
        for name in ['release', 'release-arm', 'release-armhf', 'release-windows', 'release-ios']:
            for permission in ['contents: write', 'id-token: write', 'attestations: write']:
                self.assertIn(permission, job(name), name)
        top = WORKFLOW.split('\njobs:', 1)[0]
        self.assertIn('contents: read', top)
        self.assertNotIn('id-token', top)
        self.assertEqual(WORKFLOW.count('id-token: write'), 5)
        self.assertEqual(WORKFLOW.count('contents: write'), 5)


class FedoraPackage(unittest.TestCase):
    def test_the_rpm_is_built_installed_and_run_on_fedora(self):
        fedora = job('fedora-package')
        self.assertIn('container: registry.fedoraproject.org/fedora:latest', fedora)
        install = step('Install the RPM package and run it')
        self.assertLess(fedora.index('bash scripts/package-rpm.sh'), fedora.index('dnf install -y dist/*.rpm'))
        for check in ['rpm -V poopterm', 'poopterm --version', 'infocmp xterm-poopterm']:
            self.assertIn(check, install)

    def test_the_packaging_script_tests_run_where_rpmbuild_exists(self):
        # They skip on the Ubuntu and macOS runners, which lack rpmbuild.
        setup = step('Install Fedora packaging tools').split()
        for package in ['rpm-build', 'ncurses', 'cpio', 'python3']:
            self.assertIn(package, setup)
        self.assertIn('python3 -m unittest tests.test_package_rpm', step('Test the RPM packaging script'))

    def test_it_packages_the_debian_jobs_binary_as_releases_do(self):
        fedora = job('fedora-package')
        self.assertIn('needs: [debian-package]', fedora)
        self.assertNotIn('cargo', fedora)
        for body in [step('Hand the binary to the Fedora job'), step('Take the binary from the Debian job')]:
            self.assertIn('name: poopterm-linux-amd64\n', body)
        # Artifacts lose the mode, and the RPM would install a plain file.
        self.assertLess(fedora.index('chmod +x target/release/poopterm'), fedora.index('bash scripts/package-rpm.sh'))

    def test_the_package_uploads_as_the_rpm_itself_not_a_zip(self):
        upload = step('Upload RPM package')
        self.assertRegex(upload, r'archive: false\n')
        self.assertRegex(upload, r'path: dist/\*\.rpm\n')
        self.assertRegex(upload, r'if-no-files-found: error\n')

    def test_the_release_job_can_build_rpms_on_ubuntu(self):
        # release.sh packages the RPM from the same PGO binary as the .deb.
        self.assertRegex(step('Install RPM packaging tools'), r' rpm\n')
        self.assertIn('bash scripts/package-rpm.sh', RELEASE)


class ArchPackage(unittest.TestCase):
    def test_git_is_installed_before_checkout_so_the_repository_is_cloned(self):
        # Without git, checkout downloads a tarball and makepkg has nothing to clone.
        arch = job('arch-package')
        self.assertIn('container: archlinux:latest', arch)
        self.assertIn(' git ', step('Install Arch packaging tools'))
        self.assertLess(arch.index('Install Arch packaging tools'), arch.index('actions/checkout@'))
        self.assertIn('fetch-depth: 0', arch)

    def test_pull_requests_build_their_own_code_not_the_released_tag(self):
        build = step('Build the Arch package from this checkout')
        self.assertIn('git branch -f arch-ci HEAD', build)
        self.assertIn('git+file://$GITHUB_WORKSPACE#branch=arch-ci', build)
        self.assertIn("su builder -c 'makepkg --noconfirm'", build)

    def test_the_package_is_installed_and_run_without_its_debug_package(self):
        install = step('Install the Arch package and run it')
        self.assertIn('pacman -U --noconfirm /tmp/arch/poopterm-[0-9]*.pkg.tar.zst', install)
        self.assertIn('poopterm --version', install)
        self.assertIn('infocmp xterm-poopterm', install)


class CiPassed(unittest.TestCase):
    """The ruleset requires `CI passed`, which stands for every other Linux and
    package job. Apple jobs gate releases, not merges."""

    def needs(self, name):
        match = re.search(r'(?m)^    needs: \[([^]]*)\]$', job(name))
        self.assertIsNotNone(match, f'{name} has no needs')
        return {need.strip() for need in match[1].split(',')}

    def test_it_waits_for_every_other_non_apple_job(self):
        # A new non-Apple job left out here would not be required by the ruleset.
        jobs = set(re.findall(r'(?m)^  ([a-z-]+):$', WORKFLOW.split('\njobs:\n', 1)[1]))
        later = {'ci-passed', 'mac-checked', 'release', 'release-arm', 'release-armhf', 'release-windows', 'release-ios'}
        self.assertEqual(self.needs('ci-passed'), jobs - later - {'macos', 'ios'})

    def test_apple_jobs_gate_the_release_not_a_merge(self):
        self.assertFalse(self.needs('ci-passed') & {'macos', 'ios'})
        self.assertEqual(self.needs('mac-checked'), {'macos', 'ios'})
        self.assertIn('mac-checked', self.needs('release'))

    def test_it_is_the_name_the_ruleset_requires(self):
        self.assertRegex(job('ci-passed'), r'(?m)^    name: CI passed$')

    def test_it_runs_even_when_a_job_fails_and_then_fails_itself(self):
        # Without always() a failed job would skip it, and a skipped required
        # check does not block a merge.
        body = job('ci-passed')
        self.assertIn('    if: always()\n', body)
        self.assertIn("${{ join(needs.*.result, ' ') }}", body)
        self.assertIn('[ "$result" = success ] || exit 1', body)

    def test_releases_wait_for_it_and_so_for_every_package(self):
        # Apple checks are advisory for a pull request, but not for a release.
        self.assertEqual(self.needs('release'), {'ci-passed', 'mac-checked'})
        self.assertEqual(self.needs('release-arm'), {'release'})
        self.assertEqual(self.needs('release-armhf'), {'release'})
        # It publishes, so every other package must be attached before it.
        self.assertEqual(self.needs('release-ios'), {'release', 'release-arm', 'release-armhf', 'release-windows'})

    def test_a_mac_owners_word_is_looked_for_whatever_became_of_the_apple_jobs(self):
        body = job('mac-checked')
        self.assertIn("    if: always() && github.ref == 'refs/heads/main' && github.event_name != 'pull_request'\n", body)
        script = step("Ask the Apple jobs, or a Mac owner's sign-off")
        self.assertIn('MACOS: ${{ needs.macos.result }}', script)
        self.assertIn('IOS: ${{ needs.ios.result }}', script)
        self.assertIn('python3 scripts/mac_signoff.py check "$GITHUB_SHA" "$MACOS" "$IOS"', script)
        self.assertIn('"+refs/tags/mac/$GITHUB_SHA:refs/tags/mac/$GITHUB_SHA"', script)
        self.assertNotIn('permissions:', body)

    def test_a_signed_off_release_is_not_skipped_for_its_cancelled_apple_job(self):
        # Without a status function in its condition a job is skipped when any
        # job before it, however far back, did not succeed. With always() it
        # must ask for each success it relies on itself.
        for name in ['release', 'release-arm', 'release-armhf', 'release-windows', 'release-ios']:
            condition = re.search(r'(?m)^    if: (.*(?:\n      .*)*)$', job(name))[1]
            self.assertTrue(condition.replace('>-', '').strip().startswith('always() && '), name)
            asked = set(re.findall(r"needs\.([a-z-]+)\.result == 'success'", condition))
            self.assertEqual(asked, self.needs(name), name)
            self.assertNotIn('||', condition, name)

    def test_only_main_releases(self):
        self.assertIn("github.ref == 'refs/heads/main' && github.event_name != 'pull_request'", job('release'))
        for name in ['release-arm', 'release-armhf', 'release-windows', 'release-ios']:
            self.assertIn("needs.release.outputs.version != ''", job(name), name)


class WindowsRelease(unittest.TestCase):
    def test_the_windows_release_builds_the_tag_and_attaches_both_assets(self):
        body = job('release-windows')
        self.assertIn('ref: v${{ needs.release.outputs.version }}', body)
        self.assertIn('run: cargo build --release --locked', body)
        attach = step('Attach the Windows build to the release')
        self.assertIn('gh release upload "v$VERSION" dist/poopterm.exe "dist/poopterm-$VERSION-windows-x64.zip" --clobber', attach)
        self.assertIn('group: poopterm-release-windows', body)
        self.assertIn('cancel-in-progress: false', body)

    def test_the_windows_assets_get_signed_provenance(self):
        attest = step('Attest the released Windows build')
        self.assertIn('subject-path: |', attest)
        self.assertIn('dist/poopterm.exe', attest)
        self.assertIn('dist/poopterm-*-windows-x64.zip', attest)

    def test_the_winget_manifest_is_made_from_the_released_zip(self):
        manifest = step('Make the winget manifest')
        self.assertIn('run: bash scripts/winget-manifest.sh "$VERSION" "dist/poopterm-$VERSION-windows-x64.zip"', manifest)
        upload = step('Upload the winget manifest')
        self.assertIn('name: winget-manifest', upload)
        self.assertIn('path: dist/winget/**/*.yaml', upload)


class IosApp(unittest.TestCase):
    """The unsigned IPA: built for every pull request, and attached to releases."""

    def test_pull_requests_build_the_ipa_in_the_ios_job(self):
        ios = job('ios')
        self.assertIn('runs-on: macos-26', ios)
        self.assertIn('run: ios/bundle-ipa.sh', step('Build the IPA'))
        self.assertIn('- name: Build the IPA', ios)
        self.assertNotIn('- name: Build the IPA', job('macos'))
        self.assertIn('rustup target add aarch64-apple-ios', ios.split('- name: Install nightly Rust for iOS', 1)[1])

    def test_the_app_builds_beside_the_macos_checks_not_after_them(self):
        # A `needs` would put the two back in a row, as long as before.
        self.assertNotIn('needs:', job('ios'))
        self.assertNotIn('needs:', job('macos'))

    def test_the_ipa_uploads_as_itself_and_must_exist(self):
        upload = step('Upload the IPA')
        self.assertIn('actions/upload-artifact@', upload)
        self.assertRegex(upload, r'archive: false\n')
        self.assertRegex(upload, r'path: target/ios/Poopterm\.ipa\n')
        self.assertRegex(upload, r'if-no-files-found: error\n')

    def test_the_pull_request_build_cannot_write_or_sign(self):
        for name in ['macos', 'ios']:
            body = job(name)
            self.assertNotIn('permissions:', body, name)
            self.assertIn('persist-credentials: false', body, name)

    def test_both_builds_cache_the_ports_sources_by_their_pins(self):
        for name in ['ios', 'release-ios']:
            body = job(name)
            self.assertIn('path: target/ios-ports-cache', body, name)
            self.assertIn("key: ios-ports-${{ hashFiles('ios/ports/sources') }}", body, name)

    def test_the_release_job_hands_its_version_to_the_ios_job(self):
        release = job('release')
        self.assertIn('version: ${{ steps.publish.outputs.version }}', release)
        self.assertIn('id: publish', step('Publish the checked main revision'))
        self.assertIn("needs.release.outputs.version != ''", job('release-ios'))

    def test_the_release_app_is_built_from_the_tag(self):
        self.assertIn('ref: v${{ needs.release.outputs.version }}', job('release-ios'))

    def test_the_version_reaches_the_script_through_the_environment(self):
        # Never interpolated into the shell command itself.
        publish = step('Attach the iOS app and publish the release')
        self.assertIn('VERSION: ${{ needs.release.outputs.version }}', publish)
        self.assertIn('run: bash scripts/release-ios.sh "$VERSION"', publish)
        self.assertIn('GH_TOKEN: ${{ github.token }}', publish)

    def test_the_ios_release_has_its_own_concurrency_group(self):
        # In the release job's group, a newer pending run would cancel it.
        self.assertIn('group: poopterm-release-ios', job('release-ios'))
        self.assertIn('cancel-in-progress: false', job('release-ios'))

    def test_the_released_app_gets_a_signed_build_provenance(self):
        body = job('release-ios')
        attest = step('Attest the released app')
        self.assertIn('uses: actions/attest-build-provenance@', attest)
        self.assertIn('subject-path: dist/Poopterm-*.ipa', attest)
        self.assertIn("if: hashFiles('dist/Poopterm-*.ipa') != ''", attest)
        self.assertLess(body.index('- name: Attach the iOS app and publish the release'),
                        body.index('- name: Attest the released app'))


BUNDLE = (Path(__file__).parents[1] / 'ios/bundle-ipa.sh').read_text()


class BuiltPorts(unittest.TestCase):
    """The ports' commands and packages took ten of the IPA's thirteen
    minutes; pull requests reuse them while nothing they are built from
    changed."""

    def cache(self):
        return step('Restore the built iOS ports')

    def save(self):
        return step('Save the built iOS ports')

    def test_the_cache_holds_what_the_port_builds_write(self):
        for body in [self.cache(), self.save()]:
            self.assertRegex(body, r'path: \|\n +target/ios-commands\n +target/ios-packages\n')
        self.assertIn('id: built-ports', self.cache())

    def test_only_main_saves_them_and_only_after_a_miss(self):
        # Pull requests' caches cannot be shared: each push left 21 MB that
        # no other run could read.
        self.assertIn('uses: actions/cache/restore@', self.cache())
        self.assertIn('uses: actions/cache/save@', self.save())
        self.assertIn("if: github.ref == 'refs/heads/main' && steps.built-ports.outputs.cache-hit != 'true'", self.save())
        self.assertIn('key: ${{ steps.built-ports.outputs.cache-primary-key }}', self.save())
        # No restore-and-save step, which would save from pull requests too.
        steps = re.split(r'\n      - ', WORKFLOW)
        combined = [s for s in steps if re.search(r'uses: actions/cache@', s) and 'target/ios-commands' in s]
        self.assertEqual(combined, [])

    def test_they_are_saved_after_the_build_wrote_them(self):
        ios = job('ios')
        self.assertLess(ios.index('- name: Build the IPA'), ios.index('- name: Save the built iOS ports'))

    def test_the_key_leaves_out_python_bytecode(self):
        # The tests import the ports' Python scripts; the bytecode holds the
        # checkout's times, so a key that hashed it never matched twice.
        key = re.search(r'key: (.*)', self.cache())[1]
        self.assertTrue(key.endswith("'!**/__pycache__/**') }}"), key)
        top = WORKFLOW.split('\njobs:', 1)[0]
        self.assertIn('\n  PYTHONDONTWRITEBYTECODE: 1\n', top)

    def test_the_key_is_hashed_before_any_python_runs(self):
        ios = job('ios')
        self.assertLess(ios.index('- name: Restore the built iOS ports'),
                        ios.index('python3 tests/parallel.py'))

    def test_the_ports_python_scripts_sit_inside_the_hashed_paths(self):
        # So their bytecode would land there too, without the exclusion.
        root = Path(__file__).parents[1]
        self.assertTrue((root / 'ios/ports/fetch.py').exists())
        self.assertTrue(list((root / 'ios/packages').glob('*/*.py')))

    def test_the_key_names_everything_the_ports_are_built_from(self):
        # Their scripts and patches, the pinned sources, the deployment
        # target in bundle-ipa.sh, and the runner's Xcode.
        key = re.search(r'key: (.*)', self.cache())[1]
        for source in ["'ios/bundle-ipa.sh'", "'ios/commands/**'", "'ios/packages/**'", "'ios/ports/**'"]:
            self.assertIn(source, key)
        self.assertIn('${{ steps.xcode.outputs.version }}', key)
        self.assertIn('xcodebuild -version', step('Find the Xcode version'))

    def test_the_port_builds_read_nothing_outside_the_key(self):
        # If a port build starts reading the Rust sources, the key must say so.
        root = Path(__file__).parents[1]
        scripts = [root / 'ios/commands/build.sh', root / 'ios/packages/build.sh', root / 'ios/packages/cc.sh',
                   *(root / 'ios/packages').glob('*/build.sh')]
        for script in scripts:
            for path in re.findall(r'\$root/([A-Za-z_.-]+)', script.read_text()):
                self.assertIn(path, ['ios', 'target'], script)

    def test_only_a_cache_hit_lets_the_bundle_reuse_them(self):
        build = step('Build the IPA')
        self.assertIn("POOPTERM_REUSE_PORTS: ${{ steps.built-ports.outputs.cache-hit == 'true' && '1' || '' }}", build)
        ios = job('ios')
        self.assertLess(ios.index('- name: Restore the built iOS ports'), ios.index('- name: Build the IPA'))

    def test_the_bundle_rebuilds_unless_asked_and_the_builds_are_there(self):
        reuse = BUNDLE.split('if [ "${POOPTERM_REUSE_PORTS:-}" = 1 ]', 1)
        self.assertEqual(len(reuse), 2, 'bundle-ipa.sh never reuses built ports')
        condition, rest = reuse[1].split('\nelse\n', 1)
        self.assertIn('[ -d target/ios-commands/iphoneos ]', condition)
        self.assertIn('[ -f target/ios-packages/iphoneos/base ]', condition)
        rebuild = rest.split('\nfi\n', 1)[0]
        self.assertIn('"$here/commands/build.sh" iphoneos', rebuild)
        self.assertIn('"$here/packages/build.sh" iphoneos', rebuild)
        self.assertEqual(BUNDLE.count('"$here/commands/build.sh" iphoneos'), 1)

    def test_releases_always_build_their_ports_from_scratch(self):
        release = job('release-ios')
        self.assertNotIn('ios-built-ports', release)
        self.assertNotIn('POOPTERM_REUSE_PORTS', release)
        self.assertNotIn('POOPTERM_REUSE_PORTS', (Path(__file__).parents[1] / 'scripts/release-ios.sh').read_text())


class Macos(unittest.TestCase):
    """The free plan runs few macOS jobs at a time across the organization:
    each run asks for two, the checks and the app, side by side."""

    def test_only_the_checks_the_app_and_its_release_run_on_macos(self):
        jobs = WORKFLOW.split('\njobs:\n', 1)[1]
        names = re.findall(r'(?m)^  ([a-z-]+):$', jobs)
        on_macos = [name for name in names if 'runs-on: macos' in job(name)]
        self.assertEqual(on_macos, ['macos', 'ios', 'release-ios'])

    def test_it_checks_the_macos_code(self):
        macos = job('macos')
        for command in ['cargo test --locked', 'cargo clippy --locked --all-targets -- -D warnings']:
            self.assertIn(command, macos)
        self.assertIn('./target/debug/poopterm --version', step('Build and run the binary'))

    def test_windows_waits_for_its_windowed_binary_and_reads_the_answer(self):
        # PowerShell goes on at once unless something reads the output, and
        # a release that does not start would pass.
        run = job('windows')
        self.assertIn('$said = ./target/release/poopterm.exe --version | Out-String\n', run)
        self.assertIn("if ($LASTEXITCODE -ne 0 -or $said -notmatch '^poopterm \\d') { throw", run)

    def test_both_runs_of_the_python_suite_use_the_parallel_runner(self):
        # Both jobs wait on it: run one test after another, it took 80
        # seconds on macOS.
        for name in ['check', 'ios']:
            self.assertIn('run: python3 tests/parallel.py\n', job(name), name)
        self.assertNotIn('unittest discover', WORKFLOW)

    def test_the_release_tools_are_tested_on_macos_once(self):
        # Some of them build ports with Apple's tools; the app's job has the
        # Python they need.
        self.assertIn('run: python3 tests/parallel.py', job('ios'))
        self.assertNotIn('unittest', job('macos'))

    def test_it_leaves_formatting_and_fat_lto_to_others(self):
        # rustfmt gives the same answer on Linux; the IPA's release build
        # already links with fat LTO for an Apple target.
        macos = job('macos')
        self.assertNotIn('cargo fmt', macos)
        self.assertNotIn('--release', macos)
        self.assertNotIn('aarch64-apple-ios', macos)
        self.assertIn('cargo build --release --target aarch64-apple-ios', BUNDLE)

    def test_a_newer_push_to_main_replaces_an_older_ones_macos_jobs(self):
        # due() releases every commit since the last tag, so the newer run
        # releases whatever the replaced one would have.
        for name in ['macos', 'ios']:
            body = job(name)
            self.assertIn(f"group: ci-{name}-${{{{ github.event_name == 'push' && github.ref || github.run_id }}}}", body)
            self.assertIn("cancel-in-progress: ${{ github.event_name == 'push' }}", body)
        self.assertIn('since `last_release`', (Path(__file__).parents[1] / 'scripts/release.py').read_text())

    def test_weekly_and_manual_runs_never_share_their_groups(self):
        # They release: github.run_id gives each its own group.
        for name in ['macos', 'ios']:
            self.assertIn('|| github.run_id }}', job(name), name)

    def test_the_lookup_of_macos_jobs_sees_the_linux_ones(self):
        self.assertIn('runs-on: ubuntu-26.04', job('check'))
        self.assertNotIn('macos', job('check'))


class FreeBSD(unittest.TestCase):
    """The FreeBSD VM is the slowest job; it runs only what needs FreeBSD."""

    def vm(self):
        return step('Build and test on FreeBSD')

    def test_the_vm_runs_the_tests_and_the_binary(self):
        vm = self.vm()
        self.assertIn('cargo test --locked', vm)
        self.assertIn('cargo build --locked', vm)
        self.assertIn('./target/debug/poopterm --version', vm)

    def test_the_vm_makes_the_slow_builds_only_when_the_build_changed(self):
        # Fat LTO took half the job, and no FreeBSD binary ships.
        vm = self.vm()
        self.assertNotIn('--release', vm)
        self.assertIn('envs: FULL_BUILDS\n', vm)
        self.assertLess(vm.index('if [ "$FULL_BUILDS" = true ]; then'), vm.index('scripts/pgo.py dist 1'))

    def test_lints_and_formatting_run_on_linux_instead(self):
        vm = self.vm()
        self.assertNotIn('cargo fmt', vm)
        self.assertNotIn('cargo clippy', vm)
        self.assertNotIn('--component clippy', vm)
        bsd = step('Check BSD-specific code')
        self.assertIn('cargo clippy --locked --target x86_64-unknown-freebsd --all-targets -- -D warnings', bsd)
        self.assertIn('rustup target add x86_64-unknown-freebsd', step('Install nightly Rust'))

    def test_the_vm_installs_libraries_not_the_whole_x_server(self):
        prepare = self.vm().split('prepare:', 1)[1].split('run:', 1)[0]
        packages = prepare.split('pkg install -y', 1)[1].split('\n', 1)[0].split()
        self.assertNotIn('xorg', packages)
        for package in ['pkgconf', 'libX11', 'libxkbcommon', 'wayland', 'bash', 'zsh']:
            self.assertIn(package, packages)


class Speed(unittest.TestCase):
    def test_the_linux_check_leaves_release_builds_to_the_package_job(self):
        self.assertNotIn('--release', job('check'))
        self.assertIn('cargo build --release --locked',
                      (Path(__file__).parents[1] / 'scripts/package-deb-container.sh').read_text())

    def test_ci_builds_without_incremental_compilation(self):
        # Every CI build starts cold: incremental data only costs time and cache space.
        top = WORKFLOW.split('\njobs:', 1)[0]
        self.assertRegex(top, r'\nenv:\n(  #.*\n)*  CARGO_INCREMENTAL: 0\n')

    def test_the_freebsd_vm_does_not_copy_the_build_back(self):
        # Nothing after the VM step reads it, and copying target/ back took minutes.
        self.assertIn('copyback: false', step('Build and test on FreeBSD'))

    def test_a_new_push_to_a_pull_request_cancels_its_older_run(self):
        self.assertIn("concurrency:\n  group: ci-${{ github.event_name }}-${{ github.event_name == 'pull_request' && github.ref || github.sha }}\n", WORKFLOW)
        self.assertIn("cancel-in-progress: ${{ github.event_name == 'pull_request' }}", WORKFLOW)

    def test_runs_on_main_are_never_cancelled(self):
        # Cancelling one could stop a release halfway through publishing; a
        # group per commit also keeps pushes to main from queueing (a group
        # holds one running and one pending run, and drops older pending ones).
        self.assertNotIn('cancel-in-progress: true', WORKFLOW)
        self.assertIn('|| github.sha }}', WORKFLOW)
        release = job('release')
        self.assertIn('group: poopterm-release', release)
        self.assertIn('cancel-in-progress: false', release)

    def test_the_weekly_run_and_its_commits_push_run_do_not_share_a_group(self):
        # One pending run per group: a manual run would drop a pending weekly one.
        self.assertIn('group: ci-${{ github.event_name }}-', WORKFLOW)


class RustCache(unittest.TestCase):
    """Dependencies are built once per pinned toolchain and lockfile, on
    main; every other run restores them and builds only Poopterm."""

    def paths(self):
        top = WORKFLOW.split('\njobs:', 1)[0]
        block = re.search(r'(?m)^  RUST_CACHE_PATHS: \|\n((?:    .*\n)+)', top)
        self.assertIsNotNone(block, 'no RUST_CACHE_PATHS')
        return [line.strip() for line in block[1].splitlines()]

    def test_it_keeps_dependencies_and_drops_poopterms_own_builds(self):
        paths = self.paths()
        for kept in ['~/.cargo/registry/index', '~/.cargo/registry/cache', 'target/*']:
            self.assertIn(kept, paths)
        # actions/cache excludes only paths it lists itself: `!target/ios*`
        # does nothing to `target`, nor a deeper pattern to `target/*`.
        for dropped in ['!target/ios*', '!target/pgo']:
            self.assertGreater(paths.index(dropped), paths.index('target/*'))
        self.assertEqual([path for path in paths if path.startswith('!') and path.count('/') > 1], [])

    def test_poopterms_own_builds_are_pruned_just_before_saving(self):
        for name in ['check', 'macos', 'windows', 'ios']:
            body = job(name)
            prune = body.index('run: sh scripts/prune-cache.sh')
            self.assertEqual(body.count('- name:', prune), 1, name)
            self.assertIn('- name: Save the Rust build', body[prune:], name)

    def test_each_job_restores_before_building_and_saves_last(self):
        for name, prefix, build in [('check', 'linux', 'cargo test --locked'), ('macos', 'macos', 'cargo test --locked'),
                                    ('ios', 'ios', 'ios/bundle-ipa.sh')]:
            body = job(name)
            restore = body.index('id: rust-cache')
            save = body.index('- name: Save the Rust build')
            self.assertLess(body.index('id: deps'), restore, name)
            self.assertLess(restore, body.index(build), name)
            self.assertGreater(save, body.rindex(build), name)
            self.assertEqual(body.count('path: ${{ env.RUST_CACHE_PATHS }}'), 2, name)
            self.assertIn(f"key: {prefix}-cargo-${{{{ hashFiles('rust-toolchain.toml') }}}}-${{{{ steps.deps.outputs.hash }}}}",
                          body, name)
            self.assertIn(f"restore-keys: {prefix}-cargo-${{{{ hashFiles('rust-toolchain.toml') }}}}-", body, name)

    def test_only_main_saves_and_only_after_a_miss(self):
        # Pull requests cannot share their caches; theirs would only crowd
        # main's out of the repository's 10 GB.
        for name in ['check', 'macos', 'ios']:
            saves = [s for s in re.split(r'\n      - ', job(name)) if 'actions/cache/save@' in s and 'RUST_CACHE' in s]
            self.assertEqual(len(saves), 1, name)
            self.assertIn("if: github.ref == 'refs/heads/main' && steps.rust-cache.outputs.cache-hit != 'true'",
                          saves[0], name)
            self.assertIn('key: ${{ steps.rust-cache.outputs.cache-primary-key }}', saves[0], name)
        self.assertIn('id: rust-cache', job('check'))

    def test_a_new_toolchain_starts_a_new_cache(self):
        # Artifacts of another rustc are rebuilt anyway: no fallback across pins.
        for name in ['check', 'macos', 'ios', 'release-ios']:
            for line in re.findall(r'restore-keys: .*cargo.*', job(name)):
                self.assertIn("hashFiles('rust-toolchain.toml')", line, name)

    def test_the_ios_release_restores_but_never_saves(self):
        release = job('release-ios')
        self.assertIn('uses: actions/cache/restore@', release)
        self.assertNotIn('actions/cache/save', release)
        # The ios job's cache, which holds the release build for iOS.
        self.assertIn("key: ios-cargo-${{ hashFiles('rust-toolchain.toml') }}", release)
        self.assertLess(release.index('id: deps'), release.index('ios-cargo-'))


class FullBuilds(unittest.TestCase):
    """PGO on every system it exists on, when the build itself changed."""

    def test_each_job_that_asks_has_the_base_commit_to_compare_with(self):
        for name in ['macos', 'windows', 'freebsd', 'debian-package', 'debian-package-arm', 'nix']:
            body = job(name)
            self.assertIn('fetch-depth: 2\n', body, name)
            self.assertLess(body.index('id: changed'), body.index('steps.changed.outputs.full'), name)

    def test_a_fallback_to_a_plain_build_does_not_pass_for_pgo(self):
        for name in ['macos', 'windows', 'freebsd']:
            body = job(name)
            self.assertLess(body.index('scripts/pgo.py dist 1'),
                            body.index("scripts/pgo.py describe | grep 'with profile-guided optimization'"), name)

    def test_linux_runs_the_tests_that_need_the_compiler_and_an_x_server(self):
        # Without these the tests skip, and nothing would say so.
        body = job('check')
        suite = body.index('run: python3 tests/parallel.py')
        self.assertLess(body.index('rustup component add llvm-tools'), suite)
        for package in ['xvfb', 'libxtst6']:
            self.assertRegex(body, rf'apt-get install [^\n]* {package}\b')
            self.assertLess(body.index(f' {package}'), suite, package)

    def test_every_system_runs_the_runners_tests_and_checks_its_tools(self):
        for name in ['windows', 'freebsd']:
            self.assertRegex(job(name), r'python[\d.]* -m unittest tests\.test_llvm_tools tests\.test_pgo\n', name)
        # With the rest of the Python suite, on Linux and macOS.
        for name in ['check', 'ios']:
            self.assertIn('run: python3 tests/parallel.py', job(name), name)
        for name in ['check', 'macos', 'windows', 'freebsd']:
            self.assertRegex(job(name), r'python[\d.]* scripts/pgo\.py doctor\n', name)

    def test_powershell_does_not_hide_a_failed_command(self):
        # It goes on after a failing program, and reports only the last one's.
        for body in re.split(r'\n      - ', job('windows')):
            if 'pgo.py' in body:
                self.assertIn('shell: bash\n', body)


class Runners(unittest.TestCase):
    def test_images_are_named_not_whatever_is_latest(self):
        # `latest` changes the image under an unchanged commit.
        for path in (Path(__file__).parents[1] / '.github/workflows').glob('*.yml'):
            self.assertNotRegex(path.read_text(), r'(runs-on|runner): .*-latest', path.name)

    def test_the_small_runner_only_reads_results(self):
        self.assertIn('runs-on: ubuntu-slim\n', job('ci-passed'))
        self.assertNotIn('uses:', job('ci-passed'))
        self.assertEqual(WORKFLOW.count('ubuntu-slim'), 1)


class Fuzzing(unittest.TestCase):
    FUZZ = (Path(__file__).parents[1] / '.github/workflows/fuzz.yml').read_text()

    def test_ten_targets_share_one_cache_that_one_of_them_saves(self):
        key = re.search(r'key: (fuzz-.*)', self.FUZZ)[1]
        self.assertNotIn('matrix', key)
        self.assertNotIn('uses: actions/cache@', self.FUZZ)
        target = re.search(r"matrix\.target == '(\w+)' && steps\.cache", self.FUZZ)[1]
        self.assertIn(target, re.search(r'target: \[(.*)\]', self.FUZZ)[1].split(', '))

    def test_the_cached_fuzzer_is_the_pinned_one(self):
        self.assertEqual(set(re.findall(r'\b0\.\d+\.\d+\b', self.FUZZ)), {'0.13.2'})


def trigger(name):
    """The lines under the workflow trigger `name`."""
    triggers = WORKFLOW.split('\non:\n', 1)[1].split('\n\n', 1)[0]
    match = re.search(rf'(?m)^  {name}:\n((?:    .*\n)*)', triggers + '\n')
    if not match:
        raise AssertionError(f'no trigger {name!r}')
    return match[1]


class WeeklyRelease(unittest.TestCase):
    def test_ci_runs_every_monday_morning(self):
        self.assertEqual(trigger('schedule').strip(), '- cron: "0 6 * * 1"')

    def test_a_release_can_be_started_by_hand(self):
        self.assertIsNotNone(trigger('workflow_dispatch'))

    def test_pushes_and_pull_requests_still_run_ci(self):
        self.assertIn('branches: [main]', trigger('push'))
        self.assertIsNotNone(trigger('pull_request'))

    def test_the_trigger_lookup_rejects_unknown_triggers(self):
        with self.assertRaises(AssertionError):
            trigger('release')

    def test_only_main_releases_and_never_from_a_pull_request(self):
        self.assertIn("&&\n      github.ref == 'refs/heads/main' && github.event_name != 'pull_request'\n", job('release'))

    def test_the_release_script_knows_what_started_the_run(self):
        # release.sh reads GITHUB_EVENT_NAME, which Actions sets for every run.
        self.assertIn('"${GITHUB_EVENT_NAME:?}"', (Path(__file__).parents[1] / 'scripts/release.sh').read_text())


SHADERS_SCRIPT = (Path(__file__).parents[1] / 'scripts/shaders.sh').read_text()


class Shaders(unittest.TestCase):
    def sdk(self):
        return re.search(r'^SDK=(\S+)$', SHADERS_SCRIPT, re.MULTILINE)[1]

    def test_the_linux_check_compares_the_spirv_with_its_source(self):
        check = job('check')
        self.assertIn('- name: Check the SPIR-V matches the shaders', check)
        compare = step('Check the SPIR-V matches the shaders')
        self.assertIn('scripts/shaders.sh --check', compare)
        self.assertIn('GLSLC=~/vulkan-sdk/glslc SPIRV_VAL=~/vulkan-sdk/spirv-val', compare)
        # The compiler is installed before it is used.
        self.assertLess(check.index('- name: Install the shader compiler'),
                        check.index('- name: Check the SPIR-V matches the shaders'))

    def test_ci_uses_the_sdk_the_script_names(self):
        # Another glslc compiles to other bytes, and the check would fail.
        sdk = self.sdk()
        install = step('Install the shader compiler')
        self.assertIn(f'/sdk/download/{sdk}/linux/vulkansdk-linux-x86_64-{sdk}.tar.xz', install)
        self.assertIn(f'{sdk}/x86_64/bin/glslc {sdk}/x86_64/bin/spirv-val', install)
        self.assertIn(f'key: vulkan-sdk-{sdk}-', step('Cache the shader compiler'))
        self.assertEqual(WORKFLOW.count('1.4.'), 5, 'every SDK version is the one checked here')

    def test_the_download_is_checked_before_it_is_unpacked(self):
        install = step('Install the shader compiler')
        checksum = re.search(r'echo "([0-9a-f]{64})  \$RUNNER_TEMP/sdk\.tar\.xz" \| sha256sum -c', install)
        self.assertIsNotNone(checksum, install)
        self.assertLess(install.index('sha256sum -c'), install.index('tar -xJf'))
        # Only when the cache missed.
        self.assertIn("if: steps.shader-tools.outputs.cache-hit != 'true'", install)
        self.assertIn('runs-on: ubuntu-26.04', job('check'))
        self.assertIn('id: shader-tools', step('Cache the shader compiler'))

    def test_the_script_compiles_for_vulkan_1_3_with_warnings_as_errors_and_validates(self):
        self.assertIn('--target-env=vulkan1.3 -O -Werror', SHADERS_SCRIPT)
        self.assertIn('"$SPIRV_VAL" --target-env vulkan1.3', SHADERS_SCRIPT)
        self.assertIn('cmp -s', SHADERS_SCRIPT)
        self.assertTrue(SHADERS_SCRIPT.startswith('#!/bin/sh\n'))
        self.assertIn('set -eu', SHADERS_SCRIPT)


class CpuLevel(unittest.TestCase):
    """x86-64 builds need x86-64-v2; Alpine, whose libraries are plain
    x86-64, runs the binary on emulated CPUs on both sides of that line."""

    def setUp(self):
        self.check = step('Check the x86-64-v2 level on emulated CPUs')

    def test_it_runs_in_the_alpine_job_after_the_binary_is_built(self):
        alpine = job('alpine')
        self.assertIn('- name: Check the x86-64-v2 level on emulated CPUs', alpine)
        self.assertLess(alpine.index('cargo build --locked'),
                        alpine.index('Check the x86-64-v2 level'))

    def test_a_v2_cpu_runs_the_binary(self):
        self.assertIn('apk add --no-cache qemu-x86_64', self.check)
        self.assertIn('qemu-x86_64 -cpu Nehalem target/debug/poopterm --version\n', self.check)

    def test_an_older_cpu_is_refused_with_exit_1_and_the_missing_features(self):
        self.assertIn('qemu-x86_64 -cpu Penryn target/debug/poopterm --version 2> refused.txt || status=$?',
                      self.check)
        self.assertIn('test "$status" = 1', self.check)
        self.assertIn("grep -q 'needs an x86-64-v2 CPU.*lacks SSE4.2, POPCNT' refused.txt", self.check)

    def test_the_refusal_quoted_in_ci_is_the_one_the_program_prints(self):
        source = (Path(__file__).parents[1] / 'src/cpu_baseline.rs').read_text()
        self.assertIn('this build needs an x86-64-v2 CPU (from about 2009 on), and this one lacks ', source)
        self.assertIn('write(if index == 0 { "" } else { ", " });', source)

    def test_the_check_runs_before_every_other_constructor(self):
        # Constructors run by priority, lower first; mimalloc's own is 101.
        src = Path(__file__).parents[1] / 'src'

        def priority(path):
            return int(re.search(r'link_section = "\.init_array\.(\d+)"', (src / path).read_text()).group(1))

        self.assertLess(priority('cpu_baseline.rs'), priority('allocator.rs'))
        self.assertLess(priority('allocator.rs'), 101)



class ToolDownloads(unittest.TestCase):
    # The pinned tools the runner fetches before checking their SHA-256.
    STEPS = ('Install the shader compiler', 'Install shellcheck', 'Install ruff', 'Install actionlint')

    def test_each_goes_to_the_jobs_own_temporary_directory(self):
        # A fixed /tmp path could already hold a file someone else put there.
        for name in self.STEPS:
            with self.subTest(step=name):
                body = step(name)
                self.assertNotIn('/tmp/', body)
                self.assertRegex(body, r'curl -fsSL -o "\$RUNNER_TEMP/[\w.-]+"')

    def test_the_archive_checked_is_the_one_unpacked(self):
        for name in self.STEPS:
            with self.subTest(step=name):
                body = step(name)
                download = re.search(r'curl -fsSL -o ("\$RUNNER_TEMP/[\w.-]+")', body)
                self.assertIsNotNone(download, body)
                archive = download[1]
                self.assertIn(f'  {archive[1:-1]}" | sha256sum -c', body)
                self.assertRegex(body, r'tar -x[Jz]f ' + re.escape(archive) + ' ')

    def test_no_step_on_a_runner_downloads_to_a_fixed_tmp_path(self):
        # Containers and the FreeBSD VM run rustup.sh from /tmp in a
        # system of their own; the runner's steps must not.
        hosted = [line for line in WORKFLOW.splitlines() if 'curl -fsSL -o /tmp/' in line]
        self.assertEqual(hosted, [])



class Python(unittest.TestCase):
    def test_every_job_installs_the_same_latest_release(self):
        versions = re.findall(r"python-version: '([^']+)'", WORKFLOW)
        self.assertEqual(len(versions), 8, versions)
        self.assertEqual(set(versions), {'3.15'})

    def test_the_linux_suite_runs_on_it_not_on_the_runners_own(self):
        # The runner's python3 moves with the image, not with this file.
        check = job('check')
        self.assertIn('- name: Install Python', check)
        self.assertIn('actions/setup-python@', step('Install Python for the tests'))
        self.assertLess(check.index('- name: Install Python for the tests'),
                        check.index('run: python3 tests/parallel.py'))


if __name__ == '__main__':
    unittest.main()


class Lint(unittest.TestCase):
    """actionlint checks the workflows, and shellcheck their scripts."""

    def test_the_download_is_checked_before_it_is_unpacked(self):
        install = step('Install actionlint')
        version = re.search(r'/releases/download/v([\d.]+)/actionlint_([\d.]+)_linux_amd64\.tar\.gz', install)
        self.assertIsNotNone(version, install)
        self.assertEqual(version[1], version[2])
        self.assertRegex(install, r'echo "[0-9a-f]{64}  \$RUNNER_TEMP/actionlint\.tar\.gz" \| sha256sum -c')
        self.assertLess(install.index('sha256sum -c'), install.index('tar -xzf'))

    def test_it_lints_every_workflow_on_its_own_quick_job(self):
        lint = job('lint')
        self.assertIn('runs-on: ubuntu-26.04', lint)
        self.assertIn('"$RUNNER_TEMP/actionlint"', step('Check the workflows'))
        # No file arguments: actionlint then finds every workflow itself.
        self.assertNotIn('.github/workflows', step('Check the workflows'))
        self.assertIn('persist-credentials: false', lint)
        self.assertNotIn('permissions:', lint)

    def test_shellcheck_is_pinned_checked_and_on_the_path_before_actionlint(self):
        # actionlint runs whichever shellcheck it finds first on the PATH.
        install = step('Install shellcheck')
        version = re.findall(r'shellcheck-(v\d+\.\d+\.\d+)', install)
        self.assertEqual(len(set(version)), 1, version)
        self.assertRegex(install, r'echo "[0-9a-f]{64}  \$RUNNER_TEMP/shellcheck\.tar\.xz" \| sha256sum -c')
        self.assertLess(install.index('sha256sum -c'), install.index('tar -xJf'))
        self.assertIn('>> "$GITHUB_PATH"', install)
        lint = job('lint')
        self.assertLess(lint.index('- name: Install shellcheck'), lint.index('- name: Check the workflows'))

    def test_ruff_is_pinned_and_checked_before_it_is_unpacked(self):
        install = step('Install ruff')
        versions = re.findall(r'/releases/download/(\d+\.\d+\.\d+)/ruff-x86_64-unknown-linux-gnu\.tar\.gz', install)
        self.assertEqual(len(versions), 1, install)
        self.assertRegex(install, r'echo "[0-9a-f]{64}  \$RUNNER_TEMP/ruff\.tar\.gz" \| sha256sum -c')
        self.assertLess(install.index('sha256sum -c'), install.index('tar -xzf'))
        # Into the directory the shellcheck step put on the PATH.
        self.assertIn('-C "$RUNNER_TEMP/bin"', install)
        lint = job('lint')
        self.assertLess(lint.index('- name: Install shellcheck'), lint.index('- name: Install ruff'))

    def test_ruff_checks_the_whole_tree_by_the_repositorys_rules(self):
        check = step('Check the Python scripts')
        self.assertIn('ruff check --no-cache --output-format=github .', check)
        config = (Path(__file__).parents[1] / 'ruff.toml').read_text()
        # Listed, not ruff's defaults, which move between releases.
        self.assertIn('\n[lint]\nselect = [\n', config)
        self.assertIn('target-version = "py311"', config)

    def test_scripts_with_a_shebang_are_executable(self):
        # ruff's EXE rules check it too, but only where the bit survives:
        # this reads git's own record of the mode.
        root = Path(__file__).parents[1]
        listed = subprocess.run(['git', 'ls-files', '-s', '--', '*.py'], cwd=root, capture_output=True,
                                text=True, check=True).stdout.splitlines()
        for line in listed:
            mode, _, _, path = line.split(maxsplit=3)
            if (root / path).read_text().startswith('#!'):
                self.assertEqual(mode, '100755', path)

    def test_every_tracked_shell_script_is_checked(self):
        # git ls-files: new scripts are checked without being listed here.
        check = step('Check the shell scripts')
        self.assertIn("git ls-files -z '*.sh' | xargs -0 shellcheck --severity=warning", check)

    def test_the_sourced_bash_files_are_checked_as_bash(self):
        # bash.sh and bash-loader.sh have no shebang: users source them.
        rc = (Path(__file__).parents[1] / 'shell-integration/.shellcheckrc').read_text()
        self.assertIn('\nshell=bash\n', rc)
        for name in ['bash.sh', 'bash-loader.sh']:
            first = (Path(__file__).parents[1] / 'shell-integration' / name).read_text().split('\n', 1)[0]
            self.assertFalse(first.startswith('#!'), name)

    def test_no_run_script_pipes_into_an_early_exiting_grep(self):
        # Under pipefail, grep -q exiting first can fail the writer (SC2337).
        for line in WORKFLOW.splitlines():
            self.assertNotRegex(line, r'\|\s*grep -q', line)
        self.assertIn('grep -q INTERP headers.txt', job('alpine'))
