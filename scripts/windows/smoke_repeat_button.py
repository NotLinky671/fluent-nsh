"""Exercise the standalone RepeatButton specimen.

WinUI's `RepeatButton` is a `Button` in `ClickMode=Press`: the press is reported
as soon as the pointer goes down, then again after `Delay` (250 ms by default)
and every `Interval` (also 250 ms) until the pointer is released, leaves the
control, or the button is disabled. This probe measures exactly that on a
running window: the first press lands before the release, the repeats keep
coming while the pointer stays, and releasing, leaving or disabling stops them.

The counter labels measure the callbacks the specimen actually received.
Pointer boundary cases use the desktop cursor (SetCursorPos) and injected
mouse button input, not posted mouse-move messages. Keyboard cases post
Win32 key messages, including the previous-key-state bit for auto-repeat;
counts measure the control's own timer, not the desktop typematic rate.
"""

import argparse
import ctypes
import re
import subprocess
import sys
import time
from contextlib import ExitStack, contextmanager
from ctypes import wintypes
from pathlib import Path

from smoke_button_specimen import near, topmost
from smoke_windows import (
    ROOT,
    Automation,
    Probe,
    capture,
    click,
    close_app,
    eventually,
    helpers,
    named,
    post,
    u,
)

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

QUIET = 3 * INTERVAL
VK_LBUTTON = 0x01
VK_TAB = 0x09
VK_ENTER = 0x0D
VK_SPACE = 0x20

u.GetCursorPos.argtypes = [ctypes.POINTER(wintypes.POINT)]
u.GetCursorPos.restype = wintypes.BOOL
u.GetForegroundWindow.restype = wintypes.HWND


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
    eventually(lambda: counts(probe) == {COUNTING: 0, FAST: 0}, 'Reset did not clear both counters')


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


def cursor_position():
    point = wintypes.POINT()
    if not u.GetCursorPos(ctypes.byref(point)):
        raise ctypes.WinError(ctypes.get_last_error())
    return point.x, point.y


def move_cursor(point):
    if not u.SetCursorPos(*point):
        raise ctypes.WinError(ctypes.get_last_error())
    assert cursor_position() == point, f'cursor did not reach {point}'


def screen_centre(node):
    left, top, width, height = node['bounds']
    return left + width // 2, top + height // 2


@contextmanager
def hold_pointer(probe, point):
    # Real Win32 button state and capture, unlike the posted clicks used in
    # the basic checks. SetCursorPos then generates ordinary desktop moves.
    topmost(probe.hwnd, True)
    u.SetForegroundWindow(probe.hwnd)
    eventually(lambda: u.GetForegroundWindow() == probe.hwnd,
               'the specimen did not take the foreground for desktop mouse input')
    assert not u.GetAsyncKeyState(VK_LBUTTON) & 0x8000, 'left mouse button is already held'
    move_cursor(point)
    u.mouse_event(0x0002, 0, 0, 0, None)  # MOUSEEVENTF_LEFTDOWN
    try:
        yield
    finally:
        u.mouse_event(0x0004, 0, 0, 0, None)  # MOUSEEVENTF_LEFTUP


def keyboard_event(probe, vk, *, down=True, repeat=False):
    scan = u.MapVirtualKeyW(vk, 0)  # MAPVK_VK_TO_VSC
    assert scan, f'no scan code for virtual key {vk:#x}'
    point = 1 | (scan << 16)
    if not down:
        point |= 0xC0000000  # previous state (30) and transition (31)
    elif repeat:
        point |= 0x40000000  # previous state: the key was already down
    post(probe.hwnd, 0x0100 if down else 0x0101, vk, point)


@contextmanager
def hold_key(probe, vk):
    keyboard_event(probe, vk)
    try:
        yield
    finally:
        keyboard_event(probe, vk, down=False)


def focus(probe, name):
    probe.automation.request('focus ' + name)
    eventually(lambda: one(probe, name)['focused'], f'{name!r} did not take keyboard focus')


def wait_for_count(probe, expected, action, prefix=COUNTING, *, timeout=2):
    return eventually(
        lambda: (current if (current := count(probe, prefix)) >= expected else None),
        f'{action}: {prefix!r} did not reach {expected}', timeout=timeout,
    )


def expect_count_stable(probe, expected, action, prefix=COUNTING, *, duration=QUIET):
    deadline = time.monotonic() + duration
    while True:
        current = count(probe, prefix)
        assert current == expected, f'{action}: {prefix!r} changed from {expected} to {current}'
        if time.monotonic() >= deadline:
            break
        time.sleep(0.025)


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


def check_pointer_bounds(probe):
    press_reset(probe)
    node = button(probe, COUNTING)
    left, _, width, _ = node['bounds']
    _, y = screen_centre(node)
    edge = max(1, round(2 * probe.scale))
    inside, outside = (left + edge, y), (left - edge, y)
    with hold_pointer(probe, inside):
        held = wait_for_count(probe, 2, 'before leaving the button')
        move_cursor(outside)
        expect_count_stable(probe, held, 'after moving ~4 DIP across the left edge')
        move_cursor(inside)
        expect_count_stable(probe, held, 'after moving back inside without releasing')
    expect_count_stable(probe, held, 'after releasing a cancelled pointer hold')
    with hold_pointer(probe, inside):
        wait_for_count(probe, held + 2, 'fresh press after the cancelled hold')

    press_reset(probe)
    start = screen_centre(node)
    end = start[0] + round(12 * probe.scale), y
    assert left < start[0] < end[0] < left + width, '12 DIP move must stay inside the button'
    with hold_pointer(probe, start):
        held = wait_for_count(probe, 2, 'before moving inside the button')
        move_cursor(end)
        wait_for_count(probe, held + 2, 'after moving 12 DIP inside the button')
    print('pointer: ~4 DIP boundary exit stopped without resuming; 12 DIP inside kept repeating')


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


def set_disabled(probe, disabled):
    if button(probe, COUNTING)['enabled'] != (not disabled):
        # The shared UIA helper has no Toggle command. TogglePattern invokes
        # the existing checkbox without clicking it or moving keyboard focus.
        script = f"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$root = [Windows.Automation.AutomationElement]::FromHandle([IntPtr]{probe.hwnd})
$condition = [Windows.Automation.PropertyCondition]::new(
    [Windows.Automation.AutomationElement]::NameProperty, '{SWITCH}')
$checkbox = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
if ($null -eq $checkbox) {{ throw 'Missing RepeatButton disable checkbox' }}
$checkbox.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
"""
        result = subprocess.run(
            ['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', script],
            capture_output=True, text=True, timeout=10, creationflags=subprocess.CREATE_NO_WINDOW,
        )
        assert result.returncode == 0, f'UI Automation Toggle failed: {result.stderr}'
    eventually(lambda: button(probe, COUNTING)['enabled'] != disabled,
               f'Count up did not become {"disabled" if disabled else "enabled"}')


def check_invoke(probe):
    press_reset(probe)
    probe.automation.request('invoke ' + COUNTING)
    wait_for_count(probe, 1, 'UI Automation Invoke')
    expect_count_stable(probe, 1, 'one UI Automation Invoke (no repeat)')

    try:
        # Use the counted button, not the permanently disabled specimen whose
        # callback is a no-op: the count would expose an erroneous invocation.
        set_disabled(probe, True)
        try:
            probe.automation.request('invoke ' + COUNTING)
        except AssertionError as error:
            message = str(error).casefold()
            assert any(text in message for text in (
                'unsupported pattern', 'not enabled', '80040200', 'disabled',
            )), f'disabled Invoke failed for an unexpected reason: {error}'
        expect_count_stable(probe, 1, 'disabled UI Automation Invoke')
    finally:
        set_disabled(probe, False)


def check_live_disable(probe):
    press_reset(probe)
    point = screen_centre(button(probe, COUNTING))
    try:
        with hold_pointer(probe, point):
            wait_for_count(probe, 2, 'pointer repeat before live disable')
            set_disabled(probe, True)
            assert cursor_position() == point, 'live disable moved the cursor off Count up'
            assert u.GetAsyncKeyState(VK_LBUTTON) & 0x8000, 'live disable released the pointer'
            held = count_up(probe)
            expect_count_stable(probe, held, 'disabled during a pointer hold')
            set_disabled(probe, False)
            expect_count_stable(probe, held, 're-enabled during the same pointer hold')
    finally:
        set_disabled(probe, False)

    press_reset(probe)
    focus(probe, COUNTING)
    try:
        with hold_key(probe, VK_ENTER):
            wait_for_count(probe, 2, 'Enter repeat before live disable')
            assert button(probe, COUNTING)['focused'], 'Count up lost focus before disable'
            # Toggle does not target focus. If disabling itself clears it,
            # live disable and resulting blur are both legitimate cancellation.
            set_disabled(probe, True)
            held = count_up(probe)
            expect_count_stable(probe, held, 'disabled during an Enter hold')
            set_disabled(probe, False)
            focus(probe, COUNTING)
            keyboard_event(probe, VK_ENTER, repeat=True)
            expect_count_stable(probe, held, 're-enabled during the same Enter hold')
    finally:
        set_disabled(probe, False)


def check_disabled_pointer(probe):
    press_reset(probe)
    try:
        set_disabled(probe, True)
        with hold_pointer(probe, screen_centre(button(probe, COUNTING))):
            expect_count_stable(probe, 0, 'pointer held on an already disabled button')
    finally:
        set_disabled(probe, False)


def check_disabled_box(probe):
    _, _, _, height = button(probe, DISABLED)['bounds']
    measured = dip(probe, height)
    assert abs(measured - HEIGHT) <= 1.0, (
        f'the disabled repeat button is {measured:.1f} DIP tall, not {HEIGHT}'
    )


def press_visual(probe, node, contrast):
    if not contrast:
        return fill_at(probe, node)
    # In the high-contrast preview the fill stays black. The glyphs change
    # from white to yellow; sample inside the label, away from the focus ring.
    left, top, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y = left - ox, top - oy
    pad = round(10 * probe.scale)
    image = capture(probe.hwnd, output_size=None)
    label = image.crop((x + pad, y + pad, x + width - pad, y + height - pad)).convert('RGB')
    colors = label.getcolors(maxcolors=label.width * label.height)
    return any(near(rgb, (255, 255, 0), tolerance=8) for _, rgb in colors)


def visual_changed(resting, pressed, contrast):
    return pressed and not resting if contrast else not near(resting, pressed, tolerance=1)


def check_pressed_visual(probe, contrast):
    press_reset(probe)
    node = button(probe, COUNTING)
    resting = press_visual(probe, node, contrast)
    with hold_pointer(probe, screen_centre(node)):
        wait_for_count(probe, 1, 'pointer down before pressed visual')
        eventually(lambda: visual_changed(resting, press_visual(probe, node, contrast), contrast),
                   'pointer hold did not paint the pressed state')

    press_reset(probe)
    focus(probe, COUNTING)
    resting = press_visual(probe, node, contrast)
    with hold_key(probe, VK_SPACE):
        wait_for_count(probe, 1, 'Space down before pressed visual')
        eventually(lambda: visual_changed(resting, press_visual(probe, node, contrast), contrast),
                   'Space hold did not paint the pressed state')
    eventually(lambda: not visual_changed(resting, press_visual(probe, node, contrast), contrast),
               'Space release did not restore the resting state')


def check_keyboard(probe):
    for vk, name in ((VK_SPACE, 'Space'), (VK_ENTER, 'Enter')):
        press_reset(probe)
        focus(probe, FAST)
        with hold_key(probe, vk):
            # Explicitly feed Windows auto-repeat messages ahead of the
            # specimen's 500 ms delay; they must not produce extra callbacks.
            for _ in range(3):
                keyboard_event(probe, vk, repeat=True)
            wait_for_count(probe, 1, f'{name} down', FAST, timeout=FAST_DELAY)
            expect_count_stable(probe, 1, f'{name} OS repeat before first timer tick', FAST,
                                duration=FAST_DELAY / 4)
            # No further keydown messages: these callbacks require its own timer.
            held = wait_for_count(probe, 3, f'{name} repeating without new key events', FAST)
        expect_count_stable(probe, held, f'after {name} keyup', FAST)
        print(f'keyboard: {name} repeated while held and stopped on keyup')


def check_keyboard_blur(probe):
    press_reset(probe)
    focus(probe, COUNTING)
    with hold_key(probe, VK_SPACE):
        wait_for_count(probe, 2, 'Space repeat before focus loss')
        keyboard_event(probe, VK_TAB)
        keyboard_event(probe, VK_TAB, down=False)
        eventually(lambda: not button(probe, COUNTING)['focused'],
                   'Tab did not move focus away from Count up')
        held = count_up(probe)
        expect_count_stable(probe, held, 'after Tab while Space is still held')
        focus(probe, COUNTING)
        keyboard_event(probe, VK_SPACE, repeat=True)
        expect_count_stable(probe, held, 'after restoring focus without a new Space press')
    expect_count_stable(probe, held, 'releasing Space after focus cancellation')


def check_mixed_keys(probe):
    press_reset(probe)
    focus(probe, FAST)
    with hold_key(probe, VK_SPACE):
        # Release the second key while the first still owns the hold.
        with hold_key(probe, VK_ENTER):
            wait_for_count(probe, 1, 'Space with competing Enter', FAST, timeout=FAST_DELAY)
            expect_count_stable(probe, 1, 'the second key must not activate', FAST,
                                duration=FAST_DELAY / 4)
        wait_for_count(probe, 3, 'Space after releasing competing Enter', FAST)

    press_reset(probe)
    focus(probe, FAST)
    with ExitStack() as owner:
        owner.enter_context(hold_key(probe, VK_ENTER))
        with hold_key(probe, VK_SPACE):
            held = wait_for_count(probe, 2, 'Enter before owner release', FAST)
            owner.close()  # Release the owning Enter before the competing Space.
            keyboard_event(probe, VK_SPACE, repeat=True)
            expect_count_stable(probe, held, 'owner released while the second key is still held', FAST)


def render(flags, out, name, exe):
    if not exe.exists():
        raise AssertionError(f'{exe} is missing; build the specimen first')
    log = out / f'{name}-stderr.txt'
    original_cursor = cursor_position()
    with log.open('wb') as errors:
        app, hwnd = launch(exe, flags, errors)
        automation = None
        try:
            automation = Automation(hwnd, errors)
            probe = Probe(hwnd, out, automation)
            summary = exercise(probe, name)
            probe.capture(name)
        finally:
            try:
                if automation is not None:
                    automation.close()
            finally:
                try:
                    close_app(app, hwnd)
                finally:
                    move_cursor(original_cursor)
    return summary


def exercise(probe, name):
    check_roles(probe)
    check_box(probe)
    check_disabled_box(probe)
    check_first_press_is_on_the_down(probe)
    check_repeats_while_held(probe)
    check_release_stops(probe)
    check_pointer_bounds(probe)
    check_fast_interval(probe)
    check_pressed_visual(probe, contrast=name == 'contrast')
    check_disabled_pointer(probe)
    check_invoke(probe)
    check_live_disable(probe)
    check_keyboard(probe)
    check_keyboard_blur(probe)
    check_mixed_keys(probe)
    return (f'{name}: roles, box, press-on-down, timing, release, pointer bounds, pressed visuals, '
            'disabled pointer, Invoke, live disable, keyboard, blur and mixed keys passed')


def main():
    parser = argparse.ArgumentParser()
    theme = parser.add_mutually_exclusive_group()
    theme.add_argument('--dark', action='store_true')
    theme.add_argument('--high-contrast-preview', action='store_true')
    parser.add_argument('--exe', type=Path, default=ROOT / 'target' / 'debug' / 'repeat_button.exe')
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-repeat-button')
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    if args.high_contrast_preview:
        flags, name = ['--light', '--high-contrast-preview'], 'contrast'
    else:
        name = 'dark' if args.dark else 'light'
        flags = ['--' + name]
    print(render(flags, args.out, name, args.exe.resolve()))
    return 0


if __name__ == '__main__':
    sys.exit(main())
