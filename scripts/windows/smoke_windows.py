"""Shared Windows automation and screenshot helpers for standalone specimens."""

import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import subprocess
from contextlib import contextmanager
from PIL import Image

import hidden_desktop
import smoke_session
import win32 as helpers

from smoke_session import Automation, eventually

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
u = helpers.user32
helpers.enable_dpi_awareness()
g = c.WinDLL('gdi32', use_last_error=True)
for obj, name, args, restype in [
    (u, 'GetWindowDC', [w.HWND], w.HDC),
    (u, 'GetDC', [w.HWND], w.HDC),
    (g, 'GetPixel', [w.HDC, c.c_int, c.c_int], w.COLORREF),
    (g, 'BitBlt', [w.HDC, c.c_int, c.c_int, c.c_int, c.c_int, w.HDC, c.c_int, c.c_int, w.DWORD], w.BOOL),
    (u, 'ReleaseDC', [w.HWND, w.HDC], c.c_int),
    (u, 'PrintWindow', [w.HWND, w.HDC, w.UINT], w.BOOL),
    (g, 'CreateCompatibleDC', [w.HDC], w.HDC),
    (g, 'CreateDIBSection', [w.HDC, c.c_void_p, w.UINT, c.POINTER(c.c_void_p), w.HANDLE, w.DWORD], w.HBITMAP),
    (g, 'SelectObject', [w.HDC, w.HANDLE], w.HANDLE),
    (g, 'DeleteObject', [w.HANDLE], w.BOOL),
    (g, 'DeleteDC', [w.HDC], w.BOOL),
    (u, 'PostMessageW', [w.HWND, w.UINT, w.WPARAM, w.LPARAM], w.BOOL),
]:
    api = getattr(obj, name)
    api.argtypes, api.restype = args, restype

class BitmapInfo(c.Structure):
    _fields_ = [('size', w.DWORD), ('width', w.LONG), ('height', w.LONG),
                ('planes', w.WORD), ('bits', w.WORD), ('compression', w.DWORD),
                ('image_size', w.DWORD), ('x', w.LONG), ('y', w.LONG),
                ('used', w.DWORD), ('important', w.DWORD)]


def enable_hidden_desktop():
    return hidden_desktop.enable()


@contextmanager
def probe_session(command, out, log, find, automation_type=smoke_session.Automation, *, stdout=None, timeout=15):
    """Own the app before looking up the window and the helper before building Probe."""
    output = log if stdout is None else stdout
    if hidden_desktop.active():
        app = hidden_desktop.spawn(command, stdout=output, stderr=log)
    else:
        app = subprocess.Popen(
            command, stdout=output, stderr=log,
            creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
        )
    hwnd = None
    with smoke_session.cleanup(lambda: close_app(app, hwnd)):
        def window():
            if app.poll() is not None:
                raise AssertionError(f'{command[0]} exited with {app.returncode}: {log.name}')
            return find(app.pid)

        hwnd = smoke_session.eventually(window, f'{command[0]} never showed a window', timeout=timeout)
        automation = automation_type(hwnd, log)
        with smoke_session.cleanup(automation.close):
            yield Probe(hwnd, out, automation)
    if app.returncode:
        raise AssertionError(f'{command[0]} exited with {app.returncode}: {log.name}')


@contextmanager
def specimen(exe, flags, out, log):
    def find(pid):
        try:
            return helpers.find_window(pid, desktop=hidden_desktop.handle())
        except RuntimeError:
            return None

    with probe_session([str(exe), *flags], out, log, find,
                       stdout=subprocess.DEVNULL, timeout=10) as probe:
        smoke_session.eventually(lambda: probe.automation.request('tree'), f'{exe} has no accessible content')
        yield probe


class Probe:
    def __init__(self, hwnd, out, automation):
        self.hwnd = hwnd
        self.out = out
        self.automation = automation
        self.scale = helpers.scale_of(hwnd)

    def capture(self, name, *, composed=False):
        frame = capture(self.hwnd, composed=composed)
        frame.save(self.out / (name + '.png'))
        print(name, frame.size, flush=True)
        return frame

    def snapshot(self, name):
        return self.automation.snapshot(self.out, name)

    def key(self, code):
        key(self.hwnd, code)

    def type_text(self, text):
        encoded = text.encode('utf-16-le')
        for i in range(0, len(encoded), 2):
            post(self.hwnd, 0x0102, int.from_bytes(encoded[i:i + 2], 'little'), 1)

def capture(hwnd, output_size=None, *, composed=False):
    """Use the visible client rectangle for menus: PrintWindow omits NSH popup HWNDs."""
    width, height = helpers.client_size(hwnd)
    dc = u.GetDC(None) if composed else u.GetWindowDC(hwnd)
    memory = g.CreateCompatibleDC(dc)
    bits = c.c_void_p()
    info = BitmapInfo(c.sizeof(BitmapInfo), width, -height, 1, 32)
    dib = g.CreateDIBSection(dc, c.byref(info), 0, c.byref(bits), None, 0)
    previous = g.SelectObject(memory, dib)
    try:
        if composed:
            x, y = helpers.client_origin(hwnd)
            assert g.BitBlt(memory, 0, 0, width, height, dc, x, y, 0x00CC0020), 'BitBlt failed'
        else:
            assert u.PrintWindow(hwnd, memory, 3), 'PrintWindow failed'
        image = Image.frombytes('RGB', (width, height), c.string_at(bits, 4 * width * height), 'raw', 'BGRX')
        if output_size is not None and (width, height) != output_size:
            image = image.resize(output_size, Image.Resampling.NEAREST)
        return image
    finally:
        g.SelectObject(memory, previous)
        g.DeleteObject(dib)
        g.DeleteDC(memory)
        u.ReleaseDC(None if composed else hwnd, dc)

def click(hwnd, x, y):
    point = x | (y << 16)
    for message, state in [(0x0200, 0), (0x0201, 1), (0x0202, 0)]:
        post(hwnd, message, state, point)

def key(hwnd, vk):
    for message, state in [(0x0100, 1), (0x0101, 0xC0000001)]:
        post(hwnd, message, vk, state)


def post(hwnd, message, wparam, lparam):
    if not u.PostMessageW(hwnd, message, wparam, lparam):
        raise c.WinError(c.get_last_error())


def close_app(app, hwnd):
    if app.poll() is not None:
        return
    try:
        owner = w.DWORD()
        if hwnd is not None:
            u.GetWindowThreadProcessId(hwnd, c.byref(owner))
        if owner.value == app.pid:
            post(hwnd, 0x0010, 0, 0)
        else:
            app.terminate()
        app.wait(timeout=5)
    finally:
        if app.poll() is None:
            app.kill()
            app.wait(timeout=5)


def named(tree, name, role=None):
    return [node for node in tree if node['name'] == name
            and (role is None or node['role'] == 'ControlType.' + role)]
