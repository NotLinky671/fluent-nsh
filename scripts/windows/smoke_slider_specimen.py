"""Exercise the standalone Slider specimen.

The specimen is the Slider component on its own: no navigation, no
copy. This probe checks the shapes WinUI Gallery's Slider page shows — a bare
slider, a ranged one with a step, one with outside tick marks, a vertical one —
plus live range settings, a disabled slider, one slider per tick placement,
keyboard and pointer gestures, tooltip placement, and the three appearances.
Separate fixtures exercise offset tick grids and lifecycle changes in drag callbacks.
"""

import argparse
import ctypes
import re
import sys
import time
from contextlib import contextmanager
from pathlib import Path

from smoke_windows import (
    ROOT,
    specimen,
    capture,
    click,
    eventually,
    helpers,
    key,
    post,
    u,
)

SLIDER = 'ControlType.Slider'
RADIO = 'ControlType.RadioButton'
NUMBER_FIELD = ('ControlType.Spinner', 'ControlType.Edit')
TOLERANCE = 3

# WinUI composes these tokens over the theme canvas; the specimen paints them.
CASES = {
    'light': {
        'flags': ['--light'],
        'canvas': (243, 243, 243),
        'card': (255, 255, 255),
        # The samples sit on the card, so the rail composites over CardBackground.
        'rail': (141, 141, 141),
        'accent': (0, 103, 192),
        'ring': (255, 255, 255),
        # The disabled sample sits on the page canvas, not on a card.
        'rail_disabled': (166, 166, 166),
        'inline': (255, 255, 255),
        'tick_canvas': (134, 134, 134),
    },
    'dark': {
        'flags': ['--dark'],
        'canvas': (32, 32, 32),
        'card': (41, 41, 41),
        'rail': (158, 158, 158),
        'accent': (76, 194, 255),
        'ring': (69, 69, 69),
        'rail_disabled': (87, 87, 87),
        'inline': (30, 30, 30),
        'tick_canvas': (154, 154, 154),
    },
    'contrast': {
        'flags': ['--high-contrast-preview'],
        'canvas': (0, 0, 0),
        'card': (0, 0, 0),
        'rail': (255, 255, 255),
        'accent': (255, 255, 0),
        'ring': (0, 0, 0),
        'rail_disabled': (192, 192, 192),
        'inline': (255, 255, 255),
        'tick_canvas': (255, 255, 255),
    },
}

# name, width in DIPs, height in DIPs
SHAPES = [
    ('Slider1', 200.0, 32.0),
    # Slider2 adds a 4 DIP gap and one measured line of header text.
    ('Slider2', 200.0, 36.0),
    ('Slider3', 290.0, 32.0),
    # The vertical sample is the Gallery's 100 x 100 DIP box; the track sits in it.
    ('Slider4', 100.0, 100.0),
    ('Slider5', 200.0, 32.0),
    ('Slider6 none', 120.0, 32.0),
    ('Slider7 top left', 120.0, 32.0),
    ('Slider8 inline', 120.0, 32.0),
    ('Slider9 bottom right', 120.0, 32.0),
]


def executable() -> Path:
    name = 'slider.exe' if sys.platform.startswith('win') else 'slider'
    return ROOT / 'target' / 'debug' / name


def tree(probe):
    return probe.automation.request('tree')


def matching(nodes, name, role):
    roles = (role,) if isinstance(role, str) else role
    return [n for n in nodes if n['name'] == name and n['role'] in roles]


def node(probe, name, role=SLIDER):
    matches = matching(tree(probe), name, role)
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times with role {role} in UIA'
    return matches[0]


def readout_from(nodes, name):
    """The slider's value and, when present, its change and commit counts."""
    pattern = re.compile(rf'^{re.escape(name)}\.Value = (-?\d+(?:\.\d+)?)'
                         r'(?: changes=(\d+) commits=(\d+))?$')
    for candidate in nodes:
        match = pattern.match(candidate['name'])
        if match:
            return (float(match.group(1)),
                    int(match.group(2)) if match.group(2) else -1,
                    int(match.group(3)) if match.group(3) else -1)
    return None


def readout(probe, name):
    observed = readout_from(tree(probe), name)
    assert observed is not None, f'no readout for {name!r}'
    return observed


def value(probe, name):
    return readout(probe, name)[0]


def counts(probe, name):
    _, changes, commits = readout(probe, name)
    return changes, commits


def wait_for(probe, name, expected, *, tolerance=0, callbacks=None, state=None):
    """Wait for a matching UIA snapshot, not a stale value or count from another frame."""
    observed = None

    def check():
        nonlocal observed
        nodes = tree(probe)
        observed = readout_from(nodes, name)
        return (observed is not None
                and abs(observed[0] - expected) <= tolerance
                and (callbacks is None or observed[1:] == callbacks)
                and (state is None or state(nodes)))

    try:
        eventually(check, f'{name} did not settle')
    except AssertionError as error:
        wanted = f'{expected} ±{tolerance}'
        if callbacks is not None:
            wanted += f' with callback counts {callbacks}'
        raise AssertionError(f'{name}: expected {wanted} and requested UIA state; '
                             f'last readout {observed} ({error})') from error
    return observed[0]


def bounds(probe, name, role=SLIDER):
    """The element's client-area box in physical pixels."""
    x, y, width, height = node(probe, name, role)['bounds']
    origin = helpers.client_origin(probe.hwnd)
    return x - origin[0], y - origin[1], width, height


def vertical(name):
    return name in ('Slider4', 'Vertical ticks')


def point(probe, name, fraction):
    """The physical point at `fraction` of a slider's thumb travel."""
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    if vertical(name):
        travel = height - 18.0 * scale
        return round(left + width / 2), round(top + (1.0 - fraction) * travel + 9.0 * scale)
    travel = width - 18.0 * scale
    # The bottom 32 DIP is the plot even on Slider2, which has a header.
    return round(left + fraction * travel + 9.0 * scale), round(top + height - 16.0 * scale)


def press(probe, name, fraction):
    x, y = point(probe, name, fraction)
    packed = x | (y << 16)
    post(probe.hwnd, 0x0200, 0, packed)
    post(probe.hwnd, 0x0201, 1, packed)
    time.sleep(0.05)
    post(probe.hwnd, 0x0202, 0, packed)


def hold(probe, name, fraction):
    """Press and keep the button down, so a drag's tooltip can be read."""
    x, y = point(probe, name, fraction)
    packed = x | (y << 16)
    post(probe.hwnd, 0x0200, 0, packed)
    post(probe.hwnd, 0x0201, 1, packed)
    time.sleep(0.1)


def drag_to(probe, name, fraction):
    """Move a held press, without releasing it."""
    x, y = point(probe, name, fraction)
    post(probe.hwnd, 0x0200, 1, x | (y << 16))
    time.sleep(0.1)


def release(probe, name, fraction):
    x, y = point(probe, name, fraction)
    post(probe.hwnd, 0x0202, 0, x | (y << 16))
    time.sleep(0.1)


def drag(probe, name, start, end, steps=8):
    x0, y0 = point(probe, name, start)
    x1, y1 = point(probe, name, end)
    post(probe.hwnd, 0x0200, 0, x0 | (y0 << 16))
    post(probe.hwnd, 0x0201, 1, x0 | (y0 << 16))
    time.sleep(0.05)
    for step in range(1, steps + 1):
        x = round(x0 + (x1 - x0) * step / steps)
        y = round(y0 + (y1 - y0) * step / steps)
        post(probe.hwnd, 0x0200, 1, x | (y << 16))
        time.sleep(0.03)
    post(probe.hwnd, 0x0202, 0, x1 | (y1 << 16))


def lift(hwnd):
    """Lift a specimen above the harness window that covers the desktop."""
    set_window_pos = ctypes.windll.user32.SetWindowPos
    set_window_pos.argtypes = [
        ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
        ctypes.c_int, ctypes.c_int, ctypes.c_uint,
    ]
    set_window_pos(hwnd, -1, 0, 0, 0, 0, 0x0001 | 0x0002)


def top_most(probe):
    lift(probe.hwnd)


def away():
    u.SetCursorPos(2, 2)
    time.sleep(0.25)


def hover(probe, x, y):
    """Rest the real pointer on a client-area point: hover is a real pointer."""
    ox, oy = helpers.client_origin(probe.hwnd)
    u.SetCursorPos(x + ox, y + oy)
    time.sleep(0.45)


def near(actual, expected, tolerance=TOLERANCE):
    return all(abs(a - b) <= tolerance for a, b in zip(actual, expected))


def scroll(probe, notches=6):
    """Wheel inside the specimen; positive notches reveal the lower section."""
    width, height = helpers.client_size(probe.hwnd)
    origin = helpers.client_origin(probe.hwnd)
    # WM_MOUSEWHEEL carries screen coordinates. The scroller also hit-tests
    # the real pointer, so park it in the viewport before injecting the wheel.
    x, y = origin[0] + width // 2, origin[1] + height // 2
    ctypes.windll.user32.SetCursorPos(x, y)
    delta = -120 if notches > 0 else 120
    for _ in range(abs(notches)):
        post(probe.hwnd, 0x020A, (delta & 0xFFFF) << 16, (x & 0xFFFF) | ((y & 0xFFFF) << 16))
        time.sleep(0.2)


def visible_bounds(probe, name, role=SLIDER, margin=0):
    """Find a whole UIA box inside the client area, scrolling if necessary."""
    width, height = helpers.client_size(probe.hwnd)
    for _ in range(12):
        x, y, w, h = bounds(probe, name, role)
        if w > 0 and h > 0 and x >= 0 and x + w <= width and margin <= y <= height - h - margin:
            return x, y, w, h
        scroll(probe, -1 if y < margin else 1)
    raise AssertionError(f'{name!r} is outside the viewport at {(x, y, w, h)}')


def click_named(probe, name, role):
    x, y, w, h = visible_bounds(probe, name, role)
    click(probe.hwnd, round(x + w / 2), round(y + h / 2))


def select_radio(probe, name):
    click_named(probe, name, RADIO)
    eventually(lambda: node(probe, name, RADIO)['selected'], f'{name} was not selected')


def focus_number(probe, name):
    click_named(probe, name, NUMBER_FIELD)
    eventually(lambda: node(probe, name, NUMBER_FIELD)['focused'],
               f'{name} did not get keyboard focus')


def type_number(probe, name, old, new):
    focus_number(probe, name)
    # Avoid relying on a thread-global Ctrl+A modifier for the native input.
    # The field holds the known number after commit, so delete its digits.
    key(probe.hwnd, 0x24)  # Home
    for _ in str(old):
        key(probe.hwnd, 0x2E)  # Delete
        time.sleep(0.04)
    probe.type_text(str(new))
    time.sleep(0.15)  # Let the queued text edits reach the controlled field before submit.
    key(probe.hwnd, 0x0D)  # Enter


def key_on_focused_slider(probe, name, vk, expected):
    key(probe.hwnd, vk)
    wait_for(probe, name, expected,
             state=lambda nodes: any(n['focused'] for n in matching(nodes, name, SLIDER)))


def at_rail(probe, frame, name, fraction, dy):
    """A pixel `dy` DIP off the rail, `fraction` along the rail's full length."""
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    if vertical(name):
        return frame.getpixel((round(left + width / 2 + dy * scale),
                               round(top + (1.0 - fraction) * (height - 1) + 0.5)))
    return frame.getpixel((round(left + fraction * (width - 1) + 0.5),
                           round(top + height / 2 + dy * scale)))


def at_thumb(probe, frame, name, dy):
    """A pixel `dy` DIP above the thumb's centre."""
    fraction = 1.0 if name != 'Slider1' else value(probe, name) / 100.0
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    if vertical(name):
        travel = height - 18.0 * scale
        return frame.getpixel((round(left + width / 2 + dy * scale),
                               round(top + (1.0 - fraction) * travel + 9.0 * scale)))
    travel = width - 18.0 * scale
    return frame.getpixel((round(left + fraction * travel + 9.0 * scale),
                           round(top + height / 2 + dy * scale)))


def assert_geometry(probe):
    scale = probe.scale
    for name, width, height in SHAPES:
        observed_width = node(probe, name)['bounds'][2]
        observed_height = node(probe, name)['bounds'][3]
        assert abs(observed_width - width * scale) <= 2, \
            f'{name} is {observed_width} px wide, not {width} DIP'
        expected = height * scale
        if name == 'Slider2':
            # The header and the output use the same 14 DIP body font. Line
            # height varies with the system font and is not a fixed 20 DIP.
            line, = [n for n in tree(probe) if n['name'].startswith('Slider2.Value = ')]
            expected += line['bounds'][3]
        assert abs(observed_height - expected) <= 2, \
            f'{name} is {observed_height} px tall, expected {expected} px'


def assert_enabled(probe):
    assert not node(probe, 'Slider5')['enabled'], 'the disabled slider reports enabled'
    for name, _, _ in SHAPES:
        if name != 'Slider5':
            assert node(probe, name)['enabled'], f'{name} reports disabled'


def assert_colours(probe, case):
    # The thumb sits at 40% in every theme; sample the actual fill well away
    # from the thumb, rounded rail ends, and any hover/press variant.
    def resting_rails():
        image = frame(probe)
        return image if (near(at_rail(probe, image, 'Slider1', 0.2, 0), case['accent'])
                         and near(at_rail(probe, image, 'Slider1', 0.9, 0), case['rail'])) else None

    try:
        image = eventually(resting_rails, 'waiting for Slider1 rail and fill')
    except AssertionError as error:
        image = frame(probe)
        rail = at_rail(probe, image, 'Slider1', 0.9, 0)
        fill = at_rail(probe, image, 'Slider1', 0.2, 0)
        raise AssertionError(f'Slider1 rail {rail} / fill {fill}, expected '
                             f'{case["rail"]} / {case["accent"]}') from error

    # This sample sits at 40%, so the thumb occludes that tick. The other
    # outside ticks, including both endpoints, line up with the thumb travel.
    for fraction in (0.0, 0.2, 0.6, 0.8, 1.0):
        for dy in (-8, 8):
            pixels = ticks_at(probe, image, 'Slider3', fraction, dy)
            assert has_tick(pixels, case['rail'], case['card']), \
                f'Slider3 tick at {fraction:.0%}/{dy:+} misses the thumb axis: {pixels}'
    ring = at_thumb(probe, image, 'Slider1', -8)
    assert near(ring, case['ring']), f'the thumb ring is {ring}, not {case["ring"]}'


def assert_disabled(probe, case):
    frame = capture(probe.hwnd, output_size=None)
    disabled = at_rail(probe, frame, 'Slider5', 0.9, 0)
    assert near(disabled, case['rail_disabled']), \
        f'the disabled rail is {disabled}, not {case["rail_disabled"]}'


def dot_width(probe, name):
    """How wide the accent dot inside the thumb paints, in physical pixels."""
    frame = capture(probe.hwnd, output_size=None)
    left, top, width, height = bounds(probe, name)
    fraction = value(probe, name) / 100.0
    scale = probe.scale
    if vertical(name):
        centre = (round(left + width / 2),
                  round(top + (1.0 - fraction) * (height - 18.0 * scale) + 9.0 * scale))
    else:
        centre = (round(left + fraction * (width - 18.0 * scale) + 9.0 * scale),
                  round(top + height / 2))
    accent = frame.getpixel(centre)
    span = 0
    for direction in (-1, 1):
        step = 0
        while step < 40 and near(frame.getpixel((centre[0] + direction * step, centre[1])),
                                 accent, 24):
            span += 1
            step += 1
    return span - 1


def ticks_at(probe, frame, name, fraction, dy, reach=2):
    """Pixels around a thumb centre, offset from the rail by `dy` DIP."""
    x, y = point(probe, name, fraction)
    side = round(dy * probe.scale)
    offsets = range(-reach, reach + 1)
    if vertical(name):
        return [frame.getpixel((x + side, y + offset)) for offset in offsets]
    return [frame.getpixel((x + offset, y + side)) for offset in offsets]


def has_tick(pixels, tick, background):
    # A 1-DIP mark can straddle physical pixels. Accept a substantial blend
    # toward the expected tick from its backdrop, but not just any changed pixel.
    for coverage in (0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0):
        colour = tuple(round(base + coverage * (mark - base))
                       for mark, base in zip(tick, background))
        if any(near(pixel, colour, 12) for pixel in pixels):
            return True
    return False


def assert_tick_placements(probe, case):
    frame = capture(probe.hwnd, output_size=None)
    tick, canvas = case['tick_canvas'], case['canvas']

    absent = ticks_at(probe, frame, 'Slider6 none', 0.5, -8) + \
        ticks_at(probe, frame, 'Slider6 none', 0.5, 8)
    assert all(near(pixel, canvas) for pixel in absent), f'Slider6 paints ticks: {absent}'
    for name, side in (('Slider7 top left', -8), ('Slider9 bottom right', 8)):
        for fraction in (0.0, 0.5, 1.0):
            painted = ticks_at(probe, frame, name, fraction, side)
            empty = ticks_at(probe, frame, name, fraction, -side)
            assert has_tick(painted, tick, canvas), f'{name} tick missing at {fraction}: {painted}'
            assert all(near(pixel, canvas) for pixel in empty), \
                f'{name} paints an opposite tick at {fraction}: {empty}'
    # At 10% this inline mark sits on the filled rail, even in High Contrast
    # where the empty rail and inline mark are both white.
    inline = ticks_at(probe, frame, 'Slider8 inline', 0.1, 0)
    assert has_tick(inline, case['inline'], case['accent']), \
        f'the inline tick is {inline}, not {case["inline"]}'


def assert_interactions(probe):
    name = 'Slider1'
    visible_bounds(probe, name)
    # A click on the track jumps the value and settles it exactly once.
    press(probe, name, 0.25)
    start = wait_for(probe, name, 25.0, tolerance=1, callbacks=(1, 1))

    # A press on the thumb drags from where the thumb already is.
    drag(probe, name, start / 100.0, 0.75)
    end = wait_for(probe, name, 75.0, tolerance=1,
                   state=lambda nodes: readout_from(nodes, name)[2] == 2)

    # The terminal location can arrive in End alone, without any intervening Move.
    changes, commits = counts(probe, name)
    hold(probe, name, end / 100.0)
    release(probe, name, 0.96)
    end = wait_for(probe, name, 96.0, tolerance=1, callbacks=(changes + 1, commits + 1))

    # The final End must supersede an older Move location, and a Move after
    # End may not advance or commit the finished drag.
    hold(probe, name, end / 100.0)
    drag_to(probe, name, 0.35)
    wait_for(probe, name, 35.0, tolerance=1, callbacks=(changes + 2, commits + 1))
    release(probe, name, 0.59)
    end = wait_for(probe, name, 59.0, tolerance=1, callbacks=(changes + 3, commits + 2))
    drag_to(probe, name, 0.9)
    assert readout(probe, name) == (end, changes + 3, commits + 2), 'a stale Move changed Slider1'

    # Derive the first key's expected result from the observed pointer value.
    press(probe, name, 0.25)
    start = wait_for(probe, name, 25.0, tolerance=1)
    key_on_focused_slider(probe, name, 0x27, start + 1)  # Right
    key_on_focused_slider(probe, name, 0x25, start)  # Left
    # PageUp uses its own 10-unit grid. Test from a grid point so
    # the assertion is independent of the fractional click coordinates.
    key_on_focused_slider(probe, name, 0x24, 0)  # Home
    key_on_focused_slider(probe, name, 0x21, 10)  # PageUp
    key_on_focused_slider(probe, name, 0x21, 20)
    key_on_focused_slider(probe, name, 0x23, 100)  # End


def assert_range_options(probe):
    name = 'Slider2'
    visible_bounds(probe, name)
    assert value(probe, name) == 800, 'the range specimen did not start at 800'
    # Default endpoints and zero-based pointer steps.
    press(probe, name, 0.0)
    wait_for(probe, name, 500)
    press(probe, name, 0.34)
    wait_for(probe, name, 670)
    key_on_focused_slider(probe, name, 0x23, 1000)

    type_number(probe, 'Maximum', 1000, 912)
    wait_for(probe, name, 912)  # Reducing the maximum clamps the controlled value.
    press(probe, name, 0.0)
    wait_for(probe, name, 500)
    type_number(probe, 'Minimum', 500, 672)
    wait_for(probe, name, 672)  # Raising the minimum clamps it too.
    type_number(probe, 'StepFrequency', 10, 50)
    type_number(probe, 'SmallChange', 10, 7)

    # A keyboard step must not be rounded to either of the pointer's 50-unit
    # grid points. The page interval is 24 on the new 240-unit span, not 50.
    press(probe, name, 0.0)
    wait_for(probe, name, 672)
    key_on_focused_slider(probe, name, 0x27, 679)
    key_on_focused_slider(probe, name, 0x27, 686)
    key_on_focused_slider(probe, name, 0x24, 672)
    key_on_focused_slider(probe, name, 0x21, 696)
    key_on_focused_slider(probe, name, 0x22, 672)
    # 806.4 lands on 800 with a step of 50, but not with the initial
    # step of 10 or a stray leading digit (150) in the numeric editor.
    press(probe, name, 0.56)
    wait_for(probe, name, 800)
    key_on_focused_slider(probe, name, 0x23, 912)

    # Swapping the bounds must still leave a live slider, with the new ordered
    # endpoints rather than a panic or a clamped/degenerate 914..914 interval.
    type_number(probe, 'Minimum', 672, 914)
    press(probe, name, 0.0)
    wait_for(probe, name, 912)
    key_on_focused_slider(probe, name, 0x23, 914)
    key_on_focused_slider(probe, name, 0x24, 912)


def assert_other_interactions(probe):
    name = 'Slider3'
    visible_bounds(probe, name)
    # The ticks do not change the snap while `SnapsTo` stays on StepValues.
    assert node(probe, 'StepValues', RADIO)['selected']
    press(probe, name, 0.5)
    wait_for(probe, name, 50)
    select_radio(probe, 'Ticks')
    visible_bounds(probe, name)
    press(probe, name, 0.67)
    wait_for(probe, name, 60)
    key_on_focused_slider(probe, name, 0x24, 0)
    key_on_focused_slider(probe, name, 0x27, 20)
    key_on_focused_slider(probe, name, 0x21, 40)  # PageUp jumps at least one tick.
    key_on_focused_slider(probe, name, 0x22, 20)
    key_on_focused_slider(probe, name, 0x25, 0)
    select_radio(probe, 'StepValues')

    # The vertical slider puts its minimum at the bottom.
    visible_bounds(probe, 'Slider4')
    press(probe, 'Slider4', 0.0)
    wait_for(probe, 'Slider4', -50, tolerance=1)
    press(probe, 'Slider4', 0.5)
    wait_for(probe, 'Slider4', 0, tolerance=1)
    press(probe, 'Slider4', 1.0)
    wait_for(probe, 'Slider4', 50, tolerance=1)

    # A disabled slider neither moves nor reports a change.
    visible_bounds(probe, 'Slider5')
    press(probe, 'Slider5', 0.5)
    assert value(probe, 'Slider5') == 40, 'the disabled slider moved'


def frame(probe):
    """The window's client area, in physical pixels."""
    return capture(probe.hwnd, output_size=None)


def delta(before, after, box, level=8):
    """How many pixels of `box` changed by more than `level` between frames."""
    x, y, width, height = box
    count = 0
    for row in range(y, y + height):
        for column in range(x, x + width):
            if max(abs(a - b)
                   for a, b in zip(before.getpixel((column, row)),
                                   after.getpixel((column, row)))) > level:
                count += 1
    return count


def ink(image, box, level=120):
    """How many pixels of `box` are darker than `level` on every channel."""
    x, y, width, height = box
    return sum(1
               for row in range(y, y + height)
               for column in range(x, x + width)
               if max(image.getpixel((column, row))) < level)


def tip_box(probe, name, fraction, reach=30.0):
    """The box where a horizontal slider's tooltip floats above the thumb."""
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    thumb = left + fraction * (width - 18.0 * scale) + 9.0 * scale
    # The tooltip sits 20 DIP above the thumb's top edge (7 DIP into the band)
    # and is about 30 DIP tall.
    return (round(thumb - reach * scale),
            round(top - 48.0 * scale),
            round(2 * reach * scale),
            round(36.0 * scale))


def side_box(probe, name, fraction):
    """The box where a vertical slider's tooltip floats beside the thumb."""
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    thumb = top + (1.0 - fraction) * (height - 18.0 * scale) + 9.0 * scale
    # The tooltip's right edge is 20 DIP left of the 32 DIP track, which is
    # centred in the sample.
    rail = left + (width - 32.0 * scale) / 2
    return (round(rail - 66.0 * scale),
            round(thumb - 17.0 * scale),
            round(44.0 * scale),
            round(34.0 * scale))


def assert_tooltip(probe):
    """The drag's tooltip: the value above the thumb, gone on release.

    `ThumbToolTip` is drawn over the control rather than in a popup like
    WinUI's, and it stays out of the accessibility tree, so it is read from
    the frame: the band above the thumb must change while the pointer is
    down, follow the drag, and clear again on release.
    """
    visible_bounds(probe, 'Slider3', margin=round(50 * probe.scale))
    box = tip_box(probe, 'Slider3', 0.5)
    box75 = tip_box(probe, 'Slider3', 0.75)
    wide = (min(box[0], box75[0]), min(box[1], box75[1]),
            max(box[0] + box[2], box75[0] + box75[2]) - min(box[0], box75[0]),
            max(box[1] + box[3], box75[1] + box75[3]) - min(box[1], box75[1]))
    before = frame(probe)
    hold(probe, 'Slider3', 0.5)
    wait_for(probe, 'Slider3', 50.0, tolerance=2.0)
    time.sleep(0.25)
    during = frame(probe)
    assert delta(before, during, box) > 120, \
        f'the tooltip never appeared above the thumb ({box})'
    probe.capture('tooltip')
    drag_to(probe, 'Slider3', 0.75)
    wait_for(probe, 'Slider3', 75.0, tolerance=2.0)
    time.sleep(0.25)
    moved = frame(probe)
    assert delta(during, moved, wide) > 120, \
        'the tooltip did not follow the drag / show the new value'
    probe.capture('tooltip-drag')
    release(probe, 'Slider3', 0.75)
    time.sleep(0.5)
    after = frame(probe)
    assert delta(before, after, box) < 40, 'the tooltip stayed open after the release'

    # At 20% the thumb is near the bottom; at 80% it is near the top.
    # Separate, non-overlapping bands detect a tooltip stuck at the midpoint,
    # following the opposite axis, or leaving an old tooltip behind.
    name = 'Slider4'
    visible_bounds(probe, name, margin=round(20 * probe.scale))
    away()  # Keep native hover messages out of the injected held press after scrolling.
    lower, upper = (side_box(probe, name, fraction) for fraction in (0.2, 0.8))
    blank = frame(probe)
    for box in (lower, upper):
        assert ink(blank, box) < 6, f'vertical tooltip area was not blank at {box}'

    def wait_for_side_tip(current, old):
        def shown():
            image = frame(probe)
            return ink(image, current) > 15 and ink(image, old) < 6

        eventually(shown, f'vertical tooltip did not show digits at {current} only')

    hold(probe, name, 0.2)
    wait_for(probe, name, -30, tolerance=1)
    wait_for_side_tip(lower, upper)
    probe.capture('tooltip-vertical')
    drag_to(probe, name, 0.8)
    wait_for(probe, name, 30, tolerance=1)
    wait_for_side_tip(upper, lower)
    probe.capture('tooltip-vertical-drag')
    release(probe, name, 0.8)

    def closed():
        image = frame(probe)
        return all(ink(image, box) < 6 for box in (lower, upper))

    eventually(closed, 'the vertical tooltip stayed open')

    # The keyboard keeps it open the way WinUI's Keyboard mode does, until
    # the focus moves to another slider. Slider1's card is blank above it.
    visible_bounds(probe, 'Slider1', margin=round(50 * probe.scale))
    box = tip_box(probe, 'Slider1', 0.4)
    press(probe, 'Slider1', 0.4)
    start = wait_for(probe, 'Slider1', 40, tolerance=1)
    time.sleep(0.5)
    blank = frame(probe)
    key_on_focused_slider(probe, 'Slider1', 0x27, start + 1)
    time.sleep(0.25)
    assert delta(blank, frame(probe), box) > 120, \
        'the keyboard change showed no tooltip'
    key(probe.hwnd, 0x09)  # Tab: the focus leaves for the next slider
    time.sleep(0.5)
    assert delta(blank, frame(probe), box) < 40, 'the tooltip outlived the focus'


def assert_thumb_hover(probe):
    # The dot rests at 0.86 of its 12 DIP and grows to 1.167 on hover.
    top_most(probe)
    x, y = point(probe, 'Slider1', 1.0)
    away()
    rested = dot_width(probe, 'Slider1')
    assert abs(rested - 12 * 0.86 * probe.scale) <= 3, f'the resting dot is {rested} px'
    grown = rested
    for _ in range(4):
        away()
        hover(probe, x, y)
        grown = dot_width(probe, 'Slider1')
        if grown > rested + 2:
            break
    assert grown > rested + 2, f'the hovered dot stayed {rested} px wide'
    assert abs(grown - 12 * 1.167 * probe.scale) <= 4, f'the hovered dot is {grown} px'
    away()


@contextmanager
def running_case(out, name, flags):
    log = out / f'{name}.log'
    with log.open('w', encoding='utf-8') as errors:
        with specimen(executable(), flags, out, errors) as probe:
            # A click that activates an inactive window can lose the first press.
            lift(probe.hwnd)
            ctypes.windll.user32.SetForegroundWindow(probe.hwnd)
            ctypes.windll.user32.SetFocus(probe.hwnd)
            eventually(lambda: u.GetForegroundWindow() == probe.hwnd, 'Slider did not activate')
            try:
                yield probe
            finally:
                u.SetCursorPos(2, 2)
    diagnostics = log.read_text(encoding='utf-8', errors='replace')
    assert 'a signal read or written after its owner was disposed' not in diagnostics, log
    assert 'panicked at' not in diagnostics, log


def assert_tick_grid(probe, name, minimum, maximum):
    """Compare the controlled readout, native RangeValue and painted tick axis."""
    span = maximum - minimum
    first, second = minimum + 10, minimum + 20
    previous = first if second == maximum else second
    forward, backward = (0x26, 0x28) if vertical(name) else (0x27, 0x25)
    case = CASES['light']

    def check(expected, changes, commits):
        def matches(nodes):
            sliders = matching(nodes, name, SLIDER)
            return (len(sliders) == 1 and sliders[0]['enabled'] and sliders[0]['focusable']
                    and (not changes or sliders[0]['focused'])
                    and sliders[0]['range'] == {'minimum': minimum, 'maximum': maximum,
                                                'value': expected})

        wait_for(probe, name, expected, callbacks=(changes, commits), state=matches)

    def painted(thumb):
        # A filled rail can match the accent dot. Require the outer white ring
        # as well, and check both marks on every tick not hidden by that ring.
        image = frame(probe)
        fraction = (thumb - minimum) / span
        if not near(image.getpixel(point(probe, name, fraction)), case['accent']):
            return False
        for side in (-8, 8):
            ring, = ticks_at(probe, image, name, fraction, side, reach=0)
            if not near(ring, case['ring']):
                return False
            for tick in (minimum, first, second):
                if tick == thumb:
                    continue
                pixels = ticks_at(probe, image, name, (tick - minimum) / span, side)
                if not has_tick(pixels, case['tick_canvas'], case['canvas']):
                    return False
        return image

    visible_bounds(probe, name)
    check(minimum, 0, 0)
    eventually(lambda: painted(minimum), f'{name}: missing outside marks at {first} or {second}')
    press(probe, name, 10 / span)
    check(first, 1, 1)
    post(probe.hwnd, 0x0200, 0, 2 | (2 << 16))  # Clear the injected hover.
    image = eventually(lambda: painted(first), f'{name}: thumb did not cover tick {first}')
    image.save(probe.out / f'{name}-clicked.png')
    probe.snapshot(f'{name}-clicked')

    # Drag from the snapped thumb to just shy of the second full tick. The
    # final release alone traverses the horizontal slider's short last interval.
    hold(probe, name, 10 / span)
    drag_to(probe, name, 18 / span)
    check(second, 2, 1)
    release(probe, name, 1.0)
    changes = 2 if second == maximum else 3
    check(maximum, changes, 2)
    post(probe.hwnd, 0x0200, 0, 2 | (2 << 16))
    eventually(lambda: painted(maximum), f'{name}: thumb did not reach {maximum}')

    # A page is at least one tick on these short ranges. Going back from 26
    # must land on 23, not 16 or a zero-based multiple of ten.
    for index, (vk, expected) in enumerate((
        (backward, previous),
        (0x24, minimum),  # Home
        (0x21, first),    # PageUp
        (0x22, minimum),  # PageDown
        (forward, first),
        (0x23, maximum),  # End
        (0x22, previous),
        (forward, maximum),
    ), start=1):
        key(probe.hwnd, vk)
        check(expected, changes + index, 2 + index)


def assert_ticks(out):
    with running_case(out, 'ticks', ['--light', '--reduced-motion', '--probe-ticks']) as probe:
        away()
        assert_tick_grid(probe, 'Horizontal ticks', 3, 26)
        assert_tick_grid(probe, 'Vertical ticks', -3, 17)
        # A rejected proposal moves the pending thumb only until release or cancel.
        name = 'Rejected ticks'

        def check(displayed, changes, commits):
            wait_for(probe, name, 3, callbacks=(changes, commits),
                     state=lambda nodes: matching(nodes, name, SLIDER)[0]['range']['value'] == displayed)

        hold(probe, name, 10 / 23)
        check(13, 1, 0)
        release(probe, name, 10 / 23)
        check(3, 1, 1)
        hold(probe, name, 10 / 23)
        check(13, 2, 1)
        post(probe.hwnd, 0x0215, 0, 0)  # WM_CAPTURECHANGED cancels the pending gesture.
        check(3, 2, 1)
        release(probe, name, 1.0)
        key(probe.hwnd, 0x27)  # Barrier: only this key may propose and commit again.
        check(3, 3, 2)
        probe.snapshot('ticks-end')
        probe.capture('ticks-end')


def assert_lifecycle(out):
    with running_case(out, 'lifecycle', ['--light', '--probe-lifecycle']) as probe:
        disable = 'Disable during drag'
        remove = 'Remove on commit'
        for name in (disable, remove):
            assert readout(probe, name) == (0, 0, 0)
            assert node(probe, name)['enabled'], f'{name} must start enabled'
        probe.snapshot('lifecycle-before')

        # Start on the minimum thumb. Its first change disables it while the
        # pointer is still held, without cancelling that change or committing.
        def disabled(nodes):
            return any(not n['enabled'] for n in matching(nodes, disable, SLIDER))

        hold(probe, disable, 0.0)
        drag_to(probe, disable, 0.37)
        changed = wait_for(probe, disable, 37, tolerance=1, callbacks=(1, 0), state=disabled)
        drag_to(probe, disable, 0.75)
        release(probe, disable, 0.92)
        assert readout(probe, disable) == (changed, 1, 0), 'disabled drag changed or committed again'

        # End alone changes the second slider; its only commit synchronously
        # unmounts it. The external readout must remain, and no queued work
        # may touch the signals owned by the removed slider.
        hold(probe, remove, 0.0)
        release(probe, remove, 0.74)
        wait_for(probe, remove, 74, tolerance=1, callbacks=(1, 1),
                 state=lambda nodes: not matching(nodes, remove, SLIDER))
        probe.snapshot('lifecycle-after')
        probe.capture('lifecycle-after')


def one_case(case_name, out):
    case = CASES[case_name]
    with running_case(out, case_name, case['flags']) as probe:
        assert_geometry(probe)
        assert_enabled(probe)
        if case_name == 'light':
            assert_interactions(probe)
            assert_thumb_hover(probe)
            assert_range_options(probe)
            assert_other_interactions(probe)
            assert_tooltip(probe)
        # Put the thumb in the interior in every theme, not where the end
        # knob can masquerade as the fill at a rail sample.
        visible_bounds(probe, 'Slider1')
        press(probe, 'Slider1', 0.4)
        wait_for(probe, 'Slider1', 40, tolerance=1)
        visible_bounds(probe, 'Slider3', margin=round(8 * probe.scale))
        press(probe, 'Slider3', 0.4)
        wait_for(probe, 'Slider3', 40, tolerance=1)
        away()
        post(probe.hwnd, 0x0200, 0, 2 | (2 << 16))  # Clear the injected hover too.
        assert_colours(probe, case)
        probe.capture(case_name)
        probe.snapshot(case_name)
        # The second section starts below the fold.
        scroll(probe)
        visible_bounds(probe, 'Slider5')
        visible_bounds(probe, 'Slider9 bottom right')
        assert_disabled(probe, case)
        assert_tick_placements(probe, case)
        probe.capture(f'{case_name}-bottom')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'slider')
    cases = (*CASES, 'lifecycle', 'ticks')
    parser.add_argument('--case', action='append', choices=cases,
                        help='run only this case (repeat to select multiple; default: all)')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    for case in arguments.case or cases:
        print(f'--- {case}', flush=True)
        if case == 'ticks':
            assert_ticks(arguments.out)
        elif case == 'lifecycle':
            assert_lifecycle(arguments.out)
        else:
            one_case(case, arguments.out)
    print('slider specimen: ok', flush=True)


if __name__ == '__main__':
    main()
