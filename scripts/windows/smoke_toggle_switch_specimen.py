#!/usr/bin/env python3
"""Exercise the ToggleSwitch specimen against WinUI's template metrics.

The specimen shows WinUI Gallery's two ToggleSwitch examples: a bare switch
(accessible name "simple ToggleSwitch") and a switch with the header "Toggle
work", OffContent "Do work" / OnContent "Working", paired with a spinning
ProgressRing-style indicator bound to its IsOn.

Checks: the 40x20 track and its states, the knob dot colors and pointer sizes,
the inward press pose and capsule growth, the 83 ms track cross-fade, the
knob slide, Space activation on release, the
Gallery content swap, the paired indicator, and the dark / high-contrast /
reduced-motion renders.
"""

from __future__ import annotations

import argparse
import ctypes as c
import subprocess
import sys
import time
from ctypes import wintypes as w
from pathlib import Path

from smoke_button_specimen import clear_hover, near, topmost
from smoke_windows import (
    ROOT,
    Automation,
    BitmapInfo,
    Probe,
    capture,
    click,
    close_app,
    eventually,
    g,
    helpers,
    named,
    u,
)

u.GetDC.argtypes, u.GetDC.restype = [w.HWND], w.HDC
g.BitBlt.argtypes = [w.HDC, c.c_int, c.c_int, c.c_int, c.c_int, w.HDC, c.c_int, c.c_int, w.DWORD]
g.BitBlt.restype = w.BOOL

TOLERANCE = 3

# Composited values the specimen renders, per the WinUI ToggleSwitch brushes
# over the specimen canvas (#F3F3F3 light, #202020 dark).
CASES = {
    'light': {
        'appearance': [],
        'canvas': (243, 243, 243),
        'off': (237, 237, 237),
        'hover': (229, 229, 229),
        'pressed': (220, 220, 220),
        'stroke': (134, 134, 134),
        'dot_off': (90, 90, 90),
        'accent': (0, 103, 192),
        'dot_on': (255, 255, 255),
    },
    'dark': {
        'appearance': ['--dark'],
        'canvas': (32, 32, 32),
        'off': (29, 29, 29),
        'hover': (42, 42, 42),
        'pressed': (48, 48, 48),
        'stroke': (154, 154, 154),
        'dot_off': (204, 204, 204),
        'accent': (76, 194, 255),
        'dot_on': (0, 0, 0),
    },
    'contrast': {
        'appearance': ['--high-contrast-preview'],
        'canvas': (0, 0, 0),
        'off': (0, 0, 0),
        'hover': (0, 0, 0),
        'pressed': (0, 0, 0),
        'stroke': (255, 255, 255),
        'dot_off': (255, 255, 255),
        'accent': (255, 255, 0),
        'dot_on': (0, 0, 0),
    },
}


def executable() -> Path:
    return ROOT / 'target' / 'debug' / 'toggle_switch.exe'


def launch(flags: list[str], errors) -> tuple[subprocess.Popen, int]:
    exe = executable()
    if not exe.exists():
        raise AssertionError(f'missing specimen executable: {exe}')
    app = subprocess.Popen([str(exe), *flags], stdout=subprocess.DEVNULL, stderr=errors)
    hwnd = None

    def found():
        nonlocal hwnd
        try:
            hwnd = helpers.find_window(app.pid)
        except RuntimeError:
            hwnd = None
        return hwnd

    try:
        hwnd = eventually(found, 'the ToggleSwitch specimen never showed a window')
        time.sleep(0.6)
        activate(hwnd)
    except Exception:
        app.kill()
        app.wait(timeout=5)
        raise
    return app, hwnd


def activate(hwnd: int, timeout: float = 2.0):
    """Bring the specimen to the foreground; Windows may refuse without a nudge."""
    user32 = c.windll.user32
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if user32.GetForegroundWindow() == hwnd:
            time.sleep(0.15)
            return
        user32.ShowWindow(hwnd, 9)
        user32.SwitchToThisWindow(hwnd, True)
        user32.keybd_event(0x12, 0, 0, 0)
        user32.keybd_event(0x12, 0, 2, 0)
        user32.SetForegroundWindow(hwnd)
        time.sleep(0.05)
    raise AssertionError('the specimen could not take the foreground')


def origin(probe: Probe) -> tuple[int, int]:
    return helpers.client_origin(probe.hwnd)


def tree(probe: Probe) -> list[dict]:
    return probe.automation.request('tree')


def switch_node(probe: Probe, name: str) -> dict:
    matches = named(tree(probe), name)
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times in UI Automation'
    return matches[0]


def toggle_state(probe: Probe, name: str) -> str:
    node = switch_node(probe, name)
    state = node.get('toggle')
    if state is None:
        raise AssertionError(f'{name}: no Toggle pattern in {node}')
    return state


def bounds(probe: Probe, name: str) -> tuple[int, int, int, int]:
    left, top, width, height = switch_node(probe, name)['bounds']
    ox, oy = origin(probe)
    return left - ox, top - oy, width, height


def point(probe: Probe, name: str, dx: float, dy_from_bottom: float) -> tuple[int, int]:
    """A client-pixel point measured in DIPs from the element's left and bottom."""
    left, top, _width, height = bounds(probe, name)
    scale = probe.scale
    return round(left + dx * scale), round(top + height - dy_from_bottom * scale)


def pixel(probe: Probe, x: int, y: int) -> tuple[int, int, int]:
    return capture(probe.hwnd, output_size=None).getpixel((x, y))


def wait_pixel(probe: Probe, x: int, y: int, expected, tolerance=TOLERANCE):
    return eventually(
        lambda: near(pixel(probe, x, y), expected, tolerance) or None,
        f'expected {expected} at {(x, y)}',
    )


def screen_point(probe: Probe, name: str, dx: float, dy_from_bottom: float) -> tuple[int, int]:
    """A screen-pixel point measured in DIPs from the element's left and bottom."""
    left, top, _width, height = switch_node(probe, name)['bounds']
    scale = probe.scale
    return round(left + dx * scale), round(top + height - dy_from_bottom * scale)


def move_to(probe: Probe, name: str, dx: float, dy_from_bottom: float):
    x, y = screen_point(probe, name, dx, dy_from_bottom)
    c.windll.user32.SetCursorPos(x, y)


def park_pointer():
    c.windll.user32.SetCursorPos(2, 2)


def press_pointer():
    c.windll.user32.mouse_event(0x0002, 0, 0, 0, 0)


def release_pointer():
    c.windll.user32.mouse_event(0x0004, 0, 0, 0, 0)


def click_node(probe: Probe, name: str, dx: float, dy_from_bottom: float):
    """A real pointer press and release, then the pointer leaves the control."""
    move_to(probe, name, dx, dy_from_bottom)
    time.sleep(0.08)
    press_pointer()
    time.sleep(0.05)
    release_pointer()
    park_pointer()
    time.sleep(0.02)


def dot_span(probe: Probe, name: str, dy: float, width: float = 20.0) -> int:
    """Width, in client pixels, of the knob dot across the track row."""
    left, top, _w, height = bounds(probe, name)
    scale = probe.scale
    y = round(top + height - dy * scale)
    image = capture(probe.hwnd, output_size=None)
    fill = image.getpixel((round(left + 30 * scale), y))
    dark = sum(fill) - 40
    span = 0
    for x in range(round(left + 2 * scale), round(left + width * scale)):
        if sum(image.getpixel((x, y))) < dark:
            span += 1
    return span


def dot_bounds(probe: Probe, name: str, dy: float, expected: tuple, tolerance: int = 45) -> tuple:
    """First and last x, in DIP from the track's left edge, matching the dot color."""
    left, top, _w, height = bounds(probe, name)
    scale = probe.scale
    y = round(top + height - dy * scale)
    image = capture(probe.hwnd, output_size=None)
    hits = []
    for x in range(round(left), round(left + 40 * scale)):
        pixel = image.getpixel((x, y))
        if all(abs(pixel[i] - expected[i]) <= tolerance for i in range(3)):
            hits.append((x - left) / scale)
    assert hits, f'the dot color {expected} is not on the track row'
    return hits[0], hits[-1]


def held_press_frames(probe: Probe, name: str) -> list[tuple[int, int]]:
    """Read the light Off knob's centre row from the compositor, not PrintWindow."""
    left, y = screen_point(probe, name, 0, 20)
    start = round(2 * probe.scale)  # exclude the track stroke
    width = round(22 * probe.scale)
    dc = u.GetDC(None)
    memory = g.CreateCompatibleDC(dc)
    bits = c.c_void_p()
    info = BitmapInfo(c.sizeof(BitmapInfo), width, -1, 1, 32)
    dib = g.CreateDIBSection(dc, c.byref(info), 0, c.byref(bits), None, 0)
    previous = g.SelectObject(memory, dib)

    def extent():
        assert g.BitBlt(memory, 0, 0, width, 1, dc, left, y, 0x00CC0020), 'BitBlt failed'
        row = c.string_at(bits, 4 * width)
        hits = [x for x in range(start, width) if row[4 * x + 2] < 160]
        assert hits, 'the foreground specimen must show the Off dot'
        return hits[0], hits[-1] + 1

    try:
        frames = [extent()]
        press_pointer()
        deadline = time.perf_counter() + 0.20
        while time.perf_counter() < deadline:
            frame = extent()
            if frame != frames[-1]:
                frames.append(frame)
            time.sleep(0.002)
        return frames
    finally:
        g.SelectObject(memory, previous)
        g.DeleteObject(dib)
        g.DeleteDC(memory)
        u.ReleaseDC(None, dc)


def check_pressed_growth(frames: list[tuple[int, int]], reduced: bool):
    start, end = frames[0], frames[-1]
    assert end[1] - end[0] > start[1] - start[0], f'press must widen the dot: {frames}'
    if reduced:
        assert len(frames) == 2, f'reduced motion must skip the intermediate press poses: {frames}'
    else:
        assert any(
            left > start[0] and left > end[0] and right < end[1] for left, right in frames[1:-1]
        ), f'expected an inward-shifted pose before the capsule reaches full width: {frames}'
    print(f'press geometry (track-relative physical pixels, reduced={reduced}): {frames}', flush=True)


def check_tree(probe: Probe):
    node = switch_node(probe, 'simple ToggleSwitch')
    assert node['role'] == 'ControlType.Button', node
    assert node['enabled'], node
    assert toggle_state(probe, 'simple ToggleSwitch') == 'Off'
    custom = switch_node(probe, 'Toggle work')
    assert custom['role'] == 'ControlType.Button', custom
    assert toggle_state(probe, 'Toggle work') == 'On'
    # Gallery's OffContent/OnContent are content, not the accessible name.
    assert not named(tree(probe), 'Working')
    assert not named(tree(probe), 'Do work')
    assert named(tree(probe), 'IsOn: off'), 'the readout must report Off'


def check_rest(probe: Probe, palette: dict):
    activate(probe.hwnd)
    clear_hover(probe.hwnd)
    topmost(probe.hwnd, True)
    try:
        wait_pixel(probe, *point(probe, 'simple ToggleSwitch', 20, 20), palette['off'])
        wait_pixel(probe, *point(probe, 'simple ToggleSwitch', 10, 20), palette['dot_off'])
        # The track's 1 DIP stroke on its left edge.
        wait_pixel(probe, *point(probe, 'simple ToggleSwitch', 0.0, 20), palette['stroke'], 24)
        assert toggle_state(probe, 'simple ToggleSwitch') == 'Off'
    finally:
        topmost(probe.hwnd, False)


def check_pointer(probe: Probe, palette: dict):
    activate(probe.hwnd)
    name = 'simple ToggleSwitch'
    clear_hover(probe.hwnd)
    topmost(probe.hwnd, True)
    try:
        clear_hover(probe.hwnd)
        move_to(probe, name, 20, 20)
        hover = point(probe, name, 20, 28.5)
        eventually(
            lambda: near(pixel(probe, *hover), palette['hover'], TOLERANCE) or None,
            f"hover fill: expected {palette['hover']}",
        )
        # Press without releasing: the dot moves, then grows, with no commit.
        if palette is CASES['light']:
            eventually(
                lambda: abs(dot_span(probe, name, 20) - round(14 * probe.scale)) <= 1,
                'hover dot must settle at 14 DIP before pressing',
            )
            check_pressed_growth(held_press_frames(probe, name), reduced=False)
        else:
            press_pointer()
        pressed = point(probe, name, 20, 28.5)
        eventually(
            lambda: near(pixel(probe, *pressed), palette['pressed'], TOLERANCE) or None,
            f"pressed fill: expected {palette['pressed']}",
        )
        if palette is CASES['light']:
            span = dot_span(probe, name, 20)
            assert abs(span - round(17 * probe.scale)) <= 2, f'pressed dot span {span}'
            # The pressed capsule keeps 3 DIP to the outer edge and grows flush
            # to the knob's inner edge, instead of staying centred.
            first, last = dot_bounds(probe, name, 20, palette['dot_off'])
            assert abs(first - 3.0) <= 1.0, f'pressed dot starts at {first:.1f} DIP'
            assert abs(last - 20.0) <= 1.0, f'pressed dot ends at {last:.1f} DIP'
        assert toggle_state(probe, name) == 'Off', 'a press must not commit the switch'
        release_pointer()
        park_pointer()
        eventually(
            lambda: toggle_state(probe, name) == 'On' or None,
            'releasing the pointer must toggle the switch',
        )
        wait_pixel(probe, *point(probe, name, 20, 20), palette['accent'])
        wait_pixel(probe, *point(probe, name, 30, 20), palette['dot_on'])
        if palette is CASES['light']:
            # The resting checked dot sits 4 DIP inside the translated knob.
            first, last = dot_bounds(probe, name, 20, palette['dot_on'])
            assert abs(first - 24.0) <= 1.5, f'checked dot starts at {first:.1f} DIP'
            assert abs(last - 36.0) <= 1.5, f'checked dot ends at {last:.1f} DIP'
        assert named(tree(probe), 'IsOn: on'), 'the readout must report the state'
    finally:
        release_pointer()
        if toggle_state(probe, name) == 'On':
            probe.automation.request(f'toggle {name}')
            eventually(
                lambda: toggle_state(probe, name) == 'Off' or None,
                'restoring the switch',
            )
        clear_hover(probe.hwnd)
        topmost(probe.hwnd, False)


def check_motion(probe: Probe, palette: dict):
    activate(probe.hwnd)
    """The 83 ms fill cross-fade above the dot, and the knob slide through x=20."""
    name = 'simple ToggleSwitch'
    clear_hover(probe.hwnd)
    topmost(probe.hwnd, True)
    try:
        fade = point(probe, name, 20, 28.5)
        slide = point(probe, name, 22, 20)
        start_fade = pixel(probe, *fade)
        start_slide = pixel(probe, *slide)
        assert near(start_fade, palette['off'], TOLERANCE), start_fade
        click_node(probe, name, 20, 20)
        fade_samples = []
        slide_samples = []
        for _ in range(16):
            image = capture(probe.hwnd, output_size=None)
            fade_samples.append(image.getpixel(fade))
            slide_samples.append(image.getpixel(slide))
        end_fade = palette['accent']
        # Frame sampling is capture-latency bound; high contrast can settle
        # before the first frame arrives, so only the normal themes prove the
        # intermediate frames. Every theme still proves the settled pixels.
        if palette is not CASES['contrast']:
            fading = [
                value
                for value in fade_samples
                if not near(value, start_fade, 4) and not near(value, end_fade, 4)
            ]
            assert fading, f'the track must cross-fade, samples: {fade_samples}'
            crossing = [
                value
                for value in slide_samples
                if not near(value, start_slide, 6) and not near(value, palette['accent'], 6)
            ]
            assert crossing, f'the knob must slide, samples: {slide_samples}'
        wait_pixel(probe, *fade, palette['accent'])
        wait_pixel(probe, *point(probe, name, 30, 20), palette['dot_on'])
    finally:
        click_node(probe, name, 20, 20)
        eventually(
            lambda: toggle_state(probe, name) == 'Off' or None,
            'restoring the switch',
        )
        clear_hover(probe.hwnd)
        topmost(probe.hwnd, False)


def check_keyboard(probe: Probe):
    activate(probe.hwnd)
    name = 'simple ToggleSwitch'
    probe.automation.request(f'focus {name}')
    eventually(lambda: switch_node(probe, name)['focused'], 'focusing the switch')
    before = toggle_state(probe, name)
    c.windll.user32.PostMessageW(probe.hwnd, 0x0100, 0x20, 0x00000001)  # Space down
    time.sleep(0.15)
    assert toggle_state(probe, name) == before, 'Space must commit on release'
    c.windll.user32.PostMessageW(probe.hwnd, 0x0101, 0x20, 0xC0000001)  # Space up
    after = 'On' if before == 'Off' else 'Off'
    eventually(
        lambda: toggle_state(probe, name) == after or None,
        'Space must toggle the switch',
    )


def check_custom_content(probe: Probe, palette: dict):
    activate(probe.hwnd)
    custom = 'Toggle work'
    assert toggle_state(probe, custom) == 'On'
    left, top, width, height = bounds(probe, custom)
    scale = probe.scale
    # The ring is the row sibling after the switch, so it starts 8 DIP past the
    # element's right edge. The box starts a little further right so the
    # high-contrast focus outline around the switch cannot be counted.
    ring = (left + width + 6, top, left + width + round(48 * scale), top + height)

    def accent_pixels():
        image = capture(probe.hwnd, output_size=None)
        x0, y0, x1, y1 = ring
        count = 0
        for x in range(x0, x1):
            for y in range(y0, y1):
                if near(image.getpixel((x, y)), palette['accent'], 45):
                    count += 1
        return count

    eventually(lambda: accent_pixels() > 4 or None, 'the ring must show while IsOn')
    first = capture(probe.hwnd, output_size=None).crop(ring)
    time.sleep(0.18)
    second = capture(probe.hwnd, output_size=None).crop(ring)
    assert first.tobytes() != second.tobytes(), 'the ring must spin while IsOn'
    probe.automation.request('toggle Toggle work')
    eventually(
        lambda: toggle_state(probe, custom) == 'Off' or None,
        'the custom switch must toggle',
    )
    eventually(lambda: accent_pixels() == 0 or None, 'the ring must leave when IsOff')
    assert named(tree(probe), 'Toggle work: off'), 'the readout must report off'
    probe.automation.request('toggle Toggle work')
    eventually(
        lambda: toggle_state(probe, custom) == 'On' or None,
        'restoring the custom switch',
    )


def check_drag(probe: Probe, palette: dict):
    """Check live translation, release thresholds, cancellation and UIA."""
    name = 'simple ToggleSwitch'
    activate(probe.hwnd)
    topmost(probe.hwnd, True)
    try:
        def dot_at(state, position, pressed):
            color = palette['dot_on' if state == 'On' else 'dot_off']
            try:
                first, last = dot_bounds(probe, name, 20, color)
            except AssertionError:
                return False
            # At either end the pressed capsule is 3 DIP inside the track,
            # even while it still uses the color of the opposite state.
            start = 3 + position * 17 / 20 if pressed else position + 4
            end = start + (17 if pressed else 12)
            # Pointer rounding and the antialiased edge each cost part of a
            # physical pixel; the old 3 DIP error still exceeds this tolerance.
            tolerance = min(1.5, 2 / probe.scale)
            return abs(first - start) <= tolerance and abs(last - end) <= tolerance

        for before, path, expected, cancel in (
            ('Off', [(2, 0, 2)], 'Off', False),  # Even a short drag isn't a tap.
            ('Off', [(27, 0, 20), (22, 0, 20), (7, 0, 7)], 'Off', False),
            ('Off', [(12, 0, 12), (0, 0, 0)], 'Off', False),  # Retraced to origin.
            ('Off', [(13, 0, 13)], 'Off', True),  # Capture lost beyond the midpoint.
            ('Off', [(10, 0, 10)], 'On', False),  # The threshold is inclusive.
            ('On', [(-7, 0, 13)], 'On', False),
            ('On', [(-27, 0, 0), (-22, 0, 0), (-6, 0, 14), (-10, 55, 10)], 'Off', False),  # Release outside the row.
        ):
            assert toggle_state(probe, name) == before
            move_to(probe, name, 20, 20)
            press_pointer()
            try:
                endpoint = 20 if before == 'On' else 0
                eventually(lambda: dot_at(before, endpoint, True), 'press must show the capsule')
                for dx, dy, position in path:
                    move_to(probe, name, 20 + dx, 20 - dy)
                    eventually(
                        lambda: dot_at(before, position, True),
                        f'{before}: capsule must follow X to {position} DIP',
                    )
                    assert toggle_state(probe, name) == before, 'drag must not commit before release'
                if cancel:
                    assert u.PostMessageW(probe.hwnd, 0x0215, 0, 0)  # WM_CAPTURECHANGED
                    # At x=33 the pointer still hovers the track but is no
                    # longer pressed; wait for the pre-release rollback.
                    fill = point(probe, name, 20, 28.5)
                    eventually(
                        lambda: near(pixel(probe, *fill), palette['hover'], TOLERANCE),
                        'losing capture must leave the pressed state',
                    )
                    assert toggle_state(probe, name) == before, 'losing capture must not commit'
            finally:
                release_pointer()
                park_pointer()
            eventually(lambda: toggle_state(probe, name) == expected, f'{before}: release should settle {expected}')
            endpoint = 20 if expected == 'On' else 0
            eventually(lambda: dot_at(expected, endpoint, False), 'the resting dot must settle at its endpoint')

        # A UIA Toggle still works immediately after a drag cancels the native tap.
        probe.automation.request(f'toggle {name}')
        eventually(lambda: toggle_state(probe, name) == 'On', 'UIA Toggle must work after dragging')
        probe.automation.request(f'toggle {name}')
        eventually(lambda: toggle_state(probe, name) == 'Off', 'restore after UIA Toggle')
    finally:
        clear_hover(probe.hwnd)
        topmost(probe.hwnd, False)


def exercise(probe: Probe, palette: dict):
    check_tree(probe)
    check_rest(probe, palette)
    check_pointer(probe, palette)
    if palette is CASES['light']:
        check_drag(probe, palette)
    check_motion(probe, palette)
    check_keyboard(probe)
    if toggle_state(probe, 'simple ToggleSwitch') == 'On':
        probe.automation.request('toggle simple ToggleSwitch')
    check_custom_content(probe, palette)


def check_reduced(probe: Probe, palette: dict):
    activate(probe.hwnd)
    name = 'simple ToggleSwitch'
    clear_hover(probe.hwnd)
    topmost(probe.hwnd, True)
    try:
        fade = point(probe, name, 20, 28.5)
        move_to(probe, name, 20, 20)
        wait_pixel(probe, *fade, palette['hover'])
        check_pressed_growth(held_press_frames(probe, name), reduced=True)
        assert toggle_state(probe, name) == 'Off', 'a press must not commit the switch'
        start = pixel(probe, *fade)
        release_pointer()
        park_pointer()
        first_change = None
        for _ in range(30):
            value = pixel(probe, *fade)
            if not near(value, start, 4):
                first_change = value
                break
        assert first_change is not None, 'reduced motion must still toggle'
        assert near(first_change, palette['accent'], 8), (
            f'reduced motion must not animate, first change: {first_change}'
        )
    finally:
        release_pointer()
        if toggle_state(probe, name) == 'On':
            probe.automation.request(f'toggle {name}')
            eventually(
                lambda: toggle_state(probe, name) == 'Off' or None,
                'restoring the switch',
            )
        clear_hover(probe.hwnd)
        topmost(probe.hwnd, False)


def run(name: str, out: Path, reduce_motion: bool):
    palette = CASES[name]
    flags = list(palette['appearance'])
    suffix = '-reduced' if reduce_motion else ''
    if reduce_motion:
        flags.append('--reduced-motion')
    log = out / (name + suffix + '-stderr.txt')
    with log.open('w', encoding='utf-8') as errors:
        app, hwnd = launch(flags, errors)
        automation = Automation(hwnd, errors)
        probe = Probe(hwnd, out, automation)
        try:
            probe.capture(name + suffix)
            if reduce_motion:
                check_drag(probe, palette)
                check_reduced(probe, palette)
            else:
                exercise(probe, palette)
            probe.capture(name + suffix + '-after')
            print(f'{name}: ok', flush=True)
        finally:
            automation.close()
            close_app(app, hwnd)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for name in CASES:
        run(name, args.out, False)
    run('light', args.out, True)


if __name__ == '__main__':
    try:
        main()
    except AssertionError as error:
        print(f'FAIL: {error}', file=sys.stderr)
        raise
