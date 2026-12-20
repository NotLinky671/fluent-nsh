"""Exercise the standalone ComboBox specimen.

The specimen is the ComboBox on its own: the three samples the WinUI Gallery
page shows — Colors with its swatch, Font with its preview, Font Size — and
the states the template defines: closed, open, pointer pick, keyboard pick,
Escape, dark, high contrast and reduced motion.
"""

import argparse
import ctypes as c
import sys
import time
from ctypes import wintypes
from pathlib import Path

from PIL import ImageGrab

from smoke_windows import (
    ROOT,
    specimen,
    click,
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


def render(flags, out, name, exercise_case):
    with (out / f'{name}-stderr.txt').open('w', encoding='utf-8') as errors:
        with specimen(executable(), flags, out, errors) as probe:
            exercise_case(probe)


def client_frame(probe):
    # PrintWindow on the owner omits NSH's separate popup surface.
    x, y = helpers.client_origin(probe.hwnd)
    w, h = helpers.client_size(probe.hwnd)
    return ImageGrab.grab((x, y, x + w, y + h), all_screens=True)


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
    client_frame(probe).save(probe.out / 'size-after-wheel.png')
    assert exactly(probe, '8', 'ListItem')['bounds'][1] == top, 'font sizes scrolled'
    assert exactly(probe, '72', 'ListItem')['bounds'][1] == bottom, 'font sizes scrolled'


def compact_sizes(probe):
    """Short windows scroll the rows inside the popup frame."""
    width, _ = helpers.client_size(probe.hwnd)
    assert u.SetWindowPos(probe.hwnd, None, 0, 0, width, round(455 * probe.scale),
                          0x0002 | 0x0004 | 0x0010), c.WinError()
    press(probe, SIZE)
    # A virtualized list need not expose its last row before the first scroll.
    chosen_row_overlaps(probe, SIZE, '11')
    before = exactly(probe, '11', 'ListItem')['bounds'][1]
    x, y = client_point(probe, combo(probe, SIZE)['bounds'])
    for _ in range(10):
        wheel_down(probe, x, y)
        time.sleep(0.06)
    # The popup can extend beyond the owner. Test clipping against its own viewport.
    def visible_last():
        nodes = tree(probe)
        lists = named(nodes, '', 'List')
        rows = named(nodes, '72', 'ListItem')
        if len(lists) != 1 or len(rows) != 1:
            return None
        left, top, width, height = lists[0]['bounds']
        x, y, w, h = rows[0]['bounds']
        if left <= x and x + w <= left + width and top <= y and y + h <= top + height:
            return (left, top, left + width, top + height)
        return None

    bounds = eventually(visible_last, '72 clipped after scrolling')
    assert exactly(probe, '11', 'ListItem')['bounds'][1] < before, 'list did not scroll'
    ImageGrab.grab(bounds, all_screens=True).save(probe.out / 'size-short-window.png')
    picks(probe, '72')
    wait_value(probe, SIZE, '72')
    press(probe, SIZE)
    shows(probe, '72')
    eventually(visible_last, '72 clipped after reopening')


def alt_down(hwnd):
    # Posted keys do not set the modifier state for WM_SYSKEYDOWN.
    u.SetForegroundWindow(hwnd)
    eventually(lambda: u.GetForegroundWindow() == hwnd,
               'The specimen did not get foreground focus for Alt+Down')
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


def popup_border(probe, stroke):
    """Find the stroke on all four straight edges, clear of the rounded corners."""
    chosen_row_overlaps(probe, COLORS, 'Blue')
    ox, oy = helpers.client_origin(probe.hwnd)
    left, _, width, _ = combo(probe, COLORS)['bounds']
    _, top, _, _ = exactly(probe, 'Blue', 'ListItem')['bounds']
    _, bottom, _, last_height = exactly(probe, 'Yellow', 'ListItem')['bounds']
    # The vertical inset to the first/last row is border (1), padding (4),
    # and row margin (2). UIA rounds row edges to client pixels.
    inset = 7 * probe.scale
    x0, x1 = round(left - ox), round(left + width - ox)
    y0, y1 = round(top - inset - oy), round(bottom + last_height + inset - oy)
    x = (x0 + x1) // 2
    y = round(bottom + last_height / 2 - oy)
    radius = max(2, round(probe.scale))
    edges = (
        [(i, y) for i in range(x0, x0 + radius)],
        [(i, y) for i in range(x1 - radius, x1)],
        [(x, i) for i in range(y0 - 1, y0 + radius + 1)],
        [(x, i) for i in range(y1 - radius, y1 + radius)],
    )

    def outlined_frame():
        image = client_frame(probe)
        return image if all(
            any(distance(image.getpixel(point), stroke) <= 2 for point in edge)
            for edge in edges
        ) else None

    return eventually(outlined_frame, f'Popup border {stroke} missing on one or more edges')


def pointer_and_keyboard_highlights(probe, baseline):
    """Mouse hover clears on leave, and keyboard navigation still highlights rows."""
    ox, oy = helpers.client_origin(probe.hwnd)

    def row_point(name):
        x, y, width, height = exactly(probe, name, 'ListItem')['bounds']
        return round(x + 0.8 * width - ox), round(y + height / 2 - oy)

    def move(point):
        x, y = point
        assert u.SetCursorPos(ox + x, oy + y), 'Cannot move over the popup'

    green, red, blue = [row_point(name) for name in ('Green', 'Red', 'Blue')]
    outside = (green[0] + round(100 * probe.scale), green[1])
    normal = baseline.getpixel(green)
    selected = baseline.getpixel(blue)

    def expect(point, highlighted, description):
        def has_expected_color():
            image = client_frame(probe)
            changed = distance(image.getpixel(point), normal) > 3
            return image if changed == highlighted else None
        return eventually(has_expected_color, description)

    move(green)
    image = expect(green, True, 'Green did not highlight on pointer enter')
    image.save(probe.out / 'light-hover.png')
    move(outside)
    image = expect(green, False, 'Green stayed highlighted after pointer leave')
    assert distance(image.getpixel(blue), selected) <= 2, 'Blue lost its selected fill'
    exactly(probe, 'Green', 'ListItem')
    image.save(probe.out / 'light-hover-leave.png')

    # Home and Down take the active row back to Green without changing the selection.
    key(probe.hwnd, 0x24)
    key(probe.hwnd, 0x28)
    expect(green, True, 'Down did not restore keyboard highlight on Green')
    move(red)
    expect(red, True, 'Red did not highlight when switching to the pointer')
    move(outside)
    expect(red, False, 'Red stayed highlighted after switching off the keyboard')
    key(probe.hwnd, 0x24)
    key(probe.hwnd, 0x28)
    expect(green, True, 'Down did not restore keyboard highlight after pointer leave')


def selected_pill_press(probe, appearance='light'):
    """The selected pill shrinks around its centre while the button is held."""
    bounds = exactly(probe, 'Blue', 'ListItem')['bounds']
    x, y = client_point(probe, bounds)
    pill_x = round(x - bounds[2] / 2 + 2.5 * probe.scale)
    radius = round(10 * probe.scale)
    blue = (15, 108, 189)

    def measure(image):
        rows = [py for py in range(y - radius, y + radius + 1)
                if distance(image.getpixel((pill_x, py)), blue) <= 4]
        return len(rows), (rows[0] + rows[-1]) / 2 if rows else None

    def frame_at_height(height, description):
        def matches():
            frame = client_frame(probe)
            pixels, centre = measure(frame)
            return frame if abs(pixels - height * probe.scale) <= 1.5 and abs(centre - y) <= 1.5 else None
        return eventually(matches, description)

    def pointer(message, state, position):
        px, py = position
        post(probe.hwnd, message, state, (px & 0xffff) | ((py & 0xffff) << 16))

    cursor = (x, y)
    outside = (x + round(160 * probe.scale), y)
    frame_at_height(16, 'Selected pill did not start at 16 DIP')
    previous = wintypes.POINT()
    assert u.GetCursorPos(c.byref(previous)), 'Cannot read the Windows cursor position'
    ox, oy = helpers.client_origin(probe.hwnd)
    try:
        # The window reconciles posted moves with the desktop cursor on its tracking timer.
        assert u.SetCursorPos(ox + x, oy + y), 'Cannot position the cursor over the selected row'
        pointer(0x0200, 0, cursor)
        pointer(0x0201, 1, cursor)
        try:
            held = frame_at_height(10, 'Holding the selected item did not show a 10 DIP pill')
            exactly(probe, 'Blue', 'ListItem')
            held.save(probe.out / f'{appearance}-selected-pressed.png')
            # Dragging off the item restores the pill before button-up.
            assert u.SetCursorPos(ox + outside[0], oy + outside[1]), 'Cannot drag the cursor off the row'
            pointer(0x0200, 1, outside)
            frame_at_height(16, 'The pill did not recover when the held pointer left the row')
        finally:
            pointer(0x0202, 0, outside)

        assert u.SetCursorPos(ox + x, oy + y), 'Cannot return the cursor to the selected row'
        click(probe.hwnd, *cursor)
        eventually(lambda: not named(tree(probe), 'Blue', 'ListItem'),
                   'Releasing over the selected row did not close the list')
        wait_value(probe, COLORS, 'Blue')
        key(probe.hwnd, 0x28)
        shows(probe, 'Blue')
        frame_at_height(16, 'Reopening the list left its pill shortened')
    finally:
        u.SetCursorPos(previous.x, previous.y)


def open_without_jump(probe):
    """The shadow must not move or resize the native popup after first show."""
    x, y = client_point(probe, combo(probe, COLORS)['bounds'])
    # Sample the plain canvas 3 DIP outside the 200 DIP field, beside Yellow.
    point = x + round(103 * probe.scale), y + round(108 * probe.scale)

    def brightness():
        return client_frame(probe).getpixel(point)[0]

    def popup_bounds():
        hwnd = u.GetWindow(probe.hwnd, 6)  # GW_ENABLEDPOPUP returns the owner if none.
        if not hwnd or hwnd == probe.hwnd or not u.IsWindowVisible(hwnd):
            return None
        rect = wintypes.RECT()
        assert u.GetWindowRect(hwnd, c.byref(rect)), c.WinError()
        return hwnd, rect.left, rect.top, rect.right, rect.bottom

    canvas = brightness()
    click(probe.hwnd, x, y)
    first = eventually(popup_bounds, 'Colors popup did not appear')

    def shadow_visible():
        visible = brightness() <= canvas - 4
        current = popup_bounds()
        assert current == first, f'Popup jumped during reveal: {first} -> {current}'
        return visible

    eventually(shadow_visible, 'Colors popup shadow did not fade in')


def light(probe):
    for name in (COLORS, FONT, SIZE):
        assert combo(probe, name)['role'] == 'ControlType.ComboBox'
    wait_value(probe, COLORS, 'Blue')
    wait_value(probe, FONT, 'Calibri')
    wait_value(probe, SIZE, '11')

    # The pointer: open, pick Green, and the swatch and the value follow.
    open_without_jump(probe)
    shows(probe, 'Green')
    assert any(node['name'] == 'Yellow' for node in tree(probe))
    image = popup_border(probe, (229, 229, 229))
    image.save(probe.out / 'light-open.png')
    previous = wintypes.POINT()
    assert u.GetCursorPos(c.byref(previous))
    try:
        pointer_and_keyboard_highlights(probe, image)
    finally:
        u.SetCursorPos(previous.x, previous.y)
    picks(probe, 'Green')
    wait_value(probe, COLORS, 'Green')
    pixel = client_frame(probe).getpixel(swatch(probe))[:3]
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
    client_frame(probe).save(probe.out / 'light.png')


def high_contrast(probe):
    # Take the sample well inside the row, clear of text and the selection pill.
    press(probe, COLORS)
    shows(probe, 'Green')
    image = popup_border(probe, (255, 255, 255))
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = exactly(probe, 'Green', 'ListItem')['bounds']
    point = (round(x + 0.8 * width - ox), round(y + height / 2 - oy))
    before = image.getpixel(point)
    key(probe.hwnd, 0x28)

    def highlighted_frame():
        image = client_frame(probe)
        return image if distance(image.getpixel(point), before) > 64 else None

    after = eventually(highlighted_frame, 'High contrast did not visibly highlight Green after Down')
    after.save(probe.out / 'high-contrast.png')
    key(probe.hwnd, 0x0D)
    wait_value(probe, COLORS, 'Green')

    alt_down(probe.hwnd)
    shows(probe, 'Yellow')
    alt_down(probe.hwnd)
    eventually(lambda: not named(tree(probe), 'Yellow', 'ListItem'),
               'Alt+Down did not close the popup')
    wait_value(probe, COLORS, 'Green')


def appearance(name, stroke, press_appearance=None):
    def check(probe):
        wait_value(probe, COLORS, 'Blue')
        press(probe, COLORS)
        shows(probe, 'Yellow')
        popup_border(probe, stroke).save(probe.out / f'{name}.png')
        if press_appearance:
            selected_pill_press(probe, press_appearance)
    return check


def edge_cases(probe):
    def proposals(count):
        shows(probe, f'F2: disable / Green rejected / proposals: {count}')

    wait_value(probe, 'Empty', 'No colors')
    press(probe, 'Empty')
    probe.key(0x28)
    probe.key(0x0D)
    probe.key(0x1B)
    wait_value(probe, 'Empty', 'No colors')
    proposals(0)
    wait_value(probe, COLORS, 'Pick a color')
    press(probe, COLORS)
    shows(probe, 'Cool')
    shows(probe, 'Warm')
    probe.key(0x52)  # R locates Red without editing the trigger.
    probe.key(0x0D)
    wait_value(probe, COLORS, 'Red')
    proposals(1)
    press(probe, COLORS)
    picks(probe, 'Green')
    proposals(2)
    wait_value(probe, COLORS, 'Red')
    press(probe, COLORS)
    shows(probe, 'Warm')
    probe.key(0x71)
    eventually(lambda: not combo(probe, COLORS)['enabled']
               and combo(probe, COLORS)['expanded'] == 'Collapsed'
               and not named(tree(probe), 'Green', 'ListItem'), 'disable closes list')
    wait_value(probe, COLORS, 'Red')
    proposals(2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-combo-box-specimen')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)

    render(['--light', '--edge-cases'], arguments.out, 'edge-cases', edge_cases)
    render(['--light'], arguments.out, 'light', light)
    render(['--dark'], arguments.out, 'dark', appearance('dark', (26, 26, 26)))
    render(['--high-contrast-preview'], arguments.out, 'high-contrast', high_contrast)
    render(['--light'], arguments.out, 'short-window', compact_sizes)
    render(['--light'], arguments.out, 'light-pill',
           appearance('light-pill', (229, 229, 229), press_appearance='light'))
    render(['--light', '--reduced-motion'], arguments.out, 'reduced-motion',
           appearance('reduced-motion', (229, 229, 229), press_appearance='reduced-motion'))
    print('ComboBox specimen: stable popup, pressed pill, hover, selection, keyboard, scrolling and borders passed')


if __name__ == '__main__':
    main()
