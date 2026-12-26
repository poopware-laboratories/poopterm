#!/usr/bin/env python3
"""A Mac owner's word that a commit passed, for when GitHub has no Mac free.

    scripts/mac_signoff.py sign [KEY]              # on the Mac
    scripts/mac_signoff.py check COMMIT MACOS IOS  # in CI, before a release

`sign` runs what CI's Apple jobs run and pushes the tag mac/<commit>, signed
with the owner's SSH key. `check` takes that tag in place of an Apple job
no runner took, never of one that failed. .github/mac-signers lists the
keys it trusts."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

SIGNERS = '.github/mac-signers'
# What the macos and ios jobs of ci.yml run.
CHECKS = (
    'cargo test --locked',
    'python3 scripts/pgo.py doctor',
    'cargo clippy --locked --all-targets -- -D warnings',
    'cargo build --locked',
    './target/debug/poopterm --version',
    'python3 tests/parallel.py',
    'ios/bundle-ipa.sh',
)
SIGNATURE = '-----BEGIN SSH SIGNATURE-----'


class Refused(Exception):
    """Why a commit is not, or cannot be, signed off."""


def statement(commit):
    """The message of a sign-off: what was checked, and how."""
    return f'Checked on a Mac\n\ncommit {commit}\n' + ''.join(f'passed {command}\n' for command in CHECKS)


def git(repo, *args, text=None):
    return subprocess.run(['git', *args], cwd=repo, input=text, check=True, capture_output=True, text=True).stdout


def ssh_signer(payload, signature, signers):
    """The name in the file `signers` whose key made `signature`, or None."""
    with tempfile.NamedTemporaryFile('w', suffix='.sig') as file:
        file.write(signature)
        file.flush()

        def keygen(action, *args):
            return subprocess.run(['ssh-keygen', '-Y', action, '-s', file.name, '-f', str(signers), *args],
                                  input=payload, capture_output=True, text=True, check=False)
        name = keygen('find-principals').stdout.partition('\n')[0]
        return name if name and keygen('verify', '-n', 'git', '-I', name).returncode == 0 else None


def signer(repo, commit):
    """Who signed `commit` off. The tag's own text is compared as well as its
    signature: a good one can be moved here from another commit or tag."""
    name = f'mac/{commit}'
    found = subprocess.run(['git', 'cat-file', '--batch'], cwd=repo, input=f'refs/tags/{name}\n',
                           capture_output=True, text=True, check=True).stdout
    header, _, tag = found.partition('\n')
    if header.endswith(' missing'):
        raise Refused(f'no sign-off: there is no tag {name}')
    if header.split()[1] != 'tag':
        raise Refused(f'{name} is not a signed tag')
    payload, begin, rest = tag.removesuffix('\n').partition(SIGNATURE)
    who = ssh_signer(payload, begin + rest, Path(repo) / SIGNERS)
    if who is None:
        raise Refused(f'{name} is not signed by a key in {SIGNERS}')
    headers, _, message = payload.partition('\n\n')
    if f'object {commit}' not in headers.splitlines():
        raise Refused(f'{name} was signed for another commit')
    if f'tag {name}' not in headers.splitlines():
        raise Refused(f'{name} was signed as another tag')
    if message != statement(commit):
        raise Refused(f'{name} does not list the checks a release needs now')
    return who


def check(repo, commit, results):
    """Why a release may go on after Apple jobs with these `results`."""
    if set(results.values()) == {'success'}:
        return 'The Apple jobs passed.'
    for job, result in results.items():
        if result not in ('success', 'cancelled'):
            raise Refused(f'{job}: {result or "no result"}; a sign-off does not overrule it')
    return f'{signer(repo, commit)} checked {commit} on a Mac.'


def unchanged(repo, commit):
    """Refuses unless the checkout is `commit`, with nothing added to it."""
    if git(repo, 'rev-parse', 'HEAD').strip() != commit or git(repo, 'status', '--porcelain'):
        raise Refused('the checkout has changes; sign off a clean origin/main')


def signed_before(repo, commit):
    """Whether origin already has a sign-off of `commit` that a release takes."""
    ref = f'+refs/tags/mac/{commit}:refs/tags/mac/{commit}'
    fetched = subprocess.run(['git', 'fetch', '-q', '--no-tags', 'origin', ref], cwd=repo, check=False, capture_output=True)
    try:
        return fetched.returncode == 0 and bool(signer(repo, commit))
    except Refused:
        return False


def sign(repo, key, run, platform):
    """Checks origin/main with `run` and pushes its sign-off; returns the commit."""
    if platform != 'darwin':
        raise Refused('only a Mac can sign off')
    git(repo, 'fetch', '-q', 'origin', 'main')
    commit = git(repo, 'rev-parse', 'FETCH_HEAD').strip()
    if git(repo, 'rev-parse', 'HEAD').strip() != commit:
        raise Refused('this is not origin/main; run: git switch --detach origin/main')
    unchanged(repo, commit)
    if signed_before(repo, commit):
        return commit
    for command in CHECKS:
        if not run(command):
            raise Refused(f'failed: {command}')
    unchanged(repo, commit)
    name = f'mac/{commit}'
    git(repo, '-c', 'gpg.format=ssh', '-c', f'user.signingkey={key}', 'tag', '-f', '-s', '-F', '-', name, commit,
        text=statement(commit))
    try:
        signer(repo, commit)
    except Refused:
        git(repo, 'tag', '-d', name)
        raise
    # `+`: over a tag there that signed_before() found a release would refuse.
    git(repo, 'push', '-q', 'origin', f'+refs/tags/{name}')
    return commit


def reopen(commit, gh):
    """Has a release that already gave up on `commit` look again: reruns the
    job that waits for a Mac's word, and with it the release jobs after it."""
    runs = json.loads(gh('run', 'list', '--workflow', 'ci.yml', '--branch', 'main', '--commit', commit,
                         '--status', 'completed', '--json', 'databaseId'))
    for run in runs:
        for job in json.loads(gh('run', 'view', str(run['databaseId']), '--json', 'jobs'))['jobs']:
            if job['name'] == 'mac-checked' and job['conclusion'] == 'failure':
                gh('run', 'rerun', '--job', str(job['databaseId']))
                return True
    return False


def main(args):
    repo = Path(__file__).resolve().parents[1]
    if args[:1] == ['check'] and len(args) == 4:
        print(check(repo, args[1], {'macos': args[2], 'ios': args[3]}))
    elif args[:1] == ['sign'] and len(args) <= 2:
        key = args[1] if len(args) == 2 else str(Path.home() / '.ssh/id_ed25519')
        commit = sign(repo, key, lambda command: subprocess.run(command.split(), cwd=repo, check=False).returncode == 0,
                      sys.platform)
        again = reopen(commit, lambda *args: subprocess.run(['gh', *args], cwd=repo, check=True, capture_output=True,
                                                            text=True).stdout)
        print(f'Signed off {commit}.', 'Its release goes on now.' if again else 'Its next release takes it.')
    else:
        raise Refused(__doc__)


if __name__ == '__main__':
    try:
        main(sys.argv[1:])
    except Refused as refused:
        sys.exit(str(refused))
    except subprocess.CalledProcessError as failed:
        sys.exit(f'{" ".join(failed.cmd[:3])}: {failed.stderr}')
