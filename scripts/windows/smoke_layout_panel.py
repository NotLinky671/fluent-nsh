"""Exercise the standalone LayoutPanel specimen without taking the desktop.

The specimen is the WinUI Gallery LayoutPanel sample: nine `Border` children
laid out by `FeaturedTileLayout` (the first spanning the full width, the rest
in two columns) or by a vertical `StackLayout`, with a 1 DIP card stroke, 4
DIP corner radius, 12 DIP padding and a 0..24 Spacing slider (default 8). The
probe runs the specimen on a private hidden desktop, uses posted window
messages for the radio group and slider, reads UI Automation for selection,
ranges and text positions, and samples colours through PrintWindow; it never
moves the real mouse, focuses or activates the window, or captures the
interactive desktop.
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

HEIGHTS = (96.0, 72.0, 92.0, 80.0, 64.0, 88.0, 68.0, 76.0, 96.0)
LABELS = (
    None,
    'Second',
    'Third (taller)',
    'Fourth',
    'Fifth',
    'Sixth (taller)',
    'Seventh',
    'Eighth',
    'Ninth (taller)',
)
# 560 outer - 2 border - 24 padding = 534 inner width.
INNER_WIDTH = 534.0
DEFAULT_SPACING = 8.0
MAX_SPACING = 24.0
TOLERANCE = 2.5
TEXT_TOLERANCE = 4.0
CANVAS = {
    'light': (243, 243, 243),
    'dark': (32, 32, 32),
    'contrast': (0, 0, 0),
}
ACCENT = {
    'light': (0, 103, 192),
    'dark': (76, 194, 255),
    'contrast': (255, 255, 0),
}
# ControlFillColorDefaultBrush is translucent over the page canvas.
CONTROL_FILL = {
    'light': (251, 251, 251),
    'dark': (45, 45, 45),
    'contrast': None,
}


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


def slider_value(probe):
    return round(node(probe, 'Spacing', 'Slider')['range']['value'])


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


def set_slider(probe, target, timeout=5.0):
    """Click the rail until the slider snaps to `target` (range 0..24)."""
    fraction = min(0.98, max(0.02, target / MAX_SPACING))
    deadline = time.monotonic() + timeout
    previous = slider_value(probe)
    click_slider(probe, fraction)
    while time.monotonic() < deadline:
        value = slider_value(probe)
        if value == target:
            return
        if value != previous:
            previous = value
            fraction = min(0.99, max(0.0, fraction + (target - value) / MAX_SPACING))
            click_slider(probe, fraction)
        time.sleep(0.05)
    raise AssertionError(
        f'Spacing slider never reached {target}: {slider_value(probe)}')


def featured_expected(spacing):
    """Child boxes relative to the accent tile's top-left, in DIP."""
    column = (INNER_WIDTH - spacing) / 2.0
    boxes = [(0.0, 0.0, INNER_WIDTH, HEIGHTS[0])]
    y = HEIGHTS[0]
    index = 1
    while index < len(HEIGHTS):
        y += spacing
        heights = HEIGHTS[index:index + 2]
        row_height = max(heights)
        boxes.append((0.0, y + (row_height - heights[0]) / 2.0, column, heights[0]))
        if len(heights) > 1:
            boxes.append((column + spacing,
                          y + (row_height - heights[1]) / 2.0,
                          column, heights[1]))
        y += row_height
        index += 2
    return boxes


def stack_expected(spacing):
    """Child boxes relative to the accent tile's top-left, in DIP."""
    boxes = []
    y = 0.0
    for height in HEIGHTS:
        boxes.append((0.0, y, INNER_WIDTH, height))
        y += height + spacing
    return boxes


def region_boxes(image, target, scale):
    """Large uniform regions of `target`, ignoring small control chrome."""
    return [
        box for box in exact_regions(image, target, tol=2)
        if (box[2] - box[0]) >= 150.0 * scale and (box[3] - box[1]) >= 40.0 * scale
    ]


def relative_box(box, accent, scale):
    return (
        (box[0] - accent[0]) / scale,
        (box[1] - accent[1]) / scale,
        (box[2] - box[0]) / scale,
        (box[3] - box[1]) / scale,
    )


def box_error(actual, expected):
    return max(abs(actual[i] - expected[i]) for i in range(4))


def assert_box_close(actual, expected, label):
    for index, axis in enumerate(('left', 'top', 'width', 'height')):
        assert abs(actual[index] - expected[index]) <= TOLERANCE, (
            f'{label}: {axis} {actual[index]:.1f}, expected {expected[index]:.1f} '
            f'± {TOLERANCE:.1f} (actual box {actual})')


def text_bounds(probe, label):
    left, top, width, height = client_box(probe, node(probe, label, 'Text'))
    return left, top, width, height


def assert_text_layout(probe, theme, accent, expected, visible, label):
    """Check each visible tile's label via UI Automation text bounds."""
    scale = probe.scale
    for index in visible:
        name = LABELS[index]
        left, top, width, height = text_bounds(probe, name)
        x, y, tile_width, tile_height = expected[index]
        text_left = (left - accent[0]) / scale
        text_center = (top + height / 2.0 - accent[1]) / scale
        assert abs(text_left - (x + 12.0)) <= TEXT_TOLERANCE, (
            f'{label}: {name} text left {text_left:.1f}, expected {x + 12.0:.1f} '
            f'± {TEXT_TOLERANCE:.1f}')
        assert abs(text_center - (y + tile_height / 2.0)) <= TEXT_TOLERANCE, (
            f'{label}: {name} text centre {text_center:.1f}, expected '
            f'{y + tile_height / 2.0:.1f} ± {TEXT_TOLERANCE:.1f}')


def verify_layout(probe, theme, expected, label, *, complete):
    scale = probe.scale
    image = frame(probe)
    accents = exact_regions(image, ACCENT[theme], tol=2)
    assert accents, f'{label}: no accent tile found'
    accent = max(accents, key=lambda box: (box[2] - box[0]) * (box[3] - box[1]))
    assert_box_close(
        (0.0, 0.0, (accent[2] - accent[0]) / scale, (accent[3] - accent[1]) / scale),
        expected[0], f'{label}: accent tile')

    available_bottom = (image.height - accent[1]) / scale
    visible = [
        index for index in range(1, len(expected))
        if expected[index][1] + expected[index][3] <= available_bottom - 1.0
    ]
    assert len(visible) >= 3, (
        f'{label}: only {len(visible)} tiles are inside the window')

    target = CONTROL_FILL[theme]
    if target is not None:
        regions = region_boxes(image, target, scale)
        assert len(regions) >= len(visible), (
            f'{label}: found {len(regions)} control tiles, expected at least '
            f'{len(visible)}: {regions}')
        if complete:
            assert len(regions) == len(expected) - 1, (
                f'{label}: found {len(regions)} control tiles, expected '
                f'{len(expected) - 1}')
        for index in visible:
            expected_box = expected[index]
            candidates = [
                (box_error(relative_box(box, accent, scale), expected_box), box)
                for box in regions
            ]
            error, box = min(candidates, key=lambda item: item[0])
            assert error <= TOLERANCE, (
                f'{label}: tile {index} box {relative_box(box, accent, scale)} '
                f'does not match {expected_box} (error {error:.1f})')
    assert_text_layout(probe, theme, accent, expected, visible, label)
    return accent, visible


def featured_layout(probe, theme, spacing, label):
    expected = featured_expected(spacing)
    accent, _ = verify_layout(probe, theme, expected, label, complete=True)
    # Both text blocks of the featured child stay inside its 16 DIP padding.
    for name in ('Featured item', 'The first child spans the available width.'):
        left, top, width, height = text_bounds(probe, name)
        scale = probe.scale
        assert left >= accent[0] + 16.0 * scale - 2, f'{label}: {name} crosses left padding'
        assert top >= accent[1] + 16.0 * scale - 2, f'{label}: {name} crosses top padding'
        assert left + width <= accent[2] - 16.0 * scale + 2, f'{label}: {name} crosses right padding'
        assert top + height <= accent[3] - 16.0 * scale + 2, f'{label}: {name} crosses bottom padding'
    return expected


def stack_layout(probe, theme, spacing, label):
    expected = stack_expected(spacing)
    verify_layout(probe, theme, expected, label, complete=False)
    return expected


def wait_layout(probe, theme, spacing, mode, label, timeout=3.0):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            if mode == 'featured':
                expected = featured_layout(probe, theme, spacing, label)
            else:
                expected = stack_layout(probe, theme, spacing, label)
            shown = expected if mode == 'featured' else expected[:4]
            print(f'{label}: geometry {shown}', flush=True)
            return expected
        except AssertionError as error:
            last = str(error)
            time.sleep(0.05)
    raise AssertionError(f'{label}: layout never settled ({last})')


def assert_gallery(probe, theme):
    image = frame(probe)
    canvas = image.getpixel((image.width - 8, 8))
    assert distance(canvas, CANVAS[theme]) <= 3, (
        f'{theme}: page canvas {canvas} != {CANVAS[theme]}')

    # Gallery default: Featured tile selected, Spacing 8 with range 0..24.
    assert_radio_selected(probe, 'Layout', 'Featured tile', True)
    assert_radio_selected(probe, 'Layout', 'Vertical stack', False)
    limits = node(probe, 'Spacing', 'Slider')['range']
    assert limits is not None, 'Spacing slider has no range'
    assert float(limits['minimum']) == 0.0, f'Spacing minimum {limits["minimum"]}'
    assert float(limits['maximum']) == MAX_SPACING, f'Spacing maximum {limits["maximum"]}'
    assert float(limits['value']) == DEFAULT_SPACING, f'Spacing default {limits["value"]}'

    wait_layout(probe, theme, DEFAULT_SPACING, 'featured', f'{theme}: featured default')
    probe.capture(f'{theme}-featured')

    # Vertical stack: every tile spans the inner width and stacks top to bottom.
    click_radio(probe, 'Layout', 'Vertical stack')
    assert_radio_selected(probe, 'Layout', 'Vertical stack', True)
    assert_radio_selected(probe, 'Layout', 'Featured tile', False)
    wait_layout(probe, theme, DEFAULT_SPACING, 'stack', f'{theme}: vertical stack')
    probe.capture(f'{theme}-stack')

    # Spacing 24: both layouts take the new spacing immediately.
    set_slider(probe, int(MAX_SPACING))
    wait_layout(probe, theme, MAX_SPACING, 'stack', f'{theme}: stack spacing 24')

    click_radio(probe, 'Layout', 'Featured tile')
    assert_radio_selected(probe, 'Layout', 'Featured tile', True)
    assert_radio_selected(probe, 'Layout', 'Vertical stack', False)
    wait_layout(probe, theme, MAX_SPACING, 'featured',
                f'{theme}: featured spacing 24')
    probe.capture(f'{theme}-featured-spacing-24')

    # Restore the Gallery's defaults and capture the settled page.
    set_slider(probe, int(DEFAULT_SPACING))
    wait_layout(probe, theme, DEFAULT_SPACING, 'featured', f'{theme}: restore')
    assert_radio_selected(probe, 'Layout', 'Featured tile', True)
    assert_radio_selected(probe, 'Layout', 'Vertical stack', False)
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
    run('layout_panel', check, cases=tuple(CASES))
