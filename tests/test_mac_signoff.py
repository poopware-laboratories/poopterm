"""scripts/mac_signoff.py: a Mac owner's signed word that a commit passed,
taken by the release when GitHub had no Mac for the Apple jobs. Uses real
Git repositories and throwaway SSH keys."""
import contextlib
import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).parents[1]
WORKFLOW = (ROOT / '.github/workflows/ci.yml').read_text()


def load(path):
    spec = importlib.util.spec_from_file_location('mac_signoff', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


mac_signoff = load(ROOT / 'scripts/mac_signoff.py')
Refused = mac_signoff.Refused


class Repository(unittest.TestCase):
    """A clone of a bare `origin` with two commits, and two people's keys."""

    @classmethod
    def setUpClass(cls):
        cls.keys = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.keys.cleanup)
        for name in ['friend', 'stranger']:
            subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-C', '', '-f', f'{cls.keys.name}/{name}'], check=True)

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.repo = Path(temp.name) / 'work'
        self.env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM='1')
        subprocess.run(['git', 'init', '-q', '--bare', f'{temp.name}/origin.git'], check=True, env=self.env)
        subprocess.run(['git', 'init', '-q', '-b', 'main', self.repo], check=True, env=self.env)
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 'test@example.invalid')
        self.git('remote', 'add', 'origin', f'{temp.name}/origin.git')
        self.trust('friend')
        (self.repo / 'scripts').mkdir()
        shutil.copy(ROOT / 'scripts/mac_signoff.py', self.repo / 'scripts/mac_signoff.py')
        self.git('add', '.')
        self.git('commit', '-q', '-m', 'one')
        self.old = self.git('rev-parse', 'HEAD')
        self.git('commit', '-q', '--allow-empty', '-m', 'two')
        self.head = self.git('rev-parse', 'HEAD')
        self.git('push', '-q', 'origin', 'main')

    def git(self, *args, text=None):
        return subprocess.run(['git', *args], cwd=self.repo, env=self.env, input=text, check=True,
                              capture_output=True, text=True).stdout.strip()

    def key(self, name):
        return f'{self.keys.name}/{name}'

    def trust(self, *names):
        path = self.repo / mac_signoff.SIGNERS
        path.parent.mkdir(exist_ok=True)
        path.write_text('# Mac owners\n\n' + ''.join(
            f'{name} namespaces="git" {Path(self.key(name) + ".pub").read_text()}' for name in names))

    def tag(self, key='friend', commit=None, name=None, message=None):
        commit = commit or self.head
        name = name or f'mac/{commit}'
        self.git('-c', 'gpg.format=ssh', '-c', f'user.signingkey={self.key(key)}', 'tag', '-s', '-F', '-', name, commit,
                 text=message or mac_signoff.statement(commit))
        return name

    def signer(self, commit=None):
        return mac_signoff.signer(self.repo, commit or self.head)


class Signer(Repository):
    def test_a_listed_owners_tag_names_them(self):
        self.tag()
        self.assertEqual(self.signer(), 'friend')

    def test_each_listed_owner_may_sign(self):
        self.trust('friend', 'stranger')
        self.tag('stranger')
        self.assertEqual(self.signer(), 'stranger')

    def test_a_commit_without_a_tag_is_not_signed_off(self):
        self.tag(commit=self.old)
        with self.assertRaisesRegex(Refused, 'no sign-off'):
            self.signer()

    def test_a_key_that_is_not_listed_is_refused(self):
        self.tag('stranger')
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.signer()

    def test_nobody_is_trusted_by_an_empty_or_missing_list(self):
        self.tag()
        self.trust()
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.signer()
        (self.repo / mac_signoff.SIGNERS).unlink()
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.signer()

    def test_a_key_listed_for_something_else_is_refused(self):
        self.tag()
        path = self.repo / mac_signoff.SIGNERS
        path.write_text(path.read_text().replace('namespaces="git"', 'namespaces="file"'))
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.signer()

    def test_an_owner_listed_until_a_day_is_trusted_until_then(self):
        self.tag()
        path = self.repo / mac_signoff.SIGNERS
        listed = path.read_text()
        path.write_text(listed.replace('namespaces="git"', 'namespaces="git",valid-before="20990101"'))
        self.assertEqual(self.signer(), 'friend')
        path.write_text(listed.replace('namespaces="git"', 'namespaces="git",valid-before="20200101"'))
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.signer()

    def test_a_block_that_only_looks_like_a_signature_is_refused(self):
        signed = self.git('cat-file', 'tag', self.tag())
        payload, begin, rest = signed.partition(mac_signoff.SIGNATURE)
        for block in [begin, begin + '\n-----END SSH SIGNATURE-----', begin + rest[:60], begin + rest.swapcase()]:
            forged = self.git('hash-object', '-t', 'tag', '-w', '--stdin', text=payload + block + '\n')
            self.git('update-ref', f'refs/tags/mac/{self.head}', forged)
            with self.assertRaisesRegex(Refused, 'not signed by a key'):
                self.signer()

    def test_an_unsigned_or_lightweight_tag_is_refused(self):
        self.git('tag', '-a', '-m', mac_signoff.statement(self.head), f'mac/{self.head}', self.head)
        with self.assertRaisesRegex(Refused, 'not signed'):
            self.signer()
        self.git('tag', '-f', f'mac/{self.head}', self.head)
        with self.assertRaisesRegex(Refused, 'not a signed tag'):
            self.signer()

    def test_an_older_commits_sign_off_cannot_be_moved_to_a_newer_one(self):
        # The signature is still good: only what it covers gives it away.
        moved = self.git('rev-parse', self.tag(commit=self.old))
        self.git('update-ref', f'refs/tags/mac/{self.head}', moved)
        with self.assertRaisesRegex(Refused, 'another commit'):
            self.signer()

    def test_another_tag_of_the_same_commit_is_no_sign_off(self):
        other = self.git('rev-parse', self.tag(name='v1.0.0'))
        self.git('update-ref', f'refs/tags/mac/{self.head}', other)
        with self.assertRaisesRegex(Refused, 'another tag'):
            self.signer()

    def test_an_altered_statement_breaks_the_signature(self):
        name = self.tag(message=mac_signoff.statement(self.head).replace('cargo test', 'cargo rest'))
        forged = self.git('cat-file', 'tag', name).replace('cargo rest', 'cargo test') + '\n'
        self.git('update-ref', f'refs/tags/{name}', self.git('hash-object', '-t', 'tag', '-w', '--stdin', text=forged))
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.signer()

    def test_a_sign_off_must_list_every_check_of_today(self):
        # Made with an older script, or by hand: it says too little.
        lines = mac_signoff.statement(self.head).splitlines(keepends=True)
        self.tag(message=''.join(lines[:-1]))
        with self.assertRaisesRegex(Refused, 'checks'):
            self.signer()


class Verdict(Repository):
    """What the release makes of the Apple jobs' results."""

    def check(self, macos, ios):
        return mac_signoff.check(self.repo, self.head, {'macos': macos, 'ios': ios})

    def test_apple_jobs_that_passed_need_no_sign_off(self):
        self.assertIn('passed', self.check('success', 'success'))

    def test_a_sign_off_stands_in_for_jobs_no_runner_took(self):
        self.tag()
        for macos, ios in [('cancelled', 'cancelled'), ('success', 'cancelled'), ('cancelled', 'success')]:
            self.assertIn('friend', self.check(macos, ios))

    def test_without_one_the_release_waits(self):
        for macos, ios in [('cancelled', 'cancelled'), ('success', 'cancelled'), ('cancelled', 'success')]:
            with self.assertRaisesRegex(Refused, 'no sign-off'):
                self.check(macos, ios)

    def test_a_sign_off_never_overrules_a_failure(self):
        self.tag()
        for macos, ios in [('failure', 'success'), ('success', 'failure'), ('failure', 'cancelled'), ('skipped', 'success'), ('', 'success')]:
            with self.assertRaisesRegex(Refused, 'does not overrule'):
                self.check(macos, ios)

    def test_the_command_line_exits_by_the_verdict(self):
        def run(*results):
            return subprocess.run(['python3', 'scripts/mac_signoff.py', 'check', self.head, *results], cwd=self.repo, env=self.env,
                                  capture_output=True, text=True, check=False)
        self.assertEqual(run('success', 'success').returncode, 0)
        refused = run('success', 'cancelled')
        self.assertEqual((refused.returncode, refused.stdout), (1, ''))
        self.assertIn('no sign-off', refused.stderr)
        self.assertNotIn('Traceback', refused.stderr)
        self.tag()
        self.assertIn('friend', run('success', 'cancelled').stdout)


class Sign(Repository):
    """Signing, with the checks themselves replaced by a recorder."""

    def sign(self, key='friend', failing=None, platform='darwin', during=lambda: None):
        ran = []

        def run(command):
            ran.append(command)
            during()
            return command != failing
        try:
            mac_signoff.sign(self.repo, self.key(key), run, platform)
        finally:
            self.ran = ran

    def pushed(self):
        return self.git('ls-remote', 'origin', 'refs/tags/*')

    def test_it_runs_every_check_then_pushes_a_tag_the_release_accepts(self):
        self.sign()
        self.assertEqual(self.ran, list(mac_signoff.CHECKS))
        self.assertIn(f'refs/tags/mac/{self.head}', self.pushed())
        self.git('tag', '-d', f'mac/{self.head}')
        self.git('fetch', '-q', 'origin', f'refs/tags/mac/{self.head}:refs/tags/mac/{self.head}')
        self.assertEqual(self.signer(), 'friend')

    def test_a_failed_check_stops_it_and_signs_nothing(self):
        with self.assertRaisesRegex(Refused, re.escape(mac_signoff.CHECKS[1])):
            self.sign(failing=mac_signoff.CHECKS[1])
        self.assertEqual(self.ran, list(mac_signoff.CHECKS[:2]))
        self.assertEqual((self.pushed(), self.git('tag')), ('', ''))

    def test_it_only_signs_what_is_on_main(self):
        self.git('commit', '-q', '--allow-empty', '-m', 'not pushed')
        with self.assertRaisesRegex(Refused, 'origin/main'):
            self.sign()
        self.assertEqual(self.ran, [])

    def test_a_changed_or_extra_file_stops_it(self):
        (self.repo / 'extra').write_text('x')
        with self.assertRaisesRegex(Refused, 'changes'):
            self.sign()
        self.assertEqual(self.ran, [])

    def test_a_file_changed_while_the_checks_ran_stops_it(self):
        with self.assertRaisesRegex(Refused, 'changes'):
            self.sign(during=lambda: (self.repo / 'extra').write_text('x'))
        self.assertEqual(self.pushed(), '')

    def test_it_refuses_to_vouch_from_anything_but_a_mac(self):
        for platform in ['linux', 'win32', 'freebsd15']:
            with self.assertRaisesRegex(Refused, 'Mac'):
                self.sign(platform=platform)
        self.assertEqual(self.ran, [])

    def test_a_key_the_release_would_refuse_pushes_nothing(self):
        with self.assertRaisesRegex(Refused, 'not signed by a key'):
            self.sign('stranger')
        self.assertEqual((self.pushed(), self.git('tag')), ('', ''))

    def test_a_tag_that_was_never_pushed_does_not_count(self):
        # Left by a push that failed: the release cannot see it.
        self.tag()
        self.sign()
        self.assertEqual(self.ran, list(mac_signoff.CHECKS))
        self.assertIn(f'refs/tags/mac/{self.head}', self.pushed())

    def test_a_commit_signed_off_before_is_not_checked_again(self):
        self.sign()
        before = self.pushed()
        self.git('tag', '-d', f'mac/{self.head}')
        self.sign()
        self.assertEqual((self.ran, self.pushed()), ([], before))

    def test_a_pushed_tag_the_release_refuses_is_replaced(self):
        # A stranger's, or one from before a check was added.
        self.git('push', '-q', 'origin', f'refs/tags/{self.tag("stranger")}')
        self.sign()
        self.assertEqual(self.ran, list(mac_signoff.CHECKS))
        self.git('fetch', '-q', 'origin', f'+refs/tags/mac/{self.head}:refs/tags/mac/{self.head}')
        self.assertEqual(self.signer(), 'friend')

    def test_main_moving_on_meanwhile_does_not_change_what_was_checked(self):
        newer = self.git('commit-tree', '-p', self.head, '-m', 'three', f'{self.head}^{{tree}}')
        self.sign(during=lambda: self.git('push', '-q', 'origin', f'{newer}:refs/heads/main'))
        self.assertIn(f'refs/tags/mac/{self.head}', self.pushed())
        self.assertNotIn(newer, self.pushed())


class Gate(Repository):
    """The mac-checked job's own shell script, in a checkout like CI's."""

    def gate(self, macos, ios):
        job = WORKFLOW.split('\n  mac-checked:\n', 1)[1].split('\n  release:\n', 1)[0]
        script = textwrap.dedent(job.split('        run: |\n', 1)[1])
        checkout = self.repo.parent / 'checkout'
        shutil.rmtree(checkout, ignore_errors=True)
        origin = (self.repo.parent / 'origin.git').as_uri()
        subprocess.run(['git', 'clone', '-q', '--depth=1', '--no-tags', '-b', 'main', origin, checkout], check=True, env=self.env)
        # As GitHub runs a step without a shell of its own.
        return subprocess.run(['bash', '-e', '-c', script], cwd=checkout, capture_output=True, text=True, check=False,
                              env=dict(self.env, GITHUB_SHA=self.head, MACOS=macos, IOS=ios))

    def test_a_pushed_sign_off_opens_it(self):
        self.git('push', '-q', 'origin', f'refs/tags/{self.tag()}')
        opened = self.gate('cancelled', 'cancelled')
        self.assertEqual(opened.returncode, 0, opened.stderr)
        self.assertIn(f'friend checked {self.head}', opened.stdout)

    def test_no_sign_off_or_one_for_another_commit_keeps_it_shut(self):
        self.assertEqual(self.gate('success', 'cancelled').returncode, 1)
        self.git('push', '-q', 'origin', f'refs/tags/{self.tag(commit=self.old)}')
        shut = self.gate('success', 'cancelled')
        self.assertEqual(shut.returncode, 1)
        self.assertIn('no sign-off', shut.stderr)

    def test_most_commits_have_no_tag_and_need_none(self):
        self.assertEqual(self.gate('success', 'success').returncode, 0)

    def test_the_list_is_the_one_on_main_not_one_the_signer_brings(self):
        # Trusting yourself takes a merged pull request.
        self.git('switch', '-q', '-c', 'mine')
        self.trust('friend', 'stranger')
        self.git('commit', '-q', '-a', '-m', 'trust me')
        self.git('push', '-q', 'origin', 'mine', f'refs/tags/{self.tag("stranger")}')
        self.assertEqual(self.gate('cancelled', 'success').returncode, 1)


class CommandLine(Repository):
    """`mac_signoff.py sign` as its owner types it, with stand-ins for the
    tools it runs: each writes its command line to a log."""

    def setUp(self):
        super().setUp()
        self.log = self.repo.parent / 'log'
        self.home = self.repo.parent / 'home'
        (self.home / '.ssh').mkdir(parents=True)
        fakes = self.repo.parent / 'bin'
        fakes.mkdir()
        for name in ['cargo', 'python3', 'gh']:
            (fakes / name).write_text(f'#!/bin/sh\necho "{name} $*" >> "$LOG"\n'
                                      '[ "$*" != "$FAILS" ] || exit 1\n'
                                      'case "$*" in\n'
                                      '"run list"*) echo "$RUNS" ;;\n'
                                      '"run view"*) echo \'{"jobs": [{"name": "mac-checked", "conclusion": "failure", "databaseId": 5}]}\' ;;\n'
                                      'esac\n')
            (fakes / name).chmod(0o755)
        for name in ['target/debug/poopterm', 'ios/bundle-ipa.sh']:
            path = self.repo / name
            path.parent.mkdir(parents=True)
            path.write_text(f'#!/bin/sh\necho "{name} $*" >> "$LOG"\n')
            path.chmod(0o755)
        (self.repo / '.gitignore').write_text('/target\n__pycache__\n')
        self.git('add', '.')
        self.git('commit', '-q', '-m', 'tools')
        self.git('push', '-q', 'origin', 'main')
        self.head = self.git('rev-parse', 'HEAD')
        self.env.update(LOG=str(self.log), HOME=str(self.home), RUNS='[]', FAILS='', PATH=f'{fakes}{os.pathsep}{os.environ["PATH"]}')

    def main(self, *args):
        """Runs the repository's own copy, as if on a Mac; returns what it said."""
        said = io.StringIO()
        with mock.patch.dict(os.environ, self.env), mock.patch.object(sys, 'platform', 'darwin'), contextlib.redirect_stdout(said):
            module = load(self.repo / 'scripts/mac_signoff.py')
            try:
                module.main(list(args))
            except module.Refused as refused:
                raise Refused(*refused.args) from None
        return said.getvalue()

    def ran(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def test_it_runs_the_checks_for_real_in_order(self):
        self.assertIn('next release', self.main('sign', self.key('friend')))
        commands = [' '.join(line.split()) for line in self.ran()]
        self.assertEqual(commands[:-1], [command.removeprefix('./') for command in mac_signoff.CHECKS])
        self.assertTrue(commands[-1].startswith('gh run list'))
        self.assertEqual(self.signer(), 'friend')

    def test_a_release_that_gave_up_is_told_last(self):
        self.env['RUNS'] = '[{"databaseId": 3}]'
        self.assertIn('goes on now', self.main('sign', self.key('friend')))
        self.assertEqual(self.ran()[-1], 'gh run rerun --job 5')

    def test_without_a_key_it_signs_with_the_usual_one(self):
        for suffix in ['', '.pub']:
            shutil.copy(self.key('friend') + suffix, self.home / f'.ssh/id_ed25519{suffix}')
        self.main('sign')
        self.assertEqual(self.signer(), 'friend')

    def test_a_check_that_exits_with_an_error_ends_it_there(self):
        self.env['FAILS'] = 'clippy --locked --all-targets -- -D warnings'
        with self.assertRaisesRegex(Refused, 'failed: cargo clippy'):
            self.main('sign', self.key('friend'))
        self.assertEqual(self.ran()[-1], 'cargo clippy --locked --all-targets -- -D warnings')
        self.assertEqual(self.git('ls-remote', 'origin', 'refs/tags/*'), '')

    def test_anything_else_explains_how_to_use_it(self):
        for args in [[], ['sing'], ['sign', 'a', 'b'], ['check', self.head], ['check', self.head, 'success', 'success', 'x']]:
            with self.assertRaisesRegex(Refused, 'mac_signoff.py sign'):
                self.main(*args)
        self.assertEqual(self.ran(), [])

    def test_a_failing_git_is_quoted_not_traced(self):
        shutil.rmtree(self.repo / '.git')
        failed = subprocess.run([sys.executable, 'scripts/mac_signoff.py', 'check', self.head, 'success', 'cancelled'],
                                cwd=self.repo, env=self.env, capture_output=True, text=True, check=False)
        self.assertEqual(failed.returncode, 1)
        self.assertIn('not a git repository', failed.stderr)
        self.assertNotIn('Traceback', failed.stderr)


class Reopen(unittest.TestCase):
    """A release that gave up before the sign-off came is told to look again."""

    def reopen(self, runs):
        """`runs` maps run ids to the conclusions of their jobs by name."""
        self.calls = []

        def gh(*args):
            self.calls.append(args)
            if args[:2] == ('run', 'list'):
                return json.dumps([{'databaseId': run} for run in runs])
            if args[:2] == ('run', 'view'):
                jobs = runs[int(args[2])]
                return json.dumps({'jobs': [{'name': name, 'conclusion': conclusion, 'databaseId': int(args[2]) * 10 + index}
                                            for index, (name, conclusion) in enumerate(jobs.items())]})
            return ''
        return mac_signoff.reopen('abc', gh)

    def test_the_gate_alone_is_rerun_not_the_apple_jobs(self):
        self.assertTrue(self.reopen({7: {'macos': 'cancelled', 'ios': 'success', 'mac-checked': 'failure', 'release': 'skipped'}}))
        self.assertEqual(self.calls[-1], ('run', 'rerun', '--job', '72'))

    def test_only_finished_runs_of_that_commit_on_main_are_asked_for(self):
        self.assertFalse(self.reopen({}))
        [asked] = self.calls
        for option in [('--commit', 'abc'), ('--branch', 'main'), ('--status', 'completed'), ('--workflow', 'ci.yml')]:
            self.assertEqual(asked[asked.index(option[0]) + 1], option[1])

    def test_a_run_whose_gate_passed_or_never_ran_is_left_alone(self):
        self.assertFalse(self.reopen({7: {'mac-checked': 'success', 'release': 'failure'}, 8: {'macos': 'cancelled'}}))
        self.assertNotIn('rerun', [call[1] for call in self.calls])

    def test_one_rerun_is_enough(self):
        self.assertTrue(self.reopen({7: {'mac-checked': 'failure'}, 8: {'mac-checked': 'failure'}}))
        self.assertEqual([call for call in self.calls if call[1] == 'rerun'], [('run', 'rerun', '--job', '70')])


class Project(unittest.TestCase):
    """The script against the workflow and the list it belongs with."""

    def test_it_runs_what_the_apple_jobs_run(self):
        # Both ways: a check added to a job is one a sign-off must make too.
        body = WORKFLOW.split('\n  macos:\n', 1)[1].split('\n  windows:\n', 1)[0]
        body += WORKFLOW.split('\n  ios:\n', 1)[1].split('\n  freebsd:\n', 1)[0]
        for command in mac_signoff.CHECKS:
            self.assertRegex(body, rf'(?m)^ +(run: )?{re.escape(command)}$')
        made = set(re.findall(r'(?m)^ +(?:run: )?((?:cargo|python3|ios/|\./target/)\S* ?.*)$', body))
        # The trial PGO build has no part in what a release ships from a Mac.
        trial = {command for command in made if 'scripts/pgo.py' in command and 'doctor' not in command}
        self.assertEqual(made - trial, set(mac_signoff.CHECKS))

    def test_the_list_of_owners_only_trusts_keys_for_git(self):
        for line in (ROOT / mac_signoff.SIGNERS).read_text().splitlines():
            if line.strip() and not line.startswith('#'):
                self.assertRegex(line, r'^\S+ namespaces="git"(,valid-before="\d{8}")? (ssh|sk-ssh)-ed25519(@openssh\.com)? \S+')


if __name__ == '__main__':
    unittest.main()
