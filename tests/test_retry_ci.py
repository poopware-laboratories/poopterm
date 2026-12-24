"""scripts/retry_ci.py and its workflow: a CI run whose only failures are
jobs no GitHub-hosted runner took (macOS arm64 runs short) runs again, at
most twice; a run with a real failure is left alone."""
import importlib.util
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
spec = importlib.util.spec_from_file_location('retry_ci', ROOT / 'scripts/retry_ci.py')
retry_ci = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retry_ci)

# The annotation GitHub left on #395's macOS jobs on 2026-12-01.
STRANDED = ['The job was not acquired by Runner of type hosted even after multiple attempts',
            'Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.']


def job(id, name, conclusion):
    return {'id': id, 'name': name, 'conclusion': conclusion}


GREEN = [job(1, 'check', 'success'), job(3, 'freebsd', 'success')]


class Decision(unittest.TestCase):
    def test_a_run_whose_macos_job_found_no_runner_runs_again(self):
        jobs = GREEN + [job(2, 'macos', 'cancelled'), job(9, 'CI passed', 'failure')]
        self.assertTrue(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=1))

    def test_a_job_that_failed_on_a_runner_is_a_real_failure(self):
        jobs = GREEN + [job(2, 'macos', 'failure'), job(9, 'CI passed', 'failure')]
        self.assertFalse(retry_ci.should_rerun(jobs, {2: ['Process completed with exit code 101.']}, attempt=1))

    def test_a_real_failure_beside_a_stranded_job_needs_a_fix_not_a_rerun(self):
        jobs = [job(1, 'check', 'failure'), job(2, 'macos', 'cancelled'), job(9, 'CI passed', 'failure')]
        self.assertFalse(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=1))

    def test_a_job_cancelled_by_a_newer_push_is_not_retried(self):
        # The macos job of an older push to main: replaced on purpose, no annotation.
        jobs = GREEN + [job(2, 'macos', 'cancelled'), job(9, 'CI passed', 'failure')]
        self.assertFalse(retry_ci.should_rerun(jobs, {}, attempt=1))
        self.assertFalse(retry_ci.should_rerun(jobs, {2: []}, attempt=1))

    def test_a_timed_out_or_failed_stranded_job_counts_too(self):
        for conclusion in ['failure', 'timed_out']:
            jobs = GREEN + [job(2, 'macos', conclusion), job(9, 'CI passed', 'failure')]
            self.assertTrue(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=1), conclusion)

    def test_skipped_release_jobs_do_not_count_as_failures(self):
        jobs = GREEN + [job(2, 'macos', 'cancelled'), job(9, 'CI passed', 'failure'),
                        job(10, 'release', 'skipped'), job(11, 'release-ios', 'skipped')]
        self.assertTrue(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=1))

    def test_it_gives_up_after_the_third_attempt(self):
        jobs = GREEN + [job(2, 'macos', 'cancelled')]
        self.assertTrue(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=2))
        self.assertFalse(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=3))
        self.assertFalse(retry_ci.should_rerun(jobs, {2: STRANDED}, attempt=4))
        self.assertEqual(retry_ci.MAX_ATTEMPTS, 3)

    def test_a_green_run_is_not_rerun(self):
        self.assertFalse(retry_ci.should_rerun(GREEN, {}, attempt=1))
        self.assertFalse(retry_ci.should_rerun([], {}, attempt=1))

    def test_only_the_jobs_that_did_not_succeed_need_their_annotations(self):
        jobs = GREEN + [job(2, 'macos', 'cancelled'), job(9, 'CI passed', 'failure'), job(4, 'x', 'skipped')]
        self.assertEqual(retry_ci.unfinished(jobs), [2, 9])

    def test_the_stranded_message_is_matched_anywhere_in_an_annotation(self):
        self.assertTrue(retry_ci.stranded(['x', 'Error: ' + STRANDED[0] + '.']))
        self.assertFalse(retry_ci.stranded(['The job was not acquired']))
        self.assertFalse(retry_ci.stranded([]))


class Main(unittest.TestCase):
    """main() with GitHub's API replaced by a dictionary of answers."""

    def run_main(self, jobs, annotations, attempt='1'):
        calls, reruns = [], []

        def api(path):
            calls.append(path)
            if path.endswith('/jobs?per_page=100'):
                return {'jobs': jobs}
            return [{'message': m} for m in annotations.get(int(path.split('/')[-2]), [])]

        env = {'GITHUB_REPOSITORY': 'o/r', 'RUN_ID': '77', 'RUN_ATTEMPT': attempt}
        said = retry_ci.main(env, api, reruns.append)
        return said, calls, reruns

    def test_it_reads_the_attempts_jobs_then_the_unfinished_ones_annotations(self):
        jobs = GREEN + [job(2, 'macos', 'cancelled'), job(9, 'CI passed', 'failure')]
        said, calls, reruns = self.run_main(jobs, {2: STRANDED})
        self.assertEqual(calls, ['repos/o/r/actions/runs/77/attempts/1/jobs?per_page=100',
                                 'repos/o/r/check-runs/2/annotations', 'repos/o/r/check-runs/9/annotations'])
        self.assertEqual(reruns, ['77'])
        self.assertIn('rerunning', said)

    def test_it_leaves_a_real_failure_alone(self):
        jobs = GREEN + [job(2, 'macos', 'failure'), job(9, 'CI passed', 'failure')]
        said, _, reruns = self.run_main(jobs, {2: ['exit code 101']})
        self.assertEqual(reruns, [])
        self.assertIn('not rerunning', said)

    def test_it_stops_at_the_last_attempt_without_asking_for_annotations(self):
        jobs = GREEN + [job(2, 'macos', 'cancelled')]
        _, calls, reruns = self.run_main(jobs, {2: STRANDED}, attempt='3')
        self.assertEqual(reruns, [])
        self.assertEqual(calls, [])


WORKFLOW = (ROOT / '.github/workflows/retry.yml').read_text()


class Workflow(unittest.TestCase):
    def test_it_follows_every_completed_ci_run(self):
        self.assertIn('workflow_run:\n    workflows: [Build, test and release]\n    types: [completed]\n', WORKFLOW)
        self.assertIn('name: Build, test and release\n', (ROOT / '.github/workflows/ci.yml').read_text())

    def test_it_runs_only_for_failed_runs(self):
        self.assertIn("if: github.event.workflow_run.conclusion == 'failure'", WORKFLOW)

    def test_it_may_rerun_runs_and_nothing_else(self):
        # On the job: a job added to the workflow starts with read access only.
        top, body = WORKFLOW.split('\njobs:', 1)
        self.assertIn('permissions:\n  contents: read\n', top)
        self.assertRegex(body, r'    permissions:\n      actions: write\n      checks: read\n    steps:')
        self.assertNotIn('contents: write', WORKFLOW)
        self.assertNotIn('pull-requests: write', WORKFLOW)

    def test_it_runs_mains_script_and_passes_the_run_through_the_environment(self):
        # workflow_run always runs the default branch's workflow; no pull
        # request's code is checked out, and no value is pasted into shell.
        self.assertNotIn('ref:', WORKFLOW)
        self.assertIn('RUN_ID: ${{ github.event.workflow_run.id }}', WORKFLOW)
        self.assertIn('RUN_ATTEMPT: ${{ github.event.workflow_run.run_attempt }}', WORKFLOW)
        self.assertIn('run: python3 scripts/retry_ci.py\n', WORKFLOW)
        self.assertIn('GH_TOKEN: ${{ github.token }}', WORKFLOW)
        self.assertEqual(re.findall(r'run: .*\$\{\{', WORKFLOW), [])

    def test_it_is_short_and_keeps_no_credentials(self):
        self.assertIn('timeout-minutes: 5', WORKFLOW)
        self.assertIn('persist-credentials: false', WORKFLOW)
        self.assertIn('runs-on: ubuntu-latest', WORKFLOW)


if __name__ == '__main__':
    unittest.main()
