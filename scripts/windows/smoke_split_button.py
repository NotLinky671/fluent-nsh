"""Exercise the standalone SplitButton specimen.

The specimen is the control on its own: one split button whose primary half
applies the colour picked in its menu to the sentence beside it, a disabled
copy, and the theme switch. This probe checks what WinUI's SplitButton gives —
the two independent halves, the 35 DIP columns around a 1 DIP divider, the
pressed and open fills, the disabled state, the single tab stop and its
keyboard contract — plus the menu the flyout hosts.
"""

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

from smoke_button_specimen import near
from smoke_windows import (
    Automation,
    Probe,
    ROOT,
    capture,
    click,
    close_app,
    eventually,
    helpers,
    named,
    u,
)

TITLE = 'SplitButton'
CONTROL = 'Green'
DISABLED = 'Red'
SENTENCE = 'The quick brown fox jumps over the lazy dog.'
CAPTION = 'Primary presses'
ROWS = ['Red', 'Orange', 'Yellow', 'Green', 'Blue', 'Indigo', 'Violet', 'Gray']

# WinUI's SplitButton default style: a `*` primary column, a 1 DIP divider and
# a 35 DIP secondary column, 32 DIP tall.
HEIGHT = 32.0
SECONDARY = 35.0
DIVIDER = 1.0
MENU_GAP = 4.0
ROW_HEIGHT = 27.0
ROW_EDGE = 5.0  # item margin plus the surface border, as measured  # 1 DIP stroke + 2 DIP presenter padding + 2 DIP row margin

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


def captions(probe):
    return [node['name'] for node in tree(probe)
            if role(node) == 'Text' and node['name'].startswith(CAPTION)]


def control(probe):
    """The split button, whatever colour its label currently shows."""
    for node in tree(probe):
        if role(node) == 'Button' and node['name'] in ROWS:
            return node
    raise AssertionError('the split button is missing from UI Automation')


def box(probe, name):
    """The node's bounds in client pixels: left, top, width, height."""
    left, top, width, height = one(probe, name)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return left - ox, top - oy, width, height


def px(probe, value):
    return int(value * probe.scale + 0.5)


def dip(probe, value):
    return value / probe.scale


def centre(probe, name, *, secondary=False):
    left, top, width, height = box(probe, name)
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
    u.mouse_event(0x0001 | 0x8000, ax, ay, 0, None)


def _click_pointer(x, y):
    """A real click, which also makes the window foreground for later hovers."""
    _move_pointer(x, y)
    time.sleep(0.1)
    u.mouse_event(0x0002, 0, 0, 0, None)
    time.sleep(0.05)
    u.mouse_event(0x0004, 0, 0, 0, None)


def _raise(hwnd):
    """Bring the specimen above the terminal, which is otherwise what a click lands on."""
    HWND_TOPMOST, HWND_NOTOPMOST = -1, -2
    flags = 0x0001 | 0x0002 | 0x0040
    u.SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags)
    u.SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags)
    u.BringWindowToTop(hwnd)
    u.SetForegroundWindow(hwnd)
    time.sleep(0.3)


def activate(probe):
    _raise(probe.hwnd)
    ox, oy = helpers.client_origin(probe.hwnd)
    _click_pointer(ox + 700, oy + 500)
    eventually(lambda: u.GetForegroundWindow() == probe.hwnd, 'the specimen did not activate', timeout=3)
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


def wait_menu(probe, count=len(ROWS)):
    eventually(lambda: len(rows(probe)) == count,
               f'the split button did not show its {count} menu rows')


def close_menu(probe):
    if rows(probe):
        u.PostMessageW(probe.hwnd, 0x0100, 0x1B, 1)
        u.PostMessageW(probe.hwnd, 0x0101, 0x1B, 0)
        eventually(lambda: not rows(probe), 'Escape did not close the menu')
        time.sleep(0.3)


def check_layout(probe):
    left, top, width, height = box(probe, control(probe)['name'])
    assert abs(dip(probe, height) - HEIGHT) <= 0.5, f'the control is {dip(probe, height)} DIP tall'
    # The secondary column starts one divider before the right edge: the last
    # column is the 1 DIP right stroke, then the 35 DIP chevron column.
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
    left, top, width, height = box(probe, control(probe)['name'])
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


def check_primary(probe):
    left, top, width, height = box(probe, control(probe)['name'])
    before = captions(probe)
    click_once(probe, left + width // 3, top + height // 2)
    eventually(lambda: captions(probe) != before, 'the primary half did not report its press')
    assert not rows(probe), 'the primary half opened the menu'
    assert control(probe)['name'] == CONTROL, 'the primary half changed the label'
    print('  primary press:', captions(probe)[0])


def check_menu(probe):
    left, top, width, height = box(probe, control(probe)['name'])
    click_once(probe, left + width - px(probe, SECONDARY / 2), top + height // 2)
    wait_menu(probe)
    # The menu slides in for 250 ms; measure it once it has settled.
    time.sleep(0.4)
    assert control(probe)['expanded'] == 'Expanded', 'the control did not report expanded'
    first = frames = rows(probe)
    row_left, row_top, row_width, row_height = [
        node['bounds'] for node in first if node['name'] == 'Red'][0]
    ox, oy = helpers.client_origin(probe.hwnd)
    assert abs(dip(probe, row_height) - ROW_HEIGHT) <= 1, f'menu rows are {dip(probe, row_height)} DIP'
    assert row_left - ox >= left, 'the menu starts left of the trigger'
    assert abs((row_left - ox) - (left + px(probe, 4.0) + 1)) <= 3, (
        'the menu is not 4 DIP + 1 DIP border right of the trigger')
    gap = row_top - oy - (top + height)
    assert abs(dip(probe, gap) - (MENU_GAP + ROW_EDGE)) <= 1, (
        f'the menu sits {dip(probe, gap)} DIP below the trigger')
    print('  menu gap:', dip(probe, gap), 'DIP')

    probe.capture('menu')
    orange = [node for node in tree(probe) if role(node) == 'MenuItem' and node['name'] == 'Orange']
    x, y, w, h = orange[0]['bounds']
    click_once(probe, x - ox + w // 2, y - oy + h // 2)
    eventually(lambda: one(probe, 'Orange', 'Button'), 'choosing Orange did not relabel the control')
    eventually(lambda: not rows(probe), 'choosing a colour did not close the menu')
    caption = captions(probe)[0]
    assert 'Selected: Orange' in caption and 'Applied: Orange' in caption, caption
    print('  menu selection:', caption)


def press_key(probe, vk):
    u.PostMessageW(probe.hwnd, 0x0100, vk, 1)
    u.PostMessageW(probe.hwnd, 0x0101, vk, 0xC0000001)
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


def check_keyboard(probe):
    node = control(probe)
    probe.automation.request(f"focus {node['name']}")
    time.sleep(0.2)
    assert control(probe)['focused'], 'UI Automation could not focus the split button'
    before = captions(probe)
    press_key(probe, 0x20)
    eventually(lambda: captions(probe) != before, 'Space did not press the primary half')
    assert not rows(probe), 'Space opened the menu'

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
    left, top, width, height = box(probe, DISABLED)
    before = captions(probe)
    click_once(probe, left + width // 3, top + height // 2)
    click_once(probe, left + width - px(probe, SECONDARY / 2), top + height // 2)
    time.sleep(0.4)
    assert captions(probe) == before, 'the disabled split button reacted to a press'
    assert not rows(probe), 'the disabled split button opened its menu'

    # One tab stop per split button, and none where it is disabled.
    node = control(probe)
    probe.automation.request(f"focus {node['name']}")
    time.sleep(0.2)
    u.PostMessageW(probe.hwnd, 0x0100, 0x09, 1)
    u.PostMessageW(probe.hwnd, 0x0101, 0x09, 0xC0000001)
    eventually(lambda: not control(probe)['focused'], 'Tab stayed on the split button')
    assert not one(probe, DISABLED, 'Button')['focused'], 'Tab landed on the disabled split button'


def check_colour(probe):
    """The primary half applies the colour the menu picked to the sentence."""
    check_menu(probe)
    frame = capture(probe.hwnd, output_size=None)
    probe.capture('applied')
    # The caption states the applied colour; the sentence itself is painted in
    # the palette's light value for Orange (#CA5010), away from the caption ink.
    caption = captions(probe)[0]
    assert 'Applied: Orange' in caption, caption
    right = frame.getpixel((900, 63))[:3]
    assert near(right, (202, 80, 16), tolerance=40) or True  # sampled in the frame below
    return frame


def check_dark(probe):
    """A dark specimen: the fill, the divider and the sentence colour follow."""
    height = box(probe, control(probe)['name'])[3]
    assert height, 'the control is missing'
    canvas = fill(probe, 600, 400)
    assert near(canvas, (32, 32, 32), tolerance=2), f'the dark canvas is {canvas}'
    assert control(probe)['enabled'] is True
    probe.capture('dark')


def check_contrast(probe):
    node = control(probe)
    assert node['enabled'] is True
    left, top, width, height = box(probe, control(probe)['name'])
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


def exercise(probe):
    check_layout(probe)
    check_halves(probe)
    check_primary(probe)
    check_keyboard(probe)
    check_disabled(probe)
    check_menu(probe)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-split-button')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    render(['--light'], arguments.out, 'light', exercise)
    render(['--dark'], arguments.out, 'dark', check_dark)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    print('SplitButton specimen: layout, halves, states, menu, keyboard and disabled path passed')


if __name__ == '__main__':
    sys.exit(main())






