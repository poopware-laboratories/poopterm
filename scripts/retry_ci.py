#!/usr/bin/env python3
"""Reruns a CI run whose only failures are jobs no GitHub-hosted runner took
(macOS arm64 runners run short), at most twice. Run by .github/workflows/retry.yml."""
import json
import os
import subprocess
import sys

# GitHub's annotation on a job it gave up finding a runner for.
NOT_ACQUIRED = 'was not acquired by Runner'
MAX_ATTEMPTS = 3
# Fails whenever another job does; it says nothing of its own.
SUMMARY = 'CI passed'
# The jobs pushes to main share a concurrency group for (ci.yml): a newer
# push's job replaces an older one's, and so would a rerun of the older.
SHARED = ('macos', 'windows', 'ios')


def stranded(messages):
    return any(NOT_ACQUIRED in message for message in messages)


def unfinished(jobs):
    """Ids of the jobs that neither succeeded nor were skipped."""
    return [job['id'] for job in jobs if job['conclusion'] not in ('success', 'skipped')]


def should_rerun(jobs, annotations, attempt):
    """Whether every failure of attempt `attempt` was a job without a runner.
    `annotations` maps job ids to their annotation messages."""
    if attempt >= MAX_ATTEMPTS:
        return False
    failed = [job for job in jobs if job['id'] in unfinished(jobs) and job['name'] != SUMMARY]
    return bool(failed) and all(stranded(annotations.get(job['id'], [])) for job in failed)


def superseded(run, newest, jobs):
    """Whether rerunning push `run` would cancel jobs of the `newest` push."""
    failed = unfinished(jobs)
    return run != newest and any(job['id'] in failed and job['name'] in SHARED for job in jobs)


def main(env, api, rerun):
    repo, run, attempt = env['GITHUB_REPOSITORY'], env['RUN_ID'], int(env['RUN_ATTEMPT'])
    if attempt >= MAX_ATTEMPTS:
        return f'run {run}: attempt {attempt} was the last, not rerunning'
    jobs = api(f'repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100')['jobs']
    annotations = {id: [a['message'] for a in api(f'repos/{repo}/check-runs/{id}/annotations')]
                   for id in unfinished(jobs)}
    if not should_rerun(jobs, annotations, attempt):
        return f'run {run}: a job failed on a runner, not rerunning'
    if env['RUN_EVENT'] == 'push':
        pushes = api(f'repos/{repo}/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=1')
        if superseded(run, str(pushes['workflow_runs'][0]['id']), jobs):
            return f'run {run}: a newer push to main has its jobs, not rerunning'
    rerun(run)
    return f'run {run}: only jobs without a runner failed, rerunning them'


def gh_api(path):
    return json.loads(subprocess.run(['gh', 'api', path], check=True, capture_output=True, text=True).stdout)


def gh_rerun(run):
    subprocess.run(['gh', 'run', 'rerun', run, '--failed', '--repo', os.environ['GITHUB_REPOSITORY']], check=True)


if __name__ == '__main__':
    print(main(os.environ, gh_api, gh_rerun))
    sys.exit(0)
