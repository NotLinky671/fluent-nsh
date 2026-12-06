"""Exercise the standalone SplitButton specimen.

The specimen is the control on its own: one split button whose primary half
applies the colour picked in its menu to the sentence beside it, a disabled
copy, and the theme switch. This probe checks what WinUI's SplitButton gives —
the two independent halves, the 35 DIP chevron column beside the divider, the
pressed and open fills, the disabled state, the single tab stop and its
keyboard contract — plus the menu the flyout hosts.
"""

import argparse
import ctypes as c
import subprocess
import sys
import time
from ctypes import wintypes as w
from pathlib import Path

from smoke_button_specimen import near
from smoke_windows import (
    Automation,
    Probe,
    ROOT,
    capture,
    close_app,
    eventually,
    helpers,
    named,
    post,
    u,
)

CONTROL = 'Green'
DISABLED = 'Red'
SWITCH = 'Dark theme'
SENTENCE = 'The quick brown fox jumps over the lazy dog.'
CAPTION = 'Primary presses: '
ROWS = ['Red', 'Orange', 'Yellow', 'Green', 'Blue', 'Indigo', 'Violet', 'Gray']
GREEN_LIGHT = (16, 124, 16)
ORANGE_LIGHT = (202, 80, 16)
ORANGE_DARK = (244, 191, 117)

# A content-sized primary column, a divider and a 35 DIP secondary column,
# 32 DIP tall. The divider is checked for presence, not pixel-exact width.
HEIGHT = 32.0
SECONDARY = 35.0
MENU_GAP = 4.0
ROW_HEIGHT = 27.0
ROW_EDGE = 5.0  # 1 DIP stroke + 2 DIP presenter padding + 2 DIP item margin

# ControlFillColorDefault / Secondary / Tertiary over the #F3F3F3 page.
REST = 251
HOVER = 246
PRESSED = 245


def executable() -> Path:
    return ROOT / 'target' / 'debug' / 'split_button.exe'


def launch(flags, log):
    app = subprocess.Popen([str(executable()), *flags], stdout=subprocess.DEVNULL, stderr=log)
    hwnd = None
    for _ in range(200):
        if app.poll() is not None:
            raise AssertionError(f'the specimen exited with {app.returncode}: {log}')
        try:
            hwnd = helpers.find_window(app.pid)
            break
        except RuntimeError:
            time.sleep(0.05)
    if hwnd is None:
        app.kill()
        raise AssertionError('the specimen never showed a window')
    time.sleep(0.6)
    return app, hwnd


def tree(probe):
    for attempt in range(5):
        try:
            return probe.automation.request('tree')
        except AssertionError:
            if attempt == 4:
                raise
            time.sleep(0.1)


def one(probe, name, role=None):
    matches = named(tree(probe), name, role)
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times in UI Automation'
    return matches[0]


def role(node):
    return node['role'].removeprefix('ControlType.')


def rows(probe):
    return [node for node in tree(probe) if role(node) == 'MenuItem']


def caption(probe, nodes=None):
    nodes = tree(probe) if nodes is None else nodes
    labels = [node['name'] for node in nodes
              if role(node) == 'Text' and node['name'].startswith(CAPTION)]
    assert len(labels) == 1, f'expected one primary-press caption, got {labels}'
    return labels[0]


def press_count(probe, nodes=None):
    return int(caption(probe, nodes).removeprefix(CAPTION).split('.', 1)[0])


def control(probe, nodes=None):
    """Exactly one enabled SplitButton node, even after its label changes."""
    nodes = tree(probe) if nodes is None else nodes
    matches = [node for node in nodes if role(node) == 'Button' and node['enabled']
               and node['name'] != SWITCH]
    assert len(matches) == 1 and matches[0]['name'] in ROWS, (
        f'expected one enabled SplitButton UIA node, got {matches}')
    return matches[0]


def assert_collapsed_with_count(probe, expected, action):
    nodes = tree(probe)
    actual = press_count(probe, nodes)
    assert actual == expected, f'{action}: expected {expected} primary presses, got {actual}'
    assert control(probe, nodes)['expanded'] == 'Collapsed', f'{action}: trigger not Collapsed'
    assert not any(role(node) == 'MenuItem' for node in nodes), f'{action}: menu opened'


def expect_idle(probe, expected, action):
    # Observe throughout a bounded interval so a queued or duplicate action
    # cannot pass just because the provider had not yet published a new tree.
    deadline = time.monotonic() + 0.25
    while True:
        assert_collapsed_with_count(probe, expected, action)
        if time.monotonic() >= deadline:
            return
        time.sleep(0.025)


def wait_for_press(probe, expected, action):
    def reached():
        actual = press_count(probe)
        assert actual <= expected, f'{action}: expected {expected} primary presses, got {actual}'
        return actual == expected

    eventually(reached, f'{action}: primary press count did not reach {expected}')
    expect_idle(probe, expected, action)


def box(probe, name, role=None):
    """The node's bounds in client pixels: left, top, width, height."""
    left, top, width, height = one(probe, name, role)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return left - ox, top - oy, width, height


def px(probe, value):
    return int(value * probe.scale + 0.5)


def dip(probe, value):
    return value / probe.scale


def centre(probe, name, *, secondary=False):
    left, top, width, height = box(probe, name, 'Button')
    x = left + width - px(probe, SECONDARY / 2) if secondary else left + width // 3
    return round(x), top + height // 2


def frame(probe):
    return capture(probe.hwnd, output_size=None)


def fill(probe, x, y):
    return frame(probe).getpixel((x, y))[:3]


def clear_hover(hwnd):
    u.SetCursorPos(2, 2)
    u.PostMessageW(hwnd, 0x0200, 0, 0xFFFF | (0xFFFF << 16))
    time.sleep(0.4)


def _move_pointer(x, y):
    """Move the system pointer, which makes Windows post a real WM_MOUSEMOVE."""
    vx, vy = u.GetSystemMetrics(76), u.GetSystemMetrics(77)
    width, height = u.GetSystemMetrics(78), u.GetSystemMetrics(79)
    ax = int((x - vx) * 65535 / max(width - 1, 1))
    ay = int((y - vy) * 65535 / max(height - 1, 1))
    u.mouse_event(0x0001 | 0x4000 | 0x8000, ax, ay, 0, None)  # MOVE | VIRTUALDESK | ABSOLUTE


def _click_pointer(x, y):
    """A real click, which also makes the window foreground for later hovers."""
    _move_pointer(x, y)
    time.sleep(0.1)
    u.mouse_event(0x0002, 0, 0, 0, None)
    time.sleep(0.05)
    u.mouse_event(0x0004, 0, 0, 0, None)


def activate(probe):
    # Keep the transient specimen above the terminal for the whole probe, so
    # a real click cannot land on the terminal when foreground promotion races.
    hwnd = probe.hwnd
    flags = 0x0001 | 0x0002 | 0x0040  # NOSIZE | NOMOVE | SHOWWINDOW
    set_window_pos = helpers.user32.SetWindowPos
    set_window_pos.argtypes = (w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT)
    set_window_pos.restype = w.BOOL
    if not set_window_pos(hwnd, w.HWND(-1), 0, 0, 0, 0, flags):
        raise c.WinError(c.get_last_error())
    u.BringWindowToTop(hwnd)
    u.SetForegroundWindow(hwnd)
    time.sleep(0.3)
    ox, oy = helpers.client_origin(hwnd)
    width, height = helpers.client_size(hwnd)
    _click_pointer(ox + 3 * width // 4, oy + 3 * height // 4)
    eventually(lambda: u.GetForegroundWindow() == hwnd, 'the specimen did not activate', timeout=3)
    time.sleep(0.3)


def hover(probe, x, y):
    ox, oy = helpers.client_origin(probe.hwnd)
    u.SetCursorPos(ox + x, oy + y)
    time.sleep(0.1)
    _move_pointer(ox + x, oy + y)
    time.sleep(0.2)


def hover_until(probe, point, predicate, description, attempts=3):
    """Hover can race with the window becoming active, so try it a few times."""
    for attempt in range(attempts):
        hover(probe, *point)
        try:
            eventually(predicate, description, timeout=2)
            return
        except AssertionError:
            if attempt == attempts - 1:
                raise
            time.sleep(0.3)


def press(probe, x, y, hold=None):
    hover(probe, x, y)
    time.sleep(0.15)
    u.mouse_event(0x0002, 0, 0, 0, None)
    try:
        if hold:
            eventually(lambda: hold(), 'the control did not reach its pressed look')
    finally:
        u.mouse_event(0x0004, 0, 0, 0, None)
    time.sleep(0.2)


def click_once(probe, x, y):
    # Real input: a posted WM_LBUTTONDOWN leaves GPUI's pointer bookkeeping in
    # a pressed state, and the flyout's light-dismiss overlay then closes the
    # menu as soon as it opens.
    ox, oy = helpers.client_origin(probe.hwnd)
    _click_pointer(ox + x, oy + y)
    time.sleep(0.2)


def wait_menu(probe):
    def opened():
        nodes = tree(probe)
        return (control(probe, nodes)['expanded'] == 'Expanded'
                and [node['name'] for node in nodes if role(node) == 'MenuItem'] == ROWS)

    eventually(opened, 'the split button did not expand with the eight colour rows')


def wait_closed_and_focused(probe, action):
    def restored():
        nodes = tree(probe)
        node = control(probe, nodes)
        return (node['expanded'] == 'Collapsed' and node['focused']
                and not any(role(node) == 'MenuItem' for node in nodes))

    eventually(restored, f'{action}: did not close the menu and restore trigger focus')


def close_menu(probe):
    press_key(probe, 0x1B)
    wait_closed_and_focused(probe, 'Escape')


def check_layout(probe):
    left, top, width, height = box(probe, control(probe)['name'], 'Button')
    assert abs(dip(probe, height) - HEIGHT) <= 0.5, f'the control is {dip(probe, height)} DIP tall'
    # Sample immediately to the left of the chevron column (which includes
    # the right stroke). The divider can cover fractional physical pixels.
    divider_x = left + width - 1 - px(probe, SECONDARY)
    divider = fill(probe, divider_x, top + height // 2)
    assert max(divider) - min(divider) <= 2, f'the divider is tinted: {divider}'
    assert 200 <= divider[0] <= 235, f'the divider is {divider}, not ControlStrokeColorDefault'
    # The right half keeps the 35 DIP column even when the label is short.
    secondary_left = divider_x + 1
    assert width - (secondary_left - left) >= px(probe, SECONDARY) - 1, (
        'the chevron column is narrower than 35 DIP')
    # The elevation stroke: a soft top edge and a strong bottom one.
    top_edge = fill(probe, left + width // 2, top + 1)
    bottom_edge = fill(probe, left + width // 2, top + height - 2)
    assert top_edge[0] > bottom_edge[0] + 2, (
        f'the control lost its elevation stroke: {top_edge} / {bottom_edge}')


def check_halves(probe):
    """Each half hovers and presses on its own; the open menu paints both."""
    left, top, width, height = box(probe, control(probe)['name'], 'Button')
    middle = top + height // 2
    # Fill samples sit in the padding bands, clear of the label and the glyph.
    primary_fill = (left + px(probe, 5.0), middle)
    chevron_fill = (left + width - px(probe, 6.0), middle)
    primary = (left + width // 3, middle)
    chevron = (left + width - px(probe, SECONDARY / 2), middle)

    clear_hover(probe.hwnd)
    # Windows only routes hover to an active window; a click on the empty page
    # makes the specimen the foreground window for the pointer checks below.
    activate(probe)
    eventually(lambda: fill(probe, *primary_fill)[0] == REST, 'the control did not rest')
    hover_until(probe, primary, lambda: fill(probe, *primary_fill)[0] == HOVER,
                'hovering the primary half did not light it')
    assert fill(probe, *chevron_fill)[0] == REST, 'hovering the primary half lit the chevron half'

    hover_until(probe, chevron, lambda: fill(probe, *chevron_fill)[0] == HOVER,
                'hovering the chevron half did not light it')
    assert fill(probe, *primary_fill)[0] == REST, 'hovering the chevron half lit the primary half'

    # Pressing the chevron half must not press the primary one: check it while
    # the pointer is still down, because releasing opens the menu and WinUI
    # paints both halves pressed while the flyout is open.
    press(probe, *chevron,
          hold=lambda: fill(probe, *chevron_fill)[0] == PRESSED
          and fill(probe, *primary_fill)[0] == REST)
    wait_menu(probe)

    # WinUI paints both halves pressed while the flyout is open.
    eventually(lambda: fill(probe, *primary_fill)[0] == PRESSED
               and fill(probe, *chevron_fill)[0] == PRESSED,
               'the open flyout did not press both halves')
    probe.capture('open')
    close_menu(probe)
    eventually(lambda: fill(probe, *primary_fill)[0] == REST,
               'the control stayed pressed after closing')


def half_fill_points(probe):
    left, top, width, height = box(probe, control(probe)['name'], 'Button')
    middle = top + height // 2
    return ((left + px(probe, 5.0), middle), (left + width - px(probe, 6.0), middle))


def half_fills(probe, points):
    shot = frame(probe)
    return tuple(shot.getpixel(point)[0] for point in points)


def check_primary(probe):
    before = press_count(probe)
    click_once(probe, *centre(probe, CONTROL))
    wait_for_press(probe, before + 1, 'pointer on primary half')
    assert control(probe)['name'] == CONTROL, 'the primary half changed the label'
    print('  primary press:', caption(probe))


def check_uia(probe):
    node = control(probe)
    name = node['name']
    assert node['focusable'] and node['expanded'] == 'Collapsed', node
    before = press_count(probe)
    assert probe.automation.request(f'invoke {name}') is True
    wait_for_press(probe, before + 1, 'UIA Invoke')

    assert probe.automation.request(f'expand {name}') is True
    wait_menu(probe)
    assert press_count(probe) == before + 1, 'UIA Expand invoked the primary action'
    assert probe.automation.request(f'collapse {name}') is True
    wait_closed_and_focused(probe, 'UIA Collapse')
    expect_idle(probe, before + 1, 'UIA Collapse')


def assert_sentence_colour(probe, expected):
    # Restrict the scan to the sentence's own UIA bounds: the caption or an
    # Orange menu swatch must not satisfy this check. Look for solid glyph ink.
    left, top, width, height = box(probe, SENTENCE, 'Text')
    shot = frame(probe)
    region = (round(left), round(top), round(left + width), round(top + height))
    assert width > 0 and height > 0 and (
        0 <= region[0] < region[2] <= shot.width and 0 <= region[1] < region[3] <= shot.height
    ), f'invalid sentence bounds {region} in {shot.size}'
    crop = shot.crop(region)
    matches = sum(count for count, rgb in crop.getcolors(crop.width * crop.height)
                  if near(rgb, expected))
    assert matches >= 8, f'sentence did not render RGB {expected}: found {matches} matching pixels'


def check_menu(probe, expected_colour, *, measure=False):
    name = control(probe)['name']
    before = press_count(probe)
    left, top, _, height = box(probe, name, 'Button')
    click_once(probe, *centre(probe, name, secondary=True))
    wait_menu(probe)
    # The menu slides in for 250 ms; use stable hit and measurement bounds.
    time.sleep(0.4)
    if measure:
        row_left, row_top, _, row_height = box(probe, 'Red', 'MenuItem')
        assert abs(dip(probe, row_height) - ROW_HEIGHT) <= 1, f'menu rows are {dip(probe, row_height)} DIP'
        assert row_left >= left, 'the menu starts left of the trigger'
        assert abs(row_left - (left + px(probe, 4.0) + 1)) <= 3, (
            'the menu is not 4 DIP + 1 DIP border right of the trigger')
        gap = row_top - (top + height)
        assert abs(dip(probe, gap) - (MENU_GAP + ROW_EDGE)) <= 1, (
            f'the menu sits {dip(probe, gap)} DIP below the trigger')
        print('  menu gap:', dip(probe, gap), 'DIP')
        probe.capture('menu')

    # Move focus explicitly inside the flyout, so the next assertion proves
    # restoration rather than merely observing focus that never left the trigger.
    assert probe.automation.request('focus Orange') is True
    eventually(lambda: one(probe, 'Orange', 'MenuItem')['focused'] and not control(probe)['focused'],
               'focus did not move from the split button to the Orange menu row')
    x, y, width, height = box(probe, 'Orange', 'MenuItem')
    click_once(probe, x + width // 2, y + height // 2)
    wait_closed_and_focused(probe, 'choosing Orange')
    assert control(probe)['name'] == 'Orange', 'choosing Orange did not relabel the control'
    expected = f'{CAPTION}{before}. Selected: Orange. Applied: Orange.'
    assert caption(probe) == expected, caption(probe)
    assert_sentence_colour(probe, expected_colour)
    print('  menu selection:', caption(probe))


def key_down(probe, vk, *, repeat=False):
    post(probe.hwnd, 0x0100, vk, 0x40000001 if repeat else 1)


def key_up(probe, vk):
    post(probe.hwnd, 0x0101, vk, 0xC0000001)


def press_key(probe, vk):
    key_down(probe, vk)
    key_up(probe, vk)
    time.sleep(0.2)


def open_with_key(probe, vk, description):
    """F4/Alt+Down open on key down, so hold the key until the menu shows."""
    u.PostMessageW(probe.hwnd, 0x0100, vk, 1)
    try:
        wait_menu(probe)
    except AssertionError:
        raise AssertionError(description)
    finally:
        u.PostMessageW(probe.hwnd, 0x0101, vk, 0xC0000001)
    time.sleep(0.1)


def focus_trigger(probe):
    name = control(probe)['name']
    assert probe.automation.request(f'focus {name}') is True
    eventually(lambda: control(probe)['focused'], 'UI Automation could not focus the split button')


def check_key_hold(probe, vk, name):
    points = half_fill_points(probe)
    focus_trigger(probe)
    before = press_count(probe)
    key_down(probe, vk)
    try:
        eventually(lambda: half_fills(probe, points) == (PRESSED, PRESSED),
                   f'holding {name} did not press both halves')
        expect_idle(probe, before, f'{name} held')
        for _ in range(3):
            key_down(probe, vk, repeat=True)
            time.sleep(0.035)
        expect_idle(probe, before, f'{name} repeating')
    finally:
        key_up(probe, vk)
    wait_for_press(probe, before + 1, f'{name} release')
    eventually(lambda: half_fills(probe, points) == (REST, REST),
               f'both halves did not rest after releasing {name}')


def check_blur_cancellation(probe):
    focus_trigger(probe)
    points = half_fill_points(probe)
    before = press_count(probe)
    key_down(probe, 0x20)
    try:
        eventually(lambda: half_fills(probe, points) == (PRESSED, PRESSED),
                   'Space did not arm the trigger before blur')
        assert probe.automation.request(f'focus {SWITCH}') is True
        eventually(lambda: one(probe, SWITCH)['focused'] and not control(probe)['focused'],
                   'focus did not leave the held split button')
        eventually(lambda: half_fills(probe, points) == (REST, REST),
                   'the split button stayed pressed after blur')
        # Return focus before key-up so stale state cannot hide just because
        # another control would receive the release.
        focus_trigger(probe)
        expect_idle(probe, before, 'Space refocused while still held')
    finally:
        key_up(probe, 0x20)
    expect_idle(probe, before, 'Space released after blur and refocus')


def check_keyboard(probe):
    clear_hover(probe.hwnd)
    check_key_hold(probe, 0x0D, 'Enter')
    check_key_hold(probe, 0x20, 'Space')
    check_blur_cancellation(probe)

    # F4 is reserved only without Ctrl (the real chord carries modifiers).
    before = press_count(probe)
    for modifier in (0x11, 0x10):  # Ctrl, Shift
        u.keybd_event(modifier, 0, 0, 0)
        try:
            u.keybd_event(0x73, 0, 0, 0)
            try:
                expect_idle(probe, before, f'modified F4 ({modifier:#x})')
            finally:
                u.keybd_event(0x73, 0, 0x0002, 0)
        finally:
            u.keybd_event(modifier, 0, 0x0002, 0)

    # F4 is WinUI's open shortcut for a split button.
    open_with_key(probe, 0x73, 'F4 did not open the menu')
    assert control(probe)['expanded'] == 'Expanded', 'F4 did not report expanded'
    close_menu(probe)
    assert not rows(probe), 'Escape did not close the F4 menu'

    # Alt+Down is WinUI's second open shortcut.
    # Posted keys carry no ALT context, so the wrapper cannot see the modifier;
    # press the real chord, which sets it.
    u.keybd_event(0x12, 0, 0, 0)
    u.keybd_event(0x28, 0, 0, 0)
    time.sleep(0.1)
    u.keybd_event(0x28, 0, 0x0002, 0)
    u.keybd_event(0x12, 0, 0x0002, 0)
    wait_menu(probe)
    close_menu(probe)


def check_disabled(probe):
    node = one(probe, DISABLED, 'Button')
    assert node['enabled'] is False, 'the disabled split button reports enabled'
    before = press_count(probe)
    saved_caption = caption(probe)
    click_once(probe, *centre(probe, DISABLED))
    expect_idle(probe, before, 'pointer on disabled primary half')
    click_once(probe, *centre(probe, DISABLED, secondary=True))
    expect_idle(probe, before, 'pointer on disabled secondary half')

    for action in ('invoke', 'expand', 'collapse'):
        try:
            probe.automation.request(f'{action} {DISABLED}')
        except AssertionError as error:
            # Either the provider omits this disabled pattern, or the pattern
            # exists and its operation reports that the element is not enabled.
            detail = str(error).casefold()
            # Windows PowerShell may omit the localized COM error message.
            empty_com_error = f'exception calling "{action}" with "0" argument(s): ""'
            assert detail == empty_com_error or any(
                text in detail for text in ('unsupported pattern', 'not supported', 'not enabled')
            ), f'disabled UIA {action} failed unexpectedly: {error}'
        else:
            raise AssertionError(f'disabled UIA {action} unexpectedly succeeded')
        expect_idle(probe, before, f'disabled UIA {action}')
    assert caption(probe) == saved_caption

    # One tab stop per split button, and none where it is disabled.
    focus_trigger(probe)
    press_key(probe, 0x09)
    eventually(lambda: one(probe, SWITCH)['focused'], 'Tab did not reach the theme switch')
    assert not control(probe)['focused'], 'Tab stayed on the split button'
    assert not one(probe, DISABLED, 'Button')['focused'], 'Tab landed on the disabled split button'


def check_dark(probe):
    """A dark specimen: the fill, the divider and the sentence colour follow."""
    height = box(probe, control(probe)['name'], 'Button')[3]
    assert height, 'the control is missing'
    canvas = fill(probe, 600, 400)
    assert near(canvas, (32, 32, 32), tolerance=2), f'the dark canvas is {canvas}'
    assert control(probe)['enabled'] is True
    activate(probe)
    check_menu(probe, ORANGE_DARK)
    probe.capture('dark')


def check_contrast(probe):
    node = control(probe)
    assert node['enabled'] is True
    left, top, width, height = box(probe, control(probe)['name'], 'Button')
    border = fill(probe, left + width // 2, top + 1)
    # The 1 DIP stroke covers 1.5 px at 150%, so a sampled pixel can be
    # partly filled: require a dark stroke, not an exact black.
    assert max(border) <= 160, f'the high-contrast stroke is {border}'
    probe.capture('contrast')


def render(flags, out, name, exercise):
    log = out / f'{name}-stderr.txt'
    with log.open('wb') as errors:
        app, hwnd = launch(flags, errors)
        automation = None
        try:
            automation = Automation(hwnd, errors)
            probe = Probe(hwnd, out, automation)
            exercise(probe)
        finally:
            try:
                if automation is not None:
                    automation.close()
            finally:
                close_app(app, hwnd)


class PointerInfo(c.Structure):
    _fields_ = [
        ('pointer_type', w.UINT), ('pointer_id', w.UINT), ('frame_id', w.UINT),
        ('flags', w.UINT), ('source_device', w.HANDLE), ('target', w.HWND),
        ('pixel', w.POINT), ('himetric', w.POINT),
        ('pixel_raw', w.POINT), ('himetric_raw', w.POINT),
        ('time', w.DWORD), ('history_count', w.UINT), ('input_data', c.c_int32),
        ('key_states', w.DWORD), ('performance_count', c.c_uint64), ('button_change', w.UINT),
    ]


class PointerTouchInfo(c.Structure):
    _fields_ = [
        ('pointer', PointerInfo), ('touch_flags', w.UINT), ('touch_mask', w.UINT),
        ('contact', w.RECT), ('contact_raw', w.RECT),
        ('orientation', w.UINT), ('pressure', w.UINT),
    ]


class TouchInjector:
    CONTACT = 0x0002 | 0x0004  # INRANGE | INCONTACT
    DOWN = CONTACT | 0x00010000
    UPDATE = CONTACT | 0x00020000
    UP = 0x00040000

    def __init__(self):
        user32 = c.WinDLL('user32', use_last_error=True)
        initialize = user32.InitializeTouchInjection
        initialize.argtypes = [w.UINT, w.DWORD]
        initialize.restype = w.BOOL
        self.inject = user32.InjectTouchInput
        self.inject.argtypes = [w.UINT, c.POINTER(PointerTouchInfo)]
        self.inject.restype = w.BOOL
        if not initialize(1, 3):  # TOUCH_FEEDBACK_NONE
            raise c.WinError(c.get_last_error())

    def send(self, point, flags):
        contact = PointerTouchInfo()
        contact.pointer.pointer_type = 2  # PT_TOUCH
        contact.pointer.pointer_id = 0
        contact.pointer.flags = flags
        x, y = point
        contact.pointer.pixel = w.POINT(x, y)
        contact.touch_mask = 0x0001  # TOUCH_MASK_CONTACTAREA
        contact.contact = w.RECT(x - 2, y - 2, x + 2, y + 2)
        if not self.inject(1, c.byref(contact)):
            error = c.WinError(c.get_last_error())
            error.add_note(f'InjectTouchInput: point={point}, flags={flags:#x}')
            raise error


def check_touch(probe):
    """Inject real WM_POINTER touch contacts, not mouse emulation or posted messages."""
    injector = TouchInjector()
    activate(probe)
    name = control(probe)['name']
    points = half_fill_points(probe)
    for secondary in (False, True):
        clear_hover(probe.hwnd)
        action = 'touch on secondary' if secondary else 'touch on primary'
        expected_fill = (REST, PRESSED) if secondary else (PRESSED, REST)
        before = press_count(probe)
        x, y = centre(probe, name, secondary=secondary)
        ox, oy = helpers.client_origin(probe.hwnd)
        point = (ox + x, oy + y)
        injector.send(point, injector.DOWN)
        try:
            # Keep sending stationary UPDATE frames past ContextMenu's 400 ms
            # long-press threshold, without releasing to obtain the UI state.
            deadline = time.monotonic() + 0.75
            while True:
                time.sleep(0.03)
                injector.send(point, injector.UPDATE)
                assert_collapsed_with_count(probe, before, f'{action} held')
                if time.monotonic() >= deadline:
                    break
            assert half_fills(probe, points) == expected_fill, (
                f'{action}: the touched half did not stay pressed by itself')
        finally:
            time.sleep(0.01)
            injector.send(point, injector.UP)
        if secondary:
            wait_menu(probe)
            assert press_count(probe) == before, 'touch on secondary invoked the primary action'
            close_menu(probe)
            expect_idle(probe, before, 'closing menu opened by touch')
        else:
            wait_for_press(probe, before + 1, 'touch on primary released')
        clear_hover(probe.hwnd)
        eventually(lambda: half_fills(probe, points) == (REST, REST),
                   f'{action}: the split button did not return to rest')


def exercise(probe, *, touch=False):
    check_layout(probe)
    check_halves(probe)
    assert_sentence_colour(probe, GREEN_LIGHT)
    check_primary(probe)
    check_uia(probe)
    check_keyboard(probe)
    check_disabled(probe)
    if touch:
        check_touch(probe)
    check_menu(probe, ORANGE_LIGHT, measure=True)
    probe.capture('applied')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-split-button')
    parser.add_argument('--touch', action='store_true',
                        help='also inject touch hold/release on the interactive Windows desktop')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    render(['--light'], arguments.out, 'light', lambda probe: exercise(probe, touch=arguments.touch))
    render(['--dark'], arguments.out, 'dark', check_dark)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    touch = ', touch' if arguments.touch else ''
    print(f'SplitButton specimen: layout, pointer{touch}, menu, keyboard, UIA and disabled paths passed')


if __name__ == '__main__':
    sys.exit(main())
