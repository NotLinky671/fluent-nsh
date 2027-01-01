#!/usr/bin/env python3
"""Exercise the SplitView Gallery specimen on a private desktop.

Every press and key goes through PostMessageW and frames come from
PrintWindow on the specimen window; UI Automation is read only between
interactions, for labels, bounds, states, values and focus. Nothing moves
the real pointer, activates or moves the window, or grabs the screen.

The specimen is WinUI Gallery's SplitView page: a sample area with a
navigation pane (four links with the pinned Fluent System Icons) over the
content, and the options card on the right with IsPaneOpen, Placement,
DisplayMode, PaneBackground, OpenPaneLength and CompactPaneLength. ComboBox
choices are made with the keyboard under --headless (the NSH popup HWND is
cloaked and not enumerated by UIA); slider steps use arrow keys.

Cases: light (rest geometry and colours, rail icons and compact links,
CompactInline / Inline / Overlay / CompactOverlay, both placements, the
right-side 100 ms compact inline close, OpenPaneLength 320 and
CompactPaneLength 64, PaneBackground Red/Blue/Green/default, light dismiss
by click, Escape and resize, focus return and the ComboBox truncation),
dark and high-contrast-preview (theme surfaces, rail icons, the overlay
trajectory and the high-contrast border), and reduced-motion (every
transition cuts to its settled pose).

The trajectories are compared with WinUI's DisplayModeStates storyboards in
SplitView_themeresources.xaml: 350 ms to open and 120 ms to close an overlay
pane with KeySpline 0.1,0.9 0.2,1.0; 200 ms to open an inline pane, 100 ms
to close an inline pane, 200 ms to close a left compact inline pane and
100 ms to close a right compact inline pane, with KeySpline 0.0,0.35 0.15,1.0.
"""

from __future__ import annotations

import ctypes as c
from ctypes import wintypes as w
import time

from PIL import Image, ImageChops

from smoke_windows import BitmapInfo, capture, click, enable_hidden_desktop, eventually, g, helpers, key, u
from specimen_cli import read_tree, run

# SplitView_themeresources.xaml KeySplines and transition durations.
OVERLAY_CURVE = (0.1, 0.9, 0.2, 1.0)
INLINE_CURVE = (0.0, 0.35, 0.15, 1.0)
OVERLAY_OPEN_MS, OVERLAY_CLOSE_MS = 350.0, 120.0
INLINE_OPEN_MS, INLINE_CLOSE_MS = 200.0, 100.0
# The Gallery specimen's initial slider values and the values the probe sets.
OPEN_LENGTH = 256.0
COMPACT_LENGTH = 48.0
LONG_LENGTH = 320.0
WIDENED_COMPACT = 64.0
SLIDER_STEP = 8.0
# Sample geometry: ControlPresenter padding 12, options card 228 wide in a
# 736 x 392 window, so the sample is 484 x 300 DIP.
SAMPLE_WIDTH = 484.0
SAMPLE_HEIGHT = 300.0
OPTIONS_LEFT = 736.0 - 228.0
# The specimen's scanline: inside the sample, above the pane header and the
# content heading. The heading band picks out its rightmost glyph pixel to
# measure content displacement in inline modes, where the pane itself leaves
# the sample within the first frames of a close.
SCANLINE_DIP = 8.0
HEADING_BAND = (14.0, 28.0)
COLOR_TOLERANCE = 6

# PaneBackground choices in the Gallery's ComboBox.
DEFAULT_BACKGROUND = 'SystemControlBackgroundChromeMediumLowBrush'
MODE_ITEMS = ('Inline', 'CompactInline', 'Overlay', 'CompactOverlay')
BACKGROUND_ITEMS = (DEFAULT_BACKGROUND, 'Red', 'Blue', 'Green')
RED = (0xFF, 0x00, 0x00)
BLUE = (0x00, 0x00, 0xFF)
GREEN = (0x00, 0x80, 0x00)

# The specimen's surfaces (split_view.rs) and WinUI's pane background
# (SystemControlBackgroundChromeMediumLowBrush, #F2F2F2 / #171717). Adaptive
# colours resolve to their dark values in the high-contrast preview.
LIGHT = {'canvas': (0xF3, 0xF3, 0xF3), 'pane': (0xF2, 0xF2, 0xF2),
         'options': (0xFB, 0xFB, 0xFB), 'divider': (0xE5, 0xE5, 0xE5),
         'ink': (27, 27, 27), 'border': None}
DARK = {'canvas': (0x20, 0x20, 0x20), 'pane': (0x17, 0x17, 0x17),
        'options': (0x2B, 0x2B, 0x2B), 'divider': (0x3A, 0x3A, 0x3A),
        'ink': (255, 255, 255), 'border': None}
CONTRAST = {'canvas': (0x00, 0x00, 0x00), 'pane': (0x00, 0x00, 0x00),
            'options': (0x00, 0x00, 0x00), 'divider': (0xFF, 0xFF, 0xFF),
            'ink': (255, 255, 255), 'border': (0xFF, 0xFF, 0xFF)}
THEMES = {
    'light': LIGHT,
    'dark': DARK,
    'high-contrast-preview': CONTRAST,
    'reduced-motion': LIGHT,
}
GROUP_ROLE = 'ControlType.Group'
TEXT_ROLE = 'ControlType.Text'
BUTTON_ROLE = 'ControlType.Button'
COMBO_ROLE = 'ControlType.ComboBox'
SLIDER_ROLE = 'ControlType.Slider'
ESCAPE = 0x1B
KEY_RIGHT, KEY_LEFT, KEY_DOWN, KEY_HOME, KEY_ENTER = 0x27, 0x25, 0x28, 0x24, 0x0D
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


def is_ink(pixel, ink):
    """Whether `pixel` is text/icon ink of the theme's polarity.

    Dark ink (light themes) is all channels below 100, which rejects the red,
    blue and green PaneBackground choices; bright ink (dark and high-contrast
    themes) is all channels above 170, which rejects those colours too.
    """
    if sum(ink) > 384:
        return all(channel > 170 for channel in pixel)
    return all(channel < 100 for channel in pixel)


def rightmost_ink(raw, ink):
    """Index of the rightmost ink pixel in a row, or None."""
    for index in range(len(raw) // 3 - 1, -1, -1):
        if is_ink(pixel_at(raw, index), ink):
            return index
    return None


def texts_inside(nodes, bounds):
    """Text nodes fully inside `bounds` (a ComboBox's selected value)."""
    left, top, width, height = bounds
    return [n for n in nodes if n['role'] == TEXT_ROLE
            and left <= n['bounds'][0] and n['bounds'][0] + n['bounds'][2] <= left + width
            and top <= n['bounds'][1] and n['bounds'][1] + n['bounds'][3] <= top + height]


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

    def local_bounds(self, bounds):
        x, y, width, height = bounds
        ox, oy = helpers.client_origin(self.probe.hwnd)
        return round(x - ox), round(y - oy), round(width), round(height)

    def sample_bounds(self, node):
        """A node's bounds in DIPs relative to the sample's top-left."""
        x, y, width, height = self.local_bounds(node['bounds'])
        left, top, _, _ = self.rect
        return ((x - left) / self.scale, (y - top) / self.scale,
                width / self.scale, height / self.scale)

    def text_x(self, name):
        """A text node's current x in DIPs relative to the sample."""
        return self.sample_bounds(self.node(name, TEXT_ROLE))[0]

    def node(self, name, role=None):
        def find():
            matches = [n for n in self.tree()
                       if n['name'] == name and (role is None or n['role'] == role)]
            return matches or None
        return eventually(find, f'{self.case}: no {name!r} ({role}) in the UIA tree', interval=0.05)[0]

    def ready(self):
        required = [
            ('SplitView sample', GROUP_ROLE), ('SPLITVIEW CONTENT', TEXT_ROLE),
            ('PANE CONTENT', TEXT_ROLE), ('IsPaneOpen', BUTTON_ROLE),
            ('Placement', BUTTON_ROLE), ('People', BUTTON_ROLE), ('Globe', BUTTON_ROLE),
            ('Message', BUTTON_ROLE), ('Mail', BUTTON_ROLE), ('DisplayMode', COMBO_ROLE),
            ('PaneBackground', COMBO_ROLE), ('OpenPaneLength', SLIDER_ROLE),
            ('CompactPaneLength', SLIDER_ROLE),
        ]

        def complete():
            nodes = self.tree()
            named = {(n['name'], n['role']) for n in nodes}
            return nodes if all(item in named for item in required) else None

        nodes = eventually(complete, f'{self.case}: the specimen controls never appeared', interval=0.05)
        sample = next(n for n in nodes
                      if n['name'] == 'SplitView sample' and n['role'] == GROUP_ROLE)
        self.rect = self.local_bounds(sample['bounds'])
        width, height = self.rect[2] / self.scale, self.rect[3] / self.scale
        assert abs(width - SAMPLE_WIDTH) <= 1.5 and abs(height - SAMPLE_HEIGHT) <= 1.5, (
            f'{self.case}: sample is {width} x {height} DIP, expected {SAMPLE_WIDTH} x {SAMPLE_HEIGHT}')

    def wait_text(self, name):
        eventually(lambda: any(n['name'] == name and n['role'] == TEXT_ROLE for n in self.tree()),
                   f'{self.case}: no {name!r} text in the UIA tree', interval=0.05)

    def wait_toggle(self, name, expected):
        eventually(lambda: self.node(name, BUTTON_ROLE)['toggle'] == expected,
                   f'{self.case}: {name} toggle never reached {expected!r}', interval=0.05)

    def wait_focused(self, name):
        eventually(lambda: any(n['name'] == name and n.get('focused') for n in self.tree()),
                   f'{self.case}: focus never returned to {name!r}', interval=0.05)

    def wait_slider(self, name, expected):
        def current():
            return self.node(name, SLIDER_ROLE)['range']['value'] == expected
        eventually(current, f'{self.case}: {name} never reached {expected}', interval=0.05)

    def selected_texts(self, header):
        combo = self.node(header, COMBO_ROLE)
        return [n['name'] for n in texts_inside(self.tree(), combo['bounds'])]

    def assert_selected(self, header, expected):
        def current():
            return expected in self.selected_texts(header)
        eventually(current, f'{self.case}: {header} selected {self.selected_texts(header)}, expected {expected!r}',
                   interval=0.05)

    def press(self, name):
        x, y, width, height = self.local_bounds(self.node(name, BUTTON_ROLE)['bounds'])
        click(self.probe.hwnd, x + width // 2, y + height // 2)

    def press_icon(self, label, side='left'):
        """Press a compact-rail link at its visible icon inside the rail."""
        node = self.node(label, BUTTON_ROLE)
        x, y, width, height = self.local_bounds(node['bounds'])
        row_y = (y + height / 2.0 - self.rect[1]) / self.scale
        icon_x = 28.0 if side == 'left' else SAMPLE_WIDTH - 28.0
        self.click_sample(icon_x, row_y)

    def click_sample(self, x_dip, y_dip):
        left, top, _, _ = self.rect
        click(self.probe.hwnd, left + round(x_dip * self.scale), top + round(y_dip * self.scale))

    def key(self, vk):
        key(self.probe.hwnd, vk)

    def combo_pick(self, header, item):
        items = MODE_ITEMS if header == 'DisplayMode' else BACKGROUND_ITEMS
        index = items.index(item)
        self.probe.automation.request(f'focus {header}\t{COMBO_ROLE}')
        time.sleep(0.15)
        self.key(KEY_DOWN)
        time.sleep(0.2)
        self.key(KEY_HOME)
        time.sleep(0.1)
        for _ in range(index):
            self.key(KEY_DOWN)
            time.sleep(0.08)
        self.key(KEY_ENTER)
        time.sleep(0.25)
        self.assert_selected(header, item)

    def slider_nudge(self, name, vk, count):
        self.probe.automation.request(f'focus {name}\t{SLIDER_ROLE}')
        time.sleep(0.12)
        for _ in range(count):
            self.key(vk)
            time.sleep(0.06)
        time.sleep(0.15)

    def save(self, name):
        self.probe.capture(name)

    # -- pixels ------------------------------------------------------------

    def capture(self):
        return capture(self.probe.hwnd, output_size=None)

    def capture_band(self):
        """PrintWindow into a short DIB covering only the scanline and
        heading band; a full-height capture blocks the UI thread long enough
        to drop animation frames."""
        width, _ = helpers.client_size(self.probe.hwnd)
        height = self.rect[1] + int(HEADING_BAND[1] * self.scale + 0.999) + 6
        dc = u.GetDC(self.probe.hwnd)
        memory = g.CreateCompatibleDC(dc)
        bits = c.c_void_p()
        info = BitmapInfo(c.sizeof(BitmapInfo), width, -height, 1, 32)
        dib = g.CreateDIBSection(dc, c.byref(info), 0, c.byref(bits), None, 0)
        previous = g.SelectObject(memory, dib)
        try:
            assert u.PrintWindow(self.probe.hwnd, memory, 3), 'PrintWindow failed'
            return Image.frombytes('RGB', (width, height),
                                   c.string_at(bits, 4 * width * height), 'raw', 'BGRX')
        finally:
            g.SelectObject(memory, previous)
            g.DeleteObject(dib)
            g.DeleteDC(memory)
            u.ReleaseDC(self.probe.hwnd, dc)

    def row_now(self, y_dip=SCANLINE_DIP):
        return row_pixels(self.capture_band(), self.rect, y_dip, self.scale)

    def attr(self, x_dip, y_dip=SCANLINE_DIP):
        return pixel_at(self.row_now(y_dip), round(x_dip * self.scale))

    def window_attr(self, x_dip, y_dip):
        image = self.capture()
        return image.getpixel((round(x_dip * self.scale), round(y_dip * self.scale)))

    def extent_now(self, side='left'):
        return row_extent(self.row_now(), RED, side) / self.scale

    def wait_extent(self, expected, side='left', tolerance=1.0, timeout=4):
        eventually(lambda: abs(self.extent_now(side) - expected) <= tolerance,
                   f'{self.case}: the pane extent never settled at {expected} ({side})',
                   interval=0.03, timeout=timeout)

    def wait_color(self, x_dip, color, tolerance=2, timeout=4):
        eventually(lambda: near(self.attr(x_dip), color, tolerance),
                   f'{self.case}: the pane at {x_dip} DIP never became {color}: {self.attr(x_dip)}',
                   interval=0.03, timeout=timeout)

    def heading_now(self):
        return self.heading_measure()(self.capture_band())

    def icon_groups(self, side='left'):
        """Bounding boxes (DIPs, sample-relative) of ink groups in the rail."""
        image = self.capture()
        rect, scale, ink = self.rect, self.scale, self.colors['ink']
        left, top, _, _ = rect
        if side == 'left':
            x0, x1 = 0, round(COMPACT_LENGTH)
        else:
            x0, x1 = round(SAMPLE_WIDTH - COMPACT_LENGTH), round(SAMPLE_WIDTH)
        rows = []
        for y_dip in range(30, 210):
            py = top + round(y_dip * scale)
            xs = [x_dip for x_dip in range(x0, x1)
                  if is_ink(image.getpixel((left + round(x_dip * scale), py)), ink)]
            if xs:
                rows.append((y_dip, min(xs), max(xs)))
        groups = []
        for row in rows:
            if not groups or row[0] > groups[-1]['rows'][-1][0] + 2:
                groups.append({'rows': [row]})
            else:
                groups[-1]['rows'].append(row)
        return [{'y0': g['rows'][0][0], 'y1': g['rows'][-1][0],
                 'x0': min(r[1] for r in g['rows']), 'x1': max(r[2] for r in g['rows'])}
                for g in groups]

    # -- frames ------------------------------------------------------------

    def extent_measure(self, side='left'):
        rect, scale = self.rect, self.scale
        def measure(image):
            raw = row_pixels(image, rect, SCANLINE_DIP, scale)
            return row_extent(raw, RED, side) / scale
        return measure

    def heading_measure(self):
        """The rightmost glyph pixel of SPLITVIEW CONTENT in DIPs.

        In inline modes the content slides with the pane; the heading's right
        end stays visible past the pane and tracks the content's screen x.
        The ink mask is built by Pillow in C: per-pixel Python loops over the
        heading band took ~36 ms per frame and stalled the UI thread.
        """
        rect, scale, ink = self.rect, self.scale, self.colors['ink']
        left, top, width, height = rect
        y0 = top + min(height - 1, max(0, round(HEADING_BAND[0] * scale)))
        y1 = top + min(height - 1, max(0, round(HEADING_BAND[1] * scale)))
        box = (left, y0, left + width, y1 + 1)
        bright = sum(ink) > 384
        cutoff = 170 if bright else 100

        def measure(image):
            mask = None
            for channel in image.crop(box).split():
                table = [255 if (v > cutoff if bright else v < cutoff) else 0
                         for v in range(256)]
                part = channel.point(table)
                mask = part if mask is None else ImageChops.multiply(mask, part)
            bbox = mask.getbbox()
            return None if bbox is None else (bbox[2] - 1) / scale
        return measure

    def record(self, trigger, measure, *, duration_ms, settle_ms=120.0):
        started = time.perf_counter()
        trigger()
        frames = []
        last = None
        stable = 0
        limit = duration_ms + settle_ms + 400.0
        while True:
            before = time.perf_counter()
            image = self.capture_band()
            after = time.perf_counter()
            self.frames += 1
            ms = ((before + after) / 2.0 - started) * 1000.0
            value = measure(image)
            frames.append((round(ms, 2), value))
            if ms > duration_ms + settle_ms:
                if last is not None and value == last:
                    stable += 1
                else:
                    stable = 0
                if stable >= 2 or ms > limit:
                    break
            last = value
            time.sleep(0.006)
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


def assert_default_state(view):
    """The Gallery page's initial values and the closed CompactInline pose."""
    colors = view.colors
    assert view.node('IsPaneOpen', BUTTON_ROLE)['toggle'] == 'Off', 'IsPaneOpen starts off'
    assert view.node('Placement', BUTTON_ROLE)['toggle'] == 'Off', 'Placement starts left'
    view.assert_selected('DisplayMode', 'CompactInline')
    view.assert_selected('PaneBackground', DEFAULT_BACKGROUND)
    combo = view.node('PaneBackground', COMBO_ROLE)
    assert abs(combo['bounds'][2] / view.scale - 196.0) <= 1.0, 'PaneBackground field width'
    # The long default brush name is truncated with an ellipsis inside the
    # field: its UIA text box stays within the ComboBox bounds.
    selected = next(n for n in view.tree()
                    if n['role'] == TEXT_ROLE and n['name'] == DEFAULT_BACKGROUND)
    left, top, width, height = combo['bounds']
    assert (left <= selected['bounds'][0]
            and selected['bounds'][0] + selected['bounds'][2] <= left + width), (
        f'PaneBackground text overflows the ComboBox: {selected["bounds"]} vs {combo["bounds"]}')
    for name, value, low, high in [
        ('OpenPaneLength', OPEN_LENGTH, 128.0, 500.0),
        ('CompactPaneLength', COMPACT_LENGTH, 24.0, 128.0),
    ]:
        rng = view.node(name, SLIDER_ROLE)['range']
        assert (rng['value'] == value and rng['minimum'] == low and rng['maximum'] == high), (
            f'{name} range {rng}, expected {value} in [{low}, {high}]')
    # Closed CompactInline on the left: the 48 DIP rail clips PANE CONTENT,
    # and the content heading sits at 48 + 12 DIP.
    for name, expected_x in [('SPLITVIEW CONTENT', COMPACT_LENGTH + 12.0),
                             ('PANE CONTENT', 60.0)]:
        bounds = view.sample_bounds(view.node(name, TEXT_ROLE))
        assert abs(bounds[0] - expected_x) <= 1.5, (
            f'{view.case}: {name} at {bounds[0]} DIP, expected {expected_x}')
    pane_tol = 0 if max(abs(a - b) for a, b in zip(colors['pane'], colors['canvas'])) <= 2 else 2
    expect(view.attr(24.0), colors['pane'], f'{view.case}: closed rail', tolerance=pane_tol)
    expect(view.attr(100.0), colors['canvas'], f'{view.case}: closed content', tolerance=pane_tol)
    expect(view.window_attr(OPTIONS_LEFT, 200.0), colors['divider'],
           f'{view.case}: options divider', tolerance=2)
    expect(view.window_attr(600.0, 200.0), colors['options'],
           f'{view.case}: options card', tolerance=2)
    expect(view.window_attr(OPTIONS_LEFT - 1.0, 200.0), colors['canvas'],
           f'{view.case}: canvas beside the card', tolerance=2)
    groups = view.icon_groups('left')
    assert len(groups) == 4, f'{view.case}: expected four rail icons, got {groups}'
    for group in groups:
        assert 15.0 <= group['x0'] <= 22.0 and 34.0 <= group['x1'] <= 42.0, (
            f'{view.case}: rail icon outside the 48 DIP rail: {group}')
        assert 8.0 <= group['y1'] - group['y0'] <= 24.0, (
            f'{view.case}: rail icon height: {group}')


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------

def check_light(view):
    colors = view.colors
    view.save('compact-inline-closed')

    # The rail links stay clickable while the pane is closed.
    view.press_icon('People', 'left')
    view.wait_text('People Page')
    view.press_icon('Globe', 'left')
    view.wait_text('Globe Page')

    # Red is the Gallery's measurement-friendly PaneBackground choice.
    view.combo_pick('PaneBackground', 'Red')
    view.wait_color(24.0, RED)
    view.wait_extent(COMPACT_LENGTH)
    view.save('red-closed')

    # CompactInline left: rail 48 -> pane 256 in 200 ms, close 200 ms.
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=INLINE_OPEN_MS)
    view.fit(frames, COMPACT_LENGTH, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE,
             'compact inline open', min_mid=3)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    expect(view.attr(24.0), RED, 'compact inline open rail', tolerance=8)
    expect(view.attr(300.0), colors['canvas'], 'compact inline open content', tolerance=2)
    view.save('compact-inline-open')

    # Full-width links and the pane header inside the open pane.
    view.press('Message')
    view.wait_text('Message Page')
    view.press('Mail')
    view.wait_text('Mail Page')
    view.press('People')
    view.wait_text('People Page')
    assert abs(view.text_x('PANE CONTENT') - 60.0) <= 1.5, 'PANE CONTENT margin'
    assert abs(view.text_x('SPLITVIEW CONTENT') - (OPEN_LENGTH + 12.0)) <= 1.5, (
        'SPLITVIEW CONTENT beside the open pane')

    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=INLINE_OPEN_MS)
    view.fit(frames, OPEN_LENGTH, COMPACT_LENGTH, INLINE_OPEN_MS, INLINE_CURVE,
             'compact inline close', min_mid=3)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(COMPACT_LENGTH)
    assert abs(view.text_x('SPLITVIEW CONTENT') - (COMPACT_LENGTH + 12.0)) <= 1.5, (
        'SPLITVIEW CONTENT returns to the rail')
    view.wait_text('People Page')
    view.save('compact-inline-closed-again')

    # Inline: no rail; content slides 0 -> 256 in 200 ms and back in 100 ms.
    view.combo_pick('DisplayMode', 'Inline')
    view.wait_extent(0.0)
    assert abs(view.text_x('SPLITVIEW CONTENT') - 12.0) <= 1.5, 'closed inline heading'
    expect(view.attr(24.0), colors['canvas'], 'closed inline at 24', tolerance=2)
    closed_x = view.heading_now()
    assert closed_x is not None, 'closed inline heading ink'
    view.save('inline-closed')

    frames = view.record(lambda: view.press('IsPaneOpen'), view.heading_measure(),
                         duration_ms=INLINE_OPEN_MS)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    open_x = view.heading_now()
    view.fit(frames, closed_x, open_x, INLINE_OPEN_MS, INLINE_CURVE,
             'inline open content', min_mid=3)
    expect(view.attr(100.0), RED, 'inline open pane', tolerance=8)
    expect(view.attr(300.0), colors['canvas'], 'inline open content at 300', tolerance=2)
    assert abs(view.text_x('SPLITVIEW CONTENT') - (OPEN_LENGTH + 12.0)) <= 1.5, (
        'inline open heading')
    view.save('inline-open')

    # Escape and presses never dismiss an inline pane.
    view.key(ESCAPE)
    time.sleep(0.2)
    assert view.node('IsPaneOpen', BUTTON_ROLE)['toggle'] == 'On', 'inline pane dismissed by Escape'
    view.wait_extent(OPEN_LENGTH)
    view.click_sample(400.0, 200.0)
    time.sleep(0.2)
    assert view.node('IsPaneOpen', BUTTON_ROLE)['toggle'] == 'On', 'inline pane dismissed by press'
    view.wait_extent(OPEN_LENGTH)

    frames = view.record(lambda: view.press('IsPaneOpen'), view.heading_measure(),
                         duration_ms=INLINE_CLOSE_MS)
    view.fit(frames, open_x, closed_x, INLINE_CLOSE_MS, INLINE_CURVE,
             'inline close content', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0)
    assert abs(view.text_x('SPLITVIEW CONTENT') - 12.0) <= 1.5, 'inline closed heading'
    view.save('inline-closed-again')

    # Overlay: 350 ms open, 120 ms close, light dismiss by press and Escape.
    view.combo_pick('DisplayMode', 'Overlay')
    view.wait_extent(0.0)
    view.save('overlay-closed')
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE,
             'overlay open', min_mid=4)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    expect(view.attr(100.0), RED, 'overlay pane at 100', tolerance=8)
    expect(view.attr(300.0), colors['canvas'], 'overlay content at 300', tolerance=2)
    view.save('overlay-open')

    # A press inside the pane reaches the link and does not dismiss it.
    view.press('People')
    view.wait_text('People Page')
    assert view.node('IsPaneOpen', BUTTON_ROLE)['toggle'] == 'On', 'overlay dismissed by pane press'

    frames = view.record(lambda: view.click_sample(400.0, 200.0), view.extent_measure('left'),
                         duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
             'overlay light-dismiss close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0)
    view.wait_focused('IsPaneOpen')
    expect(view.attr(24.0), colors['canvas'], 'dismissed content at 24', tolerance=2)
    view.wait_text('People Page')
    view.save('overlay-dismissed')

    view.press('IsPaneOpen')
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure('left'),
                         duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
             'overlay escape close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0)
    view.wait_focused('IsPaneOpen')

    # Escape while closed is not captured.
    view.key(ESCAPE)
    time.sleep(0.15)
    assert view.node('IsPaneOpen', BUTTON_ROLE)['toggle'] == 'Off', 'Escape opened a closed pane'
    view.wait_extent(0.0)

    # CompactOverlay: rail 48 -> 256 in 350 ms, back in 120 ms; content fixed.
    view.combo_pick('DisplayMode', 'CompactOverlay')
    view.wait_extent(COMPACT_LENGTH)
    view.save('compact-overlay-railed')
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, COMPACT_LENGTH, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE,
             'compact overlay open', min_mid=4)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    assert abs(view.text_x('SPLITVIEW CONTENT') - (COMPACT_LENGTH + 12.0)) <= 1.5, (
        'compact overlay moved the content')
    expect(view.attr(300.0), colors['canvas'], 'compact overlay content at 300', tolerance=2)
    view.save('compact-overlay-open')
    frames = view.record(lambda: view.click_sample(400.0, 200.0), view.extent_measure('left'),
                         duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, COMPACT_LENGTH, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
             'compact overlay close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(COMPACT_LENGTH)
    view.wait_focused('IsPaneOpen')

    # Right placement: overlay opens from the right, then the right
    # CompactInline storyboards (open 200 ms, close 100 ms) and right Inline.
    view.combo_pick('DisplayMode', 'Overlay')
    view.wait_extent(0.0)
    view.probe.automation.request(f'toggle Placement\t{BUTTON_ROLE}')
    view.wait_toggle('Placement', 'On')
    view.wait_extent(0.0, side='right')
    expect(view.attr(2.0), colors['canvas'], 'closed right content at 2', tolerance=2)
    view.save('right-overlay-closed')

    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('right'),
                         duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE,
             'right overlay open', min_mid=4)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH, side='right')
    expect(view.attr(2.0), colors['canvas'], 'right overlay content at 2', tolerance=2)
    expect(view.attr(SAMPLE_WIDTH - 2.0), RED, 'right overlay pane at the right edge', tolerance=8)
    view.save('right-overlay-open')

    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure('right'),
                         duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
             'right overlay close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0, side='right')
    view.wait_focused('IsPaneOpen')

    view.combo_pick('DisplayMode', 'CompactInline')
    view.wait_extent(COMPACT_LENGTH, side='right')
    groups = view.icon_groups('right')
    assert len(groups) == 4, f'{view.case}: expected four right rail icons, got {groups}'
    for group in groups:
        assert SAMPLE_WIDTH - 40.0 <= group['x0'] and group['x1'] <= SAMPLE_WIDTH - 15.0, (
            f'{view.case}: right rail icon outside the rail: {group}')
    assert abs(view.text_x('SPLITVIEW CONTENT') - 12.0) <= 1.5, 'right compact inline content'
    expect(view.attr(SAMPLE_WIDTH - 24.0), RED, 'right compact inline rail', tolerance=8)
    view.save('right-compact-inline-closed')

    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('right'),
                         duration_ms=INLINE_OPEN_MS)
    view.fit(frames, COMPACT_LENGTH, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE,
             'right compact inline open', min_mid=3)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH, side='right')
    assert abs(view.text_x('PANE CONTENT') - (SAMPLE_WIDTH - OPEN_LENGTH + 60.0)) <= 1.5, (
        'right placement PANE CONTENT margin')
    view.save('right-compact-inline-open')

    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('right'),
                         duration_ms=INLINE_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, COMPACT_LENGTH, INLINE_CLOSE_MS, INLINE_CURVE,
             'right compact inline close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(COMPACT_LENGTH, side='right')

    view.combo_pick('DisplayMode', 'Inline')
    view.wait_extent(0.0, side='right')
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('right'),
                         duration_ms=INLINE_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE,
             'right inline open', min_mid=3)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH, side='right')
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('right'),
                         duration_ms=INLINE_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, INLINE_CLOSE_MS, INLINE_CURVE,
             'right inline close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0, side='right')

    view.probe.automation.request(f'toggle Placement\t{BUTTON_ROLE}')
    view.wait_toggle('Placement', 'Off')
    view.wait_extent(0.0)

    # OpenPaneLength slider: 256 -> 320 (eight 8 DIP steps), overlay opens 320.
    view.combo_pick('DisplayMode', 'Overlay')
    view.wait_extent(0.0)
    view.slider_nudge('OpenPaneLength', KEY_RIGHT, round((LONG_LENGTH - OPEN_LENGTH) / SLIDER_STEP))
    view.wait_slider('OpenPaneLength', LONG_LENGTH)
    view.save('length-320-closed')
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, LONG_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE,
             'length 320 open', min_mid=4)
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(LONG_LENGTH)
    expect(view.attr(300.0), RED, 'length 320 pane at 300', tolerance=8)
    expect(view.attr(340.0), colors['canvas'], 'length 320 content at 340', tolerance=2)
    view.save('length-320-open')
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure('left'),
                         duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, LONG_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
             'length 320 close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0)
    view.slider_nudge('OpenPaneLength', KEY_LEFT, round((LONG_LENGTH - OPEN_LENGTH) / SLIDER_STEP))
    view.wait_slider('OpenPaneLength', OPEN_LENGTH)

    # CompactPaneLength slider: 48 -> 64 (two 8 DIP steps) moves the rail edge.
    view.combo_pick('DisplayMode', 'CompactInline')
    view.wait_extent(COMPACT_LENGTH)
    view.slider_nudge('CompactPaneLength', KEY_RIGHT, round((WIDENED_COMPACT - COMPACT_LENGTH) / SLIDER_STEP))
    view.wait_slider('CompactPaneLength', WIDENED_COMPACT)
    view.wait_extent(WIDENED_COMPACT)
    expect(view.attr(60.0), RED, 'widened rail at 60', tolerance=8)
    expect(view.attr(70.0), colors['canvas'], 'widened content at 70', tolerance=2)
    assert abs(view.text_x('SPLITVIEW CONTENT') - (WIDENED_COMPACT + 12.0)) <= 1.5, (
        'widened rail moved the content heading')
    assert len(view.icon_groups('left')) == 4, 'icons missing from the widened rail'
    view.save('compact-length-64')
    view.slider_nudge('CompactPaneLength', KEY_LEFT, round((WIDENED_COMPACT - COMPACT_LENGTH) / SLIDER_STEP))
    view.wait_slider('CompactPaneLength', COMPACT_LENGTH)
    view.wait_extent(COMPACT_LENGTH)

    # PaneBackground choices: Blue, Green and back to the theme default.
    view.combo_pick('PaneBackground', 'Blue')
    view.wait_color(24.0, BLUE)
    expect(view.attr(24.0), BLUE, 'blue pane', tolerance=8)
    view.save('blue-pane')
    view.combo_pick('PaneBackground', 'Green')
    view.wait_color(24.0, GREEN)
    expect(view.attr(24.0), GREEN, 'green pane', tolerance=8)
    view.save('green-pane')
    view.combo_pick('PaneBackground', DEFAULT_BACKGROUND)
    view.wait_color(24.0, colors['pane'])
    view.assert_selected('PaneBackground', DEFAULT_BACKGROUND)
    expect(view.attr(60.0), colors['canvas'], 'default rail ends at 48 DIP', tolerance=0)
    view.save('default-background-again')


def check_resize(view):
    """A size change after layout light-dismisses an open overlay pane."""
    view.combo_pick('PaneBackground', 'Red')
    view.wait_color(24.0, RED)
    view.combo_pick('DisplayMode', 'Overlay')
    view.wait_extent(0.0)
    u.SetWindowPos.argtypes = [w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT]
    u.SetWindowPos.restype = w.BOOL
    u.GetWindowRect.argtypes = [w.HWND, c.POINTER(w.RECT)]
    u.GetWindowRect.restype = w.BOOL
    view.press('IsPaneOpen')
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    window = w.RECT()
    assert u.GetWindowRect(view.probe.hwnd, c.byref(window)), 'GetWindowRect failed'
    flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
    assert u.SetWindowPos(view.probe.hwnd, None, 0, 0, window.right - window.left + 64,
                          window.bottom - window.top, flags), 'SetWindowPos failed'
    try:
        view.wait_toggle('IsPaneOpen', 'Off')
        eventually(lambda: view.extent_now() == 0.0,
                   f'{view.case}: the resize close never collapsed the pane', interval=0.03)
        view.wait_focused('IsPaneOpen')
    finally:
        assert u.SetWindowPos(view.probe.hwnd, None, 0, 0, window.right - window.left,
                              window.bottom - window.top, flags), 'SetWindowPos restore failed'
    original = view.rect
    eventually(lambda: view.local_bounds(view.node('SplitView sample', GROUP_ROLE)['bounds']) == original,
               f'{view.case}: the sample did not return to its size', interval=0.05)
    view.wait_extent(0.0)
    expect(view.attr(24.0), view.colors['canvas'], 'content after the resize dismiss', tolerance=2)
    view.save('resize-dismissed')


def check_theme(view):
    """Theme surfaces, rail icons, overlay trajectory and high-contrast border."""
    colors = view.colors
    view.save('closed')
    view.combo_pick('PaneBackground', 'Red')
    view.wait_color(24.0, RED)
    view.combo_pick('DisplayMode', 'Overlay')
    view.wait_extent(0.0)
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=OVERLAY_OPEN_MS)
    view.fit(frames, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE,
             'overlay open', min_mid=4)
    view.wait_toggle('IsPaneOpen', 'On')
    # In high contrast the pane's inner border sits inside the red run.
    view.wait_extent(OPEN_LENGTH, tolerance=2.0)
    expect(view.attr(100.0), RED, 'open pane at 100', tolerance=8)
    expect(view.attr(300.0), colors['canvas'], 'open content at 300', tolerance=2)
    if colors['border'] is not None:
        # HCPaneBorder and the pane's BorderBrush draw the window-text line:
        # two physical pixels (1 DIP each) at the pane's inner edge, 254..256.
        expect(view.attr(253.5), RED, 'pane inside the border at 253.5 DIP', tolerance=8)
        for dip in (254.5, 255.5):
            expect(view.attr(dip), colors['border'],
                   f'high-contrast border at {dip} DIP', tolerance=12)
        expect(view.attr(256.5), colors['canvas'], 'content inside the border', tolerance=2)
    view.save('overlay-open')
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure('left'),
                         duration_ms=OVERLAY_CLOSE_MS)
    view.fit(frames, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
             'overlay close', min_mid=1)
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0)
    view.wait_focused('IsPaneOpen')
    expect(view.attr(24.0), colors['canvas'], 'closed content again', tolerance=2)
    if colors['border'] is not None:
        for dip in (254.5, 255.5):
            expect(view.attr(dip), colors['canvas'],
                   f'border left behind at {dip} DIP', tolerance=2)
    view.save('overlay-closed')


def check_reduced(view):
    """Reduced motion cuts straight to each settled pose."""
    view.combo_pick('PaneBackground', 'Red')
    view.wait_color(24.0, RED)
    view.wait_extent(COMPACT_LENGTH)

    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=100.0, settle_ms=80.0)
    assert_reduced(frames, COMPACT_LENGTH, OPEN_LENGTH, label=f'{view.case}: reduced compact inline open')
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    view.save('compact-inline-open')

    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=100.0, settle_ms=80.0)
    assert_reduced(frames, OPEN_LENGTH, COMPACT_LENGTH, label=f'{view.case}: reduced compact inline close')
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(COMPACT_LENGTH)
    view.save('compact-inline-closed')

    view.combo_pick('DisplayMode', 'Overlay')
    view.wait_extent(0.0)
    frames = view.record(lambda: view.press('IsPaneOpen'), view.extent_measure('left'),
                         duration_ms=100.0, settle_ms=80.0)
    assert_reduced(frames, 0.0, OPEN_LENGTH, label=f'{view.case}: reduced overlay open')
    view.wait_toggle('IsPaneOpen', 'On')
    view.wait_extent(OPEN_LENGTH)
    frames = view.record(lambda: view.key(ESCAPE), view.extent_measure('left'),
                         duration_ms=100.0, settle_ms=80.0)
    assert_reduced(frames, OPEN_LENGTH, 0.0, label=f'{view.case}: reduced overlay close')
    view.wait_toggle('IsPaneOpen', 'Off')
    view.wait_extent(0.0)
    view.wait_focused('IsPaneOpen')


CASES = {
    'light': lambda view: (check_light(view), check_resize(view)),
    'dark': check_theme,
    'high-contrast-preview': check_theme,
    'reduced-motion': check_reduced,
}

EXTRA_FLAGS = {case: ['--headless'] for case in CASES}


def check(probe, case, _args):
    view = View(probe, case)
    view.ready()
    assert_default_state(view)
    CASES[case](view)
    print(f'{case}: {view.frames} PrintWindow frames inspected', flush=True)


if __name__ == '__main__':
    enable_hidden_desktop()
    run('split_view', check, cases=tuple(CASES), extra_flags=EXTRA_FLAGS)
