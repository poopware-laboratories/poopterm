"""Release versioning, codename retention, and coordinated file updates."""
import datetime
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location('release', Path(__file__).parents[1] / 'scripts/release.py')
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class Release(unittest.TestCase):
    def test_same_month_increments_patch_and_keeps_codename(self):
        self.assertEqual(release.next_version('26.10.7', datetime.date(2026, 10, 18)), '26.10.8')

    def test_new_month_and_year_start_at_zero(self):
        self.assertEqual(release.next_version('26.9.4', datetime.date(2026, 10, 1)), '26.10.0')
        self.assertEqual(release.next_version('26.12.9', datetime.date(2027, 1, 1)), '27.1.0')
        with self.assertRaises(ValueError):
            release.next_version('27.1.0', datetime.date(2026, 12, 31))

    def test_plan_updates_only_package_versions_and_prepends_notes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'Cargo.toml').write_text('[package]\nname = "poopterm"\nversion = "26.10.0"\n[package.metadata.poopterm]\ncodename = "Giga Fly"\n[dependencies]\nfoo = "26.10.0"\n')
            (root / 'Cargo.lock').write_text('version = 4\n\n[[package]]\nname = "foo"\nversion = "26.10.0"\n\n[[package]]\nname = "poopterm"\nversion = "26.10.0"\n')
            (root / 'CHANGELOG.md').write_text('# Changelog\n\n## Older\n')
            result = release.prepare(root, datetime.date(2026, 10, 18), ['feat(parser): support OSC 66'])
            self.assertEqual(result, ('26.10.1', 'Giga Fly'))
            self.assertIn('foo = "26.10.0"', (root / 'Cargo.toml').read_text())
            self.assertIn('name = "foo"\nversion = "26.10.0"', (root / 'Cargo.lock').read_text())
            self.assertIn('name = "poopterm"\nversion = "26.10.1"', (root / 'Cargo.lock').read_text())
            self.assertTrue((root / 'CHANGELOG.md').read_text().startswith(
                '# Changelog\n\n## 26.10.1 "Giga Fly" — 2026-10-18\n\n### Added\n\n- Support OSC 66 (parser).\n\n## Older\n'))
            result = release.prepare(root, datetime.date(2026, 11, 1), [])
            self.assertEqual(result[0], '26.11.0')
            self.assertNotEqual(result[1], 'Giga Fly')

    def write_package(self, root, version, metadata):
        (root / 'Cargo.toml').write_text(
            f'[package]\nname = "poopterm"\nversion = "{version}"\n'
            f'[package.metadata.poopterm]\n{metadata}[dependencies]\n')
        (root / 'Cargo.lock').write_text(f'[[package]]\nname = "poopterm"\nversion = "{version}"\n')
        (root / 'CHANGELOG.md').write_text('# Changelog\n')

    def test_new_month_takes_the_chosen_codename_once_and_drops_it(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.write_package(root, '26.11.87', 'codename = "Lunar Moth"\nnext-codename = "Frosty Firefly"\n')
            self.assertEqual(release.prepare(root, datetime.date(2026, 12, 1), []), ('26.12.0', 'Frosty Firefly'))
            manifest = (root / 'Cargo.toml').read_text()
            self.assertIn('codename = "Frosty Firefly"\n', manifest)
            self.assertNotIn('next-codename', manifest, 'used once, then gone')
            self.assertIn('## 26.12.0 "Frosty Firefly" — 2026-12-01', (root / 'CHANGELOG.md').read_text())
            # The next month is random again.
            self.assertNotEqual(release.prepare(root, datetime.date(2027, 1, 4), [])[1], 'Frosty Firefly')

    def test_patch_releases_keep_the_codename_and_the_chosen_one_for_later(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.write_package(root, '26.12.0', 'codename = "Frosty Firefly"\nnext-codename = "Velvet Yak"\n')
            self.assertEqual(release.prepare(root, datetime.date(2026, 12, 8), []), ('26.12.1', 'Frosty Firefly'))
            self.assertIn('next-codename = "Velvet Yak"', (root / 'Cargo.toml').read_text())

    def test_a_chosen_codename_equal_to_the_current_one_is_picked_at_random_instead(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.write_package(root, '26.11.87', 'codename = "Lunar Moth"\nnext-codename = "Lunar Moth"\n')
            self.assertNotEqual(release.prepare(root, datetime.date(2026, 12, 1), [])[1], 'Lunar Moth')
            self.assertNotIn('next-codename', (root / 'Cargo.toml').read_text())

    def test_a_blank_chosen_codename_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.write_package(root, '26.11.87', 'codename = "Lunar Moth"\nnext-codename = "  "\n')
            with self.assertRaises(ValueError):
                release.prepare(root, datetime.date(2026, 12, 1), [])


    def test_notes_group_conventional_commits_by_type(self):
        commits = [
            'feat(parser): support kitty\'s text sizing protocol\n\nWhy it matters.\n',
            'fix: keep images in the scrollback',
            'perf(term): freeze a frame for synchronized output',
            'docs: describe the new escape sequences',
            'chore(release): 26.10.3 after green CI\n\nPoopterm-Release-For: abc\n',
            'chore(homebrew): point formula at published v26.10.3',
            'build(install)!: install system-wide only\n\nBody.\n\nBREAKING CHANGE: scripts/install.sh needs\nroot.\nCo-Authored-By: Someone <a@b>\n',
            'Merge something without a type',
        ]
        self.assertEqual(release.notes(commits), '''### Breaking changes

- Install system-wide only (install). scripts/install.sh needs root.

### Added

- Support kitty's text sizing protocol (parser).

### Fixed

- Keep images in the scrollback.

### Performance

- Freeze a frame for synchronized output (term).

### Maintenance

- Describe the new escape sequences.
- Merge something without a type.
''')

    def test_notes_without_changes_say_so(self):
        self.assertEqual(release.notes(['chore(release): 26.10.3 after green CI']),
                         '- No changes besides release bookkeeping.\n')

    def test_security_fixes_come_right_after_breaking_changes(self):
        commits = ['feat: add a thing', 'fix(security): bound OSC 52 payloads',
                   'fix(security)!: refuse unsigned updates\n\nBREAKING CHANGE: Sign them.']
        self.assertEqual(release.notes(commits), '''### Breaking changes

- Refuse unsigned updates (security). Sign them.

### Security

- Bound OSC 52 payloads.

### Added

- Add a thing.
''')


MONDAY = datetime.date(2026, 11, 16)
WEEK_AGO = MONDAY - datetime.timedelta(days=7)


class Due(unittest.TestCase):
    """Releases are weekly; a security fix or a missed week releases on a push."""

    def due(self, messages, event, last=WEEK_AGO, today=MONDAY):
        return release.due(messages, event, last, today)

    def test_the_weekly_schedule_releases_what_changed(self):
        self.assertTrue(self.due(['fix: keep images'], 'schedule'))

    def test_the_schedule_skips_a_week_without_changes(self):
        self.assertFalse(self.due([], 'schedule'))
        self.assertFalse(self.due(['chore(release): 26.11.3 after green CI\n\n[skip ci]'], 'schedule'))

    def test_a_manual_run_releases_at_once(self):
        self.assertTrue(self.due(['docs: fix a typo'], 'workflow_dispatch', last=MONDAY))
        self.assertFalse(self.due([], 'workflow_dispatch'))

    def test_pushes_wait_for_the_schedule(self):
        self.assertFalse(self.due(['feat: add a thing'], 'push', last=MONDAY))
        self.assertFalse(self.due(['feat: add a thing'], 'push'))

    def test_a_push_catches_up_a_missed_week_after_eight_days(self):
        # Seven days is the schedule's own turn; one more means it was missed.
        last = MONDAY - datetime.timedelta(days=8)
        self.assertTrue(self.due(['feat: add a thing'], 'push', last=last))
        self.assertFalse(self.due(['feat: add a thing'], 'push', last=last + datetime.timedelta(days=1)))

    def test_a_push_releases_the_first_version(self):
        self.assertTrue(self.due(['feat: add a thing'], 'push', last=None))

    def test_a_security_fix_releases_on_its_push(self):
        for fix in ['fix(security): bound OSC 52 payloads', 'fix(security)!: refuse it\n\nBREAKING CHANGE: x.']:
            self.assertTrue(self.due(['docs: a', fix], 'push', last=MONDAY), fix)

    def test_only_fixes_scoped_security_are_urgent(self):
        for other in ['feat(security): add a sandbox', 'fix(osc): mention security', 'fix: security of OSC 52']:
            self.assertFalse(self.due([other], 'push', last=MONDAY), other)

    def test_an_unknown_event_never_releases(self):
        # A pull request's run must not publish whatever it built.
        self.assertFalse(self.due(['fix(security): x'], 'pull_request', last=None))


class State(unittest.TestCase):
    """What release.sh and release-ios.sh find on GitHub for a version."""
    VERSION = '26.12.1'
    DEB = 'poopterm_26.12.1-1_amd64.deb'
    RPM = 'poopterm-26.12.1-1.x86_64.rpm'
    IPA = 'Poopterm-26.12.1.ipa'
    ARM = 'poopterm_26.12.1-1_arm64.deb'
    ARMHF = 'poopterm_26.12.1-1_armhf.deb'

    def releases(self, *assets, draft=True, tag='v26.12.1'):
        return [{'tag_name': 'v26.12.0', 'draft': False,
                 'assets': [{'name': 'poopterm_26.12.0-1_amd64.deb'}, {'name': 'Poopterm-26.12.0.ipa'}]},
                {'tag_name': tag, 'draft': draft, 'assets': [{'name': name} for name in assets]}]

    def state(self, releases):
        return release.release_state(releases, self.VERSION)

    def test_no_release_has_no_assets(self):
        self.assertEqual(self.state([]), ('none', False, False, False, False, False))

    def test_another_versions_release_does_not_count(self):
        self.assertEqual(self.state(self.releases(self.DEB, tag='v26.12.2')), ('none', False, False, False, False, False))

    def test_a_draft_reports_each_asset_it_holds(self):
        self.assertEqual(self.state(self.releases(self.DEB)), ('draft', True, False, False, False, False))
        self.assertEqual(self.state(self.releases(self.RPM)), ('draft', False, True, False, False, False))
        self.assertEqual(self.state(self.releases(self.IPA)), ('draft', False, False, True, False, False))
        self.assertEqual(self.state(self.releases(self.ARM)), ('draft', False, False, False, True, False))
        self.assertEqual(self.state(self.releases(self.ARMHF)), ('draft', False, False, False, False, True))
        self.assertEqual(self.state(self.releases(self.DEB, self.RPM, self.IPA, self.ARM, self.ARMHF)),
                         ('draft', True, True, True, True, True))

    def test_a_published_release_is_told_apart_from_a_draft(self):
        self.assertEqual(self.state(self.releases(self.DEB, self.RPM, draft=False)),
                         ('published', True, True, False, False, False))

    def test_one_architectures_debian_package_never_stands_for_the_other(self):
        # Three jobs attach them: a rerun must see which one is missing.
        self.assertEqual(self.state(self.releases(self.ARM, self.RPM)), ('draft', False, True, False, True, False))
        self.assertEqual(self.state(self.releases(self.DEB, self.RPM)), ('draft', True, True, False, False, False))

    def test_another_versions_packages_in_the_release_do_not_count(self):
        # 26.12.10 starts with 26.12.1: the separator after the version matters.
        assets = ['poopterm_26.12.10-1_amd64.deb', 'poopterm-26.12.10-1.x86_64.rpm', 'Poopterm-26.12.10.ipa',
                  'poopterm_26.12.10-1_arm64.deb', 'poopterm_26.12.10-1_armhf.deb']
        self.assertEqual(self.state(self.releases(*assets)), ('draft', False, False, False, False, False))

    def test_the_app_needs_its_exact_name(self):
        for name in ['poopterm-26.12.1.ipa', 'Poopterm-26.12.1.ipa.zip', 'Poopterm.ipa']:
            with self.subTest(name=name):
                self.assertFalse(self.state(self.releases(name))[3])

    def test_the_command_line_prints_the_state_as_words(self):
        with tempfile.TemporaryDirectory() as directory:
            listing = Path(directory) / 'releases.json'
            listing.write_text(json.dumps(self.releases(self.DEB, self.IPA)))
            script = Path(__file__).parents[1] / 'scripts/release.py'
            with listing.open() as stdin:
                printed = subprocess.run([sys.executable, script, '--state', self.VERSION], stdin=stdin,
                                         capture_output=True, text=True, check=True).stdout
        self.assertEqual(printed, 'draft yes no yes no no\n')

    def test_the_command_line_fails_on_a_listing_that_is_not_json(self):
        result = subprocess.run([sys.executable, Path(__file__).parents[1] / 'scripts/release.py', '--state',
                                 self.VERSION], input='HTTP 503', capture_output=True, text=True, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, '')


if __name__ == '__main__':
    unittest.main()
