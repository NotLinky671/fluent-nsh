#!/usr/bin/env python3
"""Exercise the SplitView specimen on a private desktop.

Every press and key goes through PostMessageW and frames come from
PrintWindow on the specimen window; UI Automation is read only between
interactions, for labels, bounds, states and focus. Nothing moves the real
pointer, activates or moves the window, or grabs the screen.

Cases: light (rest geometry, overlay open/close trajectories, scrim light
dismiss, focus return, Escape, the PaneClosing veto, inline / compact overlay
/ compact inline, both placements, fixed and Auto lengths and a size change),
dark and high-contrast-preview (theme colours, the high-contrast border,
the overlay trajectory and the themed scrim), and reduced-motion (every
transition cuts to its settled pose).

The trajectories are compared with WinUI's DisplayModeStates storyboards in
SplitView_themeresources.xaml: 350 ms to open and 120 ms to close an overlay
pane with KeySpline 0.1,0.9 0.2,1.0; 200 ms to open and 100 ms to close an
inline pane, 200 ms to close a compact inline pane, with KeySpline
0.0,0.35 0.15,1.0.
"""

from __future__ import annotations

import ctypes as c
from ctypes import wintypes as w
import time

from smoke_windows import capture, click, enable_hidden_desktop, eventually, helpers, key, u
from specimen_cli import read_tree, run

# SplitView_themeresources.xaml KeySplines and transition durations.
OVERLAY_CURVE = (0.1, 0.9, 0.2, 1.0)
INLINE_CURVE = (0.0, 0.35, 0.15, 1.0)
OVERLAY_OPEN_MS, OVERLAY_CLOSE_MS = 350.0, 120.0
INLINE_OPEN_MS, INLINE_CLOSE_MS = 200.0, 100.0
# SplitViewOpenPaneThemeLength, SplitViewCompactPaneThemeLength.
OPEN_LENGTH = 320.0
COMPACT_LENGTH = 48.0
ALTERNATE_LENGTH = 256.0
# SplitViewLightDismissOverlayBackground (#99FFFFFF / #99000000, and the
# window colour at 60% in high contrast).
SCRIM_ALPHA = 0.6
# The specimen's scanline: inside the sample, above the pane body (16 DIP
# padding) and the content's children (24 DIP padding).
SCANLINE_DIP = 8.0
COLOR_TOLERANCE = 6

# The specimen's surfaces (split_view.rs) and WinUI's pane background
# (SystemControlPageBackgroundChromeLowBrush, #F2F2F2 / #171717). Adaptive
# colours resolve to their dark values in the high-contrast preview.
LIGHT = {'pane': (0xF2, 0xF2, 0xF2), 'content': (0xB7, 0xD3, 0xF2),
         'sample': (0xD9, 0xC7, 0xF0), 'scrim': (0xFF, 0xFF, 0xFF), 'border': None}
DARK = {'pane': (0x17, 0x17, 0x17), 'content': (0x10, 0x2A, 0x43),
        'sample': (0x2A, 0x1F, 0x3D), 'scrim': (0x00, 0x00, 0x00), 'border': None}
CONTRAST = {'pane': (0x00, 0x00, 0x00), 'content': (0x10, 0x2A, 0x43),
            'sample': (0x2A, 0x1F, 0x3D), 'scrim': (0x00, 0x00, 0x00), 'border': (0xFF, 0xFF, 0xFF)}
THEMES = {
    'light': LIGHT,
    'dark': DARK,
    'high-contrast-preview': CONTRAST,
    'reduced-motion': LIGHT,
}
BUTTON_ROLE = 'ControlType.Button'
BUTTONS = ('Toggle pane', 'Overlay mode', 'Inline mode', 'CompactOverlay mode',
           'CompactInline mode', 'Right placement', 'Length 320', 'Length 256', 'Auto length',
           'Light dismiss overlay', 'Veto close')
ESCAPE = 0x1B
SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE = 0x0002, 0x0004, 0x0010


# ---------------------------------------------------------------------------
# Pure analysis: pixel rows, curves and the transition fit
# (covered by test_smoke_split_view.py)
# ---------------------------------------------------------------------------

def cubic_bezier(curve, x):
    """The y of a CSS/WinUI cubic Bezier curve = (x1, y1, x2, y2) at x."""
    x1, y1, x2, y2 = curve
    x = min(1.0, max(0.0, x))
    if x == 0.0:
        return 0.0
    if x == 1.0:
        return 1.0
    lo, hi = 0.0, 1.0
    for _ in range(50):
        s = (lo + hi) / 2.0
        bx = 3.0 * (1.0 - s) ** 2 * s * x1 + 3.0 * (1.0 - s) * s * s * x2 + s ** 3
        if bx < x:
            lo = s
        else:
            hi = s
    s = (lo + hi) / 2.0
    return 3.0 * (1.0 - s) ** 2 * s * y1 + 3.0 * (1.0 - s) * s * s * y2 + s ** 3


def blend(base, top, alpha):
    return tuple(round(b * (1.0 - alpha) + t * alpha) for b, t in zip(base, top))


def near(actual, expected, tolerance=COLOR_TOLERANCE):
    return all(abs(a - e) <= tolerance for a, e in zip(actual, expected))


def pixel_at(raw, index):
    return raw[3 * index], raw[3 * index + 1], raw[3 * index + 2]


def row_pixels(image, rect, y_dip, scale):
    """The RGB bytes of the row at `y_dip` inside `rect` (client pixels)."""
    left, top, width, height = rect
    y = top + min(height - 1, max(0, round(y_dip * scale)))
    data = image.tobytes()
    stride = image.width * 3
    start = y * stride + left * 3
    return data[start:start + width * 3]


def row_extent(raw, color, side='left', tolerance=COLOR_TOLERANCE):
    """Pixels of the contiguous run of `color` from the row's `side`."""
    width = len(raw) // 3
    indices = range(width) if side == 'left' else range(width - 1, -1, -1)
    count = 0
    for index in indices:
        if not near(pixel_at(raw, index), color, tolerance):
            break
        count += 1
    return count


def first_color(raw, color, tolerance=COLOR_TOLERANCE):
    """Index of the first pixel of `color` from the left, or None."""
    for index in range(len(raw) // 3):
        if near(pixel_at(raw, index), color, tolerance):
            return index
    return None


def gap_color(raw, extent_px, content_px, scale, *, min_gap_dip=4.0):
    """The pixel midway between the pane's on-screen edge and the content's
    left edge, when they are at least `min_gap_dip` apart."""
    if content_px is None or content_px - extent_px < round(min_gap_dip * scale):
        return None
    mid = (extent_px + content_px) // 2
    if not 0 <= mid < len(raw) // 3:
        return None
    return pixel_at(raw, mid)


def color_progress(pixel, low, high):
    """Where `pixel` lies between `low` and `high` (0..1), on the widest channel."""
    channel = max(range(3), key=lambda i: abs(high[i] - low[i]))
    span = high[channel] - low[channel]
    assert span != 0, (low, high)
    return min(1.0, max(0.0, (pixel[channel] - low[channel]) / span))


def scrim_color(colors):
    """The content colour under the light-dismiss layer at full opacity."""
    return blend(colors['content'], colors['scrim'], SCRIM_ALPHA)


def fit_tween(samples, start, end, duration_ms, curve, *, label,
              max_error=0.14, duration_tolerance=0.4, min_mid=2,
              latency_max_ms=260.0, settle_tolerance=1.5):
    """Compare samples = [(ms, position)] with WinUI's eased transition.

    The trigger's latency is unknown, so a start delay up to `latency_max_ms`
    is searched. The samples must move the right way, settle at `end`, include
    intermediate frames, follow `curve` within `max_error` when the animation
    runs for `duration_ms` (the storyboard's duration), and a free fit of the
    duration (searched between 0.6 and 1.45 times `duration_ms`) must stay
    within `duration_tolerance` of `duration_ms` or 60 ms, whichever is wider.
    That rejects other curves (linear, for one), other directions, skipped or
    stretched animations and other durations. For the 100-120 ms closes every
    candidate the free search visits is within the 60 ms slack, so those
    transitions rely on the fixed-duration curve check.
    """
    span = end - start
    assert abs(span) > 1e-6, (start, end)
    positions = [(ms, pos) for ms, pos in samples if pos is not None]
    assert positions, f'{label}: no samples'
    progress = [(ms, (pos - start) / span) for ms, pos in positions]
    lowest = min(p for _, p in progress)
    assert lowest >= -0.02, f'{label}: moved opposite the direction: {positions}'
    assert abs(positions[-1][1] - end) <= settle_tolerance, (
        f'{label}: did not settle at {end}: {positions}')
    middle = [p for _, p in progress if 0.05 <= p <= 0.95]
    assert len(middle) >= min_mid, (
        f'{label}: too few intermediate frames ({len(middle)}): {positions}')
    moving = [ms for ms, p in progress if p > 0.01]
    assert moving, f'{label}: never started moving: {positions}'
    latency_max = max(0, min(int(latency_max_ms), int(moving[0])))

    def best_error(duration, step):
        best = None
        for latency in range(0, latency_max + 1, step):
            worst = 0.0
            for ms, p in progress:
                t = min(1.0, max(0.0, (ms - latency) / duration))
                worst = max(worst, abs(p - cubic_bezier(curve, t)))
                if best is not None and worst >= best[0]:
                    break
            if best is None or worst < best[0]:
                best = (worst, latency)
        return best

    fixed_error, fixed_latency = best_error(duration_ms, 2)
    assert fixed_error <= max_error, (
        f'{label}: not the {duration_ms:.0f} ms curve {curve}: error {fixed_error:.3f} '
        f'at latency {fixed_latency} ms, progress {[(round(m, 1), round(p, 3)) for m, p in progress]}')

    best = None
    for duration in range(int(duration_ms * 0.6), int(duration_ms * 1.45) + 1, 4):
        error, latency = best_error(duration, 4)
        if best is None or error < best[0]:
            best = (error, latency, duration)
    free_error, free_latency, free_duration = best
    assert free_error <= max_error, (
        f'{label}: does not follow the curve {curve}: error {free_error:.3f}, '
        f'progress {[(round(m, 1), round(p, 3)) for m, p in progress]}')
    allowed = max(duration_ms * duration_tolerance, 60.0)
    assert abs(free_duration - duration_ms) <= allowed, (
        f'{label}: fitted duration {free_duration} ms, expected {duration_ms:.0f} ms: '
        f'progress {[(round(m, 1), round(p, 3)) for m, p in progress]}')
    return {'label': label, 'error': round(fixed_error, 3), 'fitted_error': round(free_error, 3),
            'latency': fixed_latency, 'duration': free_duration, 'samples': len(progress)}


def assert_reduced(samples, start, end, *, label, settle_tolerance=1.5):
    """Reduced motion cuts to the settled pose: frames show only start or end."""
    positions = [(ms, pos) for ms, pos in samples if pos is not None]
    assert positions, f'{label}: no samples'
    for ms, pos in positions:
        assert (abs(pos - start) <= settle_tolerance
                or abs(pos - end) <= settle_tolerance), (
            f'{label}: showed an intermediate pose at {ms} ms: {positions}')
    assert abs(positions[-1][1] - end) <= settle_tolerance, (
        f'{label}: never reached {end}: {positions}')


# ---------------------------------------------------------------------------
# The specimen window
# ---------------------------------------------------------------------------

def parse_fields(text):
    fields = {}
    for token in text.split(' '):
        name, separator, value = token.partition('=')
        if separator:
            fields[name] = value
    return fields


class View:
    """UIA between interactions; PrintWindow rows during them."""

    def __init__(self, probe, case):
        self.probe = probe
        self.case = case
        self.colors = THEMES[case]
        self.scale = probe.scale
        self.rect = None
        self.frames = 0

    def tree(self):
        return read_tree(self.probe) or []

    def readout_text(self):
        texts = [n['name'] for n in self.tree() if n['name'].startswith('open=')]
        assert len(texts) <= 1, f'{self.case}: several readouts: {texts}'
        return texts[0] if texts else None

    def readout(self):
        text = self.readout_text()
        return None if text is None else parse_fields(text)

    def ready(self):
        def complete():
            nodes = self.tree()
            named = {(n['name'], n['role']) for n in nodes}
            controls = all((name, BUTTON_ROLE) in named for name in BUTTONS)
            sample = ('SplitView sample', 'ControlType.Group') in named
            readout = any(n['name'].startswith('open=') for n in nodes)
            return nodes if controls and sample and readout else None
        nodes = eventually(complete, f'{self.case}: the specimen controls never appeared', interval=0.05)
        sample = next(n for n in nodes if n['name'] == 'SplitView sample')
        self.rect = self.local_bounds(sample['bounds'])

    def local_bounds(self, bounds):
        x, y, width, height = bounds
        ox, oy = helpers.client_origin(self.probe.hwnd)
        return round(x - ox), round(y - oy), round(width), round(height)

    def node(self, name, role=None):
        def find():
            matches = [n for n in self.tree()
                       if n['name'] == name and (role is None or n['role'] == role)]
            return matches or None
        return eventually(find, f'{self.case}: no {name!r} ({role}) in the UIA tree', interval=0.05)[0]

    def wait(self, **expected):
        def current():
            state = self.readout()
            if state is None:
                return None
            for name, value in expected.items():
                if isinstance(value, bool):
                    value = str(value).lower()
                if state.get(name) != str(value):
                    return None
            return state
        return eventually(current, f'{self.case}: readout never reached {expected}: {self.readout()}', interval=0.04)

    def wait_focused(self, name):
        def focused():
            return any(n['name'] == name and n.get('focused') for n in self.tree())
        eventually(focused, f'{self.case}: focus never returned to {name!r}', interval=0.05)

    def press(self, name):
        x, y, width, height = self.local_bounds(self.node(name, BUTTON_ROLE)['bounds'])
        click(self.probe.hwnd, x + width // 2, y + height // 2)

    def invoke(self, name):
        # UI Automation's Invoke calls the button's handler directly, so it
        # reaches controls that the open pane or the light-dismiss layer covers.
        self.probe.automation.request('invoke ' + name)

    def click_sample(self, x_dip, y_dip):
        left, top, _, _ = self.rect
        click(self.probe.hwnd, left + round(x_dip * self.scale), top + round(y_dip * self.scale))

    def key(self, vk):
        key(self.probe.hwnd, vk)

    def save(self, name):
        self.probe.capture(name)

    # -- pixels ------------------------------------------------------------

    def dip(self, index):
        return None if index is None else index / self.scale

    def row_now(self, y_dip=SCANLINE_DIP):
        return row_pixels(capture(self.probe.hwnd, output_size=None), self.rect, y_dip, self.scale)

    def attr(self, x_dip, y_dip=SCANLINE_DIP):
        return pixel_at(self.row_now(y_dip), round(x_dip * self.scale))

    def extent_now(self, side='left'):
        return row_extent(self.row_now(), self.colors['pane'], side) / self.scale

    def wait_extent(self, expected, side='left', tolerance=1.0, timeout=4):
        eventually(lambda: abs(self.extent_now(side) - expected) <= tolerance,
                   f'{self.case}: the pane extent never settled at {expected}', interval=0.03, timeout=timeout)

    def extent_measure(self, side='left'):
        pane = self.colors['pane']
        return lambda raw: row_extent(raw, pane, side) / self.scale

    def content_measure(self):
        content = self.colors['content']
        return lambda raw: self.dip(first_color(raw, content))

    def inline_measure(self):
        """(content left edge, gap colour between pane and content) in DIP."""
        colors, scale = self.colors, self.scale
        def measure(raw):
            extent = row_extent(raw, colors['pane'])
            content = first_color(raw, colors['content'])
            return (self.dip(content), gap_color(raw, extent, content, scale))
        return measure

    def scrim_measure(self, x_dip, low, high, side='left'):
        """(pane extent, light-dismiss layer opacity at x_dip)."""
        colors, scale = self.colors, self.scale
        index = round(x_dip * scale)
        def measure(raw):
            extent = row_extent(raw, colors['pane'], side) / scale
            opacity = color_progress(pixel_at(raw, index), low, high)
            return (extent, opacity)
        return measure

    # -- frames ------------------------------------------------------------

    def record(self, trigger, measure, *, duration_ms, settle_ms=120.0):
        started = time.perf_counter()
        trigger()
        frames = []
        last = None
        stable = 0
        limit = duration_ms + settle_ms + 400.0
        while True:
            before = time.perf_counter()
            image = capture(self.probe.hwnd, output_size=None)
            raw = row_pixels(image, self.rect, SCANLINE_DIP, self.scale)
            after = time.perf_counter()
            self.frames += 1
            ms = ((before + after) / 2.0 - started) * 1000.0
            value = measure(raw)
            frames.append((round(ms, 2), value))
            if ms > duration_ms + settle_ms:
                if last is not None and value == last:
                    stable += 1
                else:
                    stable = 0
                if stable >= 2 or ms > limit:
                    break
            last = value
            time.sleep(0.001)
        return frames

    def fit(self, frames, start, end, duration_ms, curve, label, **options):
        fitted = fit_tween(frames, start, end, duration_ms, curve,
                           label=f'{self.case}: {label}', **options)
        print(f"{self.case}: {label}: {duration_ms:.0f} ms curve error {fitted['error']} "
              f"at latency {fitted['latency']} ms; fitted duration {fitted['duration']} ms "
              f"(error {fitted['fitted_error']}); {fitted['samples']} frames", flush=True)
        return fitted


def expect(actual, expected, label, tolerance=4):
    assert near(actual, expected, tolerance), f'{label}: expected {expected}, got {actual}'


def counts(state):
    return {name: int(state[name]) for name in ('opening', 'opened', 'closing', 'closed', 'items')}


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------

def check_light(view):
    colors = view.colors
    view.wait(open=False, mode='Overlay', placement='Left', length='320',
              scrim='Off', veto='Off', opening=0, opened=0, closing=0, closed=0,
              items=0, events='-')
    trace = '-'

    # Rest: the pane is closed and the content fills the sample.
    expect(view.attr(100.0), colors['content'], 'closed content at 100')
    expect(view.attr(600.0), colors['content'], 'closed content at 600')
    assert view.extent_now() == 0.0, 'closed pane extent'
    view.save('overlay-closed')

    # Open from the button in the content: the 350 ms overlay storyboard.
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, 'overlay open', min_mid=4)
    trace += 'opening;opened;'
    view.wait(open=True, opened=1, events=trace)
    expect(view.attr(100.0), colors['pane'], 'open pane at 100')
    expect(view.attr(600.0), colors['content'], 'open content at 600')
    assert abs(view.extent_now() - OPEN_LENGTH) <= 1.0, 'open pane extent'
    view.save('overlay-open')

    # A button inside the pane is reachable through the overlay and does not
    # dismiss it.
    view.press('Pane item')
    view.wait(items=1, open=True, closing=0)

    # A press outside the pane light-dismisses it with the 120 ms close
    # storyboard; focus returns to the control that opened it.
    frames = view.record(lambda: view.click_sample(560.0, 200.0), view.extent_measure(), duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, 'overlay light-dismiss close', min_mid=1)
    trace += 'closing;closed;'
    view.wait(open=False, closed=1, events=trace)
    view.wait_focused('Toggle pane')
    expect(view.attr(100.0), colors['content'], 'dismissed content at 100')
    assert view.extent_now() == 0.0, 'dismissed pane extent'
    view.save('overlay-dismissed')

    # Escape light-dismisses as well.
    view.press('Toggle pane')
    view.wait(open=True, opened=2)
    view.wait_extent(OPEN_LENGTH)
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure(), duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, 'overlay escape close', min_mid=1)
    trace += 'opening;opened;closing;closed;'
    view.wait(open=False, closed=2, events=trace)
    view.wait_focused('Toggle pane')

    # Escape while closed is not captured.
    view.key(ESCAPE)
    time.sleep(0.15)
    view.wait(open=False, closed=2, events=trace)

    # The PaneClosing veto cancels a light dismiss...
    view.press('Veto close')
    view.wait(veto='On')
    view.press('Toggle pane')
    view.wait(open=True, opened=3)
    view.wait_extent(OPEN_LENGTH)
    view.key(ESCAPE)
    view.wait(closing=3)
    time.sleep(0.25)
    state = view.wait(open=True, closed=2)
    assert state['events'] == trace + 'opening;opened;closing;', state['events']
    trace += 'opening;opened;closing;'
    expect(view.attr(100.0), colors['pane'], 'vetoed pane stays open')
    # ...but not an app-driven close (the button's handler is invoked through
    # UI Automation, which bypasses the pane covering it).
    view.invoke('Toggle pane')
    trace += 'closing;closed;'
    view.wait(open=False, closed=3, events=trace)
    eventually(lambda: view.extent_now() == 0.0, f'{view.case}: app-driven close never collapsed the pane', interval=0.03)
    view.press('Veto close')
    view.wait(veto='Off')

    # With the light-dismiss overlay On, the layer fades with the open and
    # close storyboards and paints SplitViewLightDismissOverlayBackground.
    view.press('Light dismiss overlay')
    view.wait(scrim='On')
    scrim = scrim_color(colors)
    measure = view.scrim_measure(600.0, colors['content'], scrim)
    frames = view.record(lambda: view.press('Toggle pane'), measure, duration_ms=OVERLAY_OPEN_MS)
    view.fit([(ms, value[0]) for ms, value in frames], 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS,
             OVERLAY_CURVE, 'scrim open pane', min_mid=4)
    view.fit([(ms, value[1]) for ms, value in frames], 0.0, 1.0, OVERLAY_OPEN_MS,
             OVERLAY_CURVE, 'scrim open opacity', min_mid=4, max_error=0.18)
    trace += 'opening;opened;'
    view.wait(open=True, opened=4, events=trace)
    eventually(lambda: near(view.attr(600.0), scrim, 5),
               f'{view.case}: the scrim never reached the themed colour: {view.attr(600.0)}', interval=0.04)
    expect(view.attr(100.0), colors['pane'], 'pane above the scrim')
    view.save('scrim-open')

    frames = view.record(lambda: view.click_sample(560.0, 200.0), measure, duration_ms=OVERLAY_CLOSE_MS)
    view.fit([(ms, value[0]) for ms, value in frames], OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS,
             OVERLAY_CURVE, 'scrim close pane', min_mid=1)
    view.fit([(ms, value[1]) for ms, value in frames], 1.0, 0.0, OVERLAY_CLOSE_MS,
             OVERLAY_CURVE, 'scrim close opacity', min_mid=1, max_error=0.18)
    trace += 'closing;closed;'
    view.wait(open=False, closed=4, events=trace)
    eventually(lambda: near(view.attr(600.0), colors['content'], 2),
               f'{view.case}: the scrim did not fade out: {view.attr(600.0)}', interval=0.04)
    view.press('Light dismiss overlay')
    view.wait(scrim='Off')


def check_modes(view):
    colors = view.colors
    base = counts(view.wait(open=False, mode='Overlay', placement='Left', length='320'))

    # Inline: the content slides with the 200 ms open / 100 ms close storyboards.
    # The gap between pane and content shows what is behind the SplitView;
    # Escape and presses never dismiss an inline pane.
    view.press('Inline mode')
    view.wait(mode='Inline')
    time.sleep(0.1)
    assert view.extent_now() == 0.0, 'closed inline extent'
    expect(view.attr(100.0), colors['content'], 'closed inline content at 100')
    closed_toggle = view.node('Toggle pane', BUTTON_ROLE)['bounds']
    frames = view.record(lambda: view.press('Toggle pane'), view.inline_measure(), duration_ms=INLINE_OPEN_MS)
    view.fit([(ms, value[0]) for ms, value in frames], 0.0, OPEN_LENGTH, INLINE_OPEN_MS,
             INLINE_CURVE, 'inline open content', min_mid=3)
    gaps = [value[1] for _, value in frames if value[1] is not None]
    assert gaps, f'{view.case}: no gap behind the splitting pane was sampled'
    for gap in gaps:
        expect(gap, colors['sample'], 'inline gap shows the root background')
    view.wait(open=True, opened=base['opened'] + 1)
    expect(view.attr(100.0), colors['pane'], 'inline open pane at 100')
    expect(view.attr(400.0), colors['content'], 'inline open content at 400')
    assert abs(view.extent_now() - OPEN_LENGTH) <= 1.0, 'inline open extent'
    open_toggle = view.node('Toggle pane', BUTTON_ROLE)['bounds']
    shift = (open_toggle[0] - closed_toggle[0]) / view.scale
    assert abs(shift - OPEN_LENGTH) <= 1.5, f'inline content moved {shift} DIP'
    view.save('inline-open')
    view.key(ESCAPE)
    time.sleep(0.2)
    view.wait(open=True, closing=base['closing'])
    view.click_sample(560.0, 200.0)
    time.sleep(0.2)
    view.wait(open=True, closing=base['closing'])
    frames = view.record(lambda: view.press('Toggle pane'), view.inline_measure(), duration_ms=INLINE_CLOSE_MS)
    view.fit([(ms, value[0]) for ms, value in frames], OPEN_LENGTH, 0.0, INLINE_CLOSE_MS,
             INLINE_CURVE, 'inline close content', min_mid=1)
    gaps = [value[1] for _, value in frames if value[1] is not None]
    assert gaps, f'{view.case}: no gap behind the closing inline pane was sampled'
    for gap in gaps:
        expect(gap, colors['sample'], 'inline close gap shows the root background')
    view.wait(open=False, closed=base['closed'] + 1)
    assert view.extent_now() == 0.0, 'closed inline extent after close'

    # CompactOverlay: a 48 DIP rail stays, the content keeps its offset, and
    # the pane clips open (350 ms) and closed (120 ms) with the overlay curve.
    view.press('CompactOverlay mode')
    view.wait(mode='CompactOverlay')
    time.sleep(0.1)
    assert abs(view.extent_now() - COMPACT_LENGTH) <= 1.0, 'compact overlay rail'
    expect(view.attr(20.0), colors['pane'], 'compact overlay rail pixel')
    expect(view.attr(400.0), colors['content'], 'compact overlay content pixel')
    rail_toggle = view.node('Toggle pane', BUTTON_ROLE)['bounds']
    view.save('compact-overlay-railed')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, COMPACT_LENGTH, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, 'compact overlay open', min_mid=4)
    view.wait(open=True, opened=base['opened'] + 2)
    assert abs(view.extent_now() - OPEN_LENGTH) <= 1.0, 'compact overlay open extent'
    assert view.node('Toggle pane', BUTTON_ROLE)['bounds'] == rail_toggle, 'compact overlay moved the content'
    expect(view.attr(600.0), colors['content'], 'compact overlay content at 600')
    view.save('compact-overlay-open')
    frames = view.record(lambda: view.click_sample(560.0, 200.0), view.extent_measure(), duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, COMPACT_LENGTH, OVERLAY_CLOSE_MS, OVERLAY_CURVE, 'compact overlay close', min_mid=1)
    view.wait(open=False, closed=base['closed'] + 2)
    assert abs(view.extent_now() - COMPACT_LENGTH) <= 1.0, 'compact overlay closed extent'

    # CompactInline: the rail opens to the pane and back with the inline
    # curve over 200 ms in both directions.
    view.press('CompactInline mode')
    view.wait(mode='CompactInline')
    time.sleep(0.1)
    assert abs(view.extent_now() - COMPACT_LENGTH) <= 1.0, 'compact inline rail'
    expect(view.attr(20.0), colors['pane'], 'compact inline rail pixel')
    expect(view.attr(200.0), colors['content'], 'compact inline content pixel')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=INLINE_OPEN_MS)
    view.fit(frames, COMPACT_LENGTH, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, 'compact inline open', min_mid=3)
    view.wait(open=True, opened=base['opened'] + 3)
    assert abs(view.extent_now() - OPEN_LENGTH) <= 1.0, 'compact inline open extent'
    expect(view.attr(400.0), colors['content'], 'compact inline content at 400')
    view.save('compact-inline-open')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=INLINE_OPEN_MS)
    view.fit(frames, OPEN_LENGTH, COMPACT_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, 'compact inline close', min_mid=3)
    view.wait(open=False, closed=base['closed'] + 3)
    assert abs(view.extent_now() - COMPACT_LENGTH) <= 1.0, 'compact inline closed extent'

    # Right placement: the pane sits against the right edge, slides in from
    # it and leaves the content in place in Overlay mode.
    view.press('Overlay mode')
    view.wait(mode='Overlay')
    view.press('Right placement')
    view.wait(placement='Right')
    time.sleep(0.1)
    width = view.rect[2] / view.scale
    assert view.extent_now('right') == 0.0, 'closed right extent'
    expect(view.attr(2.0), colors['content'], 'closed right content at 2')
    expect(view.attr(width - 2.0), colors['content'], 'closed right content at the right edge')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure('right'), duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, 'right overlay open', min_mid=4)
    view.wait(open=True, opened=base['opened'] + 4)
    expect(view.attr(2.0), colors['content'], 'right overlay content at 2')
    expect(view.attr(width - 2.0), colors['pane'], 'right overlay pane at the right edge')
    assert abs(view.extent_now('right') - OPEN_LENGTH) <= 1.0, 'right overlay open extent'
    view.save('right-overlay-open')
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure('right'), duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, 'right overlay close', min_mid=1)
    view.wait(open=False, closed=base['closed'] + 4)
    view.wait_focused('Toggle pane')

    # CompactInline on the right: the rail sits against the right edge and
    # the pane opens from it with the inline curve. The official
    # OpenInlineRight -> ClosedCompactRight storyboard uses CloseDuration
    # (100 ms), unlike the left side's 200 ms OpenDuration.
    view.press('CompactInline mode')
    view.wait(mode='CompactInline')
    time.sleep(0.1)
    assert abs(view.extent_now('right') - COMPACT_LENGTH) <= 1.0, 'right compact inline rail'
    expect(view.attr(width - 20.0), colors['pane'], 'right compact inline rail pixel')
    expect(view.attr(width - 200.0), colors['content'], 'right compact inline content pixel')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure('right'), duration_ms=INLINE_OPEN_MS)
    view.fit(frames, COMPACT_LENGTH, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, 'right compact inline open', min_mid=3)
    view.wait(open=True, opened=base['opened'] + 5)
    assert abs(view.extent_now('right') - OPEN_LENGTH) <= 1.0, 'right compact inline open extent'
    expect(view.attr(width - 20.0), colors['pane'], 'right compact inline open rail pixel')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure('right'), duration_ms=INLINE_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, COMPACT_LENGTH, INLINE_CLOSE_MS, INLINE_CURVE, 'right compact inline close', min_mid=1)
    view.wait(open=False, closed=base['closed'] + 5)
    assert abs(view.extent_now('right') - COMPACT_LENGTH) <= 1.0, 'right compact inline closed extent'
    view.press('Overlay mode')
    view.wait(mode='Overlay')
    view.press('Right placement')
    view.wait(placement='Left')

    # OpenPaneLength 256.
    view.press('Length 256')
    view.wait(length='256')
    time.sleep(0.1)
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, ALTERNATE_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, 'length 256 open', min_mid=4)
    view.wait(open=True, opened=base['opened'] + 6)
    assert abs(view.extent_now() - ALTERNATE_LENGTH) <= 1.0, 'length 256 extent'
    expect(view.attr(100.0), colors['pane'], 'length 256 pane at 100')
    expect(view.attr(300.0), colors['content'], 'length 256 content at 300')
    view.save('length-256-open')
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure(), duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, ALTERNATE_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, 'length 256 close', min_mid=1)
    view.wait(open=False, closed=base['closed'] + 6)

    # OpenPaneLength Auto in Inline mode: the pane takes the width its content
    # measures (plus its border), and the content starts at that edge.
    view.press('Inline mode')
    view.wait(mode='Inline')
    view.press('Auto length')
    view.wait(length='auto')
    time.sleep(0.1)
    closed_toggle = view.node('Toggle pane', BUTTON_ROLE)['bounds']
    frames = view.record(lambda: view.press('Toggle pane'), view.inline_measure(), duration_ms=INLINE_OPEN_MS)
    view.wait(open=True, opened=base['opened'] + 7)
    settled = frames[-1][1][0]
    assert settled is not None, 'auto pane content edge'
    auto_width = view.extent_now()
    assert 40.0 < auto_width < ALTERNATE_LENGTH, f'auto pane width {auto_width}'
    assert abs(settled - auto_width) <= 1.5, (settled, auto_width)
    view.fit([(ms, value[0]) for ms, value in frames], 0.0, auto_width, INLINE_OPEN_MS,
             INLINE_CURVE, 'auto length open content', min_mid=3)
    open_toggle = view.node('Toggle pane', BUTTON_ROLE)['bounds']
    shift = (open_toggle[0] - closed_toggle[0]) / view.scale
    assert abs(shift - auto_width) <= 1.5, (shift, auto_width)
    view.save('auto-open')
    view.press('Toggle pane')
    view.wait(open=False, closed=base['closed'] + 7)
    view.press('Length 320')
    view.wait(length='320')
    view.press('Overlay mode')
    view.wait(mode='Overlay')


def check_resize(view):
    """A size change after layout light-dismisses an open overlay pane."""
    u.SetWindowPos.argtypes = [w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT]
    u.SetWindowPos.restype = w.BOOL
    u.GetWindowRect.argtypes = [w.HWND, c.POINTER(w.RECT)]
    u.GetWindowRect.restype = w.BOOL
    base = counts(view.wait(open=False, mode='Overlay'))
    view.press('Toggle pane')
    view.wait(open=True, opened=base['opened'] + 1)
    view.wait_extent(OPEN_LENGTH)
    window = w.RECT()
    assert u.GetWindowRect(view.probe.hwnd, c.byref(window)), 'GetWindowRect failed'
    flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    assert u.SetWindowPos(view.probe.hwnd, None, 0, 0, window.right - window.left + 64,
                          window.bottom - window.top, flags), 'SetWindowPos failed'
    try:
        view.wait(open=False, closed=base['closed'] + 1)
        eventually(lambda: view.extent_now() == 0.0,
                   f'{view.case}: the resize close never collapsed the pane', interval=0.03)
    finally:
        assert u.SetWindowPos(view.probe.hwnd, None, 0, 0, window.right - window.left,
                              window.bottom - window.top, flags), 'SetWindowPos restore failed'
    original = view.rect
    eventually(lambda: view.local_bounds(view.node('SplitView sample')['bounds']) == original,
               f'{view.case}: the sample did not return to its size', interval=0.05)
    expect(view.attr(100.0), view.colors['content'], 'content after the resize dismiss')
    view.wait(open=False, closed=base['closed'] + 1)


def check_theme(view):
    """Theme colours, the overlay trajectory and the themed scrim."""
    colors = view.colors
    view.wait(open=False, mode='Overlay', placement='Left', length='320')
    expect(view.attr(100.0), colors['content'], 'closed content at 100')
    expect(view.attr(600.0), colors['content'], 'closed content at 600')
    view.save('closed')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, 'overlay open', min_mid=4)
    view.wait(open=True, opened=1)
    expect(view.attr(100.0), colors['pane'], 'open pane at 100')
    expect(view.attr(600.0), colors['content'], 'open content at 600')
    view.save('open')
    if colors['border'] is not None:
        # HCPaneBorder and the pane's BorderBrush draw the window-text line:
        # two physical pixels (1 DIP each) at the pane's inner edge, 318..320.
        for dip in (316.5, 317.5):
            assert not near(view.attr(dip), colors['border'], 12), f'{dip} DIP is already the border'
        for dip in (318.5, 319.5):
            expect(view.attr(dip), colors['border'], f'high-contrast border at {dip} DIP', tolerance=12)
        expect(view.attr(320.5), colors['content'], 'content just inside the border')
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure(), duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, 'overlay close', min_mid=1)
    view.wait(open=False, closed=1)
    expect(view.attr(100.0), colors['content'], 'closed content again')
    if colors['border'] is not None:
        for dip in (318.5, 319.5):
            assert not near(view.attr(dip), colors['border'], 12), f'border left behind at {dip} DIP'

    # The light-dismiss overlay On blends the content with this theme's colour.
    view.press('Light dismiss overlay')
    view.wait(scrim='On')
    scrim = scrim_color(colors)
    view.press('Toggle pane')
    view.wait(open=True, opened=2)
    eventually(lambda: near(view.attr(600.0), scrim, 5),
               f'{view.case}: the scrim never reached {scrim}: {view.attr(600.0)}', interval=0.04)
    expect(view.attr(100.0), colors['pane'], 'pane above the themed scrim')
    view.save('scrim-open')
    view.click_sample(560.0, 200.0)
    view.wait(open=False, closed=2)
    eventually(lambda: near(view.attr(600.0), colors['content'], 2),
               f'{view.case}: the scrim did not fade out: {view.attr(600.0)}', interval=0.04)
    view.press('Light dismiss overlay')
    view.wait(scrim='Off')


def check_reduced(view):
    """Reduced motion cuts straight to each settled pose."""
    view.wait(open=False, mode='Overlay')
    frames = view.record(lambda: view.press('Toggle pane'), view.extent_measure(), duration_ms=100.0, settle_ms=80.0)
    assert_reduced(frames, 0.0, OPEN_LENGTH, label=f'{view.case}: reduced open')
    view.wait(open=True, opened=1)
    assert abs(view.extent_now() - OPEN_LENGTH) <= 1.0, 'reduced open extent'
    view.save('open')

    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure(), duration_ms=100.0, settle_ms=80.0)
    assert_reduced(frames, OPEN_LENGTH, 0.0, label=f'{view.case}: reduced close')
    view.wait(open=False, closed=1)
    assert view.extent_now() == 0.0, 'reduced close extent'
    view.save('closed')


CASES = {
    'light': lambda view: (check_light(view), check_modes(view), check_resize(view)),
    'dark': check_theme,
    'high-contrast-preview': check_theme,
    'reduced-motion': check_reduced,
}

EXTRA_FLAGS = {case: ['--headless'] for case in CASES}


def check(probe, case, _args):
    view = View(probe, case)
    view.ready()
    CASES[case](view)
    print(f'{case}: {view.frames} PrintWindow frames inspected', flush=True)


if __name__ == '__main__':
    enable_hidden_desktop()
    run('split_view', check, cases=tuple(CASES), extra_flags=EXTRA_FLAGS)
