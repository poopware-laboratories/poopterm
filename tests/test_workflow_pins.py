"""Every action the workflows use is pinned to a full commit SHA.

A tag such as `@v7` can be moved to other code by whoever controls the
action's repository; a commit SHA cannot. The release it came from stays
beside it as a comment, which is what Dependabot reads and rewrites."""
import re
import unittest
from pathlib import Path

WORKFLOWS = sorted((Path(__file__).parents[1] / '.github/workflows').glob('*.yml'))
USES = re.compile(r'(?m)^\s*(?:-\s+)?uses:\s*(.*)$')
PINNED = re.compile(r'^(?P<repo>[\w.-]+/[\w.-]+)(?P<path>/[\w./-]+)?@(?P<sha>[0-9a-f]{40}) # (?P<tag>v\d+(?:\.\d+){1,2})$')


def uses(text):
    """Every `uses:` value in a workflow's text."""
    return [value.strip() for value in USES.findall(text)]


def problems(text):
    """The `uses:` values in `text` that are not pinned as required."""
    return [value for value in uses(text) if not PINNED.match(value)]


class Pins(unittest.TestCase):
    def test_there_are_workflows_to_check(self):
        names = {path.name for path in WORKFLOWS}
        for name in ['ci.yml', 'codeql.yml', 'claude.yml', 'pr.yml', 'retry.yml']:
            self.assertIn(name, names)

    def test_every_action_is_pinned_to_a_commit_with_its_release(self):
        for path in WORKFLOWS:
            with self.subTest(path.name):
                self.assertEqual(problems(path.read_text()), [])

    def test_each_action_is_pinned_to_one_commit_everywhere(self):
        # Subpaths such as actions/cache/restore come from the same commit as
        # actions/cache, so a partial update would mix two releases.
        seen = {}
        for path in WORKFLOWS:
            for value in uses(path.read_text()):
                pin = PINNED.match(value)
                seen.setdefault(pin['repo'], set()).add((pin['sha'], pin['tag']))
        for repo, versions in seen.items():
            self.assertEqual(len(versions), 1, f'{repo}: {sorted(versions)}')

    def test_tags_branches_and_short_shas_are_refused(self):
        for value in ['actions/checkout@v7', 'actions/checkout@main', 'actions/checkout@3d3c42e',
                      'actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1',
                      'actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # main',
                      'actions/checkout@3D3C42E5AAC5BA805825DA76410C181273BA90B1 # v7.0.1']:
            self.assertEqual(problems(f'      - uses: {value}\n'), [value])

    def test_a_pin_with_its_release_is_accepted_with_or_without_a_subpath(self):
        for value in ['actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1',
                      'actions/cache/restore@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0',
                      'vmactions/freebsd-vm@811efaaac0668df8bfb8308c3ec997b5ab50037b # v1.6.0']:
            self.assertEqual(problems(f'      - uses: {value}\n'), [])

    def test_both_step_forms_are_found(self):
        text = ('      - uses: a/b@v1\n'
                '      - name: x\n'
                '        uses: c/d@v2\n'
                '        # uses: e/f@v3 is a comment\n')
        self.assertEqual(uses(text), ['a/b@v1', 'c/d@v2'])


if __name__ == '__main__':
    unittest.main()
