# Trains a build by using it: Poopterm in a real window on a private X
# server (Xvfb), typed into, scrolled and clicked, drawing in software and on
# Mesa's software GPU. It never touches the desktop it runs on: the display,
# the home directory and the configuration are its own.
#
# `scripts/pgo.py` runs it, and does without where `missing` names something.
import ctypes
import ctypes.util
import os
import select
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# What the terminal shows, from `poopterm --bench-corpus`.
WORKLOADS = ['compiler', 'source', 'unicode', 'cjk', 'emoji', 'tui', 'editor', 'truecolor', 'shell', 'sixel', 'kitty-png']
SCREEN = '1280x800x24'
DRIVERS = ['/usr/share/vulkan/icd.d', '/usr/local/share/vulkan/icd.d', '/etc/vulkan/icd.d']
LIBRARIES = ['X11', 'Xtst']
# Passed on: enough to run, and where profiles go; not the user's session.
KEPT = ['PATH', 'LD_LIBRARY_PATH', 'LLVM_PROFILE_FILE']


# The session did not run to its end.
class WindowError(Exception):
    pass


# What a session lacks here, or None.
def missing(env, find=ctypes.util.find_library):
    if not shutil.which('Xvfb', path=env.get('PATH')):
        return 'no Xvfb'
    return next((f'no lib{name}' for name in LIBRARIES if not find(name)), None)


# Mesa's Vulkan driver for the CPU, or None: a real GPU's results would
# differ from machine to machine.
def software_gpu(folders=DRIVERS):
    names = [f'lvp_icd.{os.uname().machine}.json', 'lvp_icd.json']
    paths = (Path(folder) / name for folder in folders for name in names)
    return next((str(path) for path in paths if path.exists()), None)


# A user at work: (action, argument...) each.
def steps():
    chords = lambda *names: [('key', f'Control_L+Shift_L+{name}') for name in names]  # noqa: E731
    text = 'the quick brown fox jumps over the lazy dog'
    typed = [('key', 'space' if letter == ' ' else letter) for letter in text]
    wheel = [('click', 4)] * 30 + [('click', 5)] * 30
    drag = [('move', 100, 200), ('press', 1), *[('move', 100 + 12 * step, 200 + 4 * step) for step in range(50)], ('release', 1)]
    keys = ['Up', 'Down', 'Left', 'Right', 'Home', 'End', 'Tab', 'BackSpace', 'Escape', 'F5', 'Control_L+a', 'Alt_L+b', 'Shift_L+c']
    return [('move', 400, 300), *[*typed, ('key', 'Return')] * 4, *[('key', name) for name in keys],
            *wheel, ('key', 'Shift_L+Prior'), ('key', 'Shift_L+Next'), *drag, *chords('c', 'v'),
            *chords('f'), *typed[:9], ('key', 'Escape'), *chords('p'), *typed[:3], ('key', 'Escape'),
            # A second tab and a split one, each left as its shell ends.
            *chords('n'), ('wait', 1), *typed, *wheel, ('key', 'Control_L+d'), ('wait', 1),
            *chords('d'), ('wait', 1), *typed, ('key', 'Control_L+d'), ('wait', 1),
            *chords('t', 't'), *typed, ('key', 'Return')]


# The keyboard and mouse of an X display, by its test extension.
class Display:

    def __init__(self, name):
        self.x11, self.test = (ctypes.CDLL(ctypes.util.find_library(library)) for library in LIBRARIES)
        pointer, number, long = ctypes.c_void_p, ctypes.c_int, ctypes.c_ulong
        for function, result, *arguments in [
                (self.x11.XOpenDisplay, pointer, ctypes.c_char_p), (self.x11.XDefaultRootWindow, long, pointer),
                (self.x11.XStringToKeysym, long, ctypes.c_char_p), (self.x11.XKeysymToKeycode, ctypes.c_ubyte, pointer, long),
                (self.x11.XSync, number, pointer, number), (self.x11.XSetInputFocus, number, pointer, long, number, long),
                (self.x11.XQueryTree, number, pointer, long, *[pointer] * 4),
                (self.test.XTestFakeKeyEvent, number, pointer, number, number, long),
                (self.test.XTestFakeButtonEvent, number, pointer, number, number, long),
                (self.test.XTestFakeMotionEvent, number, pointer, number, number, number, long)]:
            function.restype, function.argtypes = result, arguments
        # Xlib's own handler ends the process when a window closed meanwhile.
        self.ignore = ctypes.CFUNCTYPE(number, pointer, pointer)(lambda *_: 0)
        self.x11.XSetErrorHandler(self.ignore)
        self.display = self.x11.XOpenDisplay(name.encode())
        if not self.display:
            raise WindowError(f'cannot connect to X display {name}')

    # No window manager runs there to focus the window.
    def focus(self):
        root, parent, count = ctypes.c_ulong(), ctypes.c_ulong(), ctypes.c_uint()
        children = ctypes.POINTER(ctypes.c_ulong)()
        self.x11.XQueryTree(self.display, self.x11.XDefaultRootWindow(self.display),
                            *[ctypes.byref(found) for found in (root, parent, children, count)])
        for window in children[:count.value]:
            self.x11.XSetInputFocus(self.display, window, 1, 0)
        self.x11.XSync(self.display, 0)

    def key(self, chord):
        codes = [self.x11.XKeysymToKeycode(self.display, self.x11.XStringToKeysym(name.encode())) for name in chord.split('+')]
        if 0 in codes:
            raise WindowError(f'no key for {chord} on this keyboard')
        for code in codes:
            self.test.XTestFakeKeyEvent(self.display, code, 1, 0)
        for code in reversed(codes):
            self.test.XTestFakeKeyEvent(self.display, code, 0, 0)

    def press(self, button):
        self.test.XTestFakeButtonEvent(self.display, button, 1, 0)

    def release(self, button):
        self.test.XTestFakeButtonEvent(self.display, button, 0, 0)

    def click(self, button):
        self.press(button)
        self.release(button)

    def move(self, x, y):
        self.test.XTestFakeMotionEvent(self.display, -1, x, y, 0)

    def flush(self):
        self.x11.XSync(self.display, 0)


# Each step a frame apart, so each one is drawn.
def play(display, script, sleep=time.sleep):
    for action, *arguments in script:
        if action == 'wait':
            sleep(*arguments)
            continue
        getattr(display, action)(*arguments)
        display.flush()
        sleep(0.02)


def surroundings(env, home, display, renderer, driver):
    kept = {name: env[name] for name in KEPT if name in env}
    # An address without a bus: no notifications, no cgroups of the user's.
    return dict(kept, HOME=str(home), XDG_RUNTIME_DIR=str(home / 'run'), DISPLAY=display, SHELL=str(home / 'shell'),
                LANG='C.UTF-8', POOPTERM_CONFIG=str(home / 'config.toml'), POOPTERM_RENDERER=renderer,
                DBUS_SESSION_BUS_ADDRESS=f"unix:path={home / 'no-bus'}", **{'VK_DRIVER_FILES': driver} if driver else {})


# The home directory of a session: what its shell shows, and the shell.
def prepare(home, binary, env):
    (home / 'run').mkdir(mode=0o700)
    for name in WORKLOADS:
        with (home / f'{name}.corpus').open('wb') as output:
            subprocess.run([binary, '--bench-corpus', name, '--kib', '128', '--size', '100x30'], env=env, stdout=output, check=True)
    shell = home / 'shell'
    shell.write_text(f'#!/bin/sh\nexec {shlex.join([sys.executable, str(Path(__file__).resolve()), "--inside", str(home)])}\n')
    shell.chmod(0o755)


def wait_for(ready, process, deadline):
    while not ready.exists():
        if process.poll() is not None:
            raise WindowError(f'poopterm ended with status {process.returncode} before its shell was ready')
        if time.monotonic() > deadline:
            raise WindowError('the shell in the window never got ready')
        time.sleep(0.05)


# Uses `binary` in a window until its shell ends, as a user would end it.
def session(binary, renderer, env, log, driver=None, connect=Display, timeout=300):
    binary, deadline = Path(binary).resolve(), time.monotonic() + timeout
    with tempfile.TemporaryDirectory(prefix='poopterm-training-', ignore_cleanup_errors=True) as folder:
        home, (reading, writing) = Path(folder), os.pipe()
        server = subprocess.Popen(['Xvfb', '-displayfd', str(writing), '-screen', '0', SCREEN, '-nolisten', 'tcp'],
                                  pass_fds=[writing], stdout=log, stderr=log, env=env)
        os.close(writing)
        window = None
        try:
            with os.fdopen(reading) as numbers:
                number = numbers.readline().strip() if select.select([numbers], [], [], 30)[0] else ''
            if not number:
                raise WindowError('Xvfb did not start')
            around = surroundings(env, home, f':{number}', renderer, driver)
            prepare(home, binary, around)
            window = subprocess.Popen([binary], env=around, stdout=log, stderr=log, cwd=home)
            wait_for(home / 'ready', window, deadline)
            display = connect(f':{number}')
            display.focus()
            play(display, [('wait', 0.3), *steps(), ('wait', 0.3), ('key', 'Control_L+d')])
            if status := window.wait(max(1, deadline - time.monotonic())):
                raise WindowError(f'poopterm ended with status {status}')
        except subprocess.TimeoutExpired:
            raise WindowError('poopterm did not end with its shell') from None
        except subprocess.CalledProcessError as error:
            raise WindowError(f'poopterm --bench-corpus ended with status {error.returncode}') from None
        finally:
            for process in filter(None, (window, server)):
                process.terminate()
                process.wait()


# One session per renderer available; returns their names.
def train(binary, env, log, run=session):
    driver = software_gpu()
    renderers = ['software', *['gpu'] * bool(driver)]
    for renderer in renderers:
        run(binary, renderer, env, log, driver)
    return renderers


# The shell in the window: shows every workload, then echoes keys.
def inside(home):
    import termios
    import tty
    saved = termios.tcgetattr(0)
    tty.setraw(0)
    try:
        for corpus in sorted(home.glob('*.corpus')) if not (home / 'ready').exists() else ():
            data = corpus.read_bytes()
            for start in range(0, len(data), 8192):
                os.write(1, data[start:start + 8192])
                time.sleep(0.01)
            os.write(1, b'\x1b[!p\x1b[?1049l\x1b[m\x1b[c')
            while select.select([0], [], [], 5)[0] and not os.read(0, 4096).endswith(b'c'):
                pass
        os.write(1, b'\x1b[?2004h$ ')
        (home / 'ready').touch()
        while select.select([0], [], [], 60)[0]:
            typed = os.read(0, 4096)
            if b'\x04' in typed or not typed:
                break
            os.write(1, typed.replace(b'\x1b', b'^[').replace(b'\r', b'\r\n$ '))
    finally:
        termios.tcsetattr(0, termios.TCSAFLUSH, saved)


if __name__ == '__main__':
    inside(Path(sys.argv[2]))
