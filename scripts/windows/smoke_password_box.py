#!/usr/bin/env python3
"""Exercise the PasswordBox specimen through real Windows input and UIA.

The fixture never prints password text. Readouts contain only lengths and
callback counts; masked native editors expose only their protected state.
"""

from __future__ import annotations

import argparse
import ctypes
from ctypes import wintypes
import re
import sys
import time
from pathlib import Path

from PIL import ImageChops

from smoke_windows import ROOT, click, eventually, helpers, named, post, specimen
from smoke_session import Automation


CASES = {
    'light': ['--probe', '--light'],
    'dark': ['--probe', '--dark'],
    'contrast': ['--probe', '--high-contrast-preview'],
    'reduced': ['--probe', '--light', '--reduced-motion'],
}
EDIT, BUTTON, TEXT = 'Edit', 'Button', 'Text'
REVEAL = ('Show password', 'Hide password')


def executable() -> Path:
    return ROOT / 'target' / 'debug' / ('password_box.exe' if sys.platform == 'win32' else 'password_box')


def tree(probe):
    last = None
    for _ in range(3):
        try:
            return probe.automation.request('tree', timeout=5)
        except TimeoutError:
            raise
        except (AssertionError, RuntimeError) as error:
            if isinstance(error, RuntimeError) and 'session closed' not in str(error):
                raise
            if 'session closed' in str(error):
                probe.automation = Automation(probe.hwnd, sys.stderr)
            last = error
            time.sleep(0.05)
    raise RuntimeError(f'UIA tree unavailable: {last}')


def node(probe, name, role=EDIT):
    found = named(tree(probe), name, role)
    assert len(found) == 1, f'{name!r} ({role}) appears {len(found)} times in {tree(probe)}'
    return found[0]


def has_text(probe, text):
    return any(item['name'] == text and item['role'] == 'ControlType.Text' for item in tree(probe))


def wait_text(probe, text):
    eventually(lambda: has_text(probe, text), f'missing readout {text!r}')


def reveal_buttons(probe):
    return [item for item in tree(probe) if item['role'] == 'ControlType.Button' and item['name'] in REVEAL]


def wait_reveal(probe, count, label=None):
    def ready():
        buttons = reveal_buttons(probe)
        return (len(buttons) == count and (label is None or buttons[0]['name'] == label))

    eventually(ready, f'expected {count} reveal button(s), label={label!r}; '
               f'observed {[(b["name"], b["bounds"]) for b in reveal_buttons(probe)]}')


def masked(item):
    return item['password'] and item['value'] is None and item.get('protected') is not None


def wait_masked(probe, name):
    def ready():
        item = node(probe, name)
        return item if masked(item) else None

    return eventually(ready, f'{name}: expected a protected native editor')


def wait_plain(probe, name, value):
    def ready():
        item = node(probe, name)
        return item if not item['password'] and item['value'] == value else None

    return eventually(ready, f'{name}: expected visible value of {len(value)} characters')


def wait_focus(probe, name):
    eventually(lambda: node(probe, name)['focused'], f'{name}: edit did not take focus')


def click_node(probe, name, role=EDIT, dx=None, dy=None):
    item = node(probe, name, role)
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = item['bounds']
    click(probe.hwnd, round(x - ox + (width / 2 if dx is None else dx * probe.scale)),
          round(y - oy + (height / 2 if dy is None else dy * probe.scale)))


def type_text(probe, text):
    probe.type_text(text)


def pointer_point(probe, button):
    x, y, width, height = button['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(x - ox + width / 2), round(y - oy + height / 2)


def pointer_down(probe, button):
    # Post the native button message so another foreground window cannot
    # swallow the press. NSH handles WM_LBUTTONDOWN through the same pointer
    # path as a system click; holding it across multiple UIA reads exercises
    # the persisted pressed state, not a synthesized wrapper click.
    x, y = pointer_point(probe, button)
    post(probe.hwnd, 0x0201, 0x0001, x | (y << 16))


def pointer_up(probe, button):
    x, y = pointer_point(probe, button)
    post(probe.hwnd, 0x0202, 0x0000, x | (y << 16))


def focus_window(probe):
    """Bring the specimen forward for physical modifier, shortcut and clipboard input."""
    user32 = ctypes.windll.user32
    kernel32 = ctypes.windll.kernel32
    for attempt in range(5):
        foreground = user32.GetForegroundWindow()
        if foreground == probe.hwnd:
            return
        if attempt == 0:
            foreground_thread = user32.GetWindowThreadProcessId(foreground, None)
            current_thread = kernel32.GetCurrentThreadId()
            user32.AttachThreadInput(current_thread, foreground_thread, True)
            try:
                user32.ShowWindow(probe.hwnd, 9)  # SW_RESTORE
                user32.BringWindowToTop(probe.hwnd)
                user32.SwitchToThisWindow(probe.hwnd, True)
                user32.SetForegroundWindow(probe.hwnd)
                user32.SetFocus(probe.hwnd)
            finally:
                user32.AttachThreadInput(current_thread, foreground_thread, False)
        else:
            # Windows can temporarily apply its foreground lock after queued
            # captures or UIA traffic. A lone Alt tap unlocks SetForegroundWindow.
            physical_key(0x12, True)
            physical_key(0x12, False)
            user32.SetForegroundWindow(probe.hwnd)
            user32.SetFocus(probe.hwnd)
        time.sleep(0.15)
    foreground = user32.GetForegroundWindow()
    assert foreground == probe.hwnd, (
        f'the specimen must be foreground for physical keys: '
        f'foreground={foreground:#x}, specimen={probe.hwnd:#x}')


def physical_key(vk, down):
    ctypes.windll.user32.keybd_event(vk, 0, 0 if down else 0x0002, 0)


def hold_shortcut(probe, *keys):
    focus_window(probe)
    for vk in keys:
        physical_key(vk, True)
        time.sleep(0.03)


def release_shortcut(*keys):
    for vk in reversed(keys):
        physical_key(vk, False)
        time.sleep(0.03)


def chord(probe, modifier, key):
    focus_window(probe)
    physical_key(modifier, True)
    try:
        time.sleep(0.03)
        physical_key(key, True)
        time.sleep(0.03)
        physical_key(key, False)
    finally:
        physical_key(modifier, False)
    time.sleep(0.15)


def changed_text_pixels(before, after, edit, probe):
    """Count changed pixels in the editor's text area, excluding its reveal column."""
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = edit['bounds']
    scale = probe.scale
    box = (
        round(x - ox + 4 * scale),
        round(y - oy + 4 * scale),
        round(x - ox + width - 34 * scale),
        round(y - oy + height - 4 * scale),
    )
    difference = ImageChops.difference(before.crop(box), after.crop(box))
    return sum(max(pixel) > 12 for pixel in difference.get_flattened_data())


def assert_focus_edge_unchanged(before, after, edit, probe):
    """The plaintext overlay may change glyphs, never the focused bottom edge."""
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = edit['bounds']
    scale = probe.scale
    box = (
        round(x - ox + 4 * scale),
        round(y - oy + height - 3 * scale),
        round(x - ox + width - 34 * scale),
        round(y - oy + height),
    )
    difference = ImageChops.difference(before.crop(box), after.crop(box))
    assert difference.getbbox() is None, 'password preview changed the focused bottom edge'


def clipboard_set(text):
    """Put a known sentinel on the clipboard without using a UI toolkit."""
    user32 = ctypes.windll.user32
    kernel32 = ctypes.windll.kernel32
    kernel32.GlobalAlloc.argtypes = (wintypes.UINT, ctypes.c_size_t)
    kernel32.GlobalAlloc.restype = ctypes.c_void_p
    kernel32.GlobalLock.argtypes = (ctypes.c_void_p,)
    kernel32.GlobalLock.restype = ctypes.c_void_p
    kernel32.GlobalUnlock.argtypes = (ctypes.c_void_p,)
    user32.SetClipboardData.argtypes = (wintypes.UINT, ctypes.c_void_p)
    user32.SetClipboardData.restype = ctypes.c_void_p
    data = (text + '\0').encode('utf-16-le')
    handle = kernel32.GlobalAlloc(0x0002, len(data))  # GMEM_MOVEABLE
    assert handle, 'GlobalAlloc failed'
    pointer = kernel32.GlobalLock(handle)
    assert pointer, 'GlobalLock failed'
    try:
        ctypes.memmove(pointer, data, len(data))
    finally:
        kernel32.GlobalUnlock(handle)
    assert user32.OpenClipboard(None), 'OpenClipboard failed'
    try:
        user32.EmptyClipboard()
        assert user32.SetClipboardData(13, handle), 'SetClipboardData failed'  # CF_UNICODETEXT
    finally:
        user32.CloseClipboard()


def clipboard_text():
    user32 = ctypes.windll.user32
    kernel32 = ctypes.windll.kernel32
    user32.GetClipboardData.argtypes = (wintypes.UINT,)
    user32.GetClipboardData.restype = ctypes.c_void_p
    kernel32.GlobalLock.argtypes = (ctypes.c_void_p,)
    kernel32.GlobalLock.restype = ctypes.c_void_p
    kernel32.GlobalUnlock.argtypes = (ctypes.c_void_p,)
    kernel32.GlobalSize.argtypes = (ctypes.c_void_p,)
    kernel32.GlobalSize.restype = ctypes.c_size_t
    assert user32.OpenClipboard(None), 'OpenClipboard failed'
    try:
        handle = user32.GetClipboardData(13)
        if not handle:
            return None
        pointer = kernel32.GlobalLock(handle)
        assert pointer, 'GlobalLock failed'
        try:
            raw = ctypes.string_at(pointer, kernel32.GlobalSize(handle))
        finally:
            kernel32.GlobalUnlock(handle)
        return raw.decode('utf-16-le', errors='replace').split('\0', 1)[0]
    finally:
        user32.CloseClipboard()


def secure_clipboard_does_not_copy(probe, name, sentinel):
    """Select all, Copy and Cut through physical keys; none may replace the sentinel."""
    clipboard_set(sentinel)
    try:
        chord(probe, 0x11, 0x41)  # Ctrl+A
        chord(probe, 0x11, 0x43)  # Ctrl+C
        assert clipboard_text() == sentinel, f'{name}: Copy exposed protected password text'
        chord(probe, 0x11, 0x58)  # Ctrl+X
        assert clipboard_text() == sentinel, f'{name}: Cut exposed protected password text'
        assert masked(node(probe, name)), f'{name}: Cut changed the protected editor'
    finally:
        clipboard_set(sentinel)


def wait_reactive(probe, calls, length, mode='Peek', disabled=False, max_length=0, width=280):
    wait_text(
        probe,
        f'reactive calls = {calls}, length = {length}, mode = {mode}, '
        f'disabled = {str(disabled).lower()}, max = {max_length}, width = {width}',
    )


def assert_no_reveal(probe, name, expect_masked=True):
    """Allow layout and pointer work to settle, then reject any reveal affordance."""
    time.sleep(0.2)
    assert not reveal_buttons(probe), f'{name}: unexpected reveal button while ineligible or non-Peek'
    if expect_masked:
        assert masked(node(probe, name)), f'{name}: should remain masked'
    else:
        assert not node(probe, name)['password'], f'{name}: Visible mode should stay plain text'


def readout(probe, prefix):
    names = [item['name'] for item in tree(probe) if item['name'].startswith(prefix)]
    assert len(names) == 1, f'expected one {prefix!r} readout, got {names!r}'
    return names[0]


def wait_readout(probe, pattern):
    """Wait for a readout shape and return its captured groups."""
    def match():
        for item in tree(probe):
            result = re.fullmatch(pattern, item['name'])
            if result:
                return result
        return None

    return eventually(match, f'no readout matched {pattern!r}')


def read_counter(probe, prefix):
    return int(re.search(r'(\d+)', readout(probe, prefix)).group(1))


def wait_react_number(probe, calls, length):
    wait_readout(
        probe,
        rf'reactive calls = {calls}, length = {length}, mode = (?:Peek|Hidden|Visible), '
        r'disabled = (?:true|false), max = \d+, width = \d+',
    )


def arm_reactive(probe, text):
    """Reset the specimen value, refocus, and type a fresh user password."""
    calls = read_counter(probe, 'reactive calls = ')
    click_node(probe, 'Clear reactive', BUTTON)
    wait_react_number(probe, calls, 0)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')
    type_text(probe, text)
    calls += len(text)
    wait_react_number(probe, calls, len(text))
    wait_masked(probe, 'Reactive')
    wait_focus(probe, 'Reactive')
    return calls


def wait_held(probe, name, value, description):
    held = eventually(
        lambda: (node(probe, name) if
                 masked(node(probe, name)) and node(probe, name)['focused']
                 and len(reveal_buttons(probe)) == 1
                 and reveal_buttons(probe)[0]['name'] == 'Hide password' else None),
        f'{description}: native reveal should keep the primary editor masked and focused',
        timeout=2.5,
    )
    assert masked(held)
    return held


def assert_uia_has_only_primary_editors(probe, value, edit_count):
    """The visual preview must not add a plaintext Edit to the UIA control view."""
    edits = [item for item in tree(probe) if item['role'] == 'ControlType.Edit']
    assert len(edits) == edit_count, (
        f'preview changed the number of UIA Edit controls from {edit_count} to {len(edits)}')
    assert not [item for item in edits if not item['password'] and item.get('value') == value], (
        'the visual preview exposed its plaintext through a non-password UIA Edit')


def check_initial(probe, case):
    initial_plain = {'Visible': 'Visible seed'}
    for name in ('Default', 'Hidden', 'Visible', 'Type up to 8', 'Disabled', 'Rejected', 'Reactive'):
        item = node(probe, name)
        if name in initial_plain:
            assert not item['password'] and item['value'] == initial_plain[name], (case, name, item)
        else:
            assert masked(item), (case, name, item)
    assert node(probe, 'Disabled')['enabled'] is False
    assert not reveal_buttons(probe), 'unfocused fixture should have no reveal button'
    for line in (
        'default calls = 0, length = 0',
        'hidden length = 11',
        'visible length = 12',
        'limited length = 0',
        'disabled length = 9',
        'rejected calls = 0, length = 7',
        'reactive calls = 0, length = 13, mode = Peek, disabled = false, max = 0, width = 280',
        'default length = 0',
        'limited length = 0',
    ):
        wait_text(probe, line)


def check_core(probe, case):
    """Masking, physical reveal inputs, clipboard protection, refocus, and modes."""
    edit_count = sum(item['role'] == 'ControlType.Edit' for item in tree(probe))
    # The empty field reveals nothing; three UTF-16 ASCII edits produce three
    # change callbacks and never leak through the protected UIA edit.
    click_node(probe, 'Default', dx=30)
    wait_focus(probe, 'Default')
    wait_reveal(probe, 0)
    type_text(probe, 'abc')
    wait_masked(probe, 'Default')
    wait_text(probe, 'default calls = 3, length = 3')
    probe.capture(f'{case}-focused-masked')
    probe.snapshot(f'{case}-focused-masked')
    masked_frame = probe.capture(f'{case}-before-reveal')
    wait_reveal(probe, 1, 'Show password')
    button = reveal_buttons(probe)[0]
    edit = node(probe, 'Default')
    x, y, width, height = button['bounds']
    ex, ey, ew, eh = edit['bounds']
    scale = probe.scale
    assert abs(width - 30 * scale) <= 2 and abs(height - 32 * scale) <= 2, (
        f'{case}: reveal button should be 30 x 32 DIP; got {width / scale:.2f} x {height / scale:.2f}')
    assert abs(ex + ew - (x + width)) <= 3 * scale and abs(y - ey) <= 2 * scale, (
        f'{case}: reveal button is not in the field right edge: button={button["bounds"]}, edit={edit["bounds"]}')
    # Hold the native window-message press across UIA reads; never release
    # while taking the held evidence.
    held_frame = None
    for attempt in range(5):
        pointer_down(probe, button)
        try:
            item = wait_held(probe, 'Default', 'abc', f'{case} pointer hold (attempt {attempt + 1})')
            assert_uia_has_only_primary_editors(probe, 'abc', edit_count)
            held_frame = probe.capture(f'{case}-held')
            probe.snapshot(f'{case}-held')
            assert masked(node(probe, 'Default')), 'UIA must still expose only protected password text while held'
            assert item['focused']
            break
        except (TimeoutError, AssertionError):
            # A transient miss loses the native capture; release, restore, retry.
            if attempt == 4:
                raise
        finally:
            pointer_up(probe, button)
        time.sleep(0.15)
    assert held_frame is not None, f'{case}: native pointer hold did not stay active'
    assert changed_text_pixels(masked_frame, held_frame, edit, probe) >= 50, (
        f'{case}: pointer hold did not visually reveal the password')
    assert_focus_edge_unchanged(masked_frame, held_frame, edit, probe)
    wait_masked(probe, 'Default')
    wait_reveal(probe, 1, 'Show password')
    wait_focus(probe, 'Default')
    probe.capture(f'{case}-released')

    # WinUI's physical Alt+F8 preview keeps the control masked to accessibility
    # APIs and restores it when the keys are released.
    hold_shortcut(probe, 0x12, 0x77)  # Alt, F8
    try:
        wait_held(probe, 'Default', 'abc', f'{case} Alt+F8')
        assert_uia_has_only_primary_editors(probe, 'abc', edit_count)
        alt_frame = probe.capture(f'{case}-alt-f8-held')
        probe.snapshot(f'{case}-alt-f8-held')
        assert masked(node(probe, 'Default')), 'Alt+F8 must not expose plaintext through UIA'
        assert changed_text_pixels(masked_frame, alt_frame, edit, probe) >= 50, (
            f'{case}: Alt+F8 did not visually reveal the password')
        assert_focus_edge_unchanged(masked_frame, alt_frame, edit, probe)
    finally:
        release_shortcut(0x12, 0x77)
    wait_masked(probe, 'Default')
    wait_reveal(probe, 1, 'Show password')

    # UIA Invoke is a persistent preview, not a persistent unmask. Both Copy
    # and Cut must leave an unrelated clipboard sentinel intact even while the
    # password is visibly shown. Native UIA reads remain protected throughout.
    sentinel = '__password_box_clipboard_sentinel__'
    probe.automation.request('invoke Show password')
    wait_held(probe, 'Default', 'abc', f'{case} UIA invoke')
    assert_uia_has_only_primary_editors(probe, 'abc', edit_count)
    invoked_frame = probe.capture(f'{case}-invoked')
    probe.snapshot(f'{case}-invoked')
    assert changed_text_pixels(masked_frame, invoked_frame, edit, probe) >= 50, (
        f'{case}: UIA invoke did not visually reveal the password')
    assert_focus_edge_unchanged(masked_frame, invoked_frame, edit, probe)
    assert masked(node(probe, 'Default'))
    secure_clipboard_does_not_copy(probe, 'Default', sentinel)
    assert masked(node(probe, 'Default')), 'selecting/cutting a protected preview must keep UIA masked'
    wait_focus(probe, 'Default')
    probe.automation.request('invoke Hide password')
    wait_masked(probe, 'Default')
    wait_reveal(probe, 1, 'Show password')

    # Leaving the field drops the preview, button, and reveal eligibility.
    probe.automation.request('invoke Show password')
    wait_held(probe, 'Default', 'abc', f'{case} leave while invoked')
    click_node(probe, 'Hidden', dx=30)
    wait_focus(probe, 'Hidden')
    wait_masked(probe, 'Default')
    assert_no_reveal(probe, 'Default')
    assert masked(node(probe, 'Hidden'))
    assert node(probe, 'Visible')['value'] == 'Visible seed', 'Visible mode must not mask'
    assert not node(probe, 'Visible')['password']

    # Refocusing a populated programmatic value cannot re-arm reveal. Editing
    # the existing value does not re-arm it either; only a user edit that
    # starts from an empty value grants eligibility again.
    click_node(probe, 'Default', dx=30)
    wait_focus(probe, 'Default')
    assert_no_reveal(probe, 'Default')
    probe.key(0x23)  # End
    type_text(probe, 'd')
    wait_text(probe, 'default calls = 4, length = 4')
    assert_no_reveal(probe, 'Default')
    for _ in range(4):
        probe.key(0x08)  # Backspace
        time.sleep(0.04)
    cleared = wait_readout(probe, r'default calls = (\d+), length = 0')
    cleared_calls = int(cleared.group(1))
    assert cleared_calls >= 4, 'user deletions should reach the change callback'
    assert_no_reveal(probe, 'Default')
    type_text(probe, 'new')
    wait_text(probe, f'default calls = {cleared_calls + 3}, length = 3')
    wait_reveal(probe, 1, 'Show password')
    wait_masked(probe, 'Default')
    wait_focus(probe, 'Default')

    # Leaving again removes eligibility granted by that fresh user edit.
    probe.automation.request('invoke Show password')
    wait_held(probe, 'Default', 'new', f'{case} fresh edit preview')
    click_node(probe, 'Visible', dx=30)
    wait_focus(probe, 'Visible')
    assert_no_reveal(probe, 'Default')

    # Visible mode intentionally uses the native plain-text editor. A matching
    # physical Copy is a positive control proving the Ctrl+C path works.
    clipboard_set(sentinel)
    try:
        wait_plain(probe, 'Visible', 'Visible seed')
        chord(probe, 0x11, 0x41)  # Ctrl+A
        chord(probe, 0x11, 0x43)  # Ctrl+C
        assert clipboard_text() == 'Visible seed', 'Visible mode Ctrl+C should copy its plain text'
    finally:
        clipboard_set(sentinel)
    probe.capture(f'{case}-end')
    probe.snapshot(f'{case}-end')


def check_extended(probe):
    """Change callbacks, limits, rejecting caller, and reactive password props."""
    # Zero MaxLength is unlimited.
    click_node(probe, 'Type up to 8', dx=30)
    wait_focus(probe, 'Type up to 8')
    type_text(probe, '1234567890')
    wait_text(probe, 'limited length = 8')
    wait_masked(probe, 'Type up to 8')
    wait_reveal(probe, 1, 'Show password')

    # A rejecting caller keeps the old password, restores the native editor,
    # and still observes each proposed edit.
    click_node(probe, 'Rejected', dx=30)
    wait_focus(probe, 'Rejected')
    type_text(probe, 'xyz')
    wait_masked(probe, 'Rejected')
    wait_text(probe, 'rejected calls = 3, length = 7')
    assert_no_reveal(probe, 'Rejected')

    # Hidden and Visible omit the reveal button even when focused and filled.
    click_node(probe, 'Hidden', dx=30)
    wait_focus(probe, 'Hidden')
    type_text(probe, '!')
    wait_text(probe, 'hidden length = 12')
    wait_masked(probe, 'Hidden')
    assert_no_reveal(probe, 'Hidden')
    click_node(probe, 'Visible', dx=30)
    wait_focus(probe, 'Visible')
    probe.key(0x23)  # End: append to the programmatic plain-text seed.
    type_text(probe, '!')
    wait_plain(probe, 'Visible', 'Visible seed!')
    assert_no_reveal(probe, 'Visible', expect_masked=False)

    # Disabled never accepts focus or a reveal, but renders its programmatic
    # value as masked protected text.
    assert not node(probe, 'Disabled')['enabled']
    assert not node(probe, 'Disabled')['focused']
    assert masked(node(probe, 'Disabled'))
    click_node(probe, 'Disabled', dx=30)
    time.sleep(0.15)
    assert not node(probe, 'Disabled')['focused'], 'disabled field must not take focus'
    wait_reveal(probe, 0)

    # A seeded programmatic password is not revealable on focus. Schedule a
    # programmatic replacement, return focus before it fires, and verify that
    # the focused write still cannot grant reveal eligibility. UIA Invoke may
    # focus its button, hence the deliberate refocus before the timer fires.
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    wait_reactive(probe, 0, 13)
    assert_no_reveal(probe, 'Reactive')
    probe.automation.request('invoke Deferred set reactive')
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    wait_reactive(probe, 0, 12)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')

    # Clearing and then typing is the user gesture that arms the button.
    # These programmatic writes do not call change; four typed characters do.
    click_node(probe, 'Clear reactive', BUTTON)
    wait_reactive(probe, 0, 0)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')
    type_text(probe, 'user')
    wait_reactive(probe, 4, 4)
    wait_masked(probe, 'Reactive')
    wait_reveal(probe, 1, 'Show password')
    wait_focus(probe, 'Reactive')
    calls = read_counter(probe, 'reactive calls = ')
    assert calls == 4

    # Re-enter and arm the field before a deferred external replacement fires.
    # Turning on the persistent preview first makes this cover both an eligible
    # field and an active plaintext overlay when the bound password changes.
    # The timer must not go through change; the focused field still keeps its
    # text and mask, but withdraws both reveal eligibility and the preview.
    probe.automation.request('invoke Deferred set reactive')
    calls = arm_reactive(probe, 'u')
    probe.automation.request('invoke Show password')
    wait_held(probe, 'Reactive', 'u', 'reactive replacement preview')
    assert masked(node(probe, 'Reactive'))
    wait_reactive(probe, calls, 12)  # "Programmatic": written with no change call.
    wait_focus(probe, 'Reactive')
    assert masked(node(probe, 'Reactive')), 'programmatic replacement must stay masked'
    assert_no_reveal(probe, 'Reactive')
    assert read_counter(probe, 'reactive calls = ') == calls, (
        'programmatic replacement must not call change')

    # Reactive width: WinUI requires strictly more than five 14-DIP ems.
    # Action buttons take focus, so each case explicitly refocuses and enters
    # a fresh password before checking eligibility and geometry together.
    click_node(probe, 'Narrow', BUTTON)
    wait_reactive(probe, calls, 12, width=64)
    eventually(lambda: node(probe, 'Reactive')['bounds'][2] < 70 * probe.scale,
               'Narrow did not resize Reactive')
    calls = arm_reactive(probe, 'u')
    assert_no_reveal(probe, 'Reactive')
    click_node(probe, 'Width 70', BUTTON)
    wait_reactive(probe, calls, 1, width=70)
    calls = arm_reactive(probe, 'u')
    assert_no_reveal(probe, 'Reactive')
    wait_focus(probe, 'Reactive')
    assert abs(node(probe, 'Reactive')['bounds'][2] - 70 * probe.scale) <= 3
    click_node(probe, 'Width 71', BUTTON)
    wait_reactive(probe, calls, 1, width=71)
    calls = arm_reactive(probe, 'u')
    wait_reveal(probe, 1, 'Show password')
    click_node(probe, 'Widen', BUTTON)
    wait_reactive(probe, calls, 1, width=280)
    calls = arm_reactive(probe, 'u')
    wait_reveal(probe, 1, 'Show password')
    assert abs(node(probe, 'Reactive')['bounds'][2] - 280 * probe.scale) <= 4

    # The mode props change presentation and availability immediately.
    click_node(probe, 'Hidden mode', BUTTON)
    wait_reactive(probe, calls, 1, mode='Hidden')
    assert_no_reveal(probe, 'Reactive')
    click_node(probe, 'Visible mode', BUTTON)
    wait_reactive(probe, calls, 1, mode='Visible')
    wait_plain(probe, 'Reactive', 'u')
    assert_no_reveal(probe, 'Reactive', expect_masked=False)
    click_node(probe, 'Peek mode', BUTTON)
    wait_reactive(probe, calls, 1, mode='Peek')
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')

    # Programmatic writes update the editor without calling change. Refocusing
    # a filled value still cannot reveal; only clearing and typing again can.
    click_node(probe, 'Set reactive value', BUTTON)
    wait_reactive(probe, calls, 12)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')
    calls = arm_reactive(probe, 'fresh')
    wait_reveal(probe, 1, 'Show password')

    # Disabling removes editability and reveal. Re-enable, explicitly leave
    # and re-enter, then confirm only a new user entry arms the button again.
    click_node(probe, 'Disable reactive', BUTTON)
    eventually(lambda: node(probe, 'Reactive')['enabled'] is False, 'reactive field did not disable')
    wait_reactive(probe, calls, 5, disabled=True)
    assert_no_reveal(probe, 'Reactive')
    click_node(probe, 'Enable reactive', BUTTON)
    eventually(lambda: node(probe, 'Reactive')['enabled'] is True, 'reactive field did not enable')
    wait_reactive(probe, calls, 5, disabled=False)
    click_node(probe, 'Clear reactive', BUTTON)
    wait_reactive(probe, calls, 0, disabled=False)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')
    type_text(probe, '123456')
    calls += 6
    wait_reactive(probe, calls, 6, disabled=False)
    wait_reveal(probe, 1, 'Show password')
    wait_masked(probe, 'Reactive')

    # Shorten MaxLength while seeded, then clear and type from empty. The
    # first four proposed characters call change; rejected input does not.
    click_node(probe, 'Max 4', BUTTON)
    wait_reactive(probe, calls, 6, max_length=4)
    assert_no_reveal(probe, 'Reactive')
    click_node(probe, 'Clear reactive', BUTTON)
    wait_reactive(probe, calls, 0, max_length=4)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')
    type_text(probe, '123456')
    calls += 4
    wait_reactive(probe, calls, 4, max_length=4)
    wait_reveal(probe, 1, 'Show password')
    wait_masked(probe, 'Reactive')
    wait_focus(probe, 'Reactive')

    # Blur through Unlimited, refocus the non-empty value, and append without
    # clearing: the raised limit accepts input but reveal stays unavailable.
    click_node(probe, 'Unlimited', BUTTON)
    wait_reactive(probe, calls, 4, max_length=0)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    assert_no_reveal(probe, 'Reactive')
    probe.key(0x23)  # End: append after the four-character value.
    type_text(probe, '78')
    calls += 2
    wait_reactive(probe, calls, 6)
    assert_no_reveal(probe, 'Reactive')

    # User clearing (Backspace) revokes eligibility; typing from the now
    # empty field grants it again with the raised length limit.
    for _ in range(6):
        probe.key(0x08)
        time.sleep(0.04)
    cleared = wait_readout(
        probe, r'reactive calls = (\d+), length = 0, mode = Peek, disabled = false, max = 0, width = 280')
    cleared_calls = int(cleared.group(1))
    assert cleared_calls >= calls, 'user deletions should reach the change callback'
    assert_no_reveal(probe, 'Reactive')
    wait_focus(probe, 'Reactive')
    type_text(probe, 'ok')
    wait_reactive(probe, cleared_calls + 2, 2)
    wait_reveal(probe, 1, 'Show password')
    wait_masked(probe, 'Reactive')
    wait_focus(probe, 'Reactive')

    # The headerless password editor takes its accessible name from the live
    # placeholder. Updating that prop must refresh UIA, not leave a stale name.
    click_node(probe, 'Rename placeholder', BUTTON)
    eventually(
        lambda: sum(item['role'] == 'ControlType.Edit' and item['name'] == 'Enter new passcode'
                    for item in tree(probe)) == 1,
        'headerless placeholder change did not update the editor accessible name',
    )
    assert not any(item['role'] == 'ControlType.Edit' and item['name'] == 'Type up to 8'
                   for item in tree(probe)), 'old placeholder remained an accessible name'
    assert masked(node(probe, 'Enter new passcode'))
    probe.capture('dynamic-placeholder')
    probe.snapshot('dynamic-placeholder')
    probe.capture('extended-end')
    probe.snapshot('extended-end')

def one_case(case, out):
    errors = out / f'{case}.log'
    with errors.open('w', encoding='utf-8') as log:
        with specimen(executable(), CASES[case], out, log) as probe:
            probe.capture(f'{case}-initial')
            probe.snapshot(f'{case}-initial')
            check_initial(probe, case)
            check_core(probe, case)
            if case == 'light':
                check_extended(probe)
    text = errors.read_text(encoding='utf-8', errors='replace')
    assert 'panicked at' not in text, text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'password-box')
    parser.add_argument('--case', action='append', choices=tuple(CASES),
                        help='run only this appearance (repeatable; default: all)')
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for case in args.case or tuple(CASES):
        print(f'--- {case}', flush=True)
        one_case(case, args.out)
    print('password_box specimen: ok', flush=True)


if __name__ == '__main__':
    main()
