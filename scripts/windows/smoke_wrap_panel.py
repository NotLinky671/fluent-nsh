"""Exercise the standalone WrapPanel specimen without taking the desktop.

The specimen is the WinUI docs WrapPanel example: a 132 x 132 DIP panel with
ItemSpacing and LineSpacing 4, four coloured rectangles and Horizontal /
Vertical Orientation plus None / Last ItemsStretch radio groups. The probe
runs the specimen on a private hidden desktop, uses posted window messages
for the radio groups and reads frames through PrintWindow; it never moves the
real mouse, focuses or activates the window, or captures the interactive
desktop.
"""

from __future__ import annotations

import time

from specimen_cli import run
from smoke_windows import (
    capture,
    click,
    enable_hidden_desktop,
    eventually,
    helpers,
    named,
)

BLOCKS = (
    ('Red', (255, 0, 0)),
    ('Blue', (0, 0, 255)),
    ('Green', (0, 128, 0)),
    ('Orange', (255, 165, 0)),
)
# Relative (left, top, width, height) in DIP from Red's top-left, as laid out
# by WinUI's WrapPanel UpdateRows/ArrangeOverride.
HORIZONTAL_NONE = {
    'Red': (0.0, 0.0, 44.0, 44.0),
    'Blue': (48.0, 0.0, 80.0, 44.0),
    'Green': (0.0, 48.0, 44.0, 44.0),
    'Orange': (48.0, 48.0, 60.0, 44.0),
}
HORIZONTAL_LAST = {
    **HORIZONTAL_NONE,
    # Orange has no explicit width and stretches over the remaining 84 DIP.
    'Orange': (48.0, 48.0, 84.0, 44.0),
}
VERTICAL_NONE = {
    # Relative to Red's top-left: Red is centered 18 DIP into the 80 DIP
    # column 1 (panel x = 18). Column 2 starts at panel x = 84 and is 60 DIP
    # wide, spanning past the 132 DIP panel clip: Green is centered at panel
    # x = 92 and clipped to a visible 40 DIP (panel x 92..132), and Orange's
    # 60 DIP slot is clipped to a visible 48 DIP (panel x 84..132).
    'Red': (0.0, 0.0, 44.0, 44.0),
    'Blue': (-18.0, 48.0, 80.0, 44.0),
    'Green': (74.0, 0.0, 40.0, 44.0),
    'Orange': (66.0, 48.0, 48.0, 44.0),
}
CANVAS = {'light': (243, 243, 243), 'dark': (32, 32, 32), 'contrast': (0, 0, 0)}
TOLERANCE = 2.5


def distance(a, b):
    return max(abs(int(a[i]) - int(b[i])) for i in range(3))


def exact_regions(image, target, tol=2, step=2, min_cells=4):
    """Connected regions of `target`, as exact (left, top, right, bottom) boxes."""
    width, height = image.size
    pixels = image.load()
    cells = set()
    for y in range(0, height, step):
        for x in range(0, width, step):
            if distance(pixels[x, y], target) <= tol:
                cells.add((x // step, y // step))
    boxes = []
    while cells:
        start = cells.pop()
        stack = [start]
        component = [start]
        while stack:
            cx, cy = stack.pop()
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    neighbour = (cx + dx, cy + dy)
                    if neighbour in cells:
                        cells.remove(neighbour)
                        stack.append(neighbour)
                        component.append(neighbour)
        if len(component) < min_cells:
            continue
        left = max(0, min(c[0] for c in component) * step - step)
        top = max(0, min(c[1] for c in component) * step - step)
        right = min(width, (max(c[0] for c in component) + 1) * step + step)
        bottom = min(height, (max(c[1] for c in component) + 1) * step + step)
        xs = []
        ys = []
        for y in range(top, bottom):
            for x in range(left, right):
                if distance(pixels[x, y], target) <= tol:
                    xs.append(x)
                    ys.append(y)
        if xs:
            boxes.append((min(xs), min(ys), max(xs) + 1, max(ys) + 1))
    return sorted(boxes)


def frame(probe):
    return capture(probe.hwnd, output_size=None)


def node(probe, name, role):
    matches = named(probe.automation.request('tree'), name, role)
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times in UI Automation'
    return matches[0]


def client_box(probe, item):
    ox, oy = helpers.client_origin(probe.hwnd)
    left, top, width, height = item['bounds']
    return left - ox, top - oy, width, height


def group_radio(probe, group_name, option):
    """The radio called `option` inside the named radio group."""
    group = node(probe, group_name, 'Group')
    gl, gt, gw, gh = group['bounds']
    matches = []
    for item in probe.automation.request('tree'):
        if item['role'] != 'ControlType.RadioButton' or item['name'] != option:
            continue
        left, top, width, height = item['bounds']
        cx, cy = left + width / 2, top + height / 2
        if gl <= cx <= gl + gw and gt <= cy <= gt + gh:
            matches.append(item)
    assert len(matches) == 1, (
        f'{group_name}/{option}: {len(matches)} matching radios in UI Automation')
    return matches[0]


def click_radio(probe, group_name, option):
    left, top, width, height = client_box(probe, group_radio(probe, group_name, option))
    click(probe.hwnd, round(left + width / 2), round(top + height / 2))


def assert_radio_selected(probe, group_name, option, selected):
    def matches():
        return group_radio(probe, group_name, option)['selected'] == selected

    eventually(matches, f'{group_name}/{option}: selected != {selected}', interval=0.1)


def block_boxes(probe):
    """Each rectangle as an exact (left, top, right, bottom) pixel box."""
    image = frame(probe)
    boxes = {}
    for name, color in BLOCKS:
        regions = exact_regions(image, color, tol=2)
        assert regions, f'{name}: no {color} region found'
        boxes[name] = max(
            regions, key=lambda box: (box[2] - box[0]) * (box[3] - box[1]))
    return boxes


def relative_boxes(boxes, scale):
    """Block boxes in DIP relative to the Red block's top-left."""
    red = boxes['Red']
    return {
        name: (
            (box[0] - red[0]) / scale,
            (box[1] - red[1]) / scale,
            (box[2] - box[0]) / scale,
            (box[3] - box[1]) / scale,
        )
        for name, box in boxes.items()
    }


def matches_layout(boxes, scale, expected):
    actual = relative_boxes(boxes, scale)
    return all(
        all(abs(actual[name][index] - expected[name][index]) <= TOLERANCE
            for index in range(4))
        for name in expected
    )


def assert_layout(boxes, scale, expected, label):
    actual = relative_boxes(boxes, scale)
    for name in expected:
        for index, axis in enumerate(('left', 'top', 'width', 'height')):
            want = expected[name][index]
            got = actual[name][index]
            assert abs(got - want) <= TOLERANCE, (
                f'{label}: {name} {axis} {got:.1f}, expected {want:.1f} '
                f'± {TOLERANCE:.1f} (relative boxes {actual})')


def wait_layout(probe, expected, label, timeout=3.0):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            boxes = block_boxes(probe)
        except AssertionError as error:
            last = str(error)
            time.sleep(0.04)
            continue
        last = boxes
        if matches_layout(boxes, probe.scale, expected):
            assert_layout(boxes, probe.scale, expected, label)
            return boxes
        time.sleep(0.04)
    raise AssertionError(f'{label}: layout never matched, last {last}')


def assert_gallery(probe, theme):
    image = frame(probe)
    canvas = image.getpixel((image.width - 8, 8))
    assert distance(canvas, CANVAS[theme]) <= 3, (
        f'{theme}: page canvas {canvas} != {CANVAS[theme]}')

    # Defaults: Horizontal and ItemsStretch None.
    assert_radio_selected(probe, 'Orientation', 'Horizontal', True)
    assert_radio_selected(probe, 'Orientation', 'Vertical', False)
    assert_radio_selected(probe, 'ItemsStretch', 'None', True)
    assert_radio_selected(probe, 'ItemsStretch', 'Last', False)
    boxes = wait_layout(probe, HORIZONTAL_NONE, f'{theme}: horizontal default')
    assert_layout(boxes, probe.scale, HORIZONTAL_NONE, f'{theme}: horizontal default')
    print(f'{theme}: horizontal None blocks {boxes}', flush=True)
    probe.capture(f'{theme}-horizontal-none')

    # ItemsStretch Last: Orange loses its explicit width and grows to 84 DIP.
    click_radio(probe, 'ItemsStretch', 'Last')
    assert_radio_selected(probe, 'ItemsStretch', 'Last', True)
    assert_radio_selected(probe, 'ItemsStretch', 'None', False)
    boxes = wait_layout(probe, HORIZONTAL_LAST, f'{theme}: ItemsStretch Last')
    assert_layout(boxes, probe.scale, HORIZONTAL_LAST, f'{theme}: ItemsStretch Last')
    print(f'{theme}: horizontal Last blocks {boxes}', flush=True)
    probe.capture(f'{theme}-horizontal-last')

    # Back to None, then Vertical: columns wrap and the Orange slot clips at
    # the 132 DIP panel edge (visible width 48 DIP).
    click_radio(probe, 'ItemsStretch', 'None')
    assert_radio_selected(probe, 'ItemsStretch', 'None', True)
    wait_layout(probe, HORIZONTAL_NONE, f'{theme}: restore ItemsStretch None')
    click_radio(probe, 'Orientation', 'Vertical')
    assert_radio_selected(probe, 'Orientation', 'Vertical', True)
    assert_radio_selected(probe, 'Orientation', 'Horizontal', False)
    boxes = wait_layout(probe, VERTICAL_NONE, f'{theme}: vertical')
    assert_layout(boxes, probe.scale, VERTICAL_NONE, f'{theme}: vertical')
    print(f'{theme}: vertical None blocks {boxes}', flush=True)
    probe.capture(f'{theme}-vertical-none')

    # Restore the default state.
    click_radio(probe, 'Orientation', 'Horizontal')
    assert_radio_selected(probe, 'Orientation', 'Horizontal', True)
    wait_layout(probe, HORIZONTAL_NONE, f'{theme}: restore horizontal')


def check_light(probe):
    assert_gallery(probe, 'light')


def check_dark(probe):
    assert_gallery(probe, 'dark')


def check_contrast(probe):
    assert_gallery(probe, 'contrast')


CASES = {
    'light': check_light,
    'dark': check_dark,
    'high-contrast-preview': check_contrast,
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    enable_hidden_desktop()
    run('wrap_panel', check, cases=tuple(CASES))
