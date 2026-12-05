"""Exercise the standalone RepeatButton specimen.

WinUI's `RepeatButton` is a `Button` in `ClickMode=Press`: the press is reported
as soon as the pointer goes down, then again after `Delay` (250 ms by default)
and every `Interval` (also 250 ms) until the pointer is released, leaves the
control, or the button is disabled. This probe measures exactly that on a
running window: the first press lands before the release, the repeats keep
coming while the pointer stays, and releasing, leaving or disabling stops them.

The counter labels are the measurement: every press adds one, so the number in
the label is the number of presses the app actually received.
"""

import argparse
import re
import subprocess
import sys
import time
from pathlib import Path

from smoke_button_specimen import near, topmost
from smoke_windows import (
    ROOT,
    Automation,
    Probe,
    capture,
    click,
    close_app,
    helpers,
    named,
    post,
    u,
)

TITLE = 'RepeatButton'
COUNTING = 'Count up'
FAST = 'Count fast'
DISABLED = 'Disabled repeat'
RESET = 'Reset'
SWITCH = 'Disable the repeat buttons'

# WinUI's `RepeatButton` keeps the default button's box: `ButtonPadding`
# (11, 5, 11, 6) around a 14 DIP label in 32 DIP.
HEIGHT = 32.0
# The library's default `Delay` and `Interval`, both WinUI's defaults.
DELAY = 0.250
INTERVAL = 0.250
# The specimen's second button: `fluent_repeat_button_with(…, 500, 100, …)`.
FAST_DELAY = 0.500
FAST_INTERVAL = 0.100

LIGHT_PAGE = (243, 243, 243)


def launch(exe, flags, log):
    app = subprocess.Popen([str(exe), *flags], stdout=subprocess.DEVNULL, stderr=log)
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


def button(probe, name):
    return one(probe, name, 'Button')


def centre(probe, node):
    left, top, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return left - ox + width // 2, top - oy + height // 2


def counts(probe):
    """Every counter in the tree, by its label: `Count up: 3`, `Count fast: 7`."""
    found = {}
    for node in tree(probe):
        name = node.get('name') or ''
        for prefix in (COUNTING, FAST):
            match = re.fullmatch(rf'{re.escape(prefix)}: (\d+)', name)
            if match:
                found[prefix] = int(match.group(1))
    return found


def count(probe, prefix):
    values = counts(probe)
    assert prefix in values, f'the {prefix!r} counter is missing from the tree: {values}'
    return values[prefix]


def count_up(probe):
    return count(probe, COUNTING)


def press_reset(probe):
    node = button(probe, RESET)
    x, y = centre(probe, node)
    ox, oy = helpers.client_origin(probe.hwnd)
    u.SetCursorPos(ox + x, oy + y)
    u.SetForegroundWindow(probe.hwnd)
    time.sleep(0.15)
    click(probe.hwnd, x, y)
    time.sleep(0.2)


def down(probe, name):
    node = button(probe, name)
    left, top, width, height = node['bounds']
    x, y = centre(probe, node)
    point = x | (y << 16)
    topmost(probe.hwnd, True)
    u.SetCursorPos(left + width // 2, top + height // 2)
    post(probe.hwnd, 0x0200, 0, point)
    post(probe.hwnd, 0x0201, 1, point)
    return node


def up(probe):
    post(probe.hwnd, 0x0202, 0, 0)
    time.sleep(0.2)


def leave(probe):
    ox, oy = helpers.client_origin(probe.hwnd)
    u.SetCursorPos(ox + 5, oy + 600)
    time.sleep(0.1)


def sample(probe, seconds, prefix=COUNTING, step=0.05):
    """Hold the pointer still and read the counter every `step` seconds."""
    series = []
    started = time.monotonic()
    while time.monotonic() - started < seconds:
        time.sleep(step)
        series.append((time.monotonic() - started, count(probe, prefix)))
    return series


def fill_at(probe, node):
    """The background inside the button's left padding, clear of the label."""
    left, top, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    image = capture(probe.hwnd, output_size=None)
    return image.getpixel(
        (left - ox + round(5.0 * probe.scale), top - oy + round(16.0 * probe.scale))
    )[:3]


def dip(probe, value):
    return value / probe.scale


def check_roles(probe):
    for name in (COUNTING, FAST, DISABLED, RESET):
        assert button(probe, name), f'{name!r} is not a button in UI Automation'
    assert not button(probe, DISABLED)['enabled'], 'the disabled repeat button is enabled'
    assert button(probe, COUNTING)['enabled'], 'the counting button reports itself disabled'


def check_box(probe):
    _, _, _, height = button(probe, COUNTING)['bounds']
    measured = dip(probe, height)
    assert abs(measured - HEIGHT) <= 1.0, (
        f'the repeat button is {measured:.1f} DIP tall, not the {HEIGHT} DIP button box'
    )


def check_first_press_is_on_the_down(probe):
    """`ClickMode=Press`: the count moves while the button is still held."""
    press_reset(probe)
    down(probe, COUNTING)
    try:
        time.sleep(0.08)
        early = count_up(probe)
    finally:
        up(probe)
    assert early == 1, f'holding the button 80 ms reported {early} presses, not 1'


def check_repeats_while_held(probe):
    press_reset(probe)
    down(probe, COUNTING)
    try:
        series = sample(probe, 1.2)
    finally:
        up(probe)
    final = series[-1][1]
    # 250 ms before the first repeat, then one every 250 ms.
    lowest = 1 + int(1.2 / INTERVAL) - 1
    assert final >= lowest, (
        f'holding 1.2 s reported {final} presses, fewer than {lowest}: '
        f'{[(round(t, 2), n) for t, n in series]}'
    )
    assert final <= 8, f'holding 1.2 s reported {final} presses, too many to be 250 ms apart'
    late = [n for t, n in series if t >= 0.5]
    assert len(set(late)) > 1, f'the count stopped moving after the first repeat: {late}'
    first_repeat = next(t for t, n in series if n >= 2)
    assert 0.2 <= first_repeat <= 0.45, (
        f'the second press arrived at {first_repeat:.2f} s, not one 250 ms delay after the press: '
        f'{[(round(t, 2), n) for t, n in series]}'
    )
    print(f'repeats: {[(round(t, 2), n) for t, n in series]}')


def check_release_stops(probe):
    press_reset(probe)
    down(probe, COUNTING)
    time.sleep(0.8)
    up(probe)
    settled = count_up(probe)
    time.sleep(0.9)
    after = count_up(probe)
    assert after == settled, f'the count kept moving after the release: {settled} then {after}'
    assert settled >= 2, f'the hold reported {settled} presses before the release, not a repeat'


def check_leaving_stops(probe):
    """WinUI stops when the pointer leaves while held (`IsPointerOver` false)."""
    press_reset(probe)
    down(probe, COUNTING)
    time.sleep(0.6)
    leave(probe)
    try:
        time.sleep(0.3)
        paused = count_up(probe)
        time.sleep(0.8)
        after = count_up(probe)
    finally:
        up(probe)
    assert after == paused, (
        f'the count kept moving after the pointer left: {paused} then {after}'
    )
    assert paused >= 2, f'leaving reported {paused} presses, fewer than a repeat'


def check_fast_interval(probe):
    press_reset(probe)
    down(probe, FAST)
    try:
        series = sample(probe, 1.2, FAST)
    finally:
        up(probe)
    final = series[-1][1]
    lowest = 1 + int((1.2 - FAST_DELAY) / FAST_INTERVAL) - 1
    assert final >= lowest, (
        f'the 500/100 button reported {final} presses in 1.2 s, fewer than {lowest}: '
        f'{[(round(t, 2), n) for t, n in series]}'
    )
    assert final <= 20, f'the 500/100 button reported {final} presses in 1.2 s, a hot loop'
    print(f'500/100: {final} presses in 1.2 s')


def check_disabled(probe):
    press_reset(probe)
    toggle = one(probe, SWITCH)
    x, y = centre(probe, toggle)
    ox, oy = helpers.client_origin(probe.hwnd)
    u.SetCursorPos(ox + x, oy + y)
    u.SetForegroundWindow(probe.hwnd)
    time.sleep(0.15)
    click(probe.hwnd, x, y)
    time.sleep(0.3)
    try:
        assert not button(probe, COUNTING)['enabled'], 'the disabled repeat button is enabled'
        down(probe, COUNTING)
        time.sleep(0.8)
        up(probe)
        after = count_up(probe)
        assert after == 0, f'a disabled repeat button still reported {after} presses'
    finally:
        click(probe.hwnd, x, y)
        time.sleep(0.3)


def check_disabled_box(probe):
    _, _, _, height = button(probe, DISABLED)['bounds']
    measured = dip(probe, height)
    assert abs(measured - HEIGHT) <= 1.0, (
        f'the disabled repeat button is {measured:.1f} DIP tall, not {HEIGHT}'
    )


def check_pressed_fill(probe):
    press_reset(probe)
    resting = fill_at(probe, button(probe, COUNTING))
    down(probe, COUNTING)
    try:
        time.sleep(0.15)
        pressed = fill_at(probe, button(probe, COUNTING))
    finally:
        up(probe)
    distance = sum(abs(a - b) for a, b in zip(resting, pressed))
    assert distance >= 3, (
        f'a held repeat button paints {pressed}, the same as its resting {resting}'
    )
    assert not near(resting, pressed, tolerance=1), 'the pressed fill equals the resting fill'


def check_keyboard(probe):
    """Space presses the focused button; the count must move without a mouse."""
    press_reset(probe)
    node = button(probe, COUNTING)
    x, y = centre(probe, node)
    ox, oy = helpers.client_origin(probe.hwnd)
    u.SetCursorPos(ox + x, oy + y)
    u.SetForegroundWindow(probe.hwnd)
    time.sleep(0.15)
    # The click focuses the button and, because the press is reported on the
    # way down, also counts one.
    click(probe.hwnd, x, y)
    time.sleep(0.25)
    focused_with_mouse = count_up(probe)
    post(probe.hwnd, 0x0100, 0x20, 0)
    try:
        time.sleep(0.7)
        held = count_up(probe)
    finally:
        post(probe.hwnd, 0x0101, 0x20, 0)
        time.sleep(0.25)
    assert held > focused_with_mouse, (
        f'holding Space reported {held} presses, the same {focused_with_mouse} as before it'
    )
    print(f'keyboard: {focused_with_mouse} presses before Space, {held} after', flush=True)


def render(flags, out, name):
    exe = ROOT / 'target' / 'debug' / 'repeat_button.exe'
    if not exe.exists():
        raise AssertionError(f'{exe} is missing; build the specimen first')
    log = out / f'{name}-stderr.txt'
    with log.open('wb') as errors:
        app, hwnd = launch(exe, flags, errors)
        automation = None
        try:
            automation = Automation(hwnd, errors)
            probe = Probe(hwnd, out, automation)
            exercise(probe, name)
            probe.capture(name)
        finally:
            try:
                if automation is not None:
                    automation.close()
            finally:
                close_app(app, hwnd)
    return f'{name}: roles, box, press-on-down, repeats, release, leaving, 500/100, disabled, keyboard passed'


def exercise(probe, name):
    check_roles(probe)
    check_box(probe)
    check_disabled_box(probe)
    check_first_press_is_on_the_down(probe)
    check_repeats_while_held(probe)
    check_release_stops(probe)
    check_leaving_stops(probe)
    check_fast_interval(probe)
    check_pressed_fill(probe)
    check_disabled(probe)
    check_keyboard(probe)
    return f'{name}: roles, box, press-on-down, repeats, release, leaving, 500/100, disabled, keyboard passed'


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--dark', action='store_true')
    parser.add_argument('--out', default=None)
    args = parser.parse_args()
    out = Path(args.out) if args.out else ROOT / 'target' / 'windows-repeat-button'
    out.mkdir(parents=True, exist_ok=True)
    flags = ['--dark'] if args.dark else []
    name = 'dark' if args.dark else 'light'
    print(render(flags, out, name))
    return 0


if __name__ == '__main__':
    sys.exit(main())
