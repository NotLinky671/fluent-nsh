"""Exercise the standalone CheckBox specimen.

The specimen is the CheckBox component on its own: no gallery, no navigation,
no copy. This probe checks the states WinUI's CheckBox page shows — the two
states, the mixed state, the disabled marks, the wrapping label — plus the
twelve-state look (hover and press fills), the check's draw and erase motion,
the reduced-motion shortcut, and the light, dark and high-contrast renders.
"""

import argparse
import ctypes as c
import subprocess
import sys
import time
from pathlib import Path

from smoke_windows import (
    Automation,
    Probe,
    ROOT,
    capture,
    click,
    eventually,
    helpers,
    key,
    named,
    u,
)

TITLE = 'CheckBox'
TWO = 'Two-state checkbox'
TWO_OFF = 'Two-state checkbox is unchecked'
TWO_ON = 'Two-state checkbox is checked'
THREE = 'Three-state checkbox'
THREE_OFF = 'Three-state checkbox is Unchecked'
CYCLE = 'Cycle value'
WRAPPED = ('This is a longer checkbox label that wraps onto a second line and '
           'keeps the mark centered')
DISABLED = 'Disabled unchecked checkbox'
DISABLED_ON = 'Disabled checked checkbox'
DISABLED_MIXED = 'Disabled mixed checkbox'
MARK = 20  # `CheckBoxSize`, in DIP


def executable() -> Path:
    name = 'checkbox.exe' if sys.platform.startswith('win') else 'checkbox'
    return ROOT / 'target' / 'debug' / name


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


def exactly(probe, name, role=None):
    matches = named(probe.automation.request('tree'), name, role)
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times in UI Automation'
    return matches[0]


def node(probe, name):
    return exactly(probe, name, 'CheckBox')


def client_point(probe, name):
    left, top, width, height = exactly(probe, name)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left + width / 2 - ox), round(top + height / 2 - oy)


def press(probe, name):
    x, y = client_point(probe, name)
    click(probe.hwnd, x, y)


def shows(probe, text):
    eventually(
        lambda: any(node['name'] == text for node in probe.automation.request('tree')),
        f'{text!r} never appeared',
    )


def toggle(probe, name):
    return node(probe, name)['toggle']


def box(probe, name):
    """The 20 DIP mark, in client pixels: the row's top-left corner plus its
    vertically centered `CheckBoxSize` cell."""
    left, top, width, height = node(probe, name)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    scale = (width / 150.0)  # the label's row is 150 DIP at most; the client is 150 %
    size = round(MARK * 1.5)
    return round(left - ox), round(top - oy + (height - size) / 2), size, size


def distance(a, b):
    return max(abs(a[0] - b[0]), abs(a[1] - b[1]), abs(a[2] - b[2]))


def inside(probe, name):
    x, y, size, _ = box(probe, name)
    return x, y, size


def ink(probe, name):
    """Count the check's white pixels inside the mark.

    The empty box sits on a 2.4 % wash (237 grey on the light page) and the
    filled box on the accent, so only the ink is near white.
    """
    image = capture(probe.hwnd, output_size=None)
    x, y, size = inside(probe, name)
    data = image.crop((x + 3, y + 3, x + size - 3, y + size - 3)).tobytes()
    return sum(1 for i in range(0, len(data), 3) if min(data[i:i + 3]) >= 245)


def fill_at(probe, name):
    image = capture(probe.hwnd, output_size=None)
    x, y, size = inside(probe, name)
    return image.getpixel((x + size // 2, y + size - 5))


def canvas(probe):
    image = capture(probe.hwnd, output_size=None)
    return image.getpixel((image.width - 8, 8))


def topmost(hwnd, on):
    set_window_pos = c.windll.user32.SetWindowPos
    set_window_pos.argtypes = [
        c.c_void_p, c.c_void_p, c.c_int, c.c_int, c.c_int, c.c_int, c.c_uint,
    ]
    set_window_pos(hwnd, -1 if on else -2, 0, 0, 0, 0, 0x0001 | 0x0002)


def clear_hover(hwnd):
    u.SetCursorPos(2, 2)
    u.PostMessageW(hwnd, 0x0200, 0, 0xFFFF | (0xFFFF << 16))
    time.sleep(0.4)


def hover_and_press(probe, resting):
    """`ControlAltFillColorSecondary` on hover and `...Quaternary` on press."""
    x, y = client_point(probe, TWO)
    topmost(probe.hwnd, True)
    try:
        u.SetCursorPos(*(helpers.client_origin(probe.hwnd)[i] for i in (0, 1)))
        clear_hover(probe.hwnd)
        resting_fill = fill_at(probe, TWO)
        # The empty box already sits on `ControlAltFillColorSecondary`, a 2.4 %
        # black wash over the page; hover and press deepen it.
        assert distance(resting_fill, resting) >= 4, (
            f'the unchecked box is not tinted at rest: {resting_fill} over {resting}')
        left, top, width, height = node(probe, TWO)['bounds']
        u.SetCursorPos(left + width // 2, top + height // 2)
        time.sleep(0.25)
        hovered = fill_at(probe, TWO)
        u.mouse_event(0x0002, 0, 0, 0, None)
        time.sleep(0.08)
        pressed = capture(probe.hwnd, output_size=None)
        u.mouse_event(0x0004, 0, 0, 0, None)
        time.sleep(0.4)
        bx, by, size = inside(probe, TWO)
        pressed_fill = pressed.getpixel((bx + size // 2, by + size - 5))
        assert all(pressed_fill[i] < hovered[i] for i in range(3)), (
            f'press fill {pressed_fill} is not darker than hover {hovered}')
        assert all(hovered[i] < resting_fill[i] for i in range(3)), (
            f'hover fill {hovered} is not darker than rest {resting_fill}')
        assert toggle(probe, TWO) == 'On'
    finally:
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)
        time.sleep(0.2)
    return x


def frames_after(probe, action, count):
    action()
    out = []
    for _ in range(count):
        out.append(ink(probe, TWO))
    return out


def check_draw(probe):
    """The check draws in over 19 frames; the pixels between prove it."""
    assert toggle(probe, TWO) == 'Off', 'the draw check starts from the empty box'
    frames = frames_after(probe, lambda: press(probe, TWO), 4)
    time.sleep(0.4)
    settled = ink(probe, TWO)
    assert settled >= 20, f'the settled check paints only {settled} pixels'
    assert frames[0] < settled, f'the first frame already shows the whole check: {frames}'
    assert any(0 < count < settled for count in frames), f'no partial check appeared: {frames}'
    assert toggle(probe, TWO) == 'On'
    shows(probe, TWO_ON)


def check_erase(probe):
    """The check erases in 4 frames from its first corner."""
    assert toggle(probe, TWO) == 'On', 'the erase check starts from the check'
    full = ink(probe, TWO)
    frames = frames_after(probe, lambda: press(probe, TWO), 3)
    time.sleep(0.4)
    empty = ink(probe, TWO)
    assert empty <= 2, f'the erased box still shows {empty} ink pixels'
    assert any(count < full for count in frames), f'no frame shows a partial erase: {frames}'
    assert toggle(probe, TWO) == 'Off'
    shows(probe, TWO_OFF)


def check_mixed(probe):
    press(probe, CYCLE)
    time.sleep(0.2)
    press(probe, CYCLE)
    time.sleep(0.3)
    assert toggle(probe, THREE) == 'Indeterminate', toggle(probe, THREE)
    shows(probe, 'Three-state checkbox is Mixed')
    press(probe, THREE)
    time.sleep(0.3)
    assert toggle(probe, THREE) == 'On', 'a press on the mixed box checks it'
    shows(probe, 'Three-state checkbox is Checked')


def check_disabled(probe):
    for name, state in [(DISABLED, 'Off'), (DISABLED_ON, 'On'), (DISABLED_MIXED, 'Indeterminate')]:
        assert not node(probe, name)['enabled'], name
        press(probe, name)
        time.sleep(0.2)
        assert toggle(probe, name) == state, f'{name} changed to {toggle(probe, name)}'


def check_wrapped(probe):
    left, _, width, height = node(probe, WRAPPED)['bounds']
    assert round(width / 1.5) == 260, f'the wrapped row is {width / 1.5} DIP wide'
    assert round(height / 1.5) >= 32, height


def exercise(probe):
    resting = canvas(probe)
    check_wrapped(probe)
    hover_and_press(probe, resting)
    check_erase(probe)
    check_draw(probe)
    check_mixed(probe)
    check_disabled(probe)


def check_reduced(probe):
    """`--reduced-motion` lands the check without a draw."""
    assert toggle(probe, TWO) == 'Off'
    press(probe, TWO)
    time.sleep(0.02)  # one frame to pick the posted click up
    immediates = [ink(probe, TWO) for _ in range(3)]
    time.sleep(0.3)
    settled = ink(probe, TWO)
    assert settled >= 20, settled
    assert all(count >= settled - 4 for count in immediates), (
        f'reduced motion still drew the check in: {immediates} then {settled}')
    assert toggle(probe, TWO) == 'On'


def check_contrast(probe):
    """The high contrast dictionary: white outline, black page, `GrayText` mark."""
    image = capture(probe.hwnd, output_size=None)
    x, y, size = inside(probe, TWO)
    page = image.getpixel((x + size // 2, y + size // 2))
    assert distance(page, (0, 0, 0)) <= 6, f'the high contrast page is {page}'
    # The 1 DIP outline straddles the first two device pixels, so take the
    # brightest sample of the edge rather than one antialiased pixel.
    border = max(image.getpixel((x + i, y + size // 2)) for i in range(4))
    assert min(border) > 200, f'the unchecked outline is {border}, not ButtonText'
    dx, dy, _ = inside(probe, DISABLED_ON)
    marked = image.getpixel((dx + size // 2, dy + 6))
    assert distance(marked, (0xC0, 0xC0, 0xC0)) <= 12, (
        f'the disabled mark fill is {marked}, not GrayText')


def render(flags, out, name, exercise_case):
    log = out / f'{name}-stderr.txt'
    with log.open('w', encoding='utf-8') as errors:
        app, hwnd = launch(flags, errors)
        automation = Automation(hwnd, errors)
        probe = Probe(hwnd, out, automation)
        try:
            exercise_case(probe)
            clear_hover(hwnd)
            capture(hwnd, output_size=None).save(out / f'{name}.png')
        finally:
            automation.close()
            subprocess.run(['taskkill', '/PID', str(app.pid), '/T', '/F'],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-checkbox-specimen')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)

    render(['--light'], arguments.out, 'light', exercise)
    render(['--dark'], arguments.out, 'dark', check_wrapped)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    render(['--light', '--reduced-motion'], arguments.out, 'reduced-motion', check_reduced)
    print('CheckBox specimen: states, mixed, disabled, wrapping, fills and motion passed')


if __name__ == '__main__':
    main()
