"""Exercise the standalone Border specimen.

The specimen is the Border component on its own: no navigation, no copy. This
probe checks the Gallery sample, BackgroundSizing, the unclipped child, empty
measurement, unequal edges, and the BackgroundTransition trajectories
(default 150 ms, custom 600 ms, reverse, interruption, clear, no transition and
reduced motion), in light, dark and high-contrast previews.

The probe never moves the pointer or activates the window: buttons are invoked
with posted window messages, UIA is read only between interactions, and frames
come from PrintWindow.
"""

import time
from pathlib import Path

from smoke_windows import (
    capture,
    click,
    eventually,
    helpers,
    named,
)

GALLERY_TEXT = 'Text inside a border'

# Static geometry and motion colours shared with `showcase/src/bin/border.rs`.
BACKGROUND = (200, 16, 46)
CHILD_GREEN = (16, 124, 16)
NO_CLIP_PURPLE = (122, 31, 162)
EMPTY_ORANGE = (247, 99, 12)
EMPTY_BLUE = (0, 80, 200)
UNEQUAL_TEAL = (0, 183, 195)
UNEQUAL_MAGENTA = (180, 0, 158)
UNEQUAL_YELLOW = (255, 185, 0)
YELLOW = (255, 215, 0)
WHITE = (255, 255, 255)
GALLERY_BACKGROUNDS = {
    'Green': (0, 128, 0),
    'Yellow': (255, 255, 0),
    'Blue': (0, 0, 255),
    'White': WHITE,
}
GALLERY_BORDERS = {
    'Green': (0, 100, 0),
    'Yellow': YELLOW,
    'Blue': (0, 0, 139),
    'White': WHITE,
}

RED = (232, 17, 35)
BLUE = (0, 120, 212)
GREEN = (16, 124, 16)

# 50% alpha blue: (0, 80, 200, 128/255).
BORDER_RGB = (0, 80, 200)
BORDER_ALPHA = 128 / 255


def distance(a, b):
    return max(abs(a[i] - b[i]) for i in range(3))


def blend(under, over=BORDER_RGB, alpha=BORDER_ALPHA):
    return tuple(round(under[i] * (1 - alpha) + over[i] * alpha) for i in range(3))


def exact_regions(image, target, tol=2, step=2, min_cells=4):
    """Connected regions of `target`, as exact (left, top, right, bottom) pixel boxes.

    A coarse grid finds connected components and their neighbourhoods; the
    exact bounds then come from every matching pixel in that neighbourhood.
    Boxes exclude the far edge, like PIL crops.
    """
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


def one_region(image, target, label, tol=2, min_cells=4):
    regions = exact_regions(image, target, tol=tol, min_cells=min_cells)
    assert len(regions) == 1, f'{label}: {len(regions)} {target} regions: {regions}'
    return regions[0]


def pixels(box):
    left, top, right, bottom = box
    return right - left, bottom - top


def dips(value, scale):
    return value / scale


def assert_close(actual, expected, tolerance, label):
    assert abs(actual - expected) <= tolerance, (
        f'{label}: {actual:.1f} DIP, expected {expected:.1f} ± {tolerance:.1f}')


def assert_color(actual, expected, tolerance, label):
    assert distance(actual, expected) <= tolerance, (
        f'{label}: {actual}, expected {expected} ± {tolerance}')


def client_point(probe, name, role='Button'):
    nodes = named(probe.automation.request('tree'), name, role)
    assert len(nodes) == 1, f'{name!r} appears {len(nodes)} times in UI Automation'
    left, top, width, height = nodes[0]['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left + width / 2 - ox), round(top + height / 2 - oy)


def node(probe, name, role):
    nodes = named(probe.automation.request('tree'), name, role)
    assert len(nodes) == 1, f'{name!r} appears {len(nodes)} times in UI Automation'
    return nodes[0]


def click_named(probe, name):
    click(probe.hwnd, *client_point(probe, name))


def client_box(probe, node):
    ox, oy = helpers.client_origin(probe.hwnd)
    left, top, width, height = node['bounds']
    return left - ox, top - oy, width, height


def group_radio(probe, group_name, option):
    """The radio called `option` inside the named `fluent_radio_buttons` group."""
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
    slider = node(probe, 'BorderThickness', 'Slider')
    return round(slider['range']['value'])


def gallery_sample(probe):
    """The Gallery sample's text rect and a point in its left padding."""
    tx, ty, tw, th = client_box(probe, node(probe, GALLERY_TEXT, 'Text'))
    pad_x = round(tx - 4 * probe.scale)
    mid_y = round(ty + th / 2)
    return (tx, ty, tw, th), (pad_x, mid_y)


def gallery_padding_color(probe):
    _, point = gallery_sample(probe)
    return frame(probe).getpixel(point)


def wait_gallery_padding(probe, color, label):
    eventually(lambda: distance(gallery_padding_color(probe), color) <= 2,
               f'{label}: padding never became {color}, last {gallery_padding_color(probe)}',
               interval=0.05)


def measure_gallery_border(probe, border_color, background_color):
    """Measure the rendered border band on every side, in DIP.

    Scans outwards from a point in the 8 DIP padding: right of the text for
    the horizontal sides, and above/below it for the vertical sides. Using
    the text's current UIA rect follows the content as BorderThickness moves it.
    """
    image = frame(probe)
    scale = probe.scale
    (tx, ty, tw, th), (pad_x, mid_y) = gallery_sample(probe)
    pad_right = round(tx + tw + 4 * scale)

    def scan(x, y, dx, dy):
        assert_color(image.getpixel((x, y)), background_color, 3,
                     'border scan must start inside the background')
        for _ in range(max(image.size)):
            color = image.getpixel((x, y))
            if distance(color, background_color) <= 3:
                x += dx
                y += dy
                continue
            count = 0
            while distance(image.getpixel((x, y)), border_color) <= 4:
                count += 1
                x += dx
                y += dy
                if not (0 <= x < image.width and 0 <= y < image.height):
                    break
            return count
        raise AssertionError('border scan: never left the background')

    return tuple(scan(x, y, dx, dy) / scale for x, y, dx, dy in [
        (pad_x, mid_y, -1, 0),
        (pad_right, mid_y, 1, 0),
        (pad_x, mid_y, 0, -1),
        (pad_x, mid_y, 0, 1),
    ])


def wait_gallery_border(probe, border_color, background_color, expected_dip, label):
    deadline = time.monotonic() + 2.0
    last = None
    while time.monotonic() < deadline:
        try:
            dims = measure_gallery_border(probe, border_color, background_color)
        except AssertionError:
            time.sleep(0.04)
            continue
        last = dims
        if all(abs(value - expected_dip) <= 1.5 for value in dims):
            print(f'gallery {label}: left/top/right/bottom '
                  f'{dims[0]:.1f}/{dims[2]:.1f}/{dims[1]:.1f}/{dims[3]:.1f} DIP', flush=True)
            return
        time.sleep(0.04)
    raise AssertionError(f'{label}: border bands {last}, expected {expected_dip} DIP')


def slider_track_point(probe, fraction):
    """A point on the BorderThickness slider's rail at `fraction` of its width."""
    slider = node(probe, 'BorderThickness', 'Slider')
    left, top, width, height = client_box(probe, slider)
    image = frame(probe)
    canvas = canvas_color(image)
    ints = (round(left), round(top), round(width), round(height))
    l, t, w, h = ints
    best_y, best_score = None, -1
    for y in range(t, t + h):
        score = sum(1 for x in range(l, l + w)
                    if distance(image.getpixel((x, y)), canvas) > 6)
        if score > best_score:
            best_y, best_score = y, score
    assert best_y is not None, 'slider: no rail row found'
    return round(l + fraction * w), best_y


def click_slider(probe, fraction):
    x, y = slider_track_point(probe, fraction)
    click(probe.hwnd, x, y)


def canvas_color(image):
    return image.getpixel((image.width - 8, 8))


def frame(probe):
    return capture(probe.hwnd, output_size=None)


def outer_bounds_from_region(image, box, canvas, label):
    """Scan outwards from the middle of a solid box to the page edge."""
    left, top, right, bottom = box
    cx = (left + right) // 2
    cy = (top + bottom) // 2
    pixels_ = image.load()

    def scan(x, y, dx, dy):
        # Walk from inside the solid box until the page shows; the last
        # non-page pixel is the outer edge of the padding/border around it.
        last = (x, y)
        for _ in range(max(image.size) * 2):
            if not (0 <= x < image.width and 0 <= y < image.height):
                break
            if distance(pixels_[x, y], canvas) <= 2:
                return last
            last = (x, y)
            x += dx
            y += dy
        raise AssertionError(f'{label}: no page edge found')

    outer_left = scan(cx, cy, -1, 0)[0]
    outer_right = scan(cx, cy, 1, 0)[0] + 1
    outer_top = scan(cx, cy, 0, -1)[1]
    outer_bottom = scan(cx, cy, 0, 1)[1] + 1
    return (outer_left, outer_top, outer_right, outer_bottom)


def check_gallery(probe):
    image = frame(probe)
    scale = probe.scale
    yellow = one_region(image, YELLOW, 'gallery border', tol=2)
    left, top, right, bottom = yellow
    width, height = pixels(yellow)

    text = node(probe, GALLERY_TEXT, 'Text')
    ox, oy = helpers.client_origin(probe.hwnd)
    tx, ty = text['bounds'][0] - ox, text['bounds'][1] - oy

    # The border is 2 DIP on every side around the white InnerBorderEdge fill.
    assert_close(dips(tx - left, scale), 10.0, 2.0, 'gallery text left inset (2 border + 8 padding)')
    assert_close(dips(ty - top, scale), 7.0, 2.0, 'gallery text top inset (2 border + 5 padding)')
    assert dips(width, scale) > 100.0 and dips(height, scale) > 30.0, 'gallery border is auto-sized'

    # The options add small white radio indicators; the border's white fill is
    # the largest white region.
    whites = exact_regions(image, WHITE, tol=2)
    assert whites, 'gallery background: no white region found'
    white = max(whites, key=lambda box: (box[2] - box[0]) * (box[3] - box[1]))
    wl, wt, wr, wb = white
    assert_close(dips(wl - left, scale), 2.0, 1.2, 'gallery border left thickness')
    assert_close(dips(right - wr, scale), 2.0, 1.2, 'gallery border right thickness')
    assert_close(dips(wt - top, scale), 2.0, 1.2, 'gallery border top thickness')
    assert_close(dips(bottom - wb, scale), 2.0, 1.2, 'gallery border bottom thickness')

    # The black 18 DIP text is painted on the white fill.
    crop = image.crop((wl + 2, wt + 2, wr - 2, wb - 2))
    dark = sum(1 for r, g, b in crop.getdata() if max(r, g, b) <= 48)
    assert dark >= round(120 * scale * scale), f'gallery text paints only {dark} dark pixels'
    assert image.getpixel(((wl + wr) // 2, wt + 1)) == WHITE, 'gallery interior is not white'
    print(f'gallery: border {width}x{height}px, inner {pixels(white)}px, dark text pixels {dark}', flush=True)

    # The WinUI Gallery options: BorderThickness 0..10 (step 1, value 2), and
    # the Background / BorderBrush radio groups with their defaults selected.
    slider = node(probe, 'BorderThickness', 'Slider')
    limits = slider['range']
    assert limits is not None, 'BorderThickness slider has no range'
    assert_close(float(limits['minimum']), 0.0, 0.0, 'BorderThickness minimum')
    assert_close(float(limits['maximum']), 10.0, 0.0, 'BorderThickness maximum')
    assert_close(float(limits['value']), 2.0, 0.0, 'BorderThickness default')
    for group, default in [('Background', 'White'), ('BorderBrush', 'Yellow')]:
        for option in GALLERY_BACKGROUNDS:
            assert_radio_selected(probe, group, option, option == default)
    print('gallery options: BorderThickness 0..10 value 2; Background=White; BorderBrush=Yellow',
          flush=True)

    # Background radios change the inner fill immediately; the border stays put.
    for option, color in GALLERY_BACKGROUNDS.items():
        click_radio(probe, 'Background', option)
        assert_radio_selected(probe, 'Background', option, True)
        wait_gallery_padding(probe, color, f'Background {option}')
        print(f'gallery Background {option}: fill {color}', flush=True)

    # BorderBrush radios change the band on all four sides immediately.
    for option in ('Green', 'Yellow', 'Blue'):
        click_radio(probe, 'BorderBrush', option)
        assert_radio_selected(probe, 'BorderBrush', option, True)
        wait_gallery_border(probe, GALLERY_BORDERS[option], WHITE, 2.0,
                            f'BorderBrush {option}')
    # White on white would merge with the fill, so put a blue background behind
    # the white border to measure it.
    click_radio(probe, 'Background', 'Blue')
    wait_gallery_padding(probe, GALLERY_BACKGROUNDS['Blue'], 'Background Blue for white border')
    click_radio(probe, 'BorderBrush', 'White')
    assert_radio_selected(probe, 'BorderBrush', 'White', True)
    wait_gallery_border(probe, WHITE, GALLERY_BACKGROUNDS['Blue'], 2.0,
                        'BorderBrush White over Blue')
    click_radio(probe, 'Background', 'White')
    wait_gallery_padding(probe, WHITE, 'Background White restore')
    click_radio(probe, 'BorderBrush', 'Yellow')
    assert_radio_selected(probe, 'BorderBrush', 'Yellow', True)
    wait_gallery_border(probe, YELLOW, WHITE, 2.0, 'BorderBrush Yellow restore')

    # The slider drives BorderThickness reactively; posted clicks on the rail
    # jump to 5, 10 and 0 and the rendered band follows on every side.
    for fraction, expected in [(0.5, 5.0), (0.98, 10.0), (0.06, 0.0), (0.5, 5.0)]:
        click_slider(probe, fraction)
        eventually(lambda: slider_value(probe) == round(expected),
                   f'BorderThickness slider never reached {expected}', interval=0.1)
        wait_gallery_border(probe, YELLOW, WHITE, expected,
                            f'BorderThickness {expected:.0f}')


def check_sizing_pair(image, scale, canvas):
    greens = exact_regions(image, CHILD_GREEN, tol=2)
    assert len(greens) == 2, f'expected two green children, got {greens}'
    inner_child, outer_child = sorted(greens, key=lambda box: box[0])
    boxes = []
    for label, child in [('InnerBorderEdge', inner_child), ('OuterBorderEdge', outer_child)]:
        outer = outer_bounds_from_region(image, child, canvas, label)
        boxes.append((label, outer, child))
        assert_close(dips(outer[2] - outer[0], scale), 260.0, 2.0, f'{label} width')
        assert_close(dips(outer[3] - outer[1], scale), 140.0, 2.0, f'{label} height')
        # Child fills the content box: border 8 + padding 10 on every side.
        ol, ot, or_, ob = outer
        cl, ct, cr, cb = child
        assert_close(dips(cl - ol, scale), 18.0, 1.5, f'{label} child left inset')
        assert_close(dips(ct - ot, scale), 18.0, 1.5, f'{label} child top inset')
        assert_close(dips(or_ - cr, scale), 18.0, 1.5, f'{label} child right inset')
        assert_close(dips(ob - cb, scale), 18.0, 1.5, f'{label} child bottom inset')
        cx, cy = (ol + or_) // 2, (ot + ob) // 2
        # Padding band shows the background; the outer rounded corner shows the page.
        assert_color(image.getpixel((round(ol + 13 * scale), cy)), BACKGROUND, 3,
                     f'{label} padding background')
        assert_color(image.getpixel((round(ol + 4 * scale), cy)),
                     blend(canvas) if label == 'InnerBorderEdge' else blend(BACKGROUND),
                     7, f'{label} 8 DIP border at mid-band')
        assert_color(image.getpixel((ol + 1, ot + 1)), canvas, 4, f'{label} outer rounded corner')
    (_, inner_box, _), (_, outer_box, _) = boxes
    inner_band = image.getpixel((round(inner_box[0] + 4 * scale),
                                 (inner_box[1] + inner_box[3]) // 2))
    outer_band = image.getpixel((round(outer_box[0] + 4 * scale),
                                 (outer_box[1] + outer_box[3]) // 2))
    assert distance(inner_band, outer_band) >= 25, (
        f'BackgroundSizing did not change the border band: inner {inner_band}, outer {outer_band}')
    print(f'sizing: inner band {inner_band} over page, outer band {outer_band} over background',
          flush=True)


def check_geometry(probe):
    image = frame(probe)
    scale = probe.scale
    canvas = canvas_color(image)

    check_sizing_pair(image, scale, canvas)

    # WinUI's Border does not clip the child to the rounded corners.
    clip_box = one_region(image, NO_CLIP_PURPLE, 'no-clip child', tol=2)
    assert_close(dips(clip_box[2] - clip_box[0], scale), 140.0, 2.0, 'no-clip child width')
    assert_close(dips(clip_box[3] - clip_box[1], scale), 140.0, 2.0, 'no-clip child height')
    l, t, r, b = clip_box
    for x, y, label in [(l + 1, t + 1, 'top-left'), (r - 2, t + 1, 'top-right'),
                        (l + 1, b - 2, 'bottom-left'), (r - 2, b - 2, 'bottom-right')]:
        assert_color(image.getpixel((x, y)), NO_CLIP_PURPLE, 3, f'no-clip {label} corner')
    print('no-clip: purple child reaches all four rounded-corner pixels', flush=True)

    # An empty Border measures to border (6) + padding (10) = 32 DIP, and its
    # inner background fills the 20 DIP box inside the border.
    orange = one_region(image, EMPTY_ORANGE, 'empty background', tol=2, min_cells=2)
    ow, oh = pixels(orange)
    assert_close(dips(ow, scale), 20.0, 1.5, 'empty inner background width')
    assert_close(dips(oh, scale), 20.0, 1.5, 'empty inner background height')
    outer = outer_bounds_from_region(image, orange, canvas, 'empty')
    total_w = dips(outer[2] - outer[0], scale)
    total_h = dips(outer[3] - outer[1], scale)
    assert_close(total_w, 32.0, 2.0, 'empty border measured width (2*6 + 2*10)')
    assert_close(total_h, 32.0, 2.0, 'empty border measured height (2*6 + 2*10)')
    mx = (orange[0] + orange[2]) // 2
    my = (orange[1] + orange[3]) // 2
    assert_color(image.getpixel((round(outer[0] + 3 * scale), my)), EMPTY_BLUE, 4,
                 'empty border band (3 DIP into 6 DIP border)')
    assert_color(image.getpixel((outer[0] - 1, outer[1] - 1)), canvas, 2,
                 'outside empty border')
    print(f'empty: orange {ow}x{oh}px (20 DIP), total {total_w:.1f}x{total_h:.1f} DIP', flush=True)

    # Unequal border [4, 12, 8, 20] and padding [6, 10, 14, 18].
    yellow = one_region(image, UNEQUAL_YELLOW, 'unequal child', tol=2)
    outer = outer_bounds_from_region(image, yellow, canvas, 'unequal')
    ol, ot, or_, ob = outer
    cl, ct, cr, cb = yellow
    assert_close(dips(cl - ol, scale), 20.0 + 18.0, 2.0, 'unequal left border+padding')
    assert_close(dips(or_ - cr, scale), 12.0 + 10.0, 2.0, 'unequal right border+padding')
    assert_close(dips(ct - ot, scale), 4.0 + 6.0, 2.0, 'unequal top border+padding')
    assert_close(dips(ob - cb, scale), 8.0 + 14.0, 2.0, 'unequal bottom border+padding')
    cy = (ot + ob) // 2
    cx = (ol + or_) // 2
    assert_color(image.getpixel((round(ol + 10 * scale), cy)), UNEQUAL_MAGENTA, 3,
                 'unequal left border (20 DIP mid-band)')
    assert_color(image.getpixel((round(ol + 29 * scale), cy)), UNEQUAL_TEAL, 3,
                 'unequal left padding (18 DIP mid-band)')
    assert_color(image.getpixel((cx, round(ot + 2 * scale))), UNEQUAL_MAGENTA, 3,
                 'unequal top border (4 DIP mid-band)')
    assert_color(image.getpixel((cx, round(ot + 7 * scale))), UNEQUAL_TEAL, 3,
                 'unequal top padding (6 DIP mid-band)')
    print(f'unequal: outer {pixels(outer)}px, gaps left/right/top/bottom '
          f'{dips(cl - ol, scale):.1f}/{dips(or_ - cr, scale):.1f}/'
          f'{dips(ct - ot, scale):.1f}/{dips(ob - cb, scale):.1f} DIP', flush=True)


# Motion ---------------------------------------------------------------------


def arena_bounds(probe):
    image = frame(probe)
    red = one_region(image, RED, 'initial motion background', tol=2)
    assert_close(dips(red[2] - red[0], probe.scale), 360.0, 2.0, 'motion arena width')
    assert_close(dips(red[3] - red[1], probe.scale), 200.0, 2.0, 'motion arena height')
    return red


def sample_point(bounds):
    left, top, right, bottom = bounds
    return (left + right) // 2, (top + bottom) // 2


def sample_frame(probe, point):
    image = frame(probe)
    return image.getpixel(point), canvas_color(image)


def color_at(probe, point):
    return sample_frame(probe, point)[0]


def wait_for_color(probe, point, color, timeout=1.5, tolerance=2):
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        last = color_at(probe, point)
        if distance(last, color) <= tolerance:
            return
        time.sleep(0.02)
    raise AssertionError(f'colour never reached {color}: last {last}')


def capture_loop(probe, point, seconds, *, click_name=None, click_at=None,
                 handoff_point=None, handoff_when=None, state=None):
    """Capture frames around a posted click; never touch UIA inside the loop.

    Samples are (ms since the first click, rgb at `point`, capture ms). If
    `handoff_point`/`handoff_when` are given, the second click is posted right
    after the first captured frame whose colour satisfies `handoff_when`, so
    the interruption waits for a visible in-flight frame instead of a fixed
    wall-clock delay that capture cost could push past the animation.
    """
    assert (handoff_point is None) == (handoff_when is None)
    x, y = client_point(probe, click_name) if click_name else click_at
    start = time.monotonic()
    click(probe.hwnd, x, y)
    handoff_done = False
    samples = []
    while time.monotonic() - start < seconds:
        a = time.monotonic()
        image = frame(probe)
        b = time.monotonic()
        color = image.getpixel(point)
        samples.append((((a + b) / 2 - start) * 1000, color, (b - a) * 1000))
        if not handoff_done and handoff_when is not None and handoff_when(color):
            click(probe.hwnd, *handoff_point)
            handoff_done = True
            if state is not None:
                state['handoff'] = True
                state['trigger_ms'] = samples[-1][0]
                state['trigger_color'] = color
    if state is not None:
        state.setdefault('handoff', False)
    return samples


def project_onto(color, start, end):
    """Fraction along start -> end and the worst RGB residual at that fraction."""
    delta = [end[i] - start[i] for i in range(3)]
    length = sum(d * d for d in delta)
    if length == 0:
        return 0.0, distance(color, start)
    offset = [color[i] - start[i] for i in range(3)]
    progress = sum(delta[i] * offset[i] for i in range(3)) / length
    residual = max(abs(start[i] + progress * delta[i] - color[i]) for i in range(3))
    return progress, residual


def analyze_transition(samples, start, end, expected_ms, label, *, require_linear=False,
                       rgb_tolerance=8):
    """Check a monotonic start -> end trajectory and return its fitted duration.

    The animation start is unknown (the posted click is handled on a later
    frame), so fit `t = t0 + duration * progress` over the intermediate frames
    plus the first settled frame. Linear RGB interpolation is checked by the
    residual of every frame from the start -> end colour line.
    """
    measured = [(t, c) for t, c, _ in samples]
    first = next((i for i, (_, c) in enumerate(measured)
                  if distance(c, start) > 4), None)
    assert first is not None, f'{label}: no frame changed from {start}: {measured}'
    settled = next((i for i in range(first, len(measured))
                    if distance(measured[i][1], end) <= 3), None)
    assert settled is not None, f'{label}: never settled at {end}: {measured}'
    assert distance(measured[-1][1], end) <= 3, (
        f'{label}: final frame {measured[-1][1]} is not {end}')
    for i in range(settled, len(measured)):
        assert distance(measured[i][1], end) <= 3, (
            f'{label}: left the target after settling: {measured[i]}')

    fitted = []
    for t, color in measured[first:settled + 1]:
        progress, residual = project_onto(color, start, end)
        assert residual <= rgb_tolerance, (
            f'{label}: {color} at {t:.1f} ms is {residual:.1f} off the RGB line '
            f'{start}->{end} (progress {progress:.3f})')
        fitted.append((t, min(1.0, max(0.0, progress)), residual))
    intermediates = [(t, p) for t, p, _ in fitted if 0.03 < p < 0.97]
    assert len(intermediates) >= 2, (
        f'{label}: only {len(intermediates)} intermediate frames: {fitted}')
    for _, p, _ in fitted[1:]:
        assert p >= -0.02, f'{label}: trajectory went backwards: {fitted}'
    progresses = [p for _, p, _ in fitted]
    assert all(b >= a - 0.02 for a, b in zip(progresses, progresses[1:])), (
        f'{label}: progress is not monotonic: {fitted}')

    # Least-squares fit of t against progress over all changed frames.
    mean_p = sum(p for _, p, _ in fitted) / len(fitted)
    mean_t = sum(t for t, _, _ in fitted) / len(fitted)
    var_p = sum((p - mean_p) ** 2 for _, p, _ in fitted)
    cov = sum((t - mean_t) * (p - mean_p) for t, p, _ in fitted)
    assert var_p > 0.01, f'{label}: too little progress range: {fitted}'
    slope = cov / var_p
    intercept = mean_t - slope * mean_p
    residuals = [abs(t - (intercept + slope * p)) for t, p, _ in fitted]
    max_time_residual = max(residuals)
    ss_tot = sum((t - mean_t) ** 2 for t, _, _ in fitted)
    ss_res = sum(r * r for r in residuals)
    r_squared = 1.0 - ss_res / ss_tot if ss_tot > 0 else 1.0

    tolerance = max(45.0, expected_ms * 0.12)
    assert abs(slope - expected_ms) <= tolerance, (
        f'{label}: fitted duration {slope:.1f} ms, expected {expected_ms} ± {tolerance:.0f} ms '
        f'({fitted})')
    # One frame of capture latency plus colour rounding; a non-linear curve
    # over 600 ms bends by tens of milliseconds and fails this residual.
    allowed_ms = 34.0 if expected_ms >= 400 else 28.0
    assert max_time_residual <= allowed_ms, (
        f'{label}: trajectory is not linear: max {max_time_residual:.1f} ms off the fitted line '
        f'({fitted})')
    if require_linear:
        assert r_squared >= 0.985, f'{label}: linear fit R² {r_squared:.4f} ({fitted})'
    first_change = measured[first][0]
    settled_at = measured[settled][0]
    print(f'{label}: start {start} -> {end}, click {samples[0][0]:.1f} ms, '
          f'{len(fitted)} changed frames, first change {first_change:.1f} ms, '
          f'settled {settled_at:.1f} ms, fit duration {slope:.1f} ms, '
          f'max line residual {max_time_residual:.1f} ms, R² {r_squared:.4f}', flush=True)
    for t, p, residual in fitted:
        color = next(c for ts, c, _ in samples if abs(ts - t) < 1e-9)
        print(f'  t={t:7.1f} ms  p={p:.3f}  rgb={color}  rgb-line residual={residual:.1f}',
              flush=True)
    return slope


def wait_readout(probe, text):
    eventually(lambda: any(n['name'] == text for n in probe.automation.request('tree')),
               f'{text!r} never appeared')


def check_motion(probe):
    bounds = arena_bounds(probe)
    point = sample_point(bounds)
    baseline, canvas = sample_frame(probe, point)
    assert_color(baseline, RED, 2, 'motion initial colour')
    print(f'motion: arena {bounds}, sample point {point}, canvas {canvas}, scale {probe.scale}',
          flush=True)

    # Default 150 ms linear red -> blue.
    samples = capture_loop(probe, point, 0.42, click_name='Set background to blue')
    analyze_transition(samples, RED, BLUE, 150.0, 'default 150 ms red->blue')
    wait_readout(probe, 'Background changes: 1')
    assert_color(color_at(probe, point), BLUE, 2, 'settled blue')

    # Reverse blue -> red with the same default duration.
    samples = capture_loop(probe, point, 0.42, click_name='Set background to red')
    analyze_transition(samples, BLUE, RED, 150.0, 'reverse 150 ms blue->red')
    wait_readout(probe, 'Background changes: 2')

    # 600 ms custom duration; enough frames to distinguish a linear curve
    # from an eased one.
    click_named(probe, 'Background duration 600 ms')
    wait_readout(probe, 'BackgroundTransition: enabled, 600 ms')
    assert_color(color_at(probe, point), RED, 2, 'red before slow run')
    samples = capture_loop(probe, point, 1.00, click_name='Set background to blue')
    analyze_transition(samples, RED, BLUE, 600.0, 'custom 600 ms red->blue',
                       require_linear=True)
    wait_readout(probe, 'Background changes: 3')

    # Back to the default 150 ms, then interrupt red -> blue with green while
    # the first animation is in flight.
    click_named(probe, 'Background duration 150 ms')
    wait_readout(probe, 'BackgroundTransition: enabled, 150 ms')
    click_named(probe, 'Set background to red')
    wait_for_color(probe, point, RED, timeout=1.0)
    green_button = client_point(probe, 'Set background to green')
    state = {}

    def in_flight(color):
        progress, residual = project_onto(color, RED, BLUE)
        return residual <= 8 and 0.05 <= progress <= 0.90

    samples = capture_loop(probe, point, 0.50, click_name='Set background to blue',
                           handoff_point=green_button, handoff_when=in_flight, state=state)
    assert state.get('handoff'), 'handoff: no mid-flight frame triggered the green click'
    print(f"handoff: second click posted after frame t={state['trigger_ms']:.1f} ms "
          f"rgb={state['trigger_color']}", flush=True)
    for t, c, _ in samples:
        print(f'  t={t:7.1f} ms  rgb={c}', flush=True)
    after_red = [(t, c) for t, c, _ in samples if distance(c, RED) > 4]
    assert after_red, 'handoff: red -> blue never started'
    # The frames that still sit on the red -> blue line were painted before the
    # green click was handled. The last of them is the on-screen colour the
    # restart must begin from.
    prefix = 0
    for _, color in after_red:
        progress, residual = project_onto(color, RED, BLUE)
        if residual <= 8 and -0.02 <= progress <= 0.98:
            prefix += 1
        else:
            break
    assert prefix >= 1, f'handoff: no red -> blue frame before the restart: {after_red}'
    restart_at = prefix - 1
    start_color = after_red[restart_at][1]
    assert distance(start_color, RED) > 8, (
        f'handoff: frame did not progress past red: {start_color}')
    post = after_red[restart_at:]
    assert_color(post[-1][1], GREEN, 3, 'handoff final green')
    first_after = next((color for _, color in post if distance(color, start_color) > 4), None)
    assert first_after is not None, f'handoff: green never started from {start_color}: {post}'
    assert distance(first_after, RED) >= distance(start_color, RED) - 8, (
        f'handoff: restart jumped back toward red: {first_after} after {start_color}')
    analyze_transition([(t, c, 0) for t, c in post], start_color, GREEN, 150.0,
                       'handoff restart from on-screen colour -> green', rgb_tolerance=30)
    wait_readout(probe, 'Background changes: 6')

    # Clearing to the fully transparent AdaptiveColor is immediate (WinUI's
    # null target), with no halfway frames.
    click_named(probe, 'Set background to blue')
    wait_for_color(probe, point, BLUE, timeout=1.0)
    wait_readout(probe, 'Background changes: 7')
    samples = capture_loop(probe, point, 0.20, click_name='Clear background')
    print('clear: frames after Clear background', flush=True)
    for t, c, _ in samples:
        print(f'  t={t:7.1f} ms  rgb={c}', flush=True)
    assert_color(samples[-1][1], canvas, 3, 'cleared background equals the page canvas')
    seen_clear = False
    for _, c, _ in samples:
        if distance(c, BLUE) <= 3:
            assert not seen_clear, 'clear: background flickered back to blue'
        elif distance(c, canvas) <= 3:
            seen_clear = True
        else:
            raise AssertionError(f'clear: an intermediate frame appeared: {c}, '
                                 f'blue {BLUE}, canvas {canvas}')
    assert seen_clear, f'clear: never reached the page canvas: {samples}'
    wait_readout(probe, 'Background changes: 8')

    # A fully transparent old background (WinUI's null) -> blue fades in over
    # the default 150 ms.
    samples = capture_loop(probe, point, 0.42, click_name='Set background to blue')
    analyze_transition(samples, canvas, BLUE, 150.0, 'transparent -> blue 150 ms fade-in')
    wait_readout(probe, 'Background changes: 9')

    # With BackgroundTransition off, colour changes are immediate.
    click_named(probe, 'Disable background transition')
    wait_readout(probe, 'BackgroundTransition: disabled, 150 ms')
    wait_for_color(probe, point, BLUE, timeout=1.0)
    samples = capture_loop(probe, point, 0.18, click_name='Set background to red')
    print('no-transition: frames after Set background to red', flush=True)
    for t, c, _ in samples:
        print(f'  t={t:7.1f} ms  rgb={c}', flush=True)
    assert_color(samples[-1][1], RED, 3, 'no-transition final red')
    seen_red = False
    for _, c, _ in samples:
        if distance(c, BLUE) <= 3:
            assert not seen_red, 'no-transition: reverted to blue'
        elif distance(c, RED) <= 3:
            seen_red = True
        else:
            raise AssertionError(f'no-transition: intermediate frame {c} between blue and red')
    assert seen_red, f'no-transition: never reached red: {samples}'
    wait_readout(probe, 'Background changes: 10')

    click_named(probe, 'Enable background transition')
    wait_readout(probe, 'BackgroundTransition: enabled, 150 ms')
    # Re-enabling must not itself change the settled colour.
    time.sleep(0.10)
    assert_color(color_at(probe, point), RED, 2, 're-enable keeps the red background')


def check_motion_reduced(probe):
    bounds = arena_bounds(probe)
    point = sample_point(bounds)
    baseline, canvas = sample_frame(probe, point)
    assert_color(baseline, RED, 2, 'reduced: initial red')

    samples = capture_loop(probe, point, 0.30, click_name='Set background to blue')
    print('reduced-motion: frames after Set background to blue', flush=True)
    for t, c, _ in samples:
        print(f'  t={t:7.1f} ms  rgb={c}', flush=True)
    assert_color(samples[-1][1], BLUE, 3, 'reduced: final blue')
    seen_blue = False
    for _, c, _ in samples:
        if distance(c, RED) <= 3:
            assert not seen_blue, 'reduced: reverted to red'
        elif distance(c, BLUE) <= 3:
            seen_blue = True
        else:
            raise AssertionError(f'reduced: intermediate frame {c} between red and blue')
    assert seen_blue, f'reduced: never reached blue: {samples}'

    # Clearing is already immediate; reducing motion must keep it so.
    samples = capture_loop(probe, point, 0.18, click_name='Clear background')
    assert_color(samples[-1][1], canvas, 3, 'reduced: clear reaches the page canvas')
    for _, c, _ in samples:
        assert distance(c, BLUE) <= 3 or distance(c, canvas) <= 3, (
            f'reduced: intermediate clear frame {c}')
    wait_readout(probe, 'Background changes: 2')


def check(probe, case, args):
    """Verify Border geometry, the child, and BackgroundTransition motion."""
    if case == 'gallery':
        check_gallery(probe)
    elif case == 'geometry':
        check_geometry(probe)
    elif case == 'motion':
        if args.reduced_motion:
            check_motion_reduced(probe)
        else:
            check_motion(probe)
    else:
        raise AssertionError(f'unknown Border case {case!r}')


if __name__ == '__main__':
    from specimen_cli import run

    run('border', check, cases=('gallery', 'geometry', 'motion'))
