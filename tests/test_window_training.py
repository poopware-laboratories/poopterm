"""Training in a real window: the session's own processes, played by small
programs, so no X server is needed; the last class uses Xvfb if it is there."""
import ctypes
import json
import os
import select
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SOURCE = Path(__file__).parents[1]
sys.path.insert(0, str(SOURCE / 'scripts'))
import window_training  # noqa: E402 -- scripts/ is not a package
from window_training import WindowError  # noqa: E402

# Says which display it serves, and that it was stopped.
XVFB = """import os, signal, sys, time
folder = os.path.dirname(os.path.abspath(sys.argv[0]))
def stop(*_):
    open(folder + '/stopped', 'w').close()
    sys.exit(0)
signal.signal(signal.SIGTERM, stop)
number = int(sys.argv[sys.argv.index('-displayfd') + 1])
os.write(number, b'' if os.path.exists(folder + '/broken') else b'77\\n')
os.close(number)
time.sleep(60)
"""
# A terminal without a window: runs $SHELL on a PTY, keeps what it prints,
# answers DA1, and presses what the test's display was told to press.
TERMINAL = """import json, os, pty, select, sys, time
folder = os.path.dirname(os.path.abspath(sys.argv[0]))
mode = open(folder + '/mode').read()
if sys.argv[1:2] == ['--bench-corpus']:
    if mode == 'no corpus': sys.exit(3)
    print(f'<{sys.argv[2]}>')
    sys.exit(0)
json.dump(dict(os.environ, cwd=os.getcwd()), open(folder + '/environment', 'w'))
if mode == 'crash': sys.exit(9)
child, master = pty.fork()
if not child: os.execv(os.environ['SHELL'], [os.environ['SHELL']])
shown, ended = b'', False
while True:
    if select.select([master], [], [], 0.02)[0]:
        try: read = os.read(master, 65536)
        except OSError: break
        if not read: break
        shown += read
        for _ in range(read.count(b'\\x1b[c')): os.write(master, b'\\x1b[?62c')
    if os.path.exists(folder + '/end') and not ended:
        ended = True
        os.write(master, b'l\\x1b[A\\r')
        time.sleep(0.2)
        if mode != 'deaf': os.write(master, b'\\x04')
open(folder + '/shown', 'wb').write(shown)
sys.exit(5 if mode == 'bad end' else 0)
"""


class Hands:
    """Plays the keyboard and mouse, noting what they do."""

    def __init__(self, end):
        self.end, self.done, self.flushed = end, [], 0

    def __getattr__(self, action):
        return lambda *arguments: self.done.append((action, *arguments))

    def flush(self):
        self.flushed += 1

    def focus(self):
        self.done.append(('focus',))

    def key(self, chord):
        self.done.append(('key', chord))
        # The last one ends the shell, those before it other tabs.
        if chord == 'Control_L+d' and self.done.count(('key', chord)) == 3:
            self.end.touch()


@unittest.skipIf(os.name == 'nt', 'a session needs PTYs and Xvfb')
class Session(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name).resolve() / 'my build'
        self.folder.mkdir()
        self.binary = self.program('poopterm', TERMINAL)
        self.program('Xvfb', XVFB)
        self.env = {'PATH': f"{self.folder}:{os.environ['PATH']}", 'LLVM_PROFILE_FILE': '/profiles/%p', 'HOME': '/home/someone',
                    'WAYLAND_DISPLAY': 'wayland-1', 'DISPLAY': ':0', 'XDG_CONFIG_HOME': '/home/someone/.config'}
        self.log = (self.folder / 'log').open('w+')
        self.addCleanup(self.log.close)
        self.displays = []
        # Steps wait for frames; nothing draws any here.
        play = window_training.play
        window_training.play = lambda display, script: play(display, script, sleep=lambda _: None)
        self.addCleanup(setattr, window_training, 'play', play)
        self.mode('normal')

    def mode(self, name):
        (self.folder / 'mode').write_text(name)

    def program(self, name, source):
        path = self.folder / name
        path.write_text(f'#!{sys.executable}\n{source}')
        path.chmod(0o755)
        return path

    def connect(self, name):
        self.displays.append(name)
        self.hands = Hands(self.folder / 'end')
        return self.hands

    def session(self, renderer='software', driver=None, timeout=30):
        window_training.session(self.binary, renderer, self.env, self.log, driver, self.connect, timeout)

    def environment(self):
        return json.loads((self.folder / 'environment').read_text())

    def test_the_window_shows_every_workload_and_answers_what_is_typed(self):
        self.session()
        shown = (self.folder / 'shown').read_bytes().decode()
        for name in window_training.WORKLOADS:
            self.assertIn(f'<{name}>', shown)
        self.assertTrue(shown.index('<unicode>') < shown.index('$ '), 'the prompt comes last')
        self.assertIn('l^[[A\r\n$ ', shown)

    def test_a_user_at_work_uses_it_and_then_ends_the_shell(self):
        self.session()
        self.assertEqual(self.displays, [':77'])
        self.assertEqual(self.hands.done[0], ('focus',))
        self.assertEqual(self.hands.done[1:-1], [step for step in window_training.steps() if step[0] != 'wait'])
        self.assertEqual(self.hands.done[-1], ('key', 'Control_L+d'))
        self.assertEqual(self.hands.flushed, len(self.hands.done) - 1)

    def test_nothing_of_the_users_own_session_is_reached(self):
        self.session()
        around = self.environment()
        self.assertNotIn('WAYLAND_DISPLAY', around)
        self.assertEqual(around['DISPLAY'], ':77')
        self.assertNotIn('someone', ' '.join(around.values()))
        home = Path(around['HOME'])
        for name in ['XDG_RUNTIME_DIR', 'POOPTERM_CONFIG', 'SHELL']:
            self.assertEqual(Path(around[name]).parent, home)
        self.assertIn(str(home), around['DBUS_SESSION_BUS_ADDRESS'])
        self.assertEqual(Path(around['cwd']).resolve(), home.resolve())
        self.assertFalse(home.exists(), 'removed afterwards')

    def test_the_profile_goes_where_the_build_script_wants_it(self):
        self.session()
        self.assertEqual(self.environment()['LLVM_PROFILE_FILE'], '/profiles/%p')

    def test_the_renderer_and_its_driver_are_chosen(self):
        self.session('gpu', '/drivers/lvp.json')
        around = self.environment()
        self.assertEqual((around['POOPTERM_RENDERER'], around['VK_DRIVER_FILES']), ('gpu', '/drivers/lvp.json'))
        (self.folder / 'end').unlink()
        self.session()
        self.assertEqual(self.environment()['POOPTERM_RENDERER'], 'software')
        self.assertNotIn('VK_DRIVER_FILES', self.environment())

    def test_a_binary_named_from_here_is_found_from_the_session(self):
        before = os.getcwd()
        self.addCleanup(os.chdir, before)
        # With a folder in its name, as `target/release/poopterm`: a bare one
        # would be looked up in PATH.
        os.chdir(self.folder.parent)
        self.binary = Path(self.folder.name, 'poopterm')
        self.session()
        self.assertTrue((self.folder / 'shown').exists())

    def test_what_goes_wrong_is_named_and_the_server_stopped(self):
        for mode, problem in [('crash', 'status 9 before its shell was ready'), ('bad end', 'ended with status 5'),
                              ('no corpus', '--bench-corpus ended with status 3')]:
            with self.subTest(mode):
                self.mode(mode)
                for name in ('stopped', 'end'):
                    (self.folder / name).unlink(missing_ok=True)
                with self.assertRaisesRegex(WindowError, problem):
                    self.session()
                self.assertTrue((self.folder / 'stopped').exists())

    def test_a_terminal_that_never_ends_is_stopped(self):
        self.mode('deaf')
        start = time.monotonic()
        with self.assertRaisesRegex(WindowError, 'did not end with its shell'):
            self.session(timeout=3)
        self.assertLess(time.monotonic() - start, 20)
        self.assertTrue((self.folder / 'stopped').exists())

    def test_a_server_that_does_not_start_is_an_error(self):
        (self.folder / 'broken').touch()
        with self.assertRaisesRegex(WindowError, 'Xvfb did not start'):
            self.session()
        self.assertFalse((self.folder / 'environment').exists())


class Steps(unittest.TestCase):
    def test_every_part_of_the_window_is_used(self):
        script = window_training.steps()
        actions = {step[0] for step in script}
        self.assertEqual(actions, {'key', 'move', 'press', 'release', 'click', 'wait'})
        self.assertEqual({step[1] for step in script if step[0] == 'click'}, {4, 5})
        chords = [step[1].removeprefix('Control_L+Shift_L+') for step in script if step[0] == 'key' and 'Control_L+Shift_L' in step[1]]
        # Copy, paste, search, the palette, a tab, a split and two themes.
        self.assertEqual(chords, ['c', 'v', 'f', 'p', 'n', 'd', 't', 't'])

    def test_what_is_opened_is_closed_again(self):
        keys = [step[1] for step in window_training.steps() if step[0] == 'key']
        for opened, closed in [('f', 'Escape'), ('p', 'Escape'), ('n', 'Control_L+d'), ('d', 'Control_L+d')]:
            after = keys[keys.index(f'Control_L+Shift_L+{opened}') + 1:]
            following = next(key for key in after if key == 'Escape' or key.startswith('Control_L'))
            self.assertEqual(following, closed, opened)
        self.assertEqual(keys.count('Control_L+d'), 2, 'one for each shell that was added')

    def test_the_mouse_stays_on_the_terminals_text(self):
        # The window opens 900 by 560 pixels large at the corner, with its
        # tabs above the text and a status bar below.
        width, height, _ = map(int, window_training.SCREEN.split('x'))
        self.assertTrue(width >= 900 and height >= 560)
        for _, x, y in [step for step in window_training.steps() if step[0] == 'move']:
            self.assertTrue(0 < x < 900 and 60 < y < 520, (x, y))

    def test_the_benchmark_has_every_workload_shown(self):
        corpus = (SOURCE / 'src/bench/corpus.rs').read_text()
        for name in window_training.WORKLOADS:
            self.assertIn(f'name: "{name}"', corpus)

    def test_a_button_pressed_is_let_go(self):
        held = [step for step in window_training.steps() if step[0] in ('press', 'release')]
        self.assertEqual(held, [('press', 1), ('release', 1)])

    def test_each_step_is_shown_before_the_next_and_waits_are_waited(self):
        slept, hands = [], Hands(Path(os.devnull))
        window_training.play(hands, [('key', 'a'), ('wait', 2), ('move', 3, 4)], slept.append)
        self.assertEqual(hands.done, [('key', 'a'), ('move', 3, 4)])
        self.assertEqual(slept, [0.02, 2, 0.02])
        self.assertEqual(hands.flushed, 2)


class Surroundings(unittest.TestCase):
    HOME = Path('/training')

    def around(self, env, driver=None):
        return window_training.surroundings(env, self.HOME, ':5', 'software', driver)

    def test_only_what_it_needs_to_run_is_passed_on(self):
        env = {'PATH': '/bin', 'LD_LIBRARY_PATH': '/lib', 'POOPTERM_FONT': '/mine.ttf', 'POOPTERM_THEME': 'nord', 'SHELL': '/bin/fish'}
        around = self.around(env)
        self.assertEqual((around['PATH'], around['LD_LIBRARY_PATH']), ('/bin', '/lib'))
        self.assertNotIn('POOPTERM_FONT', around)
        self.assertNotIn('POOPTERM_THEME', around)
        self.assertEqual(around['SHELL'], str(self.HOME / 'shell'))

    def test_what_is_not_set_is_not_made_up(self):
        around = self.around({})
        for name in [*window_training.KEPT, 'VK_DRIVER_FILES', 'WAYLAND_DISPLAY']:
            self.assertNotIn(name, around)


class Needs(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)

    @unittest.skipIf(os.name == 'nt', 'Xvfb is a program of Unix')
    def test_a_server_and_two_libraries_are_needed(self):
        env = {'PATH': str(self.folder)}
        self.assertEqual(window_training.missing(env, find=str), 'no Xvfb')
        (self.folder / 'Xvfb').write_text('')
        (self.folder / 'Xvfb').chmod(0o755)
        self.assertIsNone(window_training.missing(env, find=str))
        self.assertEqual(window_training.missing(env, find=lambda name: name == 'X11'), 'no libXtst')
        self.assertEqual(window_training.missing(env, find=lambda name: None), 'no libX11')

    @unittest.skipIf(os.name == 'nt', 'no os.uname')
    def test_only_mesas_driver_for_this_cpu_is_taken(self):
        first, second = self.folder / 'first', self.folder / 'second'
        for folder in (first, second):
            folder.mkdir()
        for name in ['radeon_icd.json', 'lvp_icd.other.json']:
            (first / name).touch()
        self.assertIsNone(window_training.software_gpu([first, second, self.folder / 'none']))
        (second / 'lvp_icd.json').touch()
        self.assertEqual(window_training.software_gpu([first, second]), str(second / 'lvp_icd.json'))
        own = second / f'lvp_icd.{os.uname().machine}.json'
        own.touch()
        self.assertEqual(window_training.software_gpu([first, second]), str(own))

    def test_the_gpu_is_trained_only_with_the_software_driver(self):
        found = window_training.software_gpu
        self.addCleanup(setattr, window_training, 'software_gpu', found)
        for driver, renderers in [(None, ['software']), ('/lvp.json', ['software', 'gpu'])]:
            window_training.software_gpu = lambda driver=driver: driver
            runs = []
            trained = window_training.train('poopterm', {}, None, lambda *run, runs=runs: runs.append(run))
            self.assertEqual(trained, renderers)
            self.assertEqual(runs, [('poopterm', renderer, {}, None, driver) for renderer in renderers])


KEYS = {b'space': 65, b'Control_L': 37, b'Shift_L': 50, b'c': 54}


class Library:
    """libX11 or libXtst, noting the calls that change something."""

    def __init__(self, calls, windows=(), connects=True):
        self.calls, self.windows, self.connects, self.functions = calls, windows, connects, {}

    def __getattr__(self, name):
        if name.startswith('play_'):
            raise AttributeError(name)

        def call(*arguments):
            return getattr(self, f'play_{name}', lambda *_: self.calls.append((name, *arguments[1:])))(*arguments)
        return self.functions.setdefault(name, call)

    def play_XOpenDisplay(self, name):
        self.calls.append(('XOpenDisplay', name))
        return 1234 if self.connects else None

    def play_XDefaultRootWindow(self, display):
        return 1

    def play_XStringToKeysym(self, name):
        return KEYS.get(name, 0) + 1000

    def play_XKeysymToKeycode(self, display, symbol):
        return symbol - 1000

    def play_XSetErrorHandler(self, handler):
        self.handler = handler

    def play_XQueryTree(self, display, root, found_root, parent, children, count):
        self.kept = (ctypes.c_ulong * len(self.windows))(*self.windows)
        children._obj.contents = self.kept
        count._obj.value = len(self.windows)


class Keyboard(unittest.TestCase):
    def display(self, **library):
        self.calls = []
        self.libraries = [Library(self.calls, **library), Library(self.calls)]
        loaded = iter(self.libraries)
        real = ctypes.CDLL
        ctypes.CDLL = lambda name: next(loaded)
        try:
            display = window_training.Display(':77')
        finally:
            ctypes.CDLL = real
        self.assertEqual(self.calls.pop(0), ('XOpenDisplay', b':77'))
        return display

    def test_a_chord_goes_down_in_order_and_up_in_reverse(self):
        self.display().key('Control_L+Shift_L+c')
        self.assertEqual(self.calls, [('XTestFakeKeyEvent', code, down, 0) for code, down in
                                      [(37, 1), (50, 1), (54, 1), (54, 0), (50, 0), (37, 0)]])

    def test_a_single_key_is_pressed_and_let_go(self):
        self.display().key('space')
        self.assertEqual(self.calls, [('XTestFakeKeyEvent', 65, 1, 0), ('XTestFakeKeyEvent', 65, 0, 0)])

    def test_a_key_the_keyboard_lacks_presses_nothing(self):
        display = self.display()
        for chord in ['Nonsense', 'Control_L+Nonsense']:
            with self.assertRaisesRegex(WindowError, rf'no key for {chord.replace("+", ".")} '):
                display.key(chord)
        self.assertEqual(self.calls, [])

    def test_the_wheel_and_buttons_are_the_mouses(self):
        display = self.display()
        display.click(4)
        display.press(1)
        display.move(30, 40)
        display.release(1)
        self.assertEqual(self.calls, [('XTestFakeButtonEvent', 4, 1, 0), ('XTestFakeButtonEvent', 4, 0, 0),
                                      ('XTestFakeButtonEvent', 1, 1, 0), ('XTestFakeMotionEvent', -1, 30, 40, 0),
                                      ('XTestFakeButtonEvent', 1, 0, 0)])

    def test_the_window_is_focused_whichever_it_is(self):
        # The server may hold windows of its own beside the terminal's.
        for windows in [(), (42,), (42, 43)]:
            with self.subTest(windows):
                self.display(windows=windows).focus()
                self.assertEqual(self.calls, [*[('XSetInputFocus', window, 1, 0) for window in windows], ('XSync', 0)])

    def test_flushing_sends_what_was_done(self):
        self.display().flush()
        self.assertEqual(self.calls, [('XSync', 0)])

    def test_an_error_from_the_server_does_not_end_the_build(self):
        # A window can close between being listed and being focused.
        self.display()
        self.assertEqual(self.libraries[0].handler(None, None), 0)

    def test_pointers_are_not_cut_to_32_bits(self):
        display = self.display()
        self.assertIs(display.x11.XOpenDisplay.restype, ctypes.c_void_p)
        for function in [display.x11.XQueryTree, display.x11.XSync, display.x11.XKeysymToKeycode, display.x11.XSetInputFocus,
                         display.x11.XDefaultRootWindow, display.test.XTestFakeKeyEvent,
                         display.test.XTestFakeButtonEvent, display.test.XTestFakeMotionEvent]:
            self.assertIs(function.argtypes[0], ctypes.c_void_p)

    def test_no_connection_is_an_error(self):
        self.calls = []
        with self.assertRaisesRegex(WindowError, 'cannot connect to X display :77'):
            self.display(connects=False)


@unittest.skipIf(os.name == 'nt', 'needs a PTY')
class Inside(unittest.TestCase):
    """The shell in the window, on a PTY held by the test."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.home = Path(temporary.name)
        for name in ['b', 'a']:
            (self.home / f'{name}.corpus').write_text(f'<{name}>')
        self.shown = b''

    def start(self):
        import pty
        self.master, slave = pty.openpty()
        self.addCleanup(os.close, self.master)
        self.addCleanup(os.close, slave)
        self.before = self.settings(slave)
        self.slave = slave
        self.shell = subprocess.Popen([sys.executable, str(SOURCE / 'scripts/window_training.py'), '--inside', str(self.home)],
                                      stdin=slave, stdout=slave, stderr=slave)
        self.addCleanup(lambda: (self.shell.kill(), self.shell.wait()))

    def settings(self, terminal):
        import termios
        return termios.tcgetattr(terminal)[:4]

    def until(self, text, timeout=20):
        end = time.monotonic() + timeout
        while text not in self.shown:
            left = end - time.monotonic()
            self.assertTrue(left > 0 and select.select([self.master], [], [], left)[0], f'{text} not in {self.shown}')
            self.shown += os.read(self.master, 4096)

    def type(self, text):
        os.write(self.master, text)

    def test_each_workload_waits_until_the_one_before_was_read(self):
        self.start()
        self.until(b'<a>')
        self.until(b'\x1b[c')
        self.assertFalse(select.select([self.master], [], [], 0.3)[0], 'the next one did not wait')
        self.assertFalse((self.home / 'ready').exists())
        self.type(b'\x1b[?62c')
        self.until(b'<b>')
        self.type(b'\x1b[?62c')
        self.until(b'$ ')

    def test_a_workload_leaves_the_screen_as_the_next_expects_it(self):
        self.start()
        self.until(b'\x1b[c')
        for reset in [b'\x1b[!p', b'\x1b[?1049l', b'\x1b[m']:
            self.assertIn(reset, self.shown)

    def test_a_second_shell_shows_a_prompt_at_once(self):
        # The one in another tab or pane; the first said it was ready.
        (self.home / 'ready').touch()
        self.start()
        self.until(b'$ ')
        self.assertNotIn(b'<', self.shown)

    def ready(self):
        (self.home / 'ready').touch()
        self.start()
        self.until(b'$ ')
        self.shown = b''

    def test_typed_keys_are_echoed_so_they_can_be_seen(self):
        self.ready()
        for typed, echoed in [(b'l', b'l'), (b'\x1b[A', b'^[[A'), (b'\r', b'\r\n$ '), ('é'.encode(), 'é'.encode())]:
            self.type(typed)
            self.until(echoed)

    def test_it_ends_with_control_d_and_gives_the_terminal_back(self):
        self.ready()
        self.assertNotEqual(self.settings(self.slave), self.before)
        self.type(b'\x04')
        self.assertEqual(self.shell.wait(20), 0)
        self.assertEqual(self.settings(self.slave), self.before)


class Ready(unittest.TestCase):
    """Waiting for the shell, with a process that is only its status."""

    class Process:
        def __init__(self, status):
            self.returncode = status

        def poll(self):
            return self.returncode

    def wait(self, exists, status, seconds=60):
        with tempfile.TemporaryDirectory() as folder:
            ready = Path(folder) / 'ready'
            if exists:
                ready.touch()
            window_training.wait_for(ready, self.Process(status), time.monotonic() + seconds)

    def test_a_shell_that_is_ready_is_not_waited_for(self):
        self.wait(True, None, seconds=-1)

    def test_a_terminal_that_ended_is_not_waited_for(self):
        with self.assertRaisesRegex(WindowError, 'status -6 before'):
            self.wait(False, -6)

    def test_waiting_ends(self):
        with self.assertRaisesRegex(WindowError, 'never got ready'):
            self.wait(False, None, seconds=0.1)


@unittest.skipIf(os.name == 'nt' or window_training.missing(os.environ), 'needs Xvfb, libX11 and libXtst')
class RealServer(unittest.TestCase):
    def test_keys_and_the_mouse_reach_a_real_x_server(self):
        reading, writing = os.pipe()
        server = subprocess.Popen(['Xvfb', '-displayfd', str(writing), '-nolisten', 'tcp'], pass_fds=[writing],
                                  stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: (server.terminate(), server.wait()))
        os.close(writing)
        with os.fdopen(reading) as numbers:
            display = window_training.Display(f':{numbers.readline().strip()}')
        display.focus()
        window_training.play(display, window_training.steps(), sleep=lambda _: None)
        self.assertIsNone(server.poll())
        display.move(123, 45)
        display.press(1)
        self.assertEqual(self.pointer(display), (123, 45, True))
        display.release(1)
        self.assertEqual(self.pointer(display), (123, 45, False))
        for step in window_training.steps():
            if step[0] == 'key':
                self.assertTrue(all(display.x11.XStringToKeysym(name.encode()) for name in step[1].split('+')), step)

    def pointer(self, display):
        display.flush()
        query = display.x11.XQueryPointer
        query.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_void_p] * 7
        windows, places, state = [ctypes.c_ulong() for _ in range(2)], [ctypes.c_int() for _ in range(4)], ctypes.c_uint()
        query(display.display, display.x11.XDefaultRootWindow(display.display),
              *[ctypes.byref(value) for value in (*windows, *places, state)])
        # Bit 8 is the first button's.
        return places[0].value, places[1].value, bool(state.value & 1 << 8)

    def test_a_display_that_is_not_there_is_an_error(self):
        with self.assertRaisesRegex(WindowError, 'cannot connect to X display :64999'):
            window_training.Display(':64999')


if __name__ == '__main__':
    unittest.main()
