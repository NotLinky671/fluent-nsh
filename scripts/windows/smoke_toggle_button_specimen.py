"""Exercise the standalone ToggleButton specimen.

WinUI's ToggleButton is a Button that keeps its checked state: unchecked it is
the standard button, checked it is the accent button, and WinUI paints the
checked fill under the 1 DIP stroke (`BackgroundSizing=OuterBorderEdge`). This
probe checks that split, pointer and keyboard release, inherited group
disablement, the `TogglePattern` state and action, and the 83 ms fill fade.
It captures the light, dark and high-contrast renders.
"""

import argparse
import subprocess
import sys
import time
from pathlib import Path

from smoke_button_specimen import near, topmost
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
    post,
    u,
)

TITLE = 'ToggleButton'
BOLD = 'Bold'
ITALIC = 'Italic'
UNDERLINE = 'Underline'
PIN = 'Pin to top'
DISABLE = 'Disable Pin to top'
DISABLED_OFF = 'Disabled (off)'
DISABLED_ON = 'Disabled (on)'

# The specimen page is `#F3F3F3` in light and `#202020` in dark, so the
# translucent WinUI fills composite to values this probe can predict:
# `ControlFillColorDefault` is white at 70 % (light) or 6 % (dark), its hover
# layer 50 % / 8 %, the accent fill is `#0067C0` / `#4CC2FF` at 100 / 90 / 80 %,
# and the checked label steps from white to white at 70 % (`#0xB3FFFFFF`).
LIGHT = {
    'off_rest': (251, 251, 251),
    'off_hover': (246, 246, 246),
    'off_pressed': (245, 245, 245),
    'ink': (27, 27, 27),
    'ink_pressed': (93, 93, 93),
    'on_rest': (0, 103, 192),
    'on_hover': (24, 117, 197),
    'on_pressed': (49, 131, 202),
    'on_ink': (255, 255, 255),
    'on_ink_pressed': (194, 218, 239),
}
DARK = {
    'off_rest': (45, 45, 45),
    'off_hover': (50, 50, 50),
    'off_pressed': (39, 39, 39),
    'ink': (255, 255, 255),
    'ink_pressed': (206, 206, 206),
    'on_rest': (76, 194, 255),
    'on_hover': (72, 178, 233),
    'on_pressed': (67, 162, 210),
    'on_ink': (0, 0, 0),
    'on_ink_pressed': (33, 81, 105),
}
CONTRAST = {
    'off_rest': (0, 0, 0),
    'off_hover': (0, 0, 0),
    'off_pressed': (0, 0, 0),
    'off_ink': (255, 255, 255),
    'off_ink_hover': (255, 255, 0),
    'on_rest': (255, 255, 0),
    'on_hover': (255, 255, 255),  # ButtonText
    'on_hover_edge': (255, 255, 255),  # ButtonText, not Highlight
    'on_pressed': (0, 0, 0),  # HighlightText (also ButtonFace in this preview)
    'on_ink': (0, 0, 0),
    'on_ink_hover': (0, 0, 0),
    'on_ink_pressed': (255, 255, 0),
}


def executable() -> Path:
    name = 'toggle_button.exe' if sys.platform.startswith('win') else 'toggle_button'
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


def client_point(probe, name, role=None):
    node = exactly(probe, name, role)
    left, top, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left + width / 2 - ox), round(top + height / 2 - oy)


def press(probe, name, role=None):
    x, y = client_point(probe, name, role)
    click(probe.hwnd, x, y)


def shows(probe, text):
    eventually(
        lambda: any(node['name'] == text for node in probe.automation.request('tree')),
        f'{text!r} never appeared',
    )


def clear_hover(hwnd):
    """Park the pointer outside the window so a hover fade cannot leak into the shot."""
    u.SetCursorPos(2, 2)
    u.PostMessageW(hwnd, 0x0200, 0, 0xFFFF | (0xFFFF << 16))
    time.sleep(0.5)


def focused(probe):
    tree = probe.automation.request('tree')
    return [node['name'] for node in tree if node['focused']]


def tab_to(probe, name, limit=16):
    for _ in range(limit):
        if name in focused(probe):
            return
        key(probe.hwnd, 0x09)
        time.sleep(0.12)
    raise AssertionError(f'Tab never reached {name!r}; focus sits on {focused(probe)}')


def fill(probe, name):
    """The painted fill just inside a toggle's left edge, clear of its label."""
    image = capture(probe.hwnd, output_size=None)
    origin = helpers.client_origin(probe.hwnd)
    x, y, width, height = exactly(probe, name, 'Button')['bounds']
    return image.getpixel((x - origin[0] + 5, y - origin[1] + height // 2))


def glyph(probe, name):
    """The stroke core of the label: the pixel that differs most from the fill."""
    image = capture(probe.hwnd, output_size=None)
    origin = helpers.client_origin(probe.hwnd)
    x, y, width, height = exactly(probe, name, 'Button')['bounds']
    resting = image.getpixel((x - origin[0] + 5, y - origin[1] + height // 2))
    best, spot = -1, None
    for row in range(int(height * 0.3), int(height * 0.7)):
        for column in range(int(width * 0.15), int(width * 0.85)):
            pixel = image.getpixel((x - origin[0] + column, y - origin[1] + row))
            distance = sum(abs(a - b) for a, b in zip(pixel[:3], resting[:3]))
            if distance > best:
                best, spot = distance, pixel
    assert spot is not None, f'{name!r} painted no label'
    return spot


def hover_fill(probe, name):
    """The fill while the pointer rests on the toggle, as WinUI composites it."""
    x, y, width, height = exactly(probe, name, 'Button')['bounds']
    topmost(probe.hwnd, True)
    try:
        u.SetCursorPos(2, 2)
        time.sleep(0.2)
        resting = fill(probe, name)
        read = resting
        for _ in range(4):
            u.SetCursorPos(2, 2)
            time.sleep(0.15)
            u.SetCursorPos(x + width // 2, y + height // 2)
            time.sleep(0.45)
            read = fill(probe, name)
            if read != resting:
                break
        return read
    finally:
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)
        time.sleep(0.2)


def held(probe, name, samples=4):
    """The fill and label of the first frames after the pointer goes down."""
    bounds = exactly(probe, name, 'Button')['bounds']
    x, y, width, height = bounds
    origin = helpers.client_origin(probe.hwnd)
    point = (x - origin[0] + 5, y - origin[1] + height // 2)
    topmost(probe.hwnd, True)
    try:
        u.SetCursorPos(x + width // 2, y + height // 2)
        time.sleep(0.3)
        resting = capture(probe.hwnd, output_size=None).getpixel(point)
        u.mouse_event(0x0002, 0, 0, 0, None)  # MOUSEEVENTF_LEFTDOWN
        try:
            fills = [capture(probe.hwnd, output_size=None).getpixel(point) for _ in range(samples)]
            ink = glyph(probe, name)
            # The fill animates for 83 ms, so the frames above are a ramp; read
            # the settled colour the same way a user would see it.
            time.sleep(0.15)
            settled = capture(probe.hwnd, output_size=None).getpixel(point)
        finally:
            # Release off the button: a press released outside does not toggle,
            # so the visual checks leave every switch where they found it.
            u.SetCursorPos(2, 2)
            time.sleep(0.02)
            u.mouse_event(0x0004, 0, 0, 0, None)  # MOUSEEVENTF_LEFTUP
        return resting, fills, ink, settled
    finally:
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)
        time.sleep(0.3)


def fill_samples(probe, name, samples=8):
    """The fill of the first frames after the pointer lands, with their times."""
    x, y, width, height = exactly(probe, name, 'Button')['bounds']
    origin = helpers.client_origin(probe.hwnd)
    point = (x - origin[0] + 5, y - origin[1] + height // 2)
    topmost(probe.hwnd, True)
    try:
        u.SetCursorPos(x + width // 2, y + height // 2)
        out, started = [], time.perf_counter()
        for _ in range(samples):
            out.append((
                (time.perf_counter() - started) * 1000,
                capture(probe.hwnd, output_size=None).getpixel(point),
            ))
        return out
    finally:
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)
        time.sleep(0.2)


def between(actual, resting, settled):
    """True while a sample sits strictly inside the fade from resting to settled."""
    inside = []
    for start, end, seen in zip(resting, settled, actual[:3]):
        low, high = sorted((start, end))
        inside.append(low < seen < high if low != high else seen == low)
    return all(inside)


def check_tree(probe):
    """Every toggle exposes Button + TogglePattern, with its state and enablement."""
    for name, state in [
        (BOLD, 'Off'),
        (ITALIC, 'Off'),
        (UNDERLINE, 'Off'),
        (PIN, 'On'),
        (DISABLED_OFF, 'Off'),
        (DISABLED_ON, 'On'),
    ]:
        node = exactly(probe, name, 'Button')
        assert node['toggle'] == state, f'{name!r} reports ToggleState {node["toggle"]}, not {state}'
        assert node['role'] == 'ControlType.Button', f'{name!r} is {node["role"]}'
    assert exactly(probe, DISABLED_OFF)['enabled'] is False
    assert exactly(probe, DISABLED_ON)['enabled'] is False
    assert exactly(probe, PIN, 'Button')['enabled'] is True


def check_box(probe):
    """WinUI sizes the toggle like a button: 32 DIP tall."""
    node = exactly(probe, BOLD, 'Button')
    height = node['bounds'][3] / probe.scale
    assert abs(height - 32) <= 1, f'the toggle is {height} DIP tall, not 32'


def check_colors(probe, theme):
    """The unchecked cases are the standard button, the checked one the accent."""
    cases = [
        (BOLD, theme['off_rest'], theme['off_hover'], theme['ink']),
        (ITALIC, theme['off_rest'], theme['off_hover'], theme['ink']),
        (PIN, theme['on_rest'], theme['on_hover'], theme['on_ink']),
    ]
    for name, resting, hovering, ink in cases:
        assert near(fill(probe, name), resting), (
            f'{name!r} rests on {fill(probe, name)}, not {resting}'
        )
        resting_ink = glyph(probe, name)
        assert near(resting_ink, ink, tolerance=6), f'{name!r} paints {resting_ink}, not {ink}'
        assert near(hover_fill(probe, name), hovering), (
            f'{name!r} hovers to {hover_fill(probe, name)}, not {hovering}'
        )
    clear_hover(probe.hwnd)


def check_pressed(probe, theme):
    """A held press steps the fill and the label, like WinUI's Pressed state."""
    for name, pressed, ink in [
        (BOLD, theme['off_pressed'], theme['ink_pressed']),
        (PIN, theme['on_pressed'], theme['on_ink_pressed']),
    ]:
        resting, fills, held_ink, settled = held(probe, name)
        assert near(settled, pressed), f'{name!r} presses on {settled}, not {pressed}'
        assert near(held_ink, ink, tolerance=8), f'{name!r} presses to {held_ink}, not {ink}'
        print(f'{name}: {resting} -> {settled}, label {held_ink}')


def check_fade(probe, theme):
    """WinUI transitions the fill over 83 ms; a mid-fade sample proves the ramp."""
    for name, resting, settled in [
        (BOLD, theme['off_rest'], theme['off_hover']),
        (PIN, theme['on_rest'], theme['on_hover']),
    ]:
        runs = []
        for _ in range(3):
            runs.append(fill_samples(probe, name))
            if any(between(actual, resting, settled) for _, actual in runs[-1]):
                break
        samples = [(round(ms), actual) for run in runs for ms, actual in run]
        assert near(runs[-1][-1][1], settled), (
            f'{name!r} settles on {runs[-1][-1][1]}, not {settled}: {samples}'
        )
        assert any(between(actual, resting, settled) for _, actual in samples), (
            f'{name!r} jumped from {resting} to {settled} with no frame between: {samples}'
        )
        print(f'{name}: {samples}')
    clear_hover(probe.hwnd)


def check_instant(probe, theme):
    """`--reduced-motion` removes the ramp: every frame is one end or the other."""
    for name, resting, settled in [
        (BOLD, theme['off_rest'], theme['off_hover']),
        (PIN, theme['on_rest'], theme['on_hover']),
    ]:
        samples = [actual for _, actual in fill_samples(probe, name)]
        assert near(samples[-1], settled), f'{name!r} settles on {samples[-1]}, not {settled}'
        assert all(
            near(sample, resting, tolerance=2) or near(sample, settled, tolerance=2)
            for sample in samples
        ), f'{name!r} kept a fade under reduced motion: {samples}'
    clear_hover(probe.hwnd)


def check_toggle_motion(probe, theme, reduced=False):
    """Release a real pointer press and sample the fill and stroke in the same frame."""
    x, y, width, height = exactly(probe, BOLD, 'Button')['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    px, py = x - ox, y - oy + height // 2
    edge = (px + int(probe.scale / 2), py)
    interior = (px + round(5 * probe.scale), py)

    def frame():
        image = capture(probe.hwnd, output_size=None)
        return image.getpixel(interior), image.getpixel(edge)

    topmost(probe.hwnd, True)
    try:
        # The ordinary side stroke is the same at rest and on hover.
        _, off_edge = frame()
        u.SetCursorPos(x + width // 2, y + height // 2)
        u.mouse_event(0x0001, 0, 0, 0, None)  # MOUSEEVENTF_MOVE
        eventually(lambda: near(frame()[0], theme['off_hover']), 'pointer did not reach Bold')

        got_intermediate = set()
        for _ in range(3):
            for source, target in [('off', 'on'), ('on', 'off')]:
                u.mouse_event(2, 0, 0, 0, None)  # MOUSEEVENTF_LEFTDOWN
                try:
                    previous, previous_edge = frame()

                    def pressed_frame():
                        nonlocal previous, previous_edge
                        previous, previous_edge = frame()
                        return near(previous, theme[f'{source}_pressed'])

                    eventually(pressed_frame, f'{source} press never reached its pressed fill')
                finally:
                    u.mouse_event(4, 0, 0, 0, None)  # MOUSEEVENTF_LEFTUP

                start = time.perf_counter()
                frames = []
                while time.perf_counter() - start < 0.28 or len(frames) < 3:
                    color, stroke = frame()
                    frames.append((round((time.perf_counter() - start) * 1000), color, stroke))
                _, settled, settled_edge = frames[-1]
                assert near(settled, theme[f'{target}_hover']), (target, frames)
                assert exactly(probe, BOLD, 'Button')['toggle'] == target.title()

                # On uncheck, WinUI applies InnerBorderEdge and the ordinary
                # stroke immediately, even though its interior is still blue.
                if target == 'off':
                    assert near(settled_edge, off_edge), frames
                    assert all(near(stroke, previous_edge) or near(stroke, off_edge)
                               for _, _, stroke in frames), f'border cross-faded: {frames}'
                else:
                    # The checked fill reaches beneath the edge: compare its
                    # contrast with the interior against the neutral off stroke.
                    assert not near(settled_edge, off_edge), frames

                middle = [(ms, color, stroke) for ms, color, stroke in frames
                          if not near(color, previous) and not near(color, settled)]
                if reduced:
                    assert not middle, f'{source} → {target} still faded: {frames}'
                elif target == 'off':
                    assert all(near(stroke, off_edge) for _, _, stroke in middle), (
                        f'checked fill lingered under the unchecked edge: {frames}'
                    )
                if middle:
                    got_intermediate.add(target)
                print(f'{source} → {target}, reduced={reduced}: {frames}')
            if reduced or got_intermediate == {'on', 'off'}:
                break
        else:
            raise AssertionError('the probe missed the intermediate fill in one or both directions')
    finally:
        topmost(probe.hwnd, False)
        clear_hover(probe.hwnd)


def check_clicks(probe):
    """A press toggles once and the app reads the new state back."""
    press(probe, BOLD)
    shows(probe, 'Bold: on')
    eventually(lambda: exactly(probe, BOLD, 'Button')['toggle'] == 'On', 'Bold never turned on')
    press(probe, BOLD)
    shows(probe, 'Bold: off')
    eventually(lambda: exactly(probe, BOLD, 'Button')['toggle'] == 'Off', 'Bold never turned off')

    press(probe, PIN, 'Button')
    shows(probe, 'Pin to top: off')
    eventually(lambda: exactly(probe, PIN, 'Button')['toggle'] == 'Off', 'Pin never turned off')
    press(probe, PIN, 'Button')
    shows(probe, 'Pin to top: on')


def check_leave(probe):
    """Releasing the pointer outside the toggle must not toggle it."""
    x, y, width, height = exactly(probe, PIN, 'Button')['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    before = exactly(probe, PIN, 'Button')['toggle']
    topmost(probe.hwnd, True)
    try:
        u.SetCursorPos(x + width // 2, y + height // 2)
        time.sleep(0.2)
        u.mouse_event(0x0002, 0, 0, 0, None)  # MOUSEEVENTF_LEFTDOWN
        time.sleep(0.2)
        u.SetCursorPos(ox + 12, oy + 12)
        time.sleep(0.2)
        u.mouse_event(0x0004, 0, 0, 0, None)  # MOUSEEVENTF_LEFTUP
        time.sleep(0.4)
        after = exactly(probe, PIN, 'Button')['toggle']
        assert after == before, f'releasing outside toggled {PIN!r}: {before} -> {after}'
    finally:
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)


def stays_at(read, expected, action):
    """Observe the state while queued input and accessibility updates can run."""
    deadline = time.monotonic() + 0.25
    while True:
        current = read()
        assert current == expected, f'{action}: expected {expected}, got {current}'
        if time.monotonic() >= deadline:
            return
        time.sleep(0.025)


def check_keyboard(probe):
    """Neither down nor repeat toggles; each key release calls change once."""
    tab_to(probe, UNDERLINE)

    def status():
        tree = probe.automation.request('tree')
        (button,) = named(tree, UNDERLINE, 'Button')
        prefix = 'Underline changes: '
        (counter,) = [node['name'] for node in tree if node['name'].startswith(prefix)]
        return button['toggle'], int(counter[len(prefix):])

    before = ('Off', 0)
    for vk, name, after in [(0x20, 'Space', ('On', 1)), (0x0D, 'Enter', ('Off', 2))]:
        post(probe.hwnd, 0x0100, vk, 0x00000001)
        try:
            stays_at(status, before, f'{name} keydown')
            # Bit 30 is the previous key state; set it for each repeat.
            for _ in range(3):
                post(probe.hwnd, 0x0100, vk, 0x40000001)
            stays_at(status, before, f'{name} repeat keydowns')
        finally:
            post(probe.hwnd, 0x0101, vk, 0xC0000001)
        eventually(lambda: status() == after, f'{name} keyup did not produce {after}')
        stays_at(status, after, f'after {name} keyup')
        before = after

    post(probe.hwnd, 0x0100, 0x20, 0x00000001)
    try:
        stays_at(status, before, 'Space before focus leaves the toggle')
        tab_to(probe, BOLD)
        tab_to(probe, UNDERLINE)
    finally:
        post(probe.hwnd, 0x0101, 0x20, 0xC0000001)
    stays_at(status, before, 'Space release after losing and regaining focus')
    print('Space and Enter: no change on down/repeat, one on release, none after blur')


def check_disabled(probe):
    """Disabled toggles keep their state and ignore presses."""
    before = (exactly(probe, DISABLED_OFF, 'Button')['toggle'], exactly(probe, DISABLED_ON, 'Button')['toggle'])
    press(probe, DISABLED_OFF)
    press(probe, DISABLED_ON)
    time.sleep(0.4)
    after = (exactly(probe, DISABLED_OFF, 'Button')['toggle'], exactly(probe, DISABLED_ON, 'Button')['toggle'])
    assert after == before, f'disabled toggles changed: {before} -> {after}'


def check_disabled_group(probe):
    """A native ToggleGroup disables both the interaction and the checked styling."""
    def status():
        node = exactly(probe, PIN, 'Button')
        return node['enabled'], node['toggle']

    def pin_edge_and_surface():
        x, y, _, height = exactly(probe, PIN, 'Button')['bounds']
        ox, oy = helpers.client_origin(probe.hwnd)
        x, y = x - ox, y - oy + height // 2
        image = capture(probe.hwnd, output_size=None)
        return image.getpixel((x + int(probe.scale / 2), y)), image.getpixel((x - 8, y))

    if status()[1] == 'Off':
        press(probe, PIN, 'Button')
    eventually(lambda: status() == (True, 'On'), 'Pin never reached enabled and On')
    clear_hover(probe.hwnd)
    enabled_fill = LIGHT['on_rest']
    disabled_fill = fill(probe, DISABLED_ON)
    assert near(fill(probe, PIN), enabled_fill), 'Pin started without its checked fill'
    assert not near(disabled_fill, enabled_fill), 'the checked fills do not distinguish disablement'
    edge, surface = pin_edge_and_surface()
    assert not near(edge, surface), 'enabled Pin started without its checked edge'

    press(probe, DISABLE, 'CheckBox')
    eventually(lambda: status() == (False, 'On'), 'the group never disabled its checked child')
    eventually(lambda: near(fill(probe, PIN), disabled_fill),
               f'group-disabled Pin did not match the directly disabled checked fill {disabled_fill}')
    edge, surface = pin_edge_and_surface()
    assert near(edge, surface), f'group-disabled Pin still paints an outer edge: {edge} vs {surface}'
    press(probe, PIN, 'Button')
    stays_at(status, (False, 'On'), 'clicking a child of the disabled ToggleGroup')

    press(probe, DISABLE, 'CheckBox')
    eventually(lambda: status() == (True, 'On'), 'Pin stayed disabled or lost its checked state')
    eventually(lambda: near(fill(probe, PIN), enabled_fill), 'Pin did not restore its checked fill')
    press(probe, PIN, 'Button')
    eventually(lambda: status() == (True, 'Off'), 'Pin did not toggle after re-enabling its group')


def check_uia_toggle(probe):
    """`IToggleProvider.Toggle()` is what a screen reader activates, not a click."""
    probe.automation.request('toggle Italic')
    shows(probe, 'Italic: on')
    eventually(lambda: exactly(probe, ITALIC, 'Button')['toggle'] == 'On', 'UIA Toggle did not toggle')
    probe.automation.request('toggle Italic')
    shows(probe, 'Italic: off')


def check_checked_contrast_pointer(probe):
    """The checked hover and press use WinUI's same system color for fill and stroke."""
    x, y, width, height = exactly(probe, PIN, 'Button')['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    left, middle = x - ox, y - oy + height // 2
    interior = (left + round(5 * probe.scale), middle)
    edge = (left + int(probe.scale / 2), middle)

    def expect(state, fill_color, edge_color):
        actual = None

        def matches():
            nonlocal actual
            frame = capture(probe.hwnd, output_size=None)
            actual = frame.getpixel(interior), frame.getpixel(edge)
            return near(actual[0], fill_color) and near(actual[1], edge_color)

        try:
            eventually(matches, f'checked {state} did not paint fill {fill_color} and edge {edge_color}')
        except AssertionError as error:
            raise AssertionError(f'{error}; last (fill, edge): {actual}') from error
        print(f'checked contrast {state}: fill {actual[0]}, edge {actual[1]}')

    topmost(probe.hwnd, True)
    try:
        u.SetCursorPos(x + width // 2, y + height // 2)
        u.mouse_event(0x0001, 0, 0, 0, None)  # MOUSEEVENTF_MOVE
        expect('hover', CONTRAST['on_hover'], CONTRAST['on_hover_edge'])
        u.mouse_event(0x0002, 0, 0, 0, None)  # MOUSEEVENTF_LEFTDOWN
        try:
            expect('press', CONTRAST['on_pressed'], CONTRAST['on_pressed'])
        finally:
            u.SetCursorPos(2, 2)
            u.mouse_event(0x0004, 0, 0, 0, None)  # MOUSEEVENTF_LEFTUP
    finally:
        topmost(probe.hwnd, False)
        clear_hover(probe.hwnd)


def check_contrast(probe):
    """Verify the unchecked and checked system colors, then checked pointer states."""
    for name, background, foreground, state in [
        (BOLD, CONTRAST['off_rest'], CONTRAST['off_ink'], 'Off'),
        (PIN, CONTRAST['on_rest'], CONTRAST['on_ink'], 'On'),
    ]:
        assert exactly(probe, name, 'Button')['toggle'] == state
        assert near(fill(probe, name), background, tolerance=1), (
            f'{name!r} paints {fill(probe, name)}, not {background}'
        )
        assert near(glyph(probe, name), foreground, tolerance=8), (
            f'{name!r} paints its label {glyph(probe, name)}, not {foreground}'
        )
    check_checked_contrast_pointer(probe)
    assert exactly(probe, PIN, 'Button')['toggle'] == 'On', 'the visual press changed checked state'


def pose(probe):
    """Leave the page showing each state once, for the captured frame."""
    for name in (BOLD, UNDERLINE):
        if exactly(probe, name, 'Button')['toggle'] == 'Off':
            press(probe, name)
    if exactly(probe, PIN, 'Button')['toggle'] == 'Off':
        press(probe, PIN, 'Button')
    shows(probe, 'Bold: on')
    shows(probe, 'Underline: on')
    shows(probe, 'Pin to top: on')


def exercise(probe):
    check_tree(probe)
    check_box(probe)
    check_colors(probe, LIGHT)
    check_pressed(probe, LIGHT)
    check_fade(probe, LIGHT)
    check_toggle_motion(probe, LIGHT)
    check_clicks(probe)
    check_leave(probe)
    check_keyboard(probe)
    check_disabled(probe)
    check_disabled_group(probe)
    check_uia_toggle(probe)
    pose(probe)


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
            app.wait(timeout=10) if app.poll() is not None else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-toggle-button')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)

    render(['--light'], arguments.out, 'light', exercise)
    def dark(probe):
        check_colors(probe, DARK)
        check_toggle_motion(probe, DARK)

    def reduced_motion(probe):
        check_toggle_motion(probe, LIGHT, reduced=True)
        check_instant(probe, LIGHT)

    render(['--dark'], arguments.out, 'dark', dark)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    render(['--light', '--reduced-motion'], arguments.out, 'reduced-motion', reduced_motion)
    print('ToggleButton specimen: states, colors, motion, keyboard, UIA and contrast passed')


if __name__ == '__main__':
    main()
