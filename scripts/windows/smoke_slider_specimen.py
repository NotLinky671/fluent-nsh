"""Exercise the standalone Slider specimen.

The specimen is the Slider component on its own: no gallery, no navigation, no
copy. This probe checks the shapes WinUI Gallery's Slider page shows — a bare
slider, a ranged one with a step, one with outside tick marks, a vertical one —
plus a disabled slider, one slider per tick placement, the keyboard, the thumb's
hover growth, the pointer gestures and the three appearances.
"""

import argparse
import ctypes
import re
import subprocess
import sys
import time
from pathlib import Path

from smoke_windows import (
    Automation,
    Probe,
    ROOT,
    capture,
    eventually,
    helpers,
    key,
    post,
    u,
)

SLIDER = 'ControlType.Slider'
TOLERANCE = 3

# WinUI composes these tokens over the theme canvas; the specimen paints them.
CASES = {
    'light': {
        'flags': [],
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
    # Slider2 carries a header, so its box adds the header row to the track.
    ('Slider2', 200.0, 56.0),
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
    # An inactive window eats the click that activates it, which reads as a
    # lost press; the harness window covers the desktop, so lift it too.
    lift(hwnd)
    ctypes.windll.user32.SetForegroundWindow(hwnd)
    ctypes.windll.user32.SetFocus(hwnd)
    time.sleep(0.2)
    return app, hwnd


def tree(probe):
    return probe.automation.request('tree')


def node(probe, name, role=SLIDER):
    matches = [n for n in tree(probe) if n['name'] == name and n['role'] == role]
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times in UI Automation'
    return matches[0]


def readout(probe, name):
    """The slider's value, and for the simple slider the two counts."""
    pattern = re.compile(rf'^{re.escape(name)}\.Value = (-?\d+(?:\.\d+)?)'
                         r'(?: changes=(\d+) commits=(\d+))?$')
    for candidate in tree(probe):
        match = pattern.match(candidate['name'])
        if match:
            return (float(match.group(1)),
                    int(match.group(2)) if match.group(2) else -1,
                    int(match.group(3)) if match.group(3) else -1)
    raise AssertionError(f'no readout for {name!r}')


def value(probe, name):
    return readout(probe, name)[0]


def counts(probe, name):
    _, changes, commits = readout(probe, name)
    return changes, commits


def wait_for(probe, name, expected, tolerance=1.0):
    eventually(
        lambda: abs(value(probe, name) - expected) <= tolerance,
        f'{name} never reached {expected}: it sits at {value(probe, name)}',
    )
    return value(probe, name)


def bounds(probe, name):
    """The slider's client-area box in physical pixels."""
    x, y, width, height = node(probe, name)['bounds']
    origin = helpers.client_origin(probe.hwnd)
    return x - origin[0], y - origin[1], width, height


def vertical(name):
    return name.startswith('Slider4')


def point(probe, name, fraction):
    """The physical point at `fraction` of a slider's thumb travel."""
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    if vertical(name):
        travel = height - 18.0 * scale
        return round(left + width / 2), round(top + (1.0 - fraction) * travel + 9.0 * scale)
    travel = width - 18.0 * scale
    return round(left + fraction * travel + 9.0 * scale), round(top + height / 2)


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


def text(probe, expected):
    """The tooltip's own text node: `Slider3.Value = 50` is a different name."""
    return [n for n in tree(probe)
            if n['role'] == 'ControlType.Text' and n['name'] == expected]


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
    """Wheel the specimen so its second section is on screen."""
    rect = (ctypes.c_long * 4)()
    ctypes.windll.user32.GetClientRect(probe.hwnd, ctypes.byref(rect))
    origin = helpers.client_origin(probe.hwnd)
    # WM_MOUSEWHEEL carries screen coordinates, unlike the other mouse messages.
    point = (origin[0] + rect[2] // 2) | ((origin[1] + rect[3] // 2) << 16)
    # The scroll container hit-tests the real pointer, so park it there first.
    ctypes.windll.user32.SetCursorPos(origin[0] + rect[2] // 2, origin[1] + rect[3] // 2)
    time.sleep(0.2)
    for _ in range(notches):
        post(probe.hwnd, 0x020A, ((-120) & 0xFFFF) << 16, point)
        time.sleep(0.2)
    time.sleep(0.6)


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
        assert abs(observed_height - height * scale) <= 2, \
            f'{name} is {observed_height} px tall, not {height} DIP'


def assert_enabled(probe):
    assert not node(probe, 'Slider5')['enabled'], 'the disabled slider reports enabled'
    for name, _, _ in SHAPES:
        if name != 'Slider5':
            assert node(probe, name)['enabled'], f'{name} reports disabled'


def assert_colours(probe, case):
    frame = capture(probe.hwnd, output_size=None)
    rail = at_rail(probe, frame, 'Slider1', 0.9, 0)
    assert near(rail, case['rail']), f'the rail is {rail}, not {case["rail"]}'
    accent = at_rail(probe, frame, 'Slider1', 0.05, 0)
    assert near(accent, case['accent']), f'the accent fill is {accent}, not {case["accent"]}'
    tick = at_rail(probe, frame, 'Slider3', 0.2, -8)
    assert near(tick, case['rail']), f'the outside tick is {tick}, not {case["rail"]}'
    ring = at_thumb(probe, frame, 'Slider1', -8)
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
    """The pixels within `reach` of where a tick should paint."""
    left, top, width, height = bounds(probe, name)
    scale = probe.scale
    if vertical(name):
        x = round(left + width / 2 + dy * scale)
        y = round(top + (1.0 - fraction) * (height - 1) + 0.5)
        return [frame.getpixel((x, y + offset)) for offset in range(-reach, reach + 1)]
    x = round(left + fraction * (width - 1) + 0.5)
    y = round(top + height / 2 + dy * scale)
    return [frame.getpixel((x + offset, y)) for offset in range(-reach, reach + 1)]


def assert_tick_placements(probe, case):
    frame = capture(probe.hwnd, output_size=None)
    tick, canvas = case['tick_canvas'], case['canvas']

    absent = ticks_at(probe, frame, 'Slider6 none', 0.5, -8) + \
        ticks_at(probe, frame, 'Slider6 none', 0.5, 8)
    assert all(near(pixel, canvas) for pixel in absent), f'Slider6 paints ticks: {absent}'
    above = ticks_at(probe, frame, 'Slider7 top left', 0.5, -8)
    below = ticks_at(probe, frame, 'Slider7 top left', 0.5, 8)
    assert any(near(pixel, tick) for pixel in above), f'the top-left tick is {above}, not {tick}'
    assert all(near(pixel, canvas) for pixel in below), \
        f'the top-left slider also paints a bottom tick: {below}'
    above = ticks_at(probe, frame, 'Slider9 bottom right', 0.5, -8)
    below = ticks_at(probe, frame, 'Slider9 bottom right', 0.5, 8)
    assert all(near(pixel, canvas) for pixel in above), \
        f'the bottom-right slider also paints a top tick: {above}'
    assert any(near(pixel, tick) for pixel in below), f'the bottom-right tick is {below}, not {tick}'
    left, top, width, height = bounds(probe, 'Slider8 inline')
    scale = probe.scale
    expected = round(left + 0.5 * (width - 1) + 0.5)
    row = frame.getpixel((expected, round(top + height / 2)))
    assert near(row, case['inline'], 40), f'the inline tick is {row}, not {case["inline"]}'


def assert_interactions(probe):
    # A click on the track jumps the value and settles it exactly once.
    press(probe, 'Slider1', 0.25)
    wait_for(probe, 'Slider1', 25.0)
    changes, commits = counts(probe, 'Slider1')
    assert changes >= 1 and commits == 1, f'one click reported {changes}/{commits}'

    # A press on the thumb drags from where the thumb already is.
    drag(probe, 'Slider1', 0.25, 0.75)
    wait_for(probe, 'Slider1', 75.0, tolerance=3.0)
    changes, commits = counts(probe, 'Slider1')
    assert commits == 2, f'the drag added {commits - 1} commits instead of one'

    # The steps a ranged slider snaps to, measured from zero: 500..1000 by 10.
    press(probe, 'Slider2', 0.0)
    wait_for(probe, 'Slider2', 500.0)
    press(probe, 'Slider2', 1.0 / 3.0)
    wait_for(probe, 'Slider2', 670.0, tolerance=5.0)
    press(probe, 'Slider2', 1.0)
    wait_for(probe, 'Slider2', 1000.0)

    # The ticks do not change the snap while `SnapsTo` stays on StepValues.
    press(probe, 'Slider3', 0.5)
    wait_for(probe, 'Slider3', 50.0, tolerance=2.0)

    # The vertical slider puts its minimum at the bottom.
    press(probe, 'Slider4', 0.0)
    wait_for(probe, 'Slider4', -50.0, tolerance=2.0)
    press(probe, 'Slider4', 0.5)
    wait_for(probe, 'Slider4', 0.0, tolerance=2.0)
    press(probe, 'Slider4', 1.0)
    wait_for(probe, 'Slider4', 50.0, tolerance=2.0)

    # A disabled slider neither moves nor reports a change.
    press(probe, 'Slider5', 0.5)
    time.sleep(0.3)
    assert value(probe, 'Slider5') == 40.0, \
        f'the disabled slider moved to {value(probe, "Slider5")}'

    # The keyboard: arrows by SmallChange, page keys by a tenth of the range,
    # Home and End to the ends — with the focus the press above left behind.
    press(probe, 'Slider1', 0.25)
    wait_for(probe, 'Slider1', 25.0)
    key(probe.hwnd, 0x27)  # Right
    wait_for(probe, 'Slider1', 26.0)
    key(probe.hwnd, 0x25)  # Left
    wait_for(probe, 'Slider1', 25.0)
    key(probe.hwnd, 0x21)  # PageUp: a tenth of the range
    wait_for(probe, 'Slider1', 35.0)
    key(probe.hwnd, 0x24)  # Home
    wait_for(probe, 'Slider1', 0.0)
    key(probe.hwnd, 0x23)  # End
    wait_for(probe, 'Slider1', 100.0)
    assert any(n['focused'] for n in tree(probe) if n['name'] == 'Slider1'), \
        'the slider lost the keyboard focus'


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
    return (round(rail - 60.0 * scale),
            round(thumb - 28.0 * scale),
            round(38.0 * scale),
            round(56.0 * scale))


def assert_tooltip(probe):
    """The drag's tooltip: the value above the thumb, gone on release.

    `ThumbToolTip` is drawn over the control rather than in a popup like
    WinUI's, and it stays out of the accessibility tree, so it is read from
    the frame: the band above the thumb must change while the pointer is
    down, follow the drag, and clear again on release.
    """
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

    # Vertical: WinUI places it beside the thumb, on the side of the hand it
    # does not use. This sample has no handedness, so it sits on the left.
    # The card behind it is blank, so the digits can be counted directly.
    box = side_box(probe, 'Slider4', 0.5)
    blank = frame(probe)
    assert ink(blank, box) < 6, 'the vertical tooltip area was not blank'
    hold(probe, 'Slider4', 0.5)
    wait_for(probe, 'Slider4', 0.0, tolerance=2.0)
    time.sleep(0.25)
    shown = frame(probe)
    assert ink(shown, box) > 20, 'the vertical tooltip showed no digits'
    probe.capture('tooltip-vertical')
    release(probe, 'Slider4', 0.5)
    time.sleep(0.5)
    assert ink(frame(probe), box) < 6, 'the vertical tooltip stayed open'

    # The keyboard keeps it open the way WinUI's Keyboard mode does, until
    # the focus moves to another slider. Slider1's card is blank above it.
    box = tip_box(probe, 'Slider1', 0.4)
    press(probe, 'Slider1', 0.4)
    wait_for(probe, 'Slider1', 40.0)
    time.sleep(0.5)
    blank = frame(probe)
    key(probe.hwnd, 0x27)  # Right
    wait_for(probe, 'Slider1', 41.0)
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


def one_case(case_name, out):
    case = CASES[case_name]
    log = out / f'{case_name}.log'
    with log.open('w', encoding='utf-8') as errors:
        app, hwnd = launch(case['flags'], errors)
        automation = Automation(hwnd, errors)
        probe = Probe(hwnd, out, automation)
        try:
            assert_geometry(probe)
            assert_enabled(probe)
            if case_name == 'light':
                assert_interactions(probe)
                assert_thumb_hover(probe)
                assert_tooltip(probe)
                # Put the value where the colour and tick checks expect it.
                press(probe, 'Slider1', 0.4)
                wait_for(probe, 'Slider1', 40.0)
                press(probe, 'Slider3', 0.4)
                wait_for(probe, 'Slider3', 40.0)
            assert_colours(probe, case)
            probe.capture(case_name)
            probe.snapshot(case_name)
            # The second section starts below the fold.
            scroll(probe)
            assert_disabled(probe, case)
            assert_tick_placements(probe, case)
            probe.capture(f'{case_name}-bottom')
        finally:
            if app.poll() is None:
                u.SetCursorPos(2, 2)
                post(hwnd, 0x0010, 0, 0)
                try:
                    app.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait(timeout=5)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'slider')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    for case in CASES:
        print(f'--- {case}', flush=True)
        one_case(case, arguments.out)
    print('slider specimen: ok', flush=True)


if __name__ == '__main__':
    main()
