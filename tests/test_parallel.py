"""The parallel test runner: it must find every test, run each once, and
fail whenever any of them fails."""
import importlib.util
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

SCRIPT = Path(__file__).parent / 'parallel.py'
spec = importlib.util.spec_from_file_location('parallel', SCRIPT)
parallel = importlib.util.module_from_spec(spec)
spec.loader.exec_module(parallel)


def tree(modules):
    """A temporary checkout whose tests/ holds `modules`, name to source."""
    folder = tempfile.TemporaryDirectory()
    root = Path(folder.name)
    (root / 'tests').mkdir()
    for name, source in modules.items():
        (root / 'tests' / f'{name}.py').write_text(textwrap.dedent(source))
    return folder, root


PASSING = '''
    import unittest
    class A(unittest.TestCase):
        def test_one(self): pass
        def test_two(self): pass
        @unittest.skip('not here')
        def test_skipped(self): pass
'''
FAILING = '''
    import unittest
    class B(unittest.TestCase):
        def test_fails(self): self.assertEqual(1, 2, 'the failure shows')
        def test_passes(self): pass
'''


class Deal(unittest.TestCase):
    def test_each_id_goes_to_exactly_one_process(self):
        ids = [f't{n}' for n in range(10)]
        chunks = parallel.deal(ids, 3)
        self.assertEqual(sorted(id for chunk in chunks for id in chunk), sorted(ids))
        self.assertEqual([len(chunk) for chunk in chunks], [4, 3, 3])

    def test_neighbours_go_to_different_processes(self):
        # Tests of one slow module sit together in discovery order.
        self.assertEqual(parallel.deal(['a1', 'a2', 'a3', 'b1'], 2), [['a1', 'a3'], ['a2', 'b1']])

    def test_no_process_is_left_empty(self):
        self.assertEqual(parallel.deal(['a', 'b'], 8), [['a'], ['b']])
        self.assertEqual(parallel.deal(['a'], 0), [['a']])


class Tally(unittest.TestCase):
    def test_reads_the_counts_unittest_prints(self):
        self.assertEqual(parallel.tally('...\nRan 12 tests in 0.5s\n\nOK (skipped=3)\n'), (12, 3))
        self.assertEqual(parallel.tally('Ran 1 test in 0.0s\n\nFAILED (failures=1)\n'), (1, 0))

    def test_a_crash_before_the_report_counts_nothing(self):
        self.assertEqual(parallel.tally('Traceback (most recent call last):\n'), (0, 0))


class Main(unittest.TestCase):
    def test_tests_run_from_the_checkouts_root(self):
        # The suite's tests open paths such as scripts/release.sh relative
        # to it, as under `python3 -m unittest discover -s tests`.
        status, out = self.run_main({'test_c': """
            import os, unittest
            class C(unittest.TestCase):
                def test_cwd(self): self.assertTrue(os.path.isdir('tests'), os.getcwd())
        """})
        self.assertEqual(status, 0, out)

    def run_main(self, modules, jobs='2'):
        # In a process of its own: this one has imported the real tests
        # package, which the fixture's would otherwise collide with.
        folder, root = tree(modules)
        self.addCleanup(folder.cleanup)
        result = subprocess.run([sys.executable, str(SCRIPT), jobs, str(root)], capture_output=True, text=True,
                                check=False)
        return result.returncode, result.stdout + result.stderr

    def test_passing_tests_pass_and_are_all_counted(self):
        status, out = self.run_main({'test_a': PASSING})
        self.assertEqual(status, 0, out)
        self.assertIn('Ran 3 tests in 2 processes: OK (skipped=1)', out)

    def test_one_failure_fails_the_run_and_is_shown(self):
        status, out = self.run_main({'test_a': PASSING, 'test_b': FAILING}, jobs='3')
        self.assertEqual(status, 1)
        self.assertIn('the failure shows', out)
        self.assertIn('Ran 5 tests in 3 processes: FAILED', out)

    def test_a_module_that_cannot_be_imported_fails_the_run(self):
        status, out = self.run_main({'test_a': PASSING, 'test_broken': 'import no_such_module_here\n'})
        self.assertEqual(status, 1)
        self.assertIn('no_such_module_here', out)

    def test_finding_no_tests_fails_the_run(self):
        status, out = self.run_main({})
        self.assertEqual(status, 1)
        self.assertIn('no tests found', out)

    def test_the_real_suite_is_found_from_the_checkout(self):
        ids = list(parallel.test_ids(unittest.TestLoader().discover(str(parallel.ROOT / 'tests'))))
        self.assertIn('test_parallel.Main.test_the_real_suite_is_found_from_the_checkout', ids)
        self.assertEqual(len(ids), len(set(ids)))


if __name__ == '__main__':
    unittest.main()
