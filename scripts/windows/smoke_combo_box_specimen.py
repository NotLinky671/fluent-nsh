"""Exercise the standalone ComboBox specimen.

The specimen is the ComboBox on its own: the three samples the WinUI Gallery
page shows — Colors with its swatch, Font with its preview, Font Size — and
the states the template defines: closed, open, pointer pick, keyboard pick,
Escape, dark, high contrast and reduced motion.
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
    close_app,
    eventually,
    helpers,
    key,
    named,
    post,
    u,
)

COLORS = 'Colors'
FONT = 'Font'
SIZE = 'Font Size'


def executable() -> Path:
    name = 'combo_box.exe' if sys.platform.startswith('win') else 'combo_box'
    return ROOT / 'target' / 'debug' / name


def launch(flags, errors):
    app = subprocess.Popen([str(executable()), *flags], stdout=subprocess.DEVNULL, stderr=errors)
    hwnd = None
    for _ in range(200):
        if app.poll() is not None:
            raise AssertionError(f'the specimen exited with {app.returncode}')
        try:
            hwnd = helpers.find_window(app.pid)
            break
        except RuntimeError:
            time.sleep(0.05)
    if hwnd is None:
        app.kill()
        raise AssertionError('the specimen never showed a window')
    time.sleep(0.8)
    return app, hwnd


def render(flags, out, name, exercise_case):
    with (out / f'{name}-stderr.txt').open('w', encoding='utf-8') as errors:
        app, hwnd = launch(flags, errors)
        automation = Automation(hwnd, errors)
        probe = Probe(hwnd, out, automation)
        try:
            exercise_case(probe)
        finally:
            try:
                automation.close()
            finally:
                close_app(app, hwnd)


def tree(probe):
    """The tree, retried while closing a popup churns the UIA elements."""
    last = None
    for _ in range(10):
        try:
            return probe.automation.request('tree')
        except AssertionError as error:
            last = error
            time.sleep(0.1)
    raise last


def exactly(probe, name, role=None):
    matches = named(tree(probe), name, role)
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times in UI Automation'
    return matches[0]


def combo(probe, name):
    return exactly(probe, name, 'ComboBox')


def value(probe, name):
    """The text the field shows: the chosen title, or the placeholder.

    UIA exposes the trigger as a ComboBox without a ValuePattern here, so the
    field's own Text node inside its bounds is what the user and a reader see.
    """
    left, top, width, height = combo(probe, name)['bounds']
    inside = [
        node['name']
        for node in tree(probe)
        if node['role'] == 'ControlType.Text'
        and left <= node['bounds'][0] and node['bounds'][0] + node['bounds'][2] <= left + width
        and top <= node['bounds'][1] and node['bounds'][1] + node['bounds'][3] <= top + height
    ]
    assert len(inside) == 1, f'{name!r} shows {inside!r}'
    return inside[0]


def client_point(probe, bounds):
    left, top, width, height = bounds
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left + width / 2 - ox), round(top + height / 2 - oy)


def press(probe, name):
    click(probe.hwnd, *client_point(probe, combo(probe, name)['bounds']))


def shows(probe, text):
    eventually(
        lambda: any(node['name'] == text for node in tree(probe)),
        f'{text!r} never appeared',
    )


def picks(probe, text):
    shows(probe, text)
    click(probe.hwnd, *client_point(probe, exactly(probe, text)['bounds']))


def wait_value(probe, name, expected):
    eventually(
        lambda: value(probe, name) == expected,
        f'{name!r} never showed {expected!r}',
    )


def chosen_row_overlaps(probe, field, row):
    """The list centres the chosen row on its field, as WinUI does.

    `ComboBox::ArrangePopup` puts `cbY + cbHeight/2 - rowHeight/2` at the
    list's top, so the row's centre lands on the field's centre.
    """
    last = None
    for _ in range(20):
        try:
            _, top, _, height = combo(probe, field)['bounds']
            _, row_top, _, row_height = exactly(probe, row, 'ListItem')['bounds']
            field_centre = top + height / 2
            row_centre = row_top + row_height / 2
            if abs(field_centre - row_centre) <= 4:
                return
            last = (field, row, field_centre, row_centre)
        except AssertionError as error:
            last = error
        time.sleep(0.1)
    raise AssertionError(f'{field}: {row} row is not centred on its field: {last}')


def wheel_down(probe, x, y):
    ox, oy = helpers.client_origin(probe.hwnd)
    post(probe.hwnd, 0x0200, 0, (x & 0xffff) | ((y & 0xffff) << 16))
    where = ((x + ox) & 0xffff) | (((y + oy) & 0xffff) << 16)
    post(probe.hwnd, 0x020a, (-120 & 0xffff) << 16, where)


def size_list_fits(probe):
    """Fourteen 36-DIP rows fit: decorative padding must not scroll."""
    chosen_row_overlaps(probe, SIZE, '11')
    top = exactly(probe, '8', 'ListItem')['bounds'][1]
    bottom = exactly(probe, '72', 'ListItem')['bounds'][1]
    wheel_down(probe, *client_point(probe, combo(probe, SIZE)['bounds']))
    time.sleep(0.14)
    capture(probe.hwnd, output_size=None).save(probe.out / 'size-after-wheel.png')
    assert exactly(probe, '8', 'ListItem')['bounds'][1] == top, 'font sizes scrolled'
    assert exactly(probe, '72', 'ListItem')['bounds'][1] == bottom, 'font sizes scrolled'


def compact_sizes(probe):
    """Short windows scroll the rows inside the popup frame."""
    width, _ = helpers.client_size(probe.hwnd)
    assert u.SetWindowPos(probe.hwnd, None, 0, 0, width, round(455 * probe.scale),
                          0x0002 | 0x0004 | 0x0010), c.WinError()
    press(probe, SIZE)
    shows(probe, '72')
    time.sleep(0.45)
    before = exactly(probe, '72', 'ListItem')['bounds'][1]
    x, y = client_point(probe, combo(probe, SIZE)['bounds'])
    for _ in range(10):
        wheel_down(probe, x, y)
        time.sleep(0.06)
    last = exactly(probe, '72', 'ListItem')['bounds']
    _, oy = helpers.client_origin(probe.hwnd)
    _, height = helpers.client_size(probe.hwnd)
    assert last[1] < before and 0 <= last[1] - oy <= height - last[3], (before, last, height)
    capture(probe.hwnd, output_size=None).save(probe.out / 'size-short-window.png')
    picks(probe, '72')
    wait_value(probe, SIZE, '72')
    press(probe, SIZE)
    shows(probe, '72')
    last = exactly(probe, '72', 'ListItem')['bounds']
    assert 0 <= last[1] - oy <= height - last[3], (last, height)


def alt_down():
    # Posted keys do not set the modifier state for WM_SYSKEYDOWN.
    u.keybd_event(0x12, 0, 0, 0)
    u.keybd_event(0x28, 0, 0, 0)
    time.sleep(0.1)
    u.keybd_event(0x28, 0, 0x0002, 0)
    u.keybd_event(0x12, 0, 0x0002, 0)


def swatch(probe):
    """The 100 x 30 colour block under the Colors field, in client pixels."""
    left, top, _, _ = combo(probe, COLORS)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return (round(left + 50 * probe.scale - ox),
            round(top + (32 + 8 + 15) * probe.scale - oy))


def distance(a, b):
    return max(abs(a[0] - b[0]), abs(a[1] - b[1]), abs(a[2] - b[2]))


def light(probe):
    for name in (COLORS, FONT, SIZE):
        assert combo(probe, name)['role'] == 'ControlType.ComboBox'
    wait_value(probe, COLORS, 'Blue')
    wait_value(probe, FONT, 'Calibri')
    wait_value(probe, SIZE, '11')

    # The pointer: open, pick Green, and the swatch and the value follow.
    press(probe, COLORS)
    shows(probe, 'Green')
    assert any(node['name'] == 'Yellow' for node in tree(probe))
    chosen_row_overlaps(probe, COLORS, 'Blue')
    capture(probe.hwnd, output_size=None).save(probe.out / 'light-open.png')
    picks(probe, 'Green')
    wait_value(probe, COLORS, 'Green')
    pixel = capture(probe.hwnd, output_size=None).getpixel(swatch(probe))[:3]
    assert distance(pixel, (0, 128, 0)) <= 6, pixel

    # The keyboard: Down opens on the chosen row, Down moves, Enter takes it.
    key(probe.hwnd, 0x28)
    shows(probe, 'Red')
    key(probe.hwnd, 0x28)
    key(probe.hwnd, 0x0D)
    wait_value(probe, COLORS, 'Red')

    # The other samples follow their own fields.
    press(probe, FONT)
    picks(probe, 'Arial')
    wait_value(probe, FONT, 'Arial')
    press(probe, SIZE)
    size_list_fits(probe)
    picks(probe, '36')
    wait_value(probe, SIZE, '36')

    # Escape closes without changing the value.
    press(probe, COLORS)
    shows(probe, 'Yellow')
    chosen_row_overlaps(probe, COLORS, 'Red')
    key(probe.hwnd, 0x1B)
    eventually(
        lambda: not any(node['name'] == 'Yellow' for node in tree(probe)),
        'Escape left the list open',
    )
    wait_value(probe, COLORS, 'Red')
    capture(probe.hwnd, output_size=None).save(probe.out / 'light.png')


def high_contrast(probe):
    # Take the sample well inside the row, clear of text and the selection pill.
    press(probe, COLORS)
    shows(probe, 'Green')
    time.sleep(0.35)
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = exactly(probe, 'Green', 'ListItem')['bounds']
    point = (round(x + 0.8 * width - ox), round(y + height / 2 - oy))
    before = capture(probe.hwnd, output_size=None).getpixel(point)
    key(probe.hwnd, 0x28)

    def highlighted_frame():
        image = capture(probe.hwnd, output_size=None)
        return image if distance(image.getpixel(point), before) > 64 else None

    after = eventually(highlighted_frame, 'High contrast did not visibly highlight Green after Down')
    after.save(probe.out / 'high-contrast.png')
    key(probe.hwnd, 0x0D)
    wait_value(probe, COLORS, 'Green')

    alt_down()
    shows(probe, 'Yellow')
    alt_down()
    eventually(lambda: not named(tree(probe), 'Yellow', 'ListItem'),
               'Alt+Down did not close the popup')
    wait_value(probe, COLORS, 'Green')


def appearance(name):
    def check(probe):
        wait_value(probe, COLORS, 'Blue')
        press(probe, COLORS)
        shows(probe, 'Yellow')
        capture(probe.hwnd, output_size=None).save(probe.out / f'{name}.png')
    return check


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-combo-box-specimen')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)

    render(['--light'], arguments.out, 'light', light)
    render(['--dark'], arguments.out, 'dark', appearance('dark'))
    render(['--high-contrast-preview'], arguments.out, 'high-contrast', high_contrast)
    render(['--light'], arguments.out, 'short-window', compact_sizes)
    render(['--light', '--reduced-motion'], arguments.out, 'reduced-motion', appearance('reduced-motion'))
    print('ComboBox specimen: values, centred rows, pointer, keyboard, Escape and four appearances passed')


if __name__ == '__main__':
    main()
