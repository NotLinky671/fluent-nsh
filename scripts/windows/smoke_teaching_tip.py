"""Exercise the standalone TeachingTip specimen without taking the desktop.

Every press, pointer move and key goes through PostMessageW, and frames come
from PrintWindow on the specimen window. Nothing moves the real cursor,
activates or moves the window, or grabs the screen. UIA is used only for
labels, bounds, focus and states between interactions; animation frames are
captured without UIA in the loop.

Cases: light (geometry, placement, tail, colors, light dismiss, action/close
buttons, expand and contract trajectories, interruption), dark,
high-contrast preview and reduced motion.
"""
import json
import math
import time

import numpy as np
from smoke_windows import capture, click, eventually, helpers, key
from specimen_cli import run

TITLE = 'This is the title'
SUBTITLE = 'And this is the subtitle'
HERO_LABEL = 'Sunset'
BODY = 'Description can go here'

# WinUI TeachingTip geometry in DIP.
TIP_WIDTH = 320.0
TIP_PADDING = 8.0
SAMPLE1_HEIGHT = 65.33
SAMPLE2_HEIGHT = 110.0
SAMPLE3_HEIGHT = 293.33
UNTARGETED_EDGE_MARGIN = 24.0
SAMPLE2_MARGIN = 20.0
HERO_HEIGHT = 180.0
HEADER_CLOSE_SIZE = 40.0
TAIL_EDGE_CENTER = 28.0
TAIL_SHORT = 8.0
TAIL_LONG = 20.0

# WinUI TeachingTip.xaml animation defaults.
EXPAND_MS = 300.0
CONTRACT_MS = 200.0
EXPAND_BEZIER = (0.1, 0.9, 0.2, 1.0)
CONTRACT_BEZIER = (0.7, 0.0, 1.0, 0.5)

TERTIARY = {
    'light': (249, 249, 249),
    'dark': (40, 40, 40),
    'high-contrast-preview': (0, 0, 0),
}
PAGE = {
    'light': (243, 243, 243),
    'dark': (32, 32, 32),
    'high-contrast-preview': (0, 0, 0),
}
SKY_TOP = (43, 16, 85)
SKY_MID = (233, 100, 67)
SUN = (255, 210, 122)


def tree(probe):
    last = None
    for _ in range(12):
        try:
            return probe.automation.request('tree', timeout=15)
        except AssertionError as error:
            last = error
            time.sleep(0.05)
    raise last


def one(probe, name, role=None):
    matches = [
        node for node in tree(probe)
        if node['name'] == name and (role is None or node['role'] == 'ControlType.' + role)
    ]
    assert len(matches) == 1, f'{name!r} ({role}) appears {len(matches)} times'
    return matches[0]


def show_buttons(probe):
    buttons = [
        node for node in tree(probe)
        if node['name'] == 'Show TeachingTip' and node['role'] == 'ControlType.Button'
    ]
    buttons.sort(key=lambda node: node['bounds'][1])
    assert len(buttons) == 3, f'expected three Show TeachingTip buttons, got {len(buttons)}'
    return buttons


def center(probe, node):
    origin = helpers.client_origin(probe.hwnd)
    x, y, w, h = node['bounds']
    return round(x + w / 2 - origin[0]), round(y + h / 2 - origin[1])


def local_box(probe, node):
    origin = helpers.client_origin(probe.hwnd)
    x, y, w, h = node['bounds']
    return (x - origin[0], y - origin[1], x - origin[0] + w, y - origin[1] + h)


def content_node(probe, title=TITLE):
    return one(probe, title, 'Group')


def content_box(probe, title=TITLE):
    return local_box(probe, content_node(probe, title))


def has_group(probe, title=TITLE):
    return any(
        node['name'] == title and node['role'] == 'ControlType.Group'
        for node in tree(probe)
    )


def wait_group(probe, title=TITLE, present=True, timeout=5):
    eventually(
        lambda: has_group(probe, title) == present,
        f'group {title!r} never became present={present}',
        timeout=timeout,
        interval=0.05,
    )


def readouts(probe):
    nodes = [
        node for node in tree(probe)
        if node['role'] == 'ControlType.Text' and (node['name'] or '').startswith('Open: ')
    ]
    nodes.sort(key=lambda node: node['bounds'][1])
    parsed = []
    for node in nodes:
        fields = {}
        for part in node['name'].split(' · '):
            name, _, value = part.partition(': ')
            fields[name] = value
        parsed.append(fields)
    return parsed


def wait_readout(probe, index, expected, timeout=8):
    def matches():
        rows = readouts(probe)
        if len(rows) != 3:
            return False
        return all(rows[index].get(name) == str(value) for name, value in expected.items())

    eventually(
        matches,
        f'readout {index} never matched {expected}; got {readouts(probe)}',
        timeout=timeout,
        interval=0.05,
    )


def wait_focus(probe, name, timeout=4):
    def matches():
        nodes = tree(probe)
        return any(
            node['name'] == name and node['role'] == 'ControlType.Button' and node['focused']
            for node in nodes
        )

    try:
        eventually(matches, f'{name!r} never took keyboard focus', timeout=timeout,
                   interval=0.05)
    except AssertionError:
        focused = [
            (node['role'], node['name']) for node in tree(probe) if node.get('focused')
        ]
        raise AssertionError(
            f'{name!r} never took keyboard focus; focused now: {focused}'
        ) from None


def arr_of(image):
    return np.asarray(image.convert('RGB'))


def region_mode(arr, box, inset=8):
    x0, y0, x1, y1 = [int(round(value)) for value in box]
    x0 += inset
    y0 += inset
    x1 -= inset
    y1 -= inset
    assert x1 > x0 and y1 > y0, f'degenerate sample region {box}'
    region = arr[y0:y1, x0:x1].reshape(-1, 3)
    colors, counts = np.unique(region, axis=0, return_counts=True)
    best = int(counts.argmax())
    return tuple(int(value) for value in colors[best]), float(counts[best]) / len(region)


def patch_median(arr, x, y, radius=1):
    x, y = int(round(x)), int(round(y))
    region = arr[y - radius:y + radius + 1, x - radius:x + radius + 1].reshape(-1, 3)
    return tuple(int(value) for value in np.median(region, axis=0))


def color_distance(first, second):
    return max(abs(int(a) - int(b)) for a, b in zip(first, second))


def luminance(pixel):
    return sum(pixel) / 3.0


def check_page(probe, image, theme):
    arr = arr_of(image)
    for x, y in ((10, 100), (10, 500)):
        pixel = tuple(int(value) for value in arr[y, x])
        assert color_distance(pixel, PAGE[theme]) <= 2, (
            f'{theme}: page pixel at ({x}, {y}) is {pixel}, expected {PAGE[theme]}'
        )


def check_initial(probe):
    assert any(node['name'] == 'TeachingTip' for node in tree(probe))
    shows = show_buttons(probe)
    assert all(node['enabled'] for node in shows)
    assert not has_group(probe), 'a TeachingTip is mounted before any click'
    rows = readouts(probe)
    assert len(rows) == 3, f'expected three readouts, got {rows}'
    for index, row in enumerate(rows):
        assert row.get('Open') == 'false', row
        assert row.get('Opened') == '0', row
        assert row.get('Closed') == 'none', row
    assert rows[1].get('Action clicks') == '0', rows[1]
    assert 'Action clicks' not in rows[0] and 'Action clicks' not in rows[2]


def check_sample1_geometry(probe):
    scale = probe.scale
    origin = helpers.client_origin(probe.hwnd)
    shows = show_buttons(probe)
    target = shows[0]['bounds']
    box = content_box(probe)
    x0, y0, x1, y1 = box
    width, height = x1 - x0, y1 - y0
    assert abs(width - TIP_WIDTH * scale) <= 4, f'sample1 width {width}px is not 320 DIP'
    assert abs(height - SAMPLE1_HEIGHT * scale) <= 5, (
        f'sample1 height {height}px is not {SAMPLE1_HEIGHT} DIP'
    )
    target_right = target[0] + target[2] - origin[0]
    target_center_y = target[1] + target[3] / 2 - origin[1]
    expected_left = target_right + TIP_PADDING * scale
    expected_top = target_center_y - height / 2
    assert abs(x0 - expected_left) <= 4, (
        f'sample1 content left {x0} is not target.right + 8 DIP ({expected_left})'
    )
    assert abs(y0 - expected_top) <= 4, (
        f'sample1 content top {y0} is not vertically centred on the target ({expected_top})'
    )
    assert abs((y0 + y1) / 2 - target_center_y) <= 3
    close = one(probe, 'Close', 'Button')
    close_box = local_box(probe, close)
    assert abs(close_box[2] - x1) <= 4 and abs(close_box[1] - y0) <= 4, (
        f'header close {close_box} is not at the content top-right {box}'
    )
    assert abs((close_box[2] - close_box[0]) - HEADER_CLOSE_SIZE * scale) <= 4
    assert abs((close_box[3] - close_box[1]) - HEADER_CLOSE_SIZE * scale) <= 4
    return {
        'content': [round(value, 1) for value in box],
        'target': [round(value, 1) for value in target],
        'header_close': [round(value, 1) for value in close_box],
    }


def check_sample2_geometry(probe):
    scale = probe.scale
    width_px, height_px = helpers.client_size(probe.hwnd)
    box = content_box(probe)
    x0, y0, x1, y1 = box
    width, height = x1 - x0, y1 - y0
    assert abs(width - TIP_WIDTH * scale) <= 4, f'sample2 width {width}px is not 320 DIP'
    assert abs(height - SAMPLE2_HEIGHT * scale) <= 6, (
        f'sample2 height {height}px is not {SAMPLE2_HEIGHT} DIP'
    )
    expected_left = (width_px - width) / 2
    expected_top = height_px - height - (
        2 * TIP_PADDING + UNTARGETED_EDGE_MARGIN + SAMPLE2_MARGIN - TIP_PADDING
    ) * scale
    assert abs(x0 - expected_left) <= 4, (
        f'sample2 content left {x0} is not centred at {expected_left}'
    )
    assert abs(y0 - expected_top) <= 4, (
        f'sample2 content top {y0} is not at the untargeted bottom offset {expected_top}'
    )
    assert abs((x0 + x1) / 2 - width_px / 2) <= 3
    action = one(probe, 'Action button', 'Button')
    close = one(probe, 'Close button', 'Button')
    assert not any(
        node['name'] == 'Close' and node['role'] == 'ControlType.Button'
        for node in tree(probe)
    ), 'light-dismiss sample unexpectedly shows a header close button'
    return {
        'content': [round(value, 1) for value in box],
        'action_button': [round(value, 1) for value in local_box(probe, action)],
        'close_button': [round(value, 1) for value in local_box(probe, close)],
    }


def check_sample3_geometry(probe):
    scale = probe.scale
    origin = helpers.client_origin(probe.hwnd)
    shows = show_buttons(probe)
    target = shows[2]['bounds']
    box = content_box(probe)
    x0, y0, x1, y1 = box
    width, height = x1 - x0, y1 - y0
    assert abs(width - TIP_WIDTH * scale) <= 4, f'sample3 width {width}px is not 320 DIP'
    assert abs(height - SAMPLE3_HEIGHT * scale) <= 8, (
        f'sample3 height {height}px is not {SAMPLE3_HEIGHT} DIP'
    )
    target_center_x = target[0] + target[2] / 2 - origin[0]
    target_top = target[1] - origin[1]
    wrapper_left = target_center_x - TAIL_EDGE_CENTER * scale
    wrapper_top = target_top - (height + 2 * TIP_PADDING * scale)
    expected_left = wrapper_left + TIP_PADDING * scale
    expected_top = wrapper_top + TIP_PADDING * scale
    assert abs(x0 - expected_left) <= 5, (
        f'sample3 content left {x0} is not TopRight at {expected_left}'
    )
    assert abs(y0 - expected_top) <= 5, (
        f'sample3 content top {y0} is not above the target at {expected_top}'
    )
    hero = one(probe, HERO_LABEL, 'Group')
    hero_box = local_box(probe, hero)
    assert abs((hero_box[3] - hero_box[1]) - HERO_HEIGHT * scale) <= 5, (
        f'hero height {hero_box[3] - hero_box[1]}px is not 180 DIP'
    )
    assert abs(hero_box[1] - y0) <= 4, 'hero is not at the top of the content'
    close = one(probe, 'Close', 'Button')
    close_box = local_box(probe, close)
    assert abs(close_box[2] - x1) <= 4, 'header close is not at the content right'
    assert abs(close_box[1] - hero_box[3]) <= 5, (
        f'header close top {close_box[1]} is not just below the top hero {hero_box[3]}'
    )
    assert any(
        node['name'] == BODY and node['role'] == 'ControlType.Text'
        for node in tree(probe)
    ), 'hero sample body text is missing'
    assert not any(
        node['role'] == 'ControlType.Button' and node['name'] in ('Action button', 'Close button')
        for node in tree(probe)
    ), 'hero sample unexpectedly shows footer buttons'
    return {
        'content': [round(value, 1) for value in box],
        'hero': [round(value, 1) for value in hero_box],
        'header_close': [round(value, 1) for value in close_box],
        'target': [round(value, 1) for value in target],
    }


def check_top_border(arr, theme, box, interior):
    x0, y0, x1, y1 = box
    top_rows = arr[int(round(y0)):int(round(y0)) + 3,
                   int(round(x0 + (x1 - x0) * 0.25)):int(round(x1 - (x1 - x0) * 0.25))]
    lums = top_rows.reshape(-1, 3).mean(axis=1)
    medians = [float(np.median(row, axis=0).mean()) for row in top_rows]
    # SurfaceStrokeColorDefault is #66757575: 40% of RGB 117 over the fill.
    expected = tuple(
        round((117 * 102 + channel * (255 - 102)) / 255) for channel in interior
    )
    if theme == 'high-contrast-preview':
        assert max(medians) >= 250, (
            f'high contrast border is not white: row medians {medians}'
        )
    else:
        target = luminance(expected)
        assert any(abs(value - target) <= 8 for value in medians), (
            f'{theme}: top border rows {medians} are not SurfaceStrokeColorDefault '
            f'{expected} over {interior}'
        )
    return lums


def check_targeted_colors(probe, image, theme, box, tail_point, tail_box, hero=False):
    scale = probe.scale
    arr = arr_of(image)
    x0, y0, x1, y1 = box
    interior, fraction = region_mode(arr, box, inset=8)
    assert color_distance(interior, TERTIARY[theme]) <= 2, (
        f'{theme}: tip interior {interior} is not tertiary {TERTIARY[theme]}'
    )
    if theme == 'high-contrast-preview':
        assert fraction >= 0.5, f'high contrast interior is not mostly canvas: {fraction:.2f}'

    # Top border: a 1 DIP SurfaceStrokeColorDefault line at the content edge.
    lums = check_top_border(arr, theme, box, interior)

    # Shadow to the right of the content root (sample 1 is not at the window edge).
    right_cols = arr[int(round((y0 + y1) / 2 - 8)):int(round((y0 + y1) / 2 + 8)),
                     int(round(x1)) + 2:int(round(x1)) + 13]
    right_lums = right_cols.reshape(-1, 3).mean(axis=1)
    if theme == 'high-contrast-preview':
        assert right_lums.max() <= 1, 'high contrast preview should not draw a shadow'
    elif theme == 'light':
        assert right_lums.min() <= 241, (
            f'light: elevation shadow is missing right of content (min {right_lums.min():.1f})'
        )
    else:
        assert right_lums.min() <= 30, (
            f'dark: elevation shadow is missing right of content (min {right_lums.min():.1f})'
        )

    # Tail fill and outline.
    pixel = patch_median(arr, *tail_point, radius=1)
    if theme == 'high-contrast-preview':
        assert max(pixel) <= 12, f'high contrast tail fill is not canvas: {pixel}'
        tx0, ty0, tx1, ty1 = [int(round(value)) for value in tail_box]
        tail_lums = arr[ty0:ty1, tx0:tx1].reshape(-1, 3).mean(axis=1)
        assert tail_lums.max() >= 40, (
            f'high contrast tail outline is missing (max {tail_lums.max():.1f})'
        )
    else:
        assert color_distance(pixel, TERTIARY[theme]) <= 3, (
            f'{theme}: tail fill {pixel} is not tertiary {TERTIARY[theme]}'
        )

    if hero:
        hx0 = x0 + 1 * scale
        hx1 = x1 - 1 * scale
        hy0 = y0 + 1 * scale
        hy1 = hy0 + HERO_HEIGHT * scale
        width = hx1 - hx0
        height = hy1 - hy0
        sky = patch_median(arr, hx0 + 0.15 * width, hy0 + 0.10 * height, radius=2)
        u = 0.10 / 0.55
        expected_sky = tuple(round(SKY_TOP[i] + (SKY_MID[i] - SKY_TOP[i]) * u) for i in range(3))
        assert color_distance(sky, expected_sky) <= 24, (
            f'hero sky pixel {sky} is not near {expected_sky}'
        )
        # The sun disc (cx 204, cy 112, r 36) is drawn before the hills, which
        # cover its lower half; sample the visible upper cap at y=90.
        sun = patch_median(arr, hx0 + 204.0 / 320.0 * width, hy0 + 90.0 / 180.0 * height,
                           radius=2)
        assert color_distance(sun, SUN) <= 28, f'hero sun pixel {sun} is not near {SUN}'
        hill = patch_median(arr, hx0 + 0.5 * width, hy0 + 0.95 * height, radius=2)
        assert color_distance(hill, (31, 15, 46)) <= 28, f'hero hill pixel {hill} is too bright'
    return {
        'interior': list(interior),
        'interior_fraction': round(fraction, 3),
        'border_min_lum': round(float(lums.min()), 1),
        'border_max_lum': round(float(lums.max()), 1),
        'shadow_right_min_lum': round(float(right_lums.min()), 1),
        'tail_pixel': list(pixel),
    }


def check_untargeted_colors(probe, image, theme, box):
    scale = probe.scale
    arr = arr_of(image)
    x0, y0, x1, y1 = box
    interior, fraction = region_mode(arr, box, inset=8)
    if theme == 'high-contrast-preview':
        assert interior == (0, 0, 0), f'high contrast light dismiss is not canvas: {interior}'
        assert fraction >= 0.5, f'high contrast interior is not mostly canvas: {fraction:.2f}'
    elif theme == 'light':
        assert 244 <= interior[0] <= 253, (
            f'light: light-dismiss interior {interior} is not near the acrylic surface'
        )
    else:
        assert 36 <= interior[0] <= 50, (
            f'dark: light-dismiss interior {interior} is not near the acrylic surface'
        )

    # Border uses the same SurfaceStrokeColorDefault on untargeted tips.
    lums = check_top_border(arr, theme, box, interior)

    # Untargeted tips have no tail: the 8 DIP band above the content centre
    # would otherwise carry the tertiary tail fill and its outline.
    cx = (x0 + x1) / 2
    tail_box = (cx - TAIL_LONG / 2 * scale, y0 - TIP_PADDING * scale,
                cx + TAIL_LONG / 2 * scale, y0)
    tx0, ty0, tx1, ty1 = [int(round(value)) for value in tail_box]
    region = arr[ty0:ty1, tx0:tx1].reshape(-1, 3)
    if theme == 'high-contrast-preview':
        assert region.mean(axis=1).max() < 128, 'high contrast untargeted tip has a tail outline'
    else:
        target = np.array(TERTIARY[theme])
        close = (np.abs(region.astype(int) - target).max(axis=1) <= 3).mean()
        assert close < 0.05, (
            f'{theme}: untargeted tip painted a tail ({(close * 100):.1f}% of band matches fill)'
        )

    # Elevation shadow below the untargeted tip.
    bottom = arr[int(round(y1)) + 4:int(round(y1)) + 18,
                 int(round(cx - 20)):int(round(cx + 20))].reshape(-1, 3)
    bottom_lums = bottom.mean(axis=1)
    if theme == 'high-contrast-preview':
        assert bottom_lums.max() <= 1, 'high contrast untargeted tip should not draw a shadow'
    elif theme == 'light':
        assert bottom_lums.min() <= 241, (
            f'light: untargeted shadow is missing below content (min {bottom_lums.min():.1f})'
        )
    else:
        assert bottom_lums.min() <= 30, (
            f'dark: untargeted shadow is missing below content (min {bottom_lums.min():.1f})'
        )
    return {
        'interior': list(interior),
        'interior_fraction': round(fraction, 3),
        'border_min_lum': round(float(lums.min()), 1),
        'border_max_lum': round(float(lums.max()), 1),
        'shadow_below_min_lum': round(float(bottom_lums.min()), 1),
    }


def diff_bbox(image, base_arr, mask_rows, ignore=None):
    arr = np.asarray(image.convert('RGB')).astype(np.int16)
    changed = np.any(arr != base_arr, axis=2)
    changed[mask_rows:, :] = False
    if ignore is not None:
        x0, y0, x1, y1 = ignore
        changed[y0:y1, x0:x1] = False
    ys, xs = np.nonzero(changed)
    if len(xs) == 0:
        return None
    return [int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1]


def collect_frames(probe, base_arr, mask_rows, duration_ms, click_point, ignore=None):
    click(probe.hwnd, *click_point)
    started = time.perf_counter()
    frames = []
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        if elapsed > duration_ms:
            break
        image = capture(probe.hwnd, output_size=None)
        frames.append((elapsed, image, diff_bbox(image, base_arr, mask_rows, ignore)))
    return frames


def bezier_ease(x1, y1, x2, y2, t):
    if t <= 0.0:
        return 0.0
    if t >= 1.0:
        return 1.0
    lo, hi = 0.0, 1.0
    for _ in range(40):
        u = (lo + hi) / 2
        x = 3 * (1 - u) ** 2 * u * x1 + 3 * (1 - u) * u * u * x2 + u ** 3
        if x < t:
            lo = u
        else:
            hi = u
    u = (lo + hi) / 2
    return 3 * (1 - u) ** 2 * u * y1 + 3 * (1 - u) * u * u * y2 + u ** 3


def fit_bezier(records, bezier, duration_ms, *, start=(0.0, 0.0), end=(1.0, 1.0),
               min_used, max_offset=160.0):
    x1, y1, x2, y2 = bezier
    best = None
    for offset in np.arange(0.0, max_offset + 0.001, 0.5):
        errors = []
        used = 0
        for ms, sx, sy in records:
            t = (ms - offset) / duration_ms
            if t <= 0.0 or t >= 1.0:
                continue
            eased = bezier_ease(x1, y1, x2, y2, t)
            expected_x = start[0] + (end[0] - start[0]) * eased
            expected_y = start[1] + (end[1] - start[1]) * eased
            errors.append((sx - expected_x) ** 2)
            errors.append((sy - expected_y) ** 2)
            used += 1
        if used < min_used:
            continue
        rms = math.sqrt(sum(errors) / len(errors))
        if best is None or rms < best[1]:
            best = (float(offset), rms, used)
    assert best is not None, f'not enough frames to fit the curve (min {min_used})'
    return best


def scaled_content_point(content, pivot, sx, sy, fx, fy):
    px, py = pivot
    x0, y0, x1, y1 = content
    return (
        px + ((x0 + (x1 - x0) * fx) - px) * sx,
        py + ((y0 + (y1 - y0) * fy) - py) * sy,
    )


def check_no_fade(frames_records, content, pivot, theme, min_scale):
    expected = TERTIARY[theme]
    checked = 0
    for record, image in frames_records:
        if record.get('sx', 0.0) < min_scale or record.get('sy', 0.0) < min_scale:
            continue
        x, y = scaled_content_point(content, pivot, record['sx'], record['sy'], 0.75, 0.8)
        pixel = patch_median(arr_of(image), x, y, radius=1)
        distance = color_distance(pixel, expected)
        assert distance <= 3, (
            f'{theme}: frame at {record["ms"]}ms (sx={record["sx"]:.2f}) background {pixel} '
            f'faded instead of staying {expected}'
        )
        checked += 1
    assert checked >= 1, 'no scaled frame was available for the no-fade check'


def analyze_expand(frames, pivot, full_bbox, mask_rows, content, theme, label):
    px, py = pivot
    right0, top0 = full_bbox[2], full_bbox[1]
    records = []
    visible = []
    for elapsed, image, bbox in frames:
        record = {'ms': round(elapsed, 1), 'bbox': bbox}
        if bbox is not None:
            sx = (bbox[2] - px) / (right0 - px)
            sy = (py - bbox[1]) / (py - top0)
            record['sx'] = round(sx, 4)
            record['sy'] = round(sy, 4)
            visible.append((record, image))
        records.append(record)
    assert visible, f'{label}: tip never painted'
    scales = [(r['ms'], r['sx'], r['sy']) for r, _ in visible]
    assert abs(scales[-1][1] - 1.0) <= 0.02 and abs(scales[-1][2] - 1.0) <= 0.02, (
        f'{label}: did not settle at full scale: {scales[-3:]}'
    )
    for (_, ax, ay), (_, bx, by) in zip(scales, scales[1:]):
        assert bx >= ax - 0.03, f'{label}: x scale moved backward: {scales}'
        assert by >= ay - 0.03, f'{label}: y scale moved backward: {scales}'
    intermediate = [s for s in scales if 0.05 < s[1] < 0.97]
    assert len(intermediate) >= 3, f'{label}: too few intermediate scales: {scales}'
    assert scales[0][1] <= 0.6 and scales[0][2] <= 0.6, (
        f'{label}: expand did not start small: {scales[0]}'
    )
    assert scales[0][0] <= 150.0, f'{label}: first visible frame late at {scales[0][0]}ms'
    offset, rms, used = fit_bezier(scales, EXPAND_BEZIER, EXPAND_MS,
                                   start=(0.01, 0.01), end=(1.0, 1.0), min_used=4)
    assert rms <= 0.06, f'{label}: expand trajectory RMS {rms:.3f} (offset {offset:.1f}ms)'
    assert 0.0 <= offset <= 120.0, f'{label}: fitted expand offset {offset:.1f}ms'
    check_no_fade(visible, content, pivot, theme, 0.15)
    return records, {
        'label': label,
        'first_visible_ms': scales[0][0],
        'last_frame_ms': scales[-1][0],
        'intermediate_frames': len(intermediate),
        'bezier': list(EXPAND_BEZIER),
        'duration_ms': EXPAND_MS,
        'fitted_offset_ms': round(offset, 1),
        'rms': round(rms, 4),
        'fit_frames': used,
    }


def analyze_contract(frames, pivot, full_bbox, content, end_scale, theme, label,
                     trace_path=None):
    px, py = pivot
    right0, top0 = full_bbox[2], full_bbox[1]
    records = []
    visible = []
    gone_index = None
    for index, (elapsed, image, bbox) in enumerate(frames):
        record = {'ms': round(elapsed, 1), 'bbox': bbox}
        if bbox is None:
            if gone_index is None:
                gone_index = index
        else:
            assert gone_index is None, f'{label}: tip reappeared after unmounting'
            sx = (bbox[2] - px) / (right0 - px)
            sy = (py - bbox[1]) / (py - top0)
            record['sx'] = round(sx, 4)
            record['sy'] = round(sy, 4)
            visible.append((record, image))
        records.append(record)
    if trace_path is not None:
        save_trace(trace_path, records, {'label': label, 'frames': len(records)})
    assert visible, f'{label}: no visible contract frames'
    assert gone_index is not None, f'{label}: tip never unmounted'
    gone_ms = frames[gone_index][0]
    assert gone_ms <= 450.0, f'{label}: tip stayed mounted {gone_ms:.1f}ms after closing'
    scales = [(r['ms'], r['sx'], r['sy']) for r, _ in visible]
    for (_, ax, ay), (_, bx, by) in zip(scales, scales[1:]):
        assert bx <= ax + 0.03, f'{label}: x scale grew during contract: {scales}'
        assert by <= ay + 0.03, f'{label}: y scale grew during contract: {scales}'
    intermediate = [s for s in scales if 0.15 < s[1] < 0.95]
    assert len(intermediate) >= 2, f'{label}: too few intermediate contract scales: {scales}'
    for ms, sx, sy in scales:
        if sx < 0.95:
            assert sy - sx >= -0.02, f'{label}: contract is not taller than wide at {ms}ms: {scales}'
    last_ms, last_sx, last_sy = scales[-1]
    assert last_sy - last_sx >= 0.04, (
        f'{label}: contract end is not asymmetric like (20/w, 20/h): {scales[-1]}'
    )
    assert last_sx <= 0.8, f'{label}: contract did not shrink far enough: {scales[-1]}'
    tiny = [s for s in scales if s[1] <= 0.2]
    if tiny:
        _, tx, ty = tiny[-1]
        assert abs(tx - end_scale[0]) <= 0.1, (
            f'contract end width scale {tx} is not near 20/336 = {end_scale[0]:.4f}: {scales}'
        )
        assert abs(ty - end_scale[1]) <= 0.12, (
            f'contract end height scale {ty} is not near 20/81.33 = {end_scale[1]:.4f}: {scales}'
        )
    offset, rms, used = fit_bezier(scales, CONTRACT_BEZIER, CONTRACT_MS,
                                   start=(1.0, 1.0), end=end_scale,
                                   min_used=3, max_offset=90.0)
    assert rms <= 0.06, f'{label}: contract trajectory RMS {rms:.3f} (offset {offset:.1f}ms)'
    assert 0.0 <= offset <= 70.0, f'{label}: fitted contract offset {offset:.1f}ms'
    assert 140.0 <= last_ms - offset <= 320.0, (
        f'{label}: last visible frame at {last_ms:.1f}ms is not near the end of the 200ms curve'
    )
    assert 150.0 <= gone_ms - offset <= 380.0, (
        f'{label}: unmount at {gone_ms:.1f}ms is not near the end of the 200ms curve'
    )
    check_no_fade(visible, content, pivot, theme, 0.3)
    return records, {
        'label': label,
        'last_visible_ms': last_ms,
        'gone_ms': round(gone_ms, 1),
        'intermediate_frames': len(intermediate),
        'last_scale': [last_sx, last_sy],
        'bezier': list(CONTRACT_BEZIER),
        'duration_ms': CONTRACT_MS,
        'fitted_offset_ms': round(offset, 1),
        'rms': round(rms, 4),
        'fit_frames': used,
    }


def save_trace(path, records, summary):
    path.write_text(
        json.dumps({'summary': summary, 'frames': records}, indent=2) + '\n',
        encoding='utf-8',
    )


def open_sample1_and_check_animation(probe, theme):
    scale = probe.scale
    shows = show_buttons(probe)
    point = center(probe, shows[0])
    baseline = capture(probe.hwnd, output_size=None)
    baseline.save(probe.out / 'sample1-baseline.png')
    base_arr = np.asarray(baseline.convert('RGB')).astype(np.int16)
    # Mask the state readout row below the tip; only the top and right edges
    # of the diff box are used for the scale measurements.
    mask_rows = int(round(180.0 * scale))
    frames = collect_frames(probe, base_arr, mask_rows, 760.0, point)
    wait_readout(probe, 0, {'Open': 'true', 'Opened': 1, 'Closed': 'none'}, timeout=4)
    wait_group(probe, TITLE, True, timeout=2)
    geometry = check_sample1_geometry(probe)
    content = geometry['content']
    x0, y0, x1, y1 = content
    pivot = (x0, (y0 + y1) / 2)
    full_bbox = frames[-1][2]
    assert full_bbox is not None, 'sample1 did not stay painted at the end of the expand capture'
    records, summary = analyze_expand(
        frames, pivot, full_bbox, mask_rows, content, theme, 'sample1-expand'
    )
    save_trace(probe.out / 'sample1-expand-trace.json', records, summary)
    settled = frames[-1][1]
    settled.save(probe.out / 'sample1-open.png')
    colors = check_targeted_colors(
        probe, settled, theme, content,
        tail_point=(x0 - (TIP_PADDING - 4.0) * scale, (y0 + y1) / 2),
        tail_box=(x0 - TIP_PADDING * scale, (y0 + y1) / 2 - TAIL_LONG / 2 * scale,
                  x0, (y0 + y1) / 2 + TAIL_LONG / 2 * scale),
    )
    return {
        'base_arr': base_arr,
        'mask_rows': mask_rows,
        'pivot': pivot,
        'full_bbox': full_bbox,
        'content': content,
        'geometry': geometry,
        'colors': colors,
        'expand': summary,
    }


def close_sample1_and_check_animation(probe, context, theme):
    close = one(probe, 'Close', 'Button')
    point = center(probe, close)
    frames = collect_frames(
        probe, context['base_arr'], context['mask_rows'], 520.0, point
    )
    trace_path = probe.out / 'sample1-contract-trace.json'
    x0, y0, x1, y1 = context['content']
    wrapper_w = (x1 - x0) + 2 * TIP_PADDING * probe.scale
    wrapper_h = (y1 - y0) + 2 * TIP_PADDING * probe.scale
    end_scale = (20.0 * probe.scale / wrapper_w, 20.0 * probe.scale / wrapper_h)
    records, summary = analyze_contract(
        frames, context['pivot'], context['full_bbox'], context['content'], end_scale,
        theme, 'sample1-contract', trace_path,
    )
    save_trace(trace_path, records, summary)
    for elapsed, image, bbox in frames:
        if bbox is None:
            image.save(probe.out / 'sample1-closed.png')
            break
    wait_readout(probe, 0, {'Open': 'false', 'Opened': 1, 'Closed': 'close-button'})
    wait_group(probe, TITLE, False)
    return summary


def light_case(probe):
    scale = probe.scale
    check_initial(probe)
    initial = capture(probe.hwnd, output_size=None)
    check_page(probe, initial, 'light')
    probe.snapshot('initial')

    # --- Sample 1: targeted Right, header close, expand/contract trajectories.
    context = open_sample1_and_check_animation(probe, 'light')
    tree_now = tree(probe)
    assert any(node['name'] == SUBTITLE and node['role'] == 'ControlType.Text'
               for node in tree_now), 'sample1 subtitle is missing'
    assert not any(node['name'] in ('Action button', 'Close button')
                   for node in tree_now), 'sample1 unexpectedly shows footer buttons'
    probe.snapshot('sample1-open')
    contract = close_sample1_and_check_animation(probe, context, 'light')

    # --- Sample 2: untargeted light dismiss with action and close buttons.
    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[1]))
    wait_readout(probe, 1, {'Open': 'true', 'Opened': 1, 'Closed': 'none',
                            'Action clicks': 0})
    wait_group(probe, TITLE, True)
    time.sleep(0.15)
    sample2_geometry = check_sample2_geometry(probe)
    wait_focus(probe, 'Action button')
    image2 = capture(probe.hwnd, output_size=None)
    image2.save(probe.out / 'sample2-open.png')
    colors2 = check_untargeted_colors(probe, image2, 'light', sample2_geometry['content'])
    probe.snapshot('sample2-open')
    click(probe.hwnd, *center(probe, one(probe, 'Action button', 'Button')))
    wait_readout(probe, 1, {'Open': 'true', 'Opened': 1, 'Closed': 'none',
                            'Action clicks': 1})
    assert has_group(probe, TITLE), 'action button unexpectedly closed the tip'
    click(probe.hwnd, *center(probe, one(probe, 'Close button', 'Button')))
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 1, 'Closed': 'close-button',
                            'Action clicks': 1})
    wait_group(probe, TITLE, False)

    # Reopen, then dismiss with Escape (light dismiss keeps Opened).
    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[1]))
    wait_readout(probe, 1, {'Open': 'true', 'Opened': 2, 'Closed': 'close-button',
                            'Action clicks': 1})
    wait_focus(probe, 'Action button')
    key(probe.hwnd, 0x1B)
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 2, 'Closed': 'light-dismiss',
                            'Action clicks': 1})
    wait_group(probe, TITLE, False)

    # Reopen, then press the light-dismiss shield outside the tip.
    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[1]))
    wait_readout(probe, 1, {'Open': 'true', 'Opened': 3, 'Closed': 'light-dismiss',
                            'Action clicks': 1})
    time.sleep(0.45)
    click(probe.hwnd, 10, 10)
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 3, 'Closed': 'light-dismiss',
                            'Action clicks': 1})
    wait_group(probe, TITLE, False)

    # Close during expand: Opened must not fire and the tip must unmount.
    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[1]))
    time.sleep(0.07)
    key(probe.hwnd, 0x1B)
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 3, 'Closed': 'light-dismiss',
                            'Action clicks': 1})
    wait_group(probe, TITLE, False, timeout=3)
    time.sleep(0.45)
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 3, 'Closed': 'light-dismiss',
                            'Action clicks': 1})
    assert not has_group(probe, TITLE), 'tip remounted after closing during expand'

    # --- Sample 3: hero content, preferred Bottom resolving to TopRight.
    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[2]))
    wait_readout(probe, 2, {'Open': 'true', 'Opened': 1, 'Closed': 'none'})
    wait_group(probe, TITLE, True)
    eventually(lambda: has_group(probe, HERO_LABEL), 'hero content never appeared',
               timeout=3, interval=0.05)
    time.sleep(0.15)
    sample3_geometry = check_sample3_geometry(probe)
    image3 = capture(probe.hwnd, output_size=None)
    image3.save(probe.out / 'sample3-open.png')
    x0, y0, x1, y1 = sample3_geometry['content']
    target_center_x = sample3_geometry['target'][0] + sample3_geometry['target'][2] / 2 \
        - helpers.client_origin(probe.hwnd)[0]
    colors3 = check_targeted_colors(
        probe, image3, 'light', sample3_geometry['content'],
        tail_point=(target_center_x, y1 + 4.0 * scale),
        tail_box=(target_center_x - TAIL_LONG / 2 * scale, y1,
                  target_center_x + TAIL_LONG / 2 * scale, y1 + TIP_PADDING * scale),
        hero=True,
    )
    probe.snapshot('sample3-open')
    click(probe.hwnd, *center(probe, one(probe, 'Close', 'Button')))
    wait_readout(probe, 2, {'Open': 'false', 'Opened': 1, 'Closed': 'close-button'})
    wait_group(probe, TITLE, False)

    # --- Reopen during contract on sample 1: expands from the live scale.
    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[0]))
    wait_readout(probe, 0, {'Open': 'true', 'Opened': 2, 'Closed': 'close-button'})
    time.sleep(0.4)
    close = one(probe, 'Close', 'Button')
    close_point = center(probe, close)
    click(probe.hwnd, *close_point)
    time.sleep(0.09)
    click(probe.hwnd, *center(probe, shows[0]))
    wait_readout(probe, 0, {'Open': 'true', 'Opened': 3, 'Closed': 'close-button'},
                 timeout=4)
    wait_group(probe, TITLE, True)
    time.sleep(0.15)
    geometry = check_sample1_geometry(probe)
    assert abs(geometry['content'][2] - geometry['content'][0] - TIP_WIDTH * scale) <= 4
    click(probe.hwnd, *center(probe, one(probe, 'Close', 'Button')))
    wait_readout(probe, 0, {'Open': 'false', 'Opened': 3, 'Closed': 'close-button'})
    wait_group(probe, TITLE, False)

    (probe.out / 'summary.json').write_text(json.dumps({
        'sample1': {'geometry': context['geometry'], 'colors': context['colors'],
                    'expand': context['expand'], 'contract': contract},
        'sample2': {'geometry': sample2_geometry, 'colors': colors2},
        'sample3': {'geometry': sample3_geometry, 'colors': colors3},
    }, indent=2) + '\n', encoding='utf-8')


def dark_case(probe):
    check_initial(probe)
    initial = capture(probe.hwnd, output_size=None)
    check_page(probe, initial, 'dark')

    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[0]))
    wait_readout(probe, 0, {'Open': 'true', 'Opened': 1, 'Closed': 'none'})
    wait_group(probe, TITLE, True)
    time.sleep(0.2)
    geometry1 = check_sample1_geometry(probe)
    image1 = capture(probe.hwnd, output_size=None)
    image1.save(probe.out / 'dark-sample1-open.png')
    x0, y0, x1, y1 = geometry1['content']
    colors1 = check_targeted_colors(
        probe, image1, 'dark', geometry1['content'],
        tail_point=(x0 - (TIP_PADDING - 4.0) * probe.scale, (y0 + y1) / 2),
        tail_box=(x0 - TIP_PADDING * probe.scale,
                  (y0 + y1) / 2 - TAIL_LONG / 2 * probe.scale,
                  x0, (y0 + y1) / 2 + TAIL_LONG / 2 * probe.scale),
    )
    click(probe.hwnd, *center(probe, one(probe, 'Close', 'Button')))
    wait_readout(probe, 0, {'Open': 'false', 'Opened': 1, 'Closed': 'close-button'})
    wait_group(probe, TITLE, False)

    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[1]))
    wait_readout(probe, 1, {'Open': 'true', 'Opened': 1, 'Closed': 'none',
                            'Action clicks': 0})
    wait_group(probe, TITLE, True)
    time.sleep(0.2)
    geometry2 = check_sample2_geometry(probe)
    image2 = capture(probe.hwnd, output_size=None)
    image2.save(probe.out / 'dark-sample2-open.png')
    colors2 = check_untargeted_colors(probe, image2, 'dark', geometry2['content'])
    wait_focus(probe, 'Action button')
    key(probe.hwnd, 0x1B)
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 1, 'Closed': 'light-dismiss',
                            'Action clicks': 0})
    wait_group(probe, TITLE, False)

    (probe.out / 'summary.json').write_text(json.dumps({
        'sample1': {'geometry': geometry1, 'colors': colors1},
        'sample2': {'geometry': geometry2, 'colors': colors2},
    }, indent=2) + '\n', encoding='utf-8')


def contrast_case(probe):
    check_initial(probe)
    initial = capture(probe.hwnd, output_size=None)
    check_page(probe, initial, 'high-contrast-preview')

    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[0]))
    wait_readout(probe, 0, {'Open': 'true', 'Opened': 1, 'Closed': 'none'})
    wait_group(probe, TITLE, True)
    time.sleep(0.2)
    geometry1 = check_sample1_geometry(probe)
    image1 = capture(probe.hwnd, output_size=None)
    image1.save(probe.out / 'contrast-sample1-open.png')
    x0, y0, x1, y1 = geometry1['content']
    colors1 = check_targeted_colors(
        probe, image1, 'high-contrast-preview', geometry1['content'],
        tail_point=(x0 - (TIP_PADDING - 4.0) * probe.scale, (y0 + y1) / 2),
        tail_box=(x0 - TIP_PADDING * probe.scale,
                  (y0 + y1) / 2 - TAIL_LONG / 2 * probe.scale,
                  x0, (y0 + y1) / 2 + TAIL_LONG / 2 * probe.scale),
    )
    arr = arr_of(image1)
    title_region = arr[int(round(y0)):int(round(y0 + 0.55 * (y1 - y0))),
                       int(round(x0 + 0.08 * (x1 - x0))):int(round(x0 + 0.6 * (x1 - x0)))]
    assert title_region.reshape(-1, 3).mean(axis=1).max() >= 230, (
        'high contrast title text is not white'
    )
    click(probe.hwnd, *center(probe, one(probe, 'Close', 'Button')))
    wait_readout(probe, 0, {'Open': 'false', 'Opened': 1, 'Closed': 'close-button'})
    wait_group(probe, TITLE, False)

    shows = show_buttons(probe)
    click(probe.hwnd, *center(probe, shows[1]))
    wait_readout(probe, 1, {'Open': 'true', 'Opened': 1, 'Closed': 'none',
                            'Action clicks': 0})
    wait_group(probe, TITLE, True)
    time.sleep(0.2)
    geometry2 = check_sample2_geometry(probe)
    image2 = capture(probe.hwnd, output_size=None)
    image2.save(probe.out / 'contrast-sample2-open.png')
    colors2 = check_untargeted_colors(
        probe, image2, 'high-contrast-preview', geometry2['content']
    )
    wait_focus(probe, 'Action button')
    key(probe.hwnd, 0x1B)
    wait_readout(probe, 1, {'Open': 'false', 'Opened': 1, 'Closed': 'light-dismiss',
                            'Action clicks': 0})
    wait_group(probe, TITLE, False)

    (probe.out / 'summary.json').write_text(json.dumps({
        'sample1': {'geometry': geometry1, 'colors': colors1},
        'sample2': {'geometry': geometry2, 'colors': colors2},
    }, indent=2) + '\n', encoding='utf-8')


def reduced_case(probe):
    scale = probe.scale
    check_initial(probe)
    shows = show_buttons(probe)
    baseline = capture(probe.hwnd, output_size=None)
    base_arr = np.asarray(baseline.convert('RGB')).astype(np.int16)
    mask_rows = int(round(180.0 * scale))
    # The synthetic click can render the Show button's pressed state for one
    # frame before the tip paints; ignore that button so it is not mistaken
    # for the tip's first visible frame.
    show_box = local_box(probe, shows[0])
    pad = 8.0 * scale
    ignore = (
        max(0, int(math.floor(show_box[0] - pad))),
        max(0, int(math.floor(show_box[1] - pad))),
        int(math.ceil(show_box[2] + pad)),
        int(math.ceil(show_box[3] + pad)),
    )
    frames = collect_frames(
        probe, base_arr, mask_rows, 420.0, center(probe, shows[0]), ignore
    )
    wait_readout(probe, 0, {'Open': 'true', 'Opened': 1, 'Closed': 'none'}, timeout=2)
    wait_group(probe, TITLE, True, timeout=2)
    geometry = check_sample1_geometry(probe)
    visible = [(ms, bbox) for ms, _, bbox in frames if bbox is not None]
    assert visible, 'reduced motion: tip never painted'
    assert visible[0][0] <= 150.0, f'reduced motion: first frame at {visible[0][0]:.1f}ms'
    settled = visible[-1][1]
    for ms, bbox in visible:
        assert all(abs(bbox[i] - settled[i]) <= 2 for i in (0, 1, 2)), (
            f'reduced motion: expand animated at {ms:.1f}ms ({bbox} vs {settled})'
        )
    image = capture(probe.hwnd, output_size=None)
    image.save(probe.out / 'reduced-open.png')
    open_records = [{'ms': round(ms, 1), 'bbox': bbox} for ms, _, bbox in frames]
    save_trace(probe.out / 'reduced-open-trace.json', open_records, {
        'instant': True,
        'first_visible_ms': round(visible[0][0], 1),
        'visible_frames': len(visible),
        'settled_bbox': settled,
    })

    close_point = center(probe, one(probe, 'Close', 'Button'))
    close_frames = collect_frames(
        probe, base_arr, mask_rows, 320.0, close_point, ignore
    )
    wait_readout(probe, 0, {'Open': 'false', 'Opened': 1, 'Closed': 'close-button'},
                 timeout=2)
    wait_group(probe, TITLE, False, timeout=2)
    close_visible = [(ms, bbox) for ms, _, bbox in close_frames if bbox is not None]
    gone = [(ms, bbox) for ms, _, bbox in close_frames if bbox is None]
    assert gone, 'reduced motion: tip never unmounted during close capture'
    assert gone[0][0] <= 250.0, f'reduced motion: unmount took {gone[0][0]:.1f}ms'
    for ms, bbox in close_visible:
        assert all(abs(bbox[i] - settled[i]) <= 2 for i in (0, 1, 2)), (
            f'reduced motion: contract animated at {ms:.1f}ms ({bbox} vs {settled})'
        )
    close_records = [{'ms': round(ms, 1), 'bbox': bbox} for ms, _, bbox in close_frames]
    save_trace(probe.out / 'reduced-close-trace.json', close_records, {
        'instant': True,
        'gone_ms': round(gone[0][0], 1),
        'visible_frames': len(close_visible),
        'geometry': geometry,
    })


CASES = {
    'light': light_case,
    'dark': dark_case,
    'high-contrast-preview': contrast_case,
    'reduced-motion': reduced_case,
}

EXTRA_FLAGS = {
    'reduced-motion': ['--reduced-motion'],
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    run('teaching_tip', check, cases=tuple(CASES), extra_flags=EXTRA_FLAGS)
