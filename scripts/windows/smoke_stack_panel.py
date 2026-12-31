"""Exercise the standalone StackPanel specimen without taking the desktop.

The specimen is the WinUI Gallery StackPanel sample: four fixed 40 × 40
rectangles with a Horizontal / Vertical Orientation radio group and a 0..16
Spacing slider. The probe runs the specimen on a private hidden desktop, uses
posted window messages for the controls and reads frames through PrintWindow;
it never moves the real mouse, focuses or activates the window, or captures
the interactive desktop.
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
    ('Yellow', (255, 255, 0)),
)
CASE_SIZE = 40.0
VIEW_SIZE = 200.0
CENTER_OFFSET = (VIEW_SIZE - CASE_SIZE) / 2.0
DEFAULT_SPACING = 8.0
MAX_SPACING = 16.0
CANVAS = {'light': (243, 243, 243), 'dark': (32, 32, 32), 'contrast': (0, 0, 0)}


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


def assert_close(actual, expected, tolerance, label):
    assert abs(actual - expected) <= tolerance, (
        f'{label}: {actual:.1f}, expected {expected:.1f} ± {tolerance:.1f}')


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


def slider_value(probe):
    return round(node(probe, 'Spacing', 'Slider')['range']['value'])


def wait_slider_value(probe, expected):
    eventually(lambda: slider_value(probe) == round(expected),
               f'Spacing slider never reached {expected}: {slider_value(probe)}',
               interval=0.1)


def slider_track_point(probe, fraction):
    """A point on the Spacing slider's rail at `fraction` of its width."""
    slider = node(probe, 'Spacing', 'Slider')
    left, top, width, height = client_box(probe, slider)
    image = frame(probe)
    canvas = image.getpixel((image.width - 8, 8))
    l, t, w, h = round(left), round(top), round(width), round(height)
    best_y, best_score = None, -1
    for y in range(t, t + h):
        score = sum(1 for x in range(l, l + w)
                    if distance(image.getpixel((x, y)), canvas) > 6)
        if score > best_score:
            best_y, best_score = y, score
    assert best_y is not None, 'Spacing slider: no rail row found'
    return round(l + fraction * w), best_y


def click_slider(probe, fraction):
    x, y = slider_track_point(probe, fraction)
    click(probe.hwnd, x, y)


def block_boxes(probe):
    """Each 40 × 40 block as an exact (left, top, right, bottom) pixel box.

    High-contrast preview uses yellow for the selected radio and slider fill,
    so the block is the largest region of its colour.
    """
    image = frame(probe)
    boxes = {}
    for name, color in BLOCKS:
        regions = exact_regions(image, color, tol=2)
        assert regions, f'{name}: no {color} region found'
        boxes[name] = max(
            regions, key=lambda box: (box[2] - box[0]) * (box[3] - box[1]))
    return boxes


def assert_block_size(probe, boxes):
    scale = probe.scale
    for name, box in boxes.items():
        width = (box[2] - box[0]) / scale
        height = (box[3] - box[1]) / scale
        assert_close(width, CASE_SIZE, 2.0, f'{name} width (DIP)')
        assert_close(height, CASE_SIZE, 2.0, f'{name} height (DIP)')


def horizontal_spacing(probe, boxes):
    """Measured gap between the first two horizontal blocks, rounded to a tick."""
    scale = probe.scale
    return round((boxes['Blue'][0] - boxes['Red'][2]) / scale)


def vertical_spacing(probe, boxes):
    """Measured gap between the first two vertical blocks, rounded to a tick."""
    scale = probe.scale
    return round((boxes['Blue'][1] - boxes['Red'][3]) / scale)


def assert_vertical_layout(probe, boxes, spacing):
    scale = probe.scale
    names = [name for name, _ in BLOCKS]
    assert_block_size(probe, boxes)
    lefts = {round(boxes[name][0]) for name in names}
    assert len(lefts) == 1, f'vertical blocks have different left edges: {boxes}'
    for upper, lower in zip(names, names[1:]):
        gap = (boxes[lower][1] - boxes[upper][3]) / scale
        assert_close(gap, spacing, 2.0, f'vertical gap {upper}->{lower} (DIP)')
    assert boxes[names[0]][1] < boxes[names[-1]][1], 'vertical blocks not top to bottom'


def assert_horizontal_layout(probe, boxes, spacing):
    scale = probe.scale
    names = [name for name, _ in BLOCKS]
    assert_block_size(probe, boxes)
    tops = {round(boxes[name][1]) for name in names}
    assert len(tops) == 1, f'horizontal blocks have different top edges: {boxes}'
    for left_block, right_block in zip(names, names[1:]):
        gap = (boxes[right_block][0] - boxes[left_block][2]) / scale
        assert_close(gap, spacing, 2.0, f'horizontal gap {left_block}->{right_block} (DIP)')
    assert boxes[names[0]][0] < boxes[names[-1]][0], 'horizontal blocks not left to right'


def wait_layout(probe, predicate, label, timeout=3.0):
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
        if predicate(boxes):
            return boxes
        time.sleep(0.04)
    raise AssertionError(f'{label}: layout never matched, last {last}')


def assert_gallery(probe, theme):
    scale = probe.scale
    image = frame(probe)
    canvas = image.getpixel((image.width - 8, 8))
    assert distance(canvas, CANVAS[theme]) <= 3, (
        f'{theme}: page canvas {canvas} != {CANVAS[theme]}')

    # Defaults: Vertical selected, Spacing 8.
    assert_radio_selected(probe, 'Orientation', 'Vertical', True)
    assert_radio_selected(probe, 'Orientation', 'Horizontal', False)
    limits = node(probe, 'Spacing', 'Slider')['range']
    assert limits is not None, 'Spacing slider has no range'
    assert_close(float(limits['minimum']), 0.0, 0.0, 'Spacing minimum')
    assert_close(float(limits['maximum']), MAX_SPACING, 0.0, 'Spacing maximum')
    assert_close(float(limits['value']), DEFAULT_SPACING, 0.0, 'Spacing default')

    boxes = block_boxes(probe)
    assert_vertical_layout(probe, boxes, DEFAULT_SPACING)
    vertical_red = boxes['Red']
    print(f'{theme}: vertical default blocks {boxes}', flush=True)

    # Horizontal: the same blocks become a row, still 8 DIP apart, and the
    # fixed-size children center on the cross axis (80 DIP in the 200 DIP box).
    click_radio(probe, 'Orientation', 'Horizontal')
    assert_radio_selected(probe, 'Orientation', 'Horizontal', True)
    assert_radio_selected(probe, 'Orientation', 'Vertical', False)
    boxes = wait_layout(probe, lambda b: horizontal_spacing(probe, b) == 8
                        and abs(b['Red'][1] - vertical_red[1]) > round(40 * scale),
                        f'{theme}: Horizontal did not relayout')
    assert_horizontal_layout(probe, boxes, DEFAULT_SPACING)
    assert_close((boxes['Red'][1] - vertical_red[1]) / scale, CENTER_OFFSET, 2.0,
                 f'{theme}: horizontal cross-axis centering (DIP)')
    print(f'{theme}: horizontal blocks {boxes}', flush=True)

    # Spacing slider: the gap follows the slider from its default 8 to the
    # maximum and back near 0, in both orientations.
    click_slider(probe, 0.98)
    eventually(lambda: slider_value(probe) >= 15,
               f'{theme}: Spacing slider never reached the maximum', interval=0.1)
    high = slider_value(probe)
    boxes = wait_layout(probe, lambda b: horizontal_spacing(probe, b) == high,
                        f'{theme}: horizontal spacing {high}')
    assert_horizontal_layout(probe, boxes, high)
    print(f'{theme}: Spacing {high}: horizontal blocks {boxes}', flush=True)

    click_radio(probe, 'Orientation', 'Vertical')
    assert_radio_selected(probe, 'Orientation', 'Vertical', True)
    boxes = wait_layout(probe, lambda b: vertical_spacing(probe, b) == high,
                        f'{theme}: vertical spacing {high}')
    assert_vertical_layout(probe, boxes, high)
    print(f'{theme}: Spacing {high}: vertical blocks {boxes}', flush=True)

    click_slider(probe, 0.02)
    eventually(lambda: slider_value(probe) <= 1,
               f'{theme}: Spacing slider never reached the minimum', interval=0.1)
    low = slider_value(probe)
    boxes = wait_layout(probe, lambda b: vertical_spacing(probe, b) == low,
                        f'{theme}: vertical spacing {low}')
    assert_vertical_layout(probe, boxes, low)
    print(f'{theme}: Spacing {low}: vertical blocks {boxes}', flush=True)

    click_radio(probe, 'Orientation', 'Horizontal')
    assert_radio_selected(probe, 'Orientation', 'Horizontal', True)
    boxes = wait_layout(probe, lambda b: horizontal_spacing(probe, b) == low,
                        f'{theme}: horizontal spacing {low}')
    assert_horizontal_layout(probe, boxes, low)
    print(f'{theme}: Spacing {low}: horizontal blocks {boxes}', flush=True)

    # Restore the Gallery's default state.
    click_slider(probe, 0.5)
    eventually(lambda: abs(slider_value(probe) - DEFAULT_SPACING) <= 1,
               f'{theme}: Spacing slider never returned near 8', interval=0.1)
    click_radio(probe, 'Orientation', 'Vertical')
    assert_radio_selected(probe, 'Orientation', 'Vertical', True)
    restored = slider_value(probe)
    wait_layout(probe, lambda b: vertical_spacing(probe, b) == restored, 'restore')
    probe.capture(f'{theme}-gallery')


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
    run('stack_panel', check, cases=tuple(CASES))
