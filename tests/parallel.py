#!/usr/bin/env python3
"""Runs the Python tests in parallel processes: `python3 tests/parallel.py [jobs [root]]`.

`python3 -m unittest discover -s tests` runs them one after another, and
most of their time goes to waiting on the scripts they start (release.sh
alone runs a dozen short processes per test). Every test works in its own
temporary directory, so they are dealt round-robin, one test at a time,
into one `python3 -m unittest` process per CPU; slow modules then spread
over all of them."""
import concurrent.futures
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]


def test_ids(suite):
    """The ids of every test in `suite`, in discovery order."""
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            yield from test_ids(item)
        else:
            yield item.id()


def deal(ids, count):
    """`ids` dealt round-robin into at most `count` lists, none empty."""
    count = max(1, min(count, len(ids)))
    return [ids[start::count] for start in range(count)]


def tally(output):
    """The tests run and skipped, from the end of unittest's report."""
    ran = re.search(r'^Ran (\d+) tests?', output, re.MULTILINE)
    skipped = re.search(r'skipped=(\d+)', output)
    return int(ran[1]) if ran else 0, int(skipped[1]) if skipped else 0


def run(chunk, root):
    """Runs the tests `chunk` names from the checkout's root, as `unittest
    discover -s tests` does: their modules are found through tests/."""
    path = os.pathsep.join(filter(None, [str(root / 'tests'), os.environ.get('PYTHONPATH')]))
    return subprocess.run([sys.executable, '-m', 'unittest', *chunk], cwd=root, capture_output=True, text=True,
                          check=False, env=dict(os.environ, PYTHONPATH=path))


def main(argv, out=sys.stdout):
    """Runs the tests under root/tests (by default this checkout's) and
    returns the exit status."""
    jobs = int(argv[0]) if argv else os.cpu_count() or 1
    root = Path(argv[1]) if len(argv) > 1 else ROOT
    loader = unittest.TestLoader()
    suite = loader.discover(str(root / 'tests'))
    if loader.errors:
        out.write(''.join(loader.errors))
        return 1
    ids = list(test_ids(suite))
    if not ids:
        out.write('no tests found\n')
        return 1
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        results = list(pool.map(lambda chunk: run(chunk, root), deal(ids, jobs)))
    ran = skipped = 0
    for result in results:
        counted, passed_over = tally(result.stderr)
        ran, skipped = ran + counted, skipped + passed_over
        if result.returncode != 0:
            out.write(result.stdout + result.stderr)
    failed = any(result.returncode != 0 for result in results)
    out.write(f'Ran {ran} tests in {len(results)} processes: {"FAILED" if failed else "OK"} (skipped={skipped})\n')
    return 1 if failed or ran != len(ids) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
