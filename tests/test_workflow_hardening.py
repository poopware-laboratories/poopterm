"""Every workflow runs with the least access it needs, bounded in time.

Read as text, like test_workflow_pins.py: the runners' Python has no YAML
parser, and the workflows keep one regular layout."""
import re
import unittest
from pathlib import Path

WORKFLOWS = {path.name: path.read_text()
             for path in sorted((Path(__file__).parents[1] / '.github/workflows').glob('*.yml'))}
# The checkouts that keep a credential, and why.
KEEPS_CREDENTIALS = {
    ('ci.yml', 'release'),    # pushes the release commit with the deploy key
    ('claude.yml', 'claude'),  # read-only; the action swaps in its own token to push
}


def jobs(text):
    """The body of every job in a workflow's text, by name."""
    body = text.split('\njobs:\n', 1)[1]
    parts = re.split(r'(?m)^  ([\w-]+):\n', body)
    return dict(zip(parts[1::2], parts[2::2], strict=True))


def scripts(text):
    """Every `run:` script in a workflow's text."""
    found, lines = [], text.splitlines()
    for index, line in enumerate(lines):
        match = re.match(r'(\s*)(?:- )?run: (.*)$', line)
        if not match:
            continue
        if match[2] not in ('|', '>'):
            found.append(match[2])
            continue
        body = []
        for rest in lines[index + 1:]:
            if rest.strip() and len(rest) - len(rest.lstrip()) <= len(match[1]):
                break
            body.append(rest)
        found.append('\n'.join(body))
    return found


def checkouts(text):
    """The text of each actions/checkout step, up to the next step."""
    return [re.split(r'(?m)^\s+- ', part)[0] for part in text.split('uses: actions/checkout@')[1:]]


class Hardening(unittest.TestCase):
    def test_the_default_token_only_reads(self):
        # Write access is granted job by job, so a new job starts with none.
        for name, text in WORKFLOWS.items():
            top = text.split('\njobs:\n', 1)[0]
            block = re.search(r'(?m)^permissions:\n((?:  .*\n)+)', top)
            self.assertIsNotNone(block, f'{name} sets no permissions')
            self.assertNotIn('write', block[1], name)

    def test_every_job_has_a_time_limit(self):
        for name, text in WORKFLOWS.items():
            for job, body in jobs(text).items():
                self.assertRegex(body, r'(?m)^    timeout-minutes: \d+$', f'{name}: {job}')

    def test_every_workflow_limits_its_own_overlap(self):
        for name, text in WORKFLOWS.items():
            top = text.split('\njobs:\n', 1)[0]
            self.assertRegex(top, r'(?m)^concurrency:\n  group: \S', name)
            self.assertRegex(top, r'(?m)^  cancel-in-progress: \S', name)

    def test_release_jobs_are_never_cancelled_midway(self):
        released = [(job, body) for job, body in jobs(WORKFLOWS['ci.yml']).items() if job.startswith('release')]
        self.assertEqual(len(released), 5)
        for job, body in released:
            self.assertRegex(body, r'(?m)^      cancel-in-progress: false$', job)

    def test_checkouts_leave_no_token_behind_unless_the_job_pushes(self):
        for name, text in WORKFLOWS.items():
            for job, body in jobs(text).items():
                if (name, job) in KEEPS_CREDENTIALS:
                    continue
                for step in checkouts(body):
                    self.assertIn('persist-credentials: false', step, f'{name}: {job}')

    def test_no_script_has_an_expression_pasted_into_it(self):
        # A title or branch name pasted into a script is run by the shell;
        # through env it is only data.
        for name, text in WORKFLOWS.items():
            for script in scripts(text):
                self.assertNotIn('${{ github', script, name)
                self.assertNotIn('${{ needs', script, name)
                self.assertNotIn('${{ inputs', script, name)


class Lookups(unittest.TestCase):
    TEXT = ('permissions:\n  contents: read\n\njobs:\n'
            '  one:\n    timeout-minutes: 5\n    steps:\n'
            '      - uses: actions/checkout@abc # v1\n        with:\n          persist-credentials: false\n'
            '      - run: echo one\n'
            '      - name: Two\n        run: |\n          echo two\n\n          echo "${{ github.ref }}"\n        env:\n          A: b\n'
            '  two-b:\n    steps:\n      - uses: actions/checkout@abc # v1\n      - run: persist-credentials: false\n')

    def test_jobs_are_split_at_their_names(self):
        self.assertEqual(list(jobs(self.TEXT)), ['one', 'two-b'])
        self.assertNotIn('two-b', jobs(self.TEXT)['one'])

    def test_scripts_hold_whole_blocks_and_nothing_after_them(self):
        found = scripts(self.TEXT)
        self.assertEqual(found[0], 'echo one')
        self.assertIn('${{ github.ref }}', found[1])
        self.assertNotIn('env:', found[1])

    def test_a_checkout_ends_at_the_next_step(self):
        [kept] = checkouts(jobs(self.TEXT)['one'])
        self.assertIn('persist-credentials: false', kept)
        [bare] = checkouts(jobs(self.TEXT)['two-b'])
        self.assertNotIn('persist-credentials', bare)


if __name__ == '__main__':
    unittest.main()
