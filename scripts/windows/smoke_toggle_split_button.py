"""Exercise the standalone ToggleSplitButton specimen.

The specimen is WinUI Gallery's toggle-split-button page: a list icon button
whose primary half toggles list formatting and whose chevron half chooses
between a bulleted list and a Roman-numeral list. The probe checks the WinUI
contract this library implements: the checked accent look, the pressed-toggle
state exposed to UI Automation, one Tab stop, primary press toggling once on
release, the open flyout pressing both halves, and the menu selection applying
the chosen list style.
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

CONTROL = 'Bullets'
SWITCH = 'Dark theme'
CAPTION = 'ToggleSplitButton: '
ROWS = ['Bulleted list', 'Roman numerals list']

HEIGHT = 32.0
SECONDARY = 35.0

# ControlFillColorDefault / Secondary / Tertiary over the #F3F3F3 page.
REST = 251
HOVER = 246
PRESSED = 245
# SystemAccentColor / Secondary over the same page.
ACCENT = (0, 103, 192)
ACCENT_HOVER = (24, 117, 197)
ACCENT_PRESSED = (49, 131, 202)
ACCENT_DARK = (76, 194, 255)
# ControlStrokeColorOnAccentTertiary (#37000000) over the accent fill.
ACCENT_DIVIDER = (0, 81, 151)
ACCENT_DIVIDER_DARK = (60, 152, 200)


def executable() -> Path:
    return ROOT / 'target' / 'debug' / 'toggle_split_button.exe'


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


def control(probe, nodes=None):
    nodes = tree(probe) if nodes is None else nodes
    matches = [node for node in nodes if role(node) == 'Button' and node['name'] == CONTROL]
    assert len(matches) == 1, f'expected one ToggleSplitButton UIA node, got {matches}'
    return matches[0]


def caption(probe):
    labels = [node['name'] for node in tree(probe)
              if role(node) == 'Text' and node['name'].startswith(CAPTION)]
    assert len(labels) == 1, f'expected one state caption, got {labels}'
    return labels[0]


def click_count(probe):
    prefix = 'Primary clicks: '
    counts = [int(node['name'][len(prefix):-1]) for node in tree(probe)
              if role(node) == 'Text' and node['name'].startswith(prefix)]
    assert len(counts) == 1, f'expected one primary click counter, got {counts}'
    return counts[0]


def box(probe, name, role=None):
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
    vx, vy = u.GetSystemMetrics(76), u.GetSystemMetrics(77)
    width, height = u.GetSystemMetrics(78), u.GetSystemMetrics(79)
    ax = int((x - vx) * 65535 / max(width - 1, 1))
    ay = int((y - vy) * 65535 / max(height - 1, 1))
    u.mouse_event(0x0001 | 0x4000 | 0x8000, ax, ay, 0, None)


def _click_pointer(x, y):
    _move_pointer(x, y)
    time.sleep(0.1)
    u.mouse_event(0x0002, 0, 0, 0, None)
    time.sleep(0.05)
    u.mouse_event(0x0004, 0, 0, 0, None)


def activate(probe):
    hwnd = probe.hwnd
    flags = 0x0001 | 0x0002 | 0x0040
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
            eventually(hold, 'the control did not reach its pressed look')
    except AssertionError:
        probe.capture('press-failure')
        print(f'  pressed-look failure: foreground={u.GetForegroundWindow()} '
              f'expected window={probe.hwnd}')
        raise
    finally:
        u.mouse_event(0x0004, 0, 0, 0, None)
    time.sleep(0.2)


def click_once(probe, x, y):
    ox, oy = helpers.client_origin(probe.hwnd)
    _click_pointer(ox + x, oy + y)
    time.sleep(0.25)


def key_down(probe, vk, *, repeat=False):
    post(probe.hwnd, 0x0100, vk, 0x40000001 if repeat else 1)


def key_up(probe, vk):
    post(probe.hwnd, 0x0101, vk, 0xC0000001)


def press_key(probe, vk):
    key_down(probe, vk)
    key_up(probe, vk)
    time.sleep(0.25)


def half_points(probe):
    left, top, width, height = box(probe, CONTROL, 'Button')
    middle = top + height // 2
    return ((left + px(probe, 5.0), middle), (left + width - px(probe, 6.0), middle))


def fills(probe, points):
    shot = frame(probe)
    return tuple(shot.getpixel(point)[:3] for point in points)


def checked_divider(probe, expected):
    left, top, width, height = box(probe, CONTROL, 'Button')
    start = left + width - px(probe, SECONDARY) - px(probe, 1.5)
    shot = frame(probe)
    samples = [shot.getpixel((x, top + height // 2))[:3]
               for x in range(start, start + max(1, px(probe, 2.0)))]
    assert any(near(sample, expected, tolerance=6) for sample in samples), (
        f'the checked divider is {samples}, not the on-accent stroke over accent {expected}')


def divider_within_fill(probe):
    """The dark separator must start and stop with the fill, not the stroke band."""
    left, top, width, height = box(probe, CONTROL, 'Button')
    shot = frame(probe)
    page = shot.getpixel((left - px(probe, 8.0), top - px(probe, 8.0)))[:3]
    divider = left + width - px(probe, SECONDARY) - px(probe, 1.0)
    fill = divider - px(probe, 8.0)
    rows = range(top, top + height)

    def edge(column, reverse=False):
        ordered = list(rows)
        if reverse:
            ordered.reverse()
        return next((y for y in ordered
                     if not near(shot.getpixel((column, y))[:3], page, tolerance=8)), None)

    divider_top, fill_top = edge(divider), edge(fill)
    divider_bottom, fill_bottom = edge(divider, True), edge(fill, True)
    assert divider_top is not None and abs(divider_top - fill_top) <= 1, (
        f'the divider starts at row {divider_top}, the fill at {fill_top}')
    assert divider_bottom is not None and abs(divider_bottom - fill_bottom) <= 1, (
        f'the divider ends at row {divider_bottom}, the fill at {fill_bottom}')


def wait_state(probe, toggle, caption_text):
    def updated():
        return control(probe)['toggle'] == toggle and caption(probe) == caption_text

    try:
        eventually(updated, f'the specimen did not reach {toggle}: {caption_text}')
    except AssertionError:
        node = control(probe)
        raise AssertionError(
            f'{toggle} not reached: toggle={node.get("toggle")}, caption={caption(probe)!r}, '
            f'focused={node.get("focused")}, expanded={node.get("expanded")}') from None


def wait_menu(probe):
    def opened():
        nodes = tree(probe)
        return (control(probe, nodes)['expanded'] == 'Expanded'
                and [node['name'] for node in nodes if role(node) == 'MenuItem'] == ROWS)

    eventually(opened, 'the toggle split button did not expand with the two list styles')


def close_menu(probe):
    press_key(probe, 0x1B)

    def closed():
        nodes = tree(probe)
        node = control(probe, nodes)
        return (node['expanded'] == 'Collapsed' and node['focused']
                and not any(role(item) == 'MenuItem' for item in nodes))

    eventually(closed, 'Escape did not close the menu and restore trigger focus')


def check_layout(probe):
    left, top, width, height = box(probe, CONTROL, 'Button')
    assert abs(dip(probe, height) - HEIGHT) <= 0.5, f'the control is {dip(probe, height)} DIP tall'
    assert width >= px(probe, 70), 'the checked icon button lost its content width'
    # The primary half is accent-filled while checked, at rest.
    primary = fill(probe, left + px(probe, 5.0), top + height // 2)
    assert near(primary, ACCENT, tolerance=4), f'the checked primary is {primary}, not accent'
    checked_divider(probe, ACCENT_DIVIDER)
    divider_within_fill(probe)
    node = control(probe)
    assert node['toggle'] == 'On', f'the checked button reports toggle {node["toggle"]}'
    assert node['expanded'] == 'Collapsed', 'the button started expanded'


def check_hover_and_press(probe):
    left, top, width, height = box(probe, CONTROL, 'Button')
    middle = top + height // 2
    primary_fill = (left + px(probe, 5.0), middle)
    chevron_fill = (left + width - px(probe, 6.0), middle)
    primary = (left + width // 3, middle)
    chevron = (left + width - px(probe, SECONDARY / 2), middle)
    clear_hover(probe.hwnd)
    activate(probe)
    eventually(lambda: near(fill(probe, *primary_fill), ACCENT, tolerance=4),
               'the checked control did not rest on accent')
    hover_until(probe, primary,
                lambda: near(fill(probe, *primary_fill), ACCENT_HOVER, tolerance=4),
                'hovering the checked primary did not lighten it')
    assert near(fill(probe, *chevron_fill), ACCENT, tolerance=4), (
        'hovering the primary lit the chevron half before the flyout opened')
    hover_until(probe, chevron,
                lambda: near(fill(probe, *chevron_fill), ACCENT_HOVER, tolerance=4),
                'hovering the checked chevron did not lighten it')
    # Pressing the primary must keep the accent gradient on the checked
    # control, then toggle on release.
    press(probe, *primary,
          hold=lambda: near(fill(probe, *primary_fill), ACCENT_PRESSED, tolerance=4))
    wait_state(probe, 'Off', f'{CAPTION}unchecked, no list.')
    clear_hover(probe.hwnd)
    eventually(lambda: near(fill(probe, *primary_fill), (REST,) * 3, tolerance=3),
               'the unchecked control did not return to the standard fill')
    # Hover styles must follow the checked state: an unchecked control uses the
    # neutral hover fill, never the accent hover frozen from the checked look.
    hover_until(probe, primary,
                lambda: near(fill(probe, *primary_fill), (HOVER,) * 3, tolerance=3),
                'hovering the unchecked primary did not use the neutral hover fill')
    clear_hover(probe.hwnd)
    press(probe, *primary,
          hold=lambda: near(fill(probe, *primary_fill), (PRESSED,) * 3, tolerance=3))
    wait_state(probe, 'On', f'{CAPTION}checked, bulleted list.')
    clear_hover(probe.hwnd)
    eventually(lambda: near(fill(probe, *primary_fill), ACCENT, tolerance=4),
               'the re-checked control did not return to accent')


def check_uia(probe):
    name = CONTROL
    before = click_count(probe)
    assert before > 0, 'pointer activation did not report primary clicks'
    # WinUI's ToggleSplitButtonAutomationPeer offers ExpandCollapse + Toggle;
    # the TogglePattern replaces InvokePattern, exactly as WinUI does.
    try:
        probe.automation.request(f'invoke {name}')
    except AssertionError as error:
        assert 'unsupported pattern' in str(error).casefold(), error
    else:
        raise AssertionError('the toggle split button unexpectedly exposes InvokePattern')
    assert probe.automation.request(f'toggle {name}') is True
    wait_state(probe, 'Off', f'{CAPTION}unchecked, no list.')
    assert probe.automation.request(f'toggle {name}') is True
    wait_state(probe, 'On', f'{CAPTION}checked, bulleted list.')
    assert click_count(probe) == before, 'UIA Toggle called the primary click callback'
    assert probe.automation.request(f'expand {name}') is True
    wait_menu(probe)
    assert probe.automation.request(f'collapse {name}') is True

    def closed():
        nodes = tree(probe)
        return (control(probe, nodes)['expanded'] == 'Collapsed'
                and not any(role(node) == 'MenuItem' for node in nodes))

    eventually(closed, 'UIA Collapse did not close the menu')
    assert control(probe)['toggle'] == 'On', 'expanding or collapsing changed the checked state'


def check_menu(probe):
    left, top, width, height = box(probe, CONTROL, 'Button')
    middle = top + height // 2
    primary_fill = (left + px(probe, 5.0), middle)
    chevron_fill = (left + width - px(probe, 6.0), middle)
    click_once(probe, *centre(probe, CONTROL, secondary=True))
    wait_menu(probe)
    # WinUI paints both halves pressed while the flyout is open.
    eventually(lambda: near(fill(probe, *primary_fill), ACCENT_PRESSED, tolerance=4)
               and near(fill(probe, *chevron_fill), ACCENT_PRESSED, tolerance=4),
               'the open flyout did not press both checked halves')
    probe.capture('open')
    row_left, row_top, row_width, row_height = box(probe, 'Roman numerals list', 'MenuItem')
    click_once(probe, row_left + row_width // 2, row_top + row_height // 2)

    def applied():
        node = control(probe)
        return (node['expanded'] == 'Collapsed' and node['focused']
                and node['toggle'] == 'On'
                and caption(probe) == f'{CAPTION}checked, Roman-numeral list.')

    try:
        eventually(applied, 'choosing the Roman list did not apply it and check the button')
    except AssertionError:
        node = control(probe)
        raise AssertionError(
            f'Roman list not applied: toggle={node.get("toggle")}, caption={caption(probe)!r}, '
            f'focused={node.get("focused")}, expanded={node.get("expanded")}') from None


def check_keyboard(probe):
    clear_hover(probe.hwnd)
    name = CONTROL
    assert probe.automation.request(f'focus {name}') is True
    eventually(lambda: control(probe)['focused'], 'UI Automation could not focus the button')
    # A held Space must not toggle until release, and auto-repeat must not
    # toggle at all.
    before = click_count(probe)
    key_down(probe, 0x20)
    try:
        for _ in range(3):
            key_down(probe, 0x20, repeat=True)
            time.sleep(0.035)
        assert control(probe)['toggle'] == 'On', 'a held Space toggled before release'
        assert click_count(probe) == before, 'a held Space reported a primary click'
    finally:
        key_up(probe, 0x20)
    wait_state(probe, 'Off', f'{CAPTION}unchecked, no list.')
    assert click_count(probe) == before + 1, 'Space release must report exactly one click'
    press_key(probe, 0x20)
    wait_state(probe, 'On', f'{CAPTION}checked, Roman-numeral list.')
    press_key(probe, 0x0D)
    wait_state(probe, 'Off', f'{CAPTION}unchecked, no list.')
    press_key(probe, 0x0D)
    wait_state(probe, 'On', f'{CAPTION}checked, Roman-numeral list.')
    # F4 opens without toggling.
    u.PostMessageW(probe.hwnd, 0x0100, 0x73, 1)
    try:
        wait_menu(probe)
    finally:
        u.PostMessageW(probe.hwnd, 0x0101, 0x73, 0xC0000001)
    assert control(probe)['toggle'] == 'On', 'F4 toggled the checked state'
    close_menu(probe)


def check_divider_transition(probe):
    """Sample paired pixels during the uncheck animation, not just its endpoints."""
    assert probe.automation.request(f'focus {CONTROL}') is True
    clear_hover(probe.hwnd)
    checked_caption = caption(probe)
    left, top, width, height = box(probe, CONTROL, 'Button')
    middle = top + height // 2
    primary = (left + px(probe, 5.0), middle)
    seam = left + width - px(probe, SECONDARY)
    candidates = [(x, middle) for x in range(seam - px(probe, 3), seam + px(probe, 2))]
    pressed_divider = tuple(round(channel * (1 - 55 / 255)) for channel in ACCENT_PRESSED)

    for _ in range(3):
        key_down(probe, 0x20)
        try:
            eventually(lambda: near(fill(probe, *primary), ACCENT_PRESSED, tolerance=4),
                       'Space did not press the checked fill before sampling')
            # Find the actual separator pixel, not a neighbouring fill pixel;
            # the seam can round in either direction at fractional scale.
            shot = frame(probe)
            divider = next((point for point in candidates
                            if near(shot.getpixel(point)[:3], pressed_divider, tolerance=6)), None)
            assert divider is not None, 'could not locate the pressed on-accent divider'
        finally:
            key_up(probe, 0x20)

        samples = []
        deadline = time.monotonic() + 1.0
        while time.monotonic() < deadline:
            background, stroke = fills(probe, (primary, divider))
            # Only count frames early enough that an instant jump to the
            # neutral separator (green=222) would trip this assertion.
            if background[2] - background[0] >= 35 and background[1] <= 200:
                assert stroke[1] <= background[1] + 12, (
                    f'near-white divider flashed over blue: {stroke=}, {background=}')
                if not near(background, ACCENT_PRESSED, tolerance=5):
                    samples.append((background, stroke))
            if near(background, (REST,) * 3, tolerance=4):
                break
        else:
            raise AssertionError('the unchecked fill did not settle')

        wait_state(probe, 'Off', f'{CAPTION}unchecked, no list.')
        press_key(probe, 0x20)
        wait_state(probe, 'On', checked_caption)
        if samples:
            print(f'  divider during uncheck (fill, stroke): {samples}')
            return
    raise AssertionError('no intermediate blue fill frame observed; cannot verify the divider transition')


def check_editor_source(probe):
    editor = 'Text entry'
    assert probe.automation.request(f'focus {editor}') is True
    eventually(lambda: one(probe, editor, 'Edit')['focused'], 'could not focus the list editor')
    u.keybd_event(0x11, 0, 0, 0)
    try:
        u.keybd_event(0x41, 0, 0, 0)
        u.keybd_event(0x41, 0, 0x0002, 0)
    finally:
        u.keybd_event(0x11, 0, 0x0002, 0)
    probe.type_text('mix. notes')
    press_key(probe, 0x0D)
    probe.type_text('• literal')
    press_key(probe, 0x0D)

    def source():
        return one(probe, editor, 'Edit')['value']

    expected = 'mix. notes\n• literal\n'
    eventually(lambda: source().replace('\r\n', '\n') == expected,
               'the test editor did not accept the literal markers and trailing newline')
    original = source()
    assert probe.automation.request(f'toggle {CONTROL}') is True
    wait_state(probe, 'Off', f'{CAPTION}unchecked, no list.')
    assert source() == original, 'turning formatting off rewrote the editor'
    assert probe.automation.request(f'toggle {CONTROL}') is True
    wait_state(probe, 'On', f'{CAPTION}checked, Roman-numeral list.')
    assert source() == original, 'turning formatting on rewrote the editor'
    eventually(lambda: any(role(node) == 'Text' and node['name'].startswith('i. mix. notes')
                           for node in tree(probe)),
               'the Roman preview did not preserve the user-typed marker')

    assert probe.automation.request(f'expand {CONTROL}') is True
    wait_menu(probe)
    left, top, width, height = box(probe, 'Bulleted list', 'MenuItem')
    click_once(probe, left + width // 2, top + height // 2)
    wait_state(probe, 'On', f'{CAPTION}checked, bulleted list.')
    assert source() == original, 'choosing a list style rewrote the editor'
    eventually(lambda: any(role(node) == 'Text' and node['name'].startswith('• mix. notes')
                           for node in tree(probe)),
               'the bullet preview did not preserve the user-typed marker')


def check_dark(probe):
    canvas = fill(probe, 600, 400)
    assert near(canvas, (32, 32, 32), tolerance=2), f'the dark canvas is {canvas}'
    left, top, width, height = box(probe, CONTROL, 'Button')
    primary = fill(probe, left + px(probe, 5.0), top + height // 2)
    assert near(primary, ACCENT_DARK, tolerance=4), f'the dark checked fill is {primary}'
    checked_divider(probe, ACCENT_DIVIDER_DARK)
    probe.capture('dark')


def check_contrast(probe):
    left, top, width, height = box(probe, CONTROL, 'Button')
    border = fill(probe, left + width // 2, top + 1)
    assert max(border) <= 160 or min(border) >= 240, f'the high-contrast stroke is {border}'
    checked_divider(probe, (255, 255, 255))
    probe.capture('contrast')
    activate(probe)
    points = half_points(probe)
    icons = (centre(probe, CONTROL), centre(probe, CONTROL, secondary=True))
    black, white = (0, 0, 0), (255, 255, 255)

    def visible(index, background, foreground):
        shot = frame(probe)
        if not near(shot.getpixel(points[index])[:3], background, tolerance=4):
            return False
        x, y = icons[index]
        radius = px(probe, 7)
        return sum(near(shot.getpixel((sx, sy))[:3], foreground, tolerance=40)
                   for sy in range(y - radius, y + radius)
                   for sx in range(x - radius, x + radius)) >= 4

    for index, icon in enumerate(icons):
        hover_until(probe, icon, lambda: visible(index, white, black),
                    f'high-contrast hover lost the glyph in half {index}')
    clear_hover(probe.hwnd)
    assert probe.automation.request(f'focus {CONTROL}') is True
    key_down(probe, 0x20)
    try:
        for index in range(2):
            eventually(lambda: visible(index, black, white),
                       f'high-contrast Space hold lost the glyph in half {index}')
        probe.capture('contrast-space-held')
    finally:
        key_up(probe, 0x20)


def exercise(probe):
    check_layout(probe)
    check_hover_and_press(probe)
    check_uia(probe)
    check_menu(probe)
    check_keyboard(probe)
    check_divider_transition(probe)
    probe.capture('applied')
    check_editor_source(probe)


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


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path,
                        default=ROOT / 'target' / 'windows-toggle-split-button')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    render(['--light'], arguments.out, 'light', exercise)
    render(['--dark'], arguments.out, 'dark', check_dark)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    print('ToggleSplitButton specimen: layout, accent look, toggle, menu, keyboard and UIA passed')


if __name__ == '__main__':
    sys.exit(main())
