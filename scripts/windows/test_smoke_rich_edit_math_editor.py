"""Exercise the math-editor probe's clipboard guard without touching the user's clipboard."""

import ctypes as c
import importlib.util
from pathlib import Path
import subprocess
import sys
import unittest


HERE = Path(__file__).resolve()
PROBE = HERE.with_name('smoke_rich_edit_math_editor.py')


def private_clipboard_check():
    """Run in a child process assigned to a new window station and desktop."""
    from ctypes import wintypes as w

    user32 = c.WinDLL('user32', use_last_error=True)
    user32.CreateWindowStationW.argtypes = (c.c_wchar_p, w.DWORD, w.DWORD, c.c_void_p)
    user32.CreateWindowStationW.restype = c.c_void_p
    user32.SetProcessWindowStation.argtypes = (c.c_void_p,)
    user32.SetProcessWindowStation.restype = w.BOOL
    user32.GetProcessWindowStation.restype = c.c_void_p
    user32.CreateDesktopW.argtypes = (c.c_wchar_p, c.c_wchar_p, c.c_void_p, w.DWORD, w.DWORD, c.c_void_p)
    user32.CreateDesktopW.restype = c.c_void_p
    user32.SetThreadDesktop.argtypes = (c.c_void_p,)
    user32.SetThreadDesktop.restype = w.BOOL

    station = user32.CreateWindowStationW(None, 0, 0x000F037F, None)
    assert station, ('CreateWindowStationW', c.get_last_error())
    interactive = user32.GetProcessWindowStation()
    assert user32.SetProcessWindowStation(station), ('SetProcessWindowStation', c.get_last_error())
    assert user32.GetProcessWindowStation() == station and station != interactive, 'not on the private window station'
    desktop = user32.CreateDesktopW('Default', None, None, 0, 0x000F01FF, None)
    assert desktop, ('CreateDesktopW', c.get_last_error())
    assert user32.SetThreadDesktop(desktop), ('SetThreadDesktop', c.get_last_error())

    # Only now is it safe to import and call the probe's clipboard helpers.
    spec = importlib.util.spec_from_file_location('math_editor_probe', PROBE)
    probe = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(probe)

    sentinel = '__rich_edit_math_editor_private_clipboard__'
    seeded, reason = probe.clipboard_seed_if_empty(sentinel)
    assert seeded, reason
    sequence = probe.clipboard_sequence()
    assert sequence, 'private clipboard has no sequence number'
    assert probe.clipboard_text() == sentinel

    # A second seed must refuse to replace the sentinel, even in isolation.
    seeded, reason = probe.clipboard_seed_if_empty('replacement must be refused')
    assert not seeded and 'not empty' in reason, (seeded, reason)
    assert probe.clipboard_sequence() == sequence and probe.clipboard_text() == sentinel

    # Cleanup must refuse both a stale sequence and the wrong expected text.
    assert not probe.restore_empty_if_owned(sentinel, sequence + 1)
    assert not probe.restore_empty_if_owned('different text', sequence)
    assert probe.clipboard_sequence() == sequence and probe.clipboard_text() == sentinel
    assert probe.restore_empty_if_owned(sentinel, sequence), 'owned cleanup failed'
    assert probe.clipboard_text() is None, 'private clipboard was not empty after cleanup'

    # Proving that cleanup restored emptiness also proves the first seed can
    # run again; then clean up the second seed too.
    second = '__second_seed_after_cleanup__'
    seeded, reason = probe.clipboard_seed_if_empty(second)
    assert seeded, reason
    sequence = probe.clipboard_sequence()
    assert probe.clipboard_text() == second
    assert probe.restore_empty_if_owned(second, sequence)
    assert probe.clipboard_text() is None
    print('ok: private clipboard seed, refusal, stale ownership and cleanup', flush=True)


@unittest.skipUnless(sys.platform == 'win32', 'Windows clipboard APIs')
class PrivateClipboardTests(unittest.TestCase):
    def test_empty_seed_refusal_ownership_and_cleanup(self):
        result = subprocess.run([sys.executable, '-W', 'error', str(HERE), '--clipboard-child'],
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('warning: clipboard changed during the test', result.stdout)
        self.assertIn('ok: private clipboard seed, refusal, stale ownership and cleanup', result.stdout)


if __name__ == '__main__':
    if '--clipboard-child' in sys.argv:
        private_clipboard_check()
    else:
        unittest.main()
