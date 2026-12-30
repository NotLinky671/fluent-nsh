#!/usr/bin/env python3
"""Exercise the standalone Expander specimen without taking the desktop.

Every press, release and key goes through PostMessageW, and animation frames
come from PrintWindow on the specimen window into a reusable DIB. Nothing moves
the real cursor, activates or moves the window, or grabs the screen. UIA is used
only for labels, bounds, focus and states between interactions; motion frames
never wait on UIA.

Cases: light (geometry, tokens, corners, padding, wrapped header, pressed state,
UIA actions, keyboard, interruption, stale-collapse guard), dark and
high-contrast-preview (theme tokens plus the expand and collapse trajectories),
reduced-motion (instant states), and up (upward layout, motion and hide hold).
"""

from __future__ import annotations

import ctypes as c
import json
import math
import time

from smoke_windows import (
    BitmapInfo,
    capture,
    click,
    enable_hidden_desktop,
    eventually,
    g,
    helpers,
    u,
)
from specimen_cli import run

LONG_HEADER = (
    'A long header that wraps onto a second line so the row grows past its 48 DIP minimum'
)
CASE_WIDTH = 520.0
LONG_WIDTH = 360.0
HEADER_DIP = 48.0
MIN_WIDTH_DIP = 96.0
EXPAND_MS = 333.0
COLLAPSE_MS = 167.0
COLLAPSE_UP_HIDE_MS = 200.0
EXPAND_CURVE = (0.0, 0.0, 0.0, 1.0)
COLLAPSE_CURVE = (1.0, 1.0, 0.0, 1.0)

BUTTONS = {
    'basic': ('Basic Expander', 'Basic Expander'),
    'up': ('Up Expander', 'Up Expander'),
    'disabled': ('Disabled Expander', 'Disabled Expander'),
    'open': ('Initially Open Expander', 'Initially Open Expander'),
    'long': (LONG_HEADER, 'Long Header Expander'),
    'custom': ('Custom Header Expander', 'Custom Header Expander'),
}


class Spec:
    """Composited colour tokens measured from a WinUI theme over the page."""

    def __init__(self, key, canvas, header_fill, header_border, content_fill,
                 content_border, border_px, pressed_chevron, accent):
        self.key = key
        self.canvas = canvas
        self.header_fill = header_fill
        self.header_border = header_border
        self.content_fill = content_fill
        self.content_border = content_border
        self.border_px = border_px
        self.pressed_chevron = pressed_chevron
        self.accent = accent
        self.dark = key == 'dark'
        self.contrast = key == 'contrast'
        self.light = key == 'light'

    @property
    def ink_high(self):
        return self.dark or self.contrast

    @property
    def pressed_accent(self):
        return (255, 255, 0) if self.contrast else None


SPECS = {
    'light': Spec(
        'light', canvas=(243, 243, 243), header_fill=(251, 251, 251),
        header_border=(236, 236, 236), content_fill=(244, 244, 244),
        content_border=(230, 230, 230), border_px=1,
        pressed_chevron=(245, 245, 245), accent=(0, 103, 192),
    ),
    'dark': Spec(
        'dark', canvas=(32, 32, 32), header_fill=(43, 43, 43),
        header_border=(39, 39, 39), content_fill=(39, 39, 39),
        content_border=(35, 35, 35), border_px=1,
        pressed_chevron=(51, 51, 51), accent=(76, 194, 255),
    ),
    'contrast': Spec(
        'contrast', canvas=(0, 0, 0), header_fill=(0, 0, 0),
        header_border=(255, 255, 255), content_fill=(0, 0, 0),
        content_border=(255, 255, 255), border_px=3,
        pressed_chevron=None, accent=(255, 255, 0),
    ),
}


def near(px, color, tolerance=2):
    return all(abs(int(a) - int(b)) <= tolerance for a, b in zip(px[:3], color))


def luminance(px):
    return px[0]


class Reader:
    """A reusable PrintWindow DIB for fast frame sampling."""

    def __init__(self, hwnd):
        self.hwnd = hwnd
        self.width, self.height = helpers.client_size(hwnd)
        dc = u.GetDC(None)
        assert dc, 'GetDC failed'
        self.memory = g.CreateCompatibleDC(dc)
        assert self.memory, 'CreateCompatibleDC failed'
        self.bits = c.c_void_p()
        info = BitmapInfo(c.sizeof(BitmapInfo), self.width, -self.height, 1, 32)
        self.dib = g.CreateDIBSection(dc, c.byref(info), 0, c.byref(self.bits), None, 0)
        assert self.dib and self.bits, 'CreateDIBSection failed'
        g.SelectObject(self.memory, self.dib)
        u.ReleaseDC(None, dc)
        self.size = 4 * self.width * self.height

    def grab(self):
        for attempt in range(30):
            if u.PrintWindow(self.hwnd, self.memory, 3):
                return c.string_at(self.bits, self.size)
            time.sleep(0.005 + 0.001 * attempt)
        raise AssertionError(
            f'PrintWindow failed (hwnd={self.hwnd}, valid={bool(u.IsWindow(self.hwnd))})')

    def rgb(self, buf, x, y):
        index = (y * self.width + x) * 4
        return buf[index + 2], buf[index + 1], buf[index]

    def red(self, buf, x, y):
        return buf[(y * self.width + x) * 4 + 2]

    def crop(self, buf, rect):
        x, y, width, height = rect
        stride = self.width * 4
        rows = [buf[(y + row) * stride + x * 4:
                    (y + row) * stride + (x + width) * 4]
                for row in range(height)]
        return (height, width, b''.join(rows))

    def close(self):
        g.DeleteObject(self.dib)
        g.DeleteDC(self.memory)


def flip_vertical(crop):
    height, width, data = crop
    stride = width * 4
    rows = [data[row * stride:(row + 1) * stride] for row in range(height)]
    return (height, width, b''.join(reversed(rows)))


def crop_distance(first, second):
    a, b = first[2], second[2]
    total = 0
    count = 0
    for index in range(0, len(a), 4):
        total += abs(a[index] - b[index])
        total += abs(a[index + 1] - b[index + 1])
        total += abs(a[index + 2] - b[index + 2])
        count += 3
    return total / count


def post_mouse(hwnd, message, wparam, x, y):
    lparam = (x & 0xFFFF) | ((y & 0xFFFF) << 16)
    assert u.PostMessageW(hwnd, message, wparam, lparam), f'PostMessage {message:#x} failed'


def mouse_down(hwnd, x, y):
    post_mouse(hwnd, 0x0201, 1, x, y)


def mouse_up(hwnd, x, y):
    post_mouse(hwnd, 0x0202, 0, x, y)


def key_down(hwnd, vk):
    assert u.PostMessageW(hwnd, 0x0100, vk, 1), 'key down failed'


def key_up(hwnd, vk):
    assert u.PostMessageW(hwnd, 0x0101, vk, 0xC0000001), 'key up failed'


def tab_key(hwnd):
    # Tab keeps keyboard focus inside the process; unlike UI Automation's
    # SetFocus it does not change the desktop's foreground window.
    key_down(hwnd, 0x09)
    key_up(hwnd, 0x09)


def uia(probe, command, retries=12):
    """Send a UIA command, retrying a briefly missing element after a re-render."""
    last = None
    for _ in range(retries):
        try:
            return probe.automation.request(command)
        except AssertionError as error:
            if 'No accessible element' not in str(error):
                raise
            last = error
            time.sleep(0.05)
    raise last


def tree(probe):
    last = None
    for _ in range(12):
        try:
            return probe.automation.request('tree', timeout=15)
        except AssertionError as error:
            last = error
            time.sleep(0.05)
    raise last


def button(probe, key):
    name = BUTTONS[key][0]
    matches = [
        node for node in tree(probe)
        if node['name'] == name and node['role'] == 'ControlType.Button'
    ]
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times'
    return matches[0]


def local_bounds(probe, key):
    node = button(probe, key)
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = node['bounds']
    return node, (x - ox, y - oy, width, height)


def readout(probe, key):
    prefix = BUTTONS[key][1] + ' readout: '
    matches = [
        node for node in tree(probe)
        if node['role'] == 'ControlType.Text' and node['name'].startswith(prefix)
    ]
    assert len(matches) == 1, f'readout for {prefix!r} appears {len(matches)} times'
    fields = {}
    for part in matches[0]['name'][len(prefix):].split(' '):
        name, _, value = part.partition('=')
        fields[name] = value
    return fields['expanded'] == 'true', int(fields['changes'])


def named_button(probe, name):
    matches = [
        node for node in tree(probe)
        if node['name'] == name and node['role'] == 'ControlType.Button'
    ]
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times'
    return matches[0]


def named_readout(probe, name):
    prefix = name + ' readout: '
    matches = [
        node for node in tree(probe)
        if node['role'] == 'ControlType.Text' and node['name'].startswith(prefix)
    ]
    assert len(matches) == 1, f'readout for {prefix!r} appears {len(matches)} times'
    fields = {}
    for part in matches[0]['name'][len(prefix):].split(' '):
        field, _, value = part.partition('=')
        fields[field] = value
    return fields['expanded'] == 'true', int(fields['changes'])


def wait_named_readout(probe, name, expanded, changes, timeout=6):
    def matches():
        try:
            current_expanded, current_changes = named_readout(probe, name)
        except AssertionError:
            return False
        return current_expanded == expanded and current_changes == changes

    eventually(matches, f'{name} readout never reached expanded={expanded} '
                        f'changes={changes}: {named_readout(probe, name)}',
               timeout=timeout, interval=0.04)


def wait_readout(probe, key, expanded=None, changes=None, timeout=6):
    def matches():
        try:
            current_expanded, current_changes = readout(probe, key)
        except AssertionError:
            return False
        return ((expanded is None or current_expanded == expanded)
                and (changes is None or current_changes == changes))

    eventually(matches, f'{key} readout never reached expanded={expanded} '
                        f'changes={changes}: {readout(probe, key)}',
               timeout=timeout, interval=0.04)


def wait_bounds_height(probe, key, expected, timeout=5, tolerance=2):
    def matches():
        _, (_, _, _, height) = local_bounds(probe, key)
        return abs(height - expected) <= tolerance

    eventually(matches, f'{key} height never reached {expected}: '
                        f'{local_bounds(probe, key)[1]}', timeout=timeout, interval=0.04)


def chevron_rect(lx, header_top, width, height, scale, border_px):
    box = round(32 * scale)
    inner_right = lx + width - border_px
    box_right = inner_right - round(8 * scale)
    left = box_right - box
    top = header_top + border_px + (height - 2 * border_px - box) // 2
    return (left, top, box, box)


def is_card_line(px, spec):
    value = px[0]
    if spec.contrast:
        return value >= 60
    if spec.dark:
        return 33 <= value <= 38
    return 225 <= value <= 241


def is_header_fill(px, spec):
    return near(px, spec.header_fill, 1)


def is_ink(px, spec, tolerance=150):
    if spec.ink_high:
        return max(px[:3]) > tolerance
    return max(px[:3]) < tolerance


def header_fill_pixel(reader, buf, lx, ly, spec):
    """A fill sample in the left padding, clear of text, border and corners."""
    x = lx + spec.border_px + round(6 * reader_scale(reader))
    y = ly + round(24 * reader_scale(reader))
    return reader.rgb(buf, x, y)


_SCALES = {}


def reader_scale(reader):
    return _SCALES[reader.hwnd]


def ink_rows(buf, reader, x0, x1, y0, y1, spec):
    rows = []
    for y in range(y0, y1 + 1):
        count = 0
        for x in range(x0, x1 + 1):
            if is_ink(reader.rgb(buf, x, y), spec):
                count += 1
        if count >= 2:
            rows.append(y)
    return rows


def clusters(rows):
    result = []
    for row in rows:
        if result and row <= result[-1][1] + 1:
            result[-1] = (result[-1][0], row)
        else:
            result.append((row, row))
    return result


def check_static(probe, reader, spec):
    time.sleep(0.2)
    scale = probe.scale
    buf = reader.grab()
    image = probe.capture(f'{spec.key}-initial')
    assert near(reader.rgb(buf, 10, 10), spec.canvas), (
        f'{spec.key}: page canvas is {reader.rgb(buf, 10, 10)}, expected {spec.canvas}')

    # Every case is present once with its initial state.
    nodes = tree(probe)
    for key, (name, prefix) in BUTTONS.items():
        matches = [n for n in nodes if n['name'] == name and n['role'] == 'ControlType.Button']
        assert len(matches) == 1, f'{spec.key}: {name!r} Button appears {len(matches)} times'
        node = matches[0]
        expected = 'Expanded' if key == 'open' else 'Collapsed'
        assert node['expanded'] == expected, f'{spec.key}: {key} reports {node["expanded"]}'
        if key == 'disabled':
            assert node['enabled'] is False, 'disabled Expander reports enabled'
            assert node['focusable'] is False, 'disabled Expander is focusable'
        else:
            assert node['enabled'] is True, f'{key} should be enabled'
            assert node['focusable'] is True, f'{key} should be focusable'
        expanded, changes = readout(probe, key)
        assert (expanded, changes) == (key == 'open', 0), (
            f'{spec.key}: {key} readout starts {(expanded, changes)}')
    assert not any(n['name'] == 'Custom header visual' for n in nodes), (
        'custom header visual must not be exposed separately')

    rects = {}
    for key in BUTTONS:
        _, rects[key] = local_bounds(probe, key)
    # The wrapped Long header sits on a fractional layout row, so UIA's
    # integer bounds are a pixel off; anchor it on its rendered top stroke.
    llx, lly, llw, llh = rects['long']
    probe_x = llx + round(20 * scale)
    stroke_rows = [
        row for row in range(lly - 3, lly + round(6 * scale))
        if near(reader.rgb(buf, probe_x, row), spec.header_border)
    ]
    assert stroke_rows, f'{spec.key}: Long header top stroke not found near {lly}'
    rects['long'] = (llx, stroke_rows[0], llw, round(HEADER_DIP * scale))
    lx, ly, width, header_h = rects['basic']
    assert abs(width - round(CASE_WIDTH * scale)) <= 2, f'Basic width {width}'
    assert abs(header_h - round(HEADER_DIP * scale)) <= 2, f'Basic height {header_h}'
    assert width >= round(MIN_WIDTH_DIP * scale), 'root min width'
    assert rects['up'][1] == ly + header_h + (rects['up'][1] - ly - header_h)
    assert abs(rects['up'][2] - width) <= 2, f'Up width {rects["up"][2]}'
    assert abs(rects['up'][3] - header_h) <= 2, f'Up height {rects["up"][3]}'
    assert abs(rects['disabled'][2] - width) <= 2, 'disabled width'
    assert abs(rects['disabled'][3] - header_h) <= 2, 'disabled height'
    assert abs(rects['open'][2] - width) <= 2, 'open width'
    open_h = rects['open'][3]
    card_h = open_h - header_h
    assert card_h > round(48 * scale), f'open content too short: {card_h}'
    assert abs(rects['long'][2] - round(LONG_WIDTH * scale)) <= 2, (
        f'Long width {rects["long"][2]}')
    assert abs(rects['long'][3] - header_h) <= 3, f'Long height {rects["long"][3]}'
    assert abs(rects['custom'][2] - width) <= 2, 'custom width'
    assert abs(rects['custom'][3] - header_h) <= 2, 'custom height'

    # Basic collapsed header: rounded corners, fill, stroke width and colours.
    corner = round(4 * scale)
    for x, y in ((lx, ly), (lx + width - 1, ly), (lx, ly + header_h - 1),
                 (lx + width - 1, ly + header_h - 1)):
        assert near(reader.rgb(buf, x, y), spec.canvas), (
            f'{spec.key}: Basic corner ({x},{y}) is {reader.rgb(buf, x, y)}, not page')
    assert near(reader.rgb(buf, lx + corner, ly), spec.header_border), (
        f'{spec.key}: Basic top border {reader.rgb(buf, lx + corner, ly)}')
    assert near(reader.rgb(buf, lx, ly + corner), spec.header_border), (
        f'{spec.key}: Basic left border {reader.rgb(buf, lx, ly + corner)}')
    assert near(reader.rgb(buf, lx + width // 2, ly + header_h - 1), spec.header_border), (
        f'{spec.key}: Basic bottom border')
    assert near(header_fill_pixel(reader, buf, lx, ly, spec), spec.header_fill), (
        f'{spec.key}: Basic header fill {header_fill_pixel(reader, buf, lx, ly, spec)}')
    for offset in range(spec.border_px):
        assert near(reader.rgb(buf, lx + round(20 * scale), ly + offset),
                    spec.header_border), f'{spec.key}: top stroke row {offset}'
    if spec.border_px < 3:
        assert near(reader.rgb(buf, lx + round(20 * scale), ly + spec.border_px),
                    spec.header_fill), 'header stroke is thicker than 1 DIP'

    # Chevron box: 32 DIP at 20/8 margins, 12 DIP glyph centred, 0 stroke
    # (2 DIP in high contrast).
    box_rect = chevron_rect(lx, ly, width, header_h, scale, spec.border_px)
    bx, by, bw, bh = box_rect
    assert near(reader.rgb(buf, bx + round(8 * scale), by + round(8 * scale)),
                spec.header_fill), f'{spec.key}: chevron box is not transparent'
    if spec.contrast:
        for offset in range(spec.border_px):
            assert near(reader.rgb(buf, bx + offset, by + bh // 2),
                        spec.header_border), 'HC chevron box stroke'
            assert near(reader.rgb(buf, bx + bw - 1 - offset, by + bh // 2),
                        spec.header_border), 'HC chevron box right stroke'
    else:
        assert near(reader.rgb(buf, bx, by + bh // 2), spec.header_fill), (
            'standard chevron box must have no stroke')
    inset = max(1, spec.border_px + 2) if spec.contrast else 1
    ink = [(x, y) for y in range(by + inset, by + bh - inset)
           for x in range(bx + inset, bx + bw - inset)
           if is_ink(reader.rgb(buf, x, y), spec)]
    assert len(ink) >= 8, f'{spec.key}: chevron glyph missing ({len(ink)} ink pixels)'
    min_x, max_x = min(p[0] for p in ink), max(p[0] for p in ink)
    min_y, max_y = min(p[1] for p in ink), max(p[1] for p in ink)
    assert max_x - min_x + 1 <= round(14 * scale), 'chevron glyph wider than 12 DIP source'
    assert max_y - min_y + 1 <= round(14 * scale), 'chevron glyph taller than 12 DIP source'
    centre_x = (bx + bx + bw - 1) / 2
    centre_y = (by + by + bh - 1) / 2
    assert abs((min_x + max_x) / 2 - centre_x) <= 3, 'chevron glyph off-centre horizontally'
    assert abs((min_y + max_y) / 2 - centre_y) <= 3, 'chevron glyph off-centre vertically'

    # Header text starts 16 DIP in and stays clear of the chevron margin.
    text_x0 = lx + spec.border_px + 1
    text_x1 = bx - round(20 * scale) + round(3 * scale)
    header_ink = [(x, y) for y in range(ly + spec.border_px, ly + header_h - spec.border_px)
                  for x in range(text_x0, text_x1)
                  if is_ink(reader.rgb(buf, x, y), spec)]
    assert header_ink, f'{spec.key}: Basic header text missing'
    ink_left = min(p[0] for p in header_ink) - lx
    assert round(16 * scale) - 2 <= ink_left <= round(20 * scale), (
        f'{spec.key}: header padding left {ink_left}')
    assert len(clusters(ink_rows(buf, reader, text_x0, text_x1, ly + spec.border_px,
                                 ly + header_h - spec.border_px - 1, spec))) == 1, (
        'Basic header must stay on one line')
    long_lx, long_ly, long_w, long_h = rects['long']
    long_x1 = (long_lx + long_w - spec.border_px - round(8 * scale)
               - round(32 * scale) - round(16 * scale))
    lines = clusters(ink_rows(buf, reader, long_lx + spec.border_px + 1, long_x1,
                              long_ly + spec.border_px, long_ly + long_h - spec.border_px - 1,
                              spec))
    assert len(lines) >= 2, f'{spec.key}: long header must wrap onto two lines: {lines}'
    assert abs(rects['long'][3] - header_h) <= 3, 'wrapped header still uses the 48 DIP row'

    # Up header on its own carries the upward chevron; the open Down card is
    # filling its content area.
    up_lx, up_ly, up_w, up_h = rects['up']
    up_box = chevron_rect(up_lx, up_ly, up_w, up_h, scale, spec.border_px)
    up_crop = reader.crop(buf, up_box)
    basic_crop = reader.crop(buf, box_rect)
    assert crop_distance(up_crop, flip_vertical(basic_crop)) <= 1.5, (
        f'{spec.key}: Up collapsed chevron must point up')
    assert crop_distance(up_crop, basic_crop) > 2.0, (
        f'{spec.key}: Up chevron must differ from Down chevron')

    # Initially open: header top corners round, header bottom corners square,
    # card bottom corners round, card fills and strokes.
    ox, oy, ow, oh = rects['open']
    card_top = oy + header_h
    card_bottom = oy + oh - 1
    for x, y in ((ox, oy), (ox + ow - 1, oy), (ox, card_bottom), (ox + ow - 1, card_bottom)):
        assert near(reader.rgb(buf, x, y), spec.canvas), (
            f'{spec.key}: open corner ({x},{y}) is {reader.rgb(buf, x, y)}')
    assert near(reader.rgb(buf, ox, oy + header_h - 1), spec.header_border), (
        f'{spec.key}: expanded header bottom corner {reader.rgb(buf, ox, oy + header_h - 1)}')
    assert near(reader.rgb(buf, ox + ow - 1, oy + header_h - 1), spec.header_border), (
        'expanded header bottom right corner')
    assert near(reader.rgb(buf, ox + corner + 1, card_bottom), spec.content_border), (
        f'{spec.key}: card bottom corner {reader.rgb(buf, ox + corner, card_bottom)}')
    assert near(reader.rgb(buf, ox, oy + header_h + card_h // 2), spec.content_border), (
        f'{spec.key}: card left border {reader.rgb(buf, ox, oy + header_h + card_h // 2)}')
    assert near(reader.rgb(buf, ox + ow - 1, oy + header_h + card_h // 2),
                spec.content_border), 'card right border'
    assert near(reader.rgb(buf, ox + ow // 2, card_top), spec.content_fill), (
        f'{spec.key}: Down card must not draw a top border {reader.rgb(buf, ox + ow // 2, card_top)}')
    fill_x = ox + spec.border_px + round(6 * scale)
    fill_y = card_top + round(8 * scale)
    assert near(reader.rgb(buf, fill_x, fill_y), spec.content_fill), (
        f'{spec.key}: card fill {reader.rgb(buf, fill_x, fill_y)}, expected {spec.content_fill}')
    assert near(header_fill_pixel(reader, buf, ox, oy, spec), spec.header_fill), (
        'open header fill')

    # 16 DIP content padding: no ink in any padding strip (corners excluded
    # because the rounded stroke enters them), and ink inside the padded box.
    pad = round(16 * scale)
    radius = round(4 * scale) + 2
    strip_x0, strip_x1 = ox + corner + 2, ox + ow - corner - 3
    # The card's own stroke is 1 DIP in every theme, unlike the HC 2 DIP
    # header/chevron stroke, so the padding strips exclude only one pixel.
    for y0, y1, label in (
        (card_top + 1, card_top + pad - 1, 'top'),
        (card_bottom - pad, card_bottom - 1, 'bottom'),
    ):
        for x in range(strip_x0, strip_x1 + 1):
            for y in range(y0, y1 + 1):
                px = reader.rgb(buf, x, y)
                assert not is_ink(px, spec), (
                    f'{spec.key}: content ink in {label} padding at ({x - ox},{y - card_top}): {px}')
    strip_y0, strip_y1 = card_top + radius, card_bottom - radius
    for x0, x1, label in (
        (ox + 1, ox + pad - 1, 'left'),
        (ox + ow - pad + 1, ox + ow - 2, 'right'),
    ):
        for y in range(strip_y0, strip_y1 + 1):
            for x in range(x0, x1 + 1):
                px = reader.rgb(buf, x, y)
                assert not is_ink(px, spec), (
                    f'{spec.key}: content ink in {label} padding at ({x - ox},{y - card_top}): {px}')
    content_ink = [(x, y) for y in range(card_top + 1, card_bottom - corner - 2)
                   for x in range(ox + corner + 2, ox + ow - corner - 3)
                   if is_ink(reader.rgb(buf, x, y), spec)]
    assert content_ink, f'{spec.key}: open content text missing'
    first_row = min(p[1] for p in content_ink) - card_top
    first_col = min(p[0] for p in content_ink) - ox
    assert pad <= first_row <= pad + round(14 * scale), (
        f'{spec.key}: content top padding {first_row}px for {pad}px pad')
    assert pad <= first_col <= pad + round(5 * scale), (
        f'{spec.key}: content left padding {first_col}px for {pad}px pad')
    assert max(p[0] for p in content_ink) - ox <= ow - pad, 'content overflows right padding'
    assert max(p[1] for p in content_ink) - card_top <= oh - header_h - pad - 1, (
        'content overflows bottom padding')

    # Custom header: accent dot inside the same 16 DIP header padding, and
    # the header label stays solely on the wrapper.
    cx, cy, cw, ch = rects['custom']
    dot_center = (cx + spec.border_px + pad + round(6 * scale), cy + ch // 2)
    assert near(reader.rgb(buf, *dot_center), spec.accent, 3), (
        f'{spec.key}: custom header dot {reader.rgb(buf, *dot_center)}, expected {spec.accent}')

    if spec.key == 'light':
        probe.out.joinpath('initial-pixels.json').write_text(
            json.dumps({
                'basic': {'rect': rects['basic'], 'box': box_rect},
                'open': {'rect': rects['open'], 'card_h': card_h},
                'long': {'rect': rects['long'], 'lines': lines},
                'scale': scale,
            }, indent=2) + '\n', encoding='utf-8')
    return {'rects': rects, 'card_h': card_h, 'header_h': header_h, 'scale': scale}


def press_check(probe, reader, spec, geom):
    """Hold a PostMessage press on the Long header: pressed colours, no commit."""
    rects = geom['rects']
    scale = geom['scale']
    lx, ly, width, header_h = rects['long']
    prefix = BUTTONS['long'][1]
    box = chevron_rect(lx, ly, width, header_h, scale, spec.border_px)
    bx, by, bw, bh = box
    px, py = lx + width // 2, ly + header_h // 2
    before = reader.grab()
    assert near(reader.rgb(before, bx + round(8 * scale), by + round(8 * scale)),
                spec.header_fill), 'chevron box starts transparent'
    mouse_down(probe.hwnd, px, py)
    try:
        def pressed():
            buf = reader.grab()
            if spec.contrast:
                return all(near(reader.rgb(buf, lx + round(20 * scale), ly + row),
                                spec.pressed_accent) for row in range(spec.border_px))
            return near(reader.rgb(buf, bx + round(8 * scale), by + round(24 * scale)),
                        spec.pressed_chevron, 1)

        eventually(pressed, f'{spec.key}: press did not apply the pressed look',
                   timeout=2, interval=0.04)
        time.sleep(0.2)  # let the pressed chevron marker settle
        buf = reader.grab()
        probe.capture(f'{spec.key}-pressed')
        assert readout(probe, 'long') == (False, 0), 'press must not commit before release'
        if spec.contrast:
            # Pressed foreground, header outline and chevron box outline use
            # the HC highlight while the fill stays button face.
            yellow = spec.pressed_accent
            for row in range(spec.border_px):
                assert near(reader.rgb(buf, lx + round(20 * scale), ly + row), yellow), (
                    'HC pressed header stroke')
            inset = max(1, spec.border_px + 2)
            glyph = [(x, y) for y in range(by + inset, by + bh - inset)
                     for x in range(bx + inset, bx + bw - inset)
                     if near(reader.rgb(buf, x, y), yellow, 6)]
            assert len(glyph) >= 6, f'HC pressed chevron glyph is not highlight: {len(glyph)}'
            assert near(reader.rgb(buf, lx + spec.border_px + round(6 * scale),
                                   ly + round(24 * scale)), (0, 0, 0)), (
                'HC pressed header fill changed')
        else:
            assert near(reader.rgb(buf, bx + round(8 * scale), by + round(24 * scale)),
                        spec.pressed_chevron, 1), 'pressed chevron background'
            assert near(reader.rgb(buf, lx + spec.border_px + round(6 * scale),
                                   ly + round(24 * scale)), spec.header_fill), (
                'standard pressed header fill must stay header fill')
            assert near(reader.rgb(buf, lx + round(20 * scale), ly),
                        spec.header_border), 'standard pressed header border unchanged'
    finally:
        mouse_up(probe.hwnd, px, py)
    wait_readout(probe, 'long', expanded=True, changes=1)
    eventually(lambda: local_bounds(probe, 'long')[1][3] > header_h + 3,
               'long expander did not expand on release', interval=0.04)
    time.sleep(0.7)


def layout_expanded(reader, buf, spec, basic_lx, basic_width, up_ly, card_h, scale):
    """Whether Basic is laid out expanded, from the Up header it pushes down."""
    if spec.contrast:
        for top, expanded in ((up_ly + card_h, True), (up_ly, False)):
            rows = all(near(reader.rgb(buf, basic_lx + round(180 * scale), top + row),
                            (255, 255, 255), 2) for row in range(3))
            if rows:
                return expanded
        return False
    x = basic_lx + round(180 * scale)
    y = up_ly + round(24 * scale)
    return not near(reader.rgb(buf, x, y), spec.header_fill, 2)


def up_layout_expanded(reader, buf, spec, lx, ly, width, card_h, scale):
    """Whether the Up expander's header has moved below its content row."""
    if spec.contrast:
        for top, expanded in ((ly + card_h, True), (ly, False)):
            rows = all(near(reader.rgb(buf, lx + round(180 * scale), top + row),
                            (255, 255, 255), 2) for row in range(3))
            if rows:
                return expanded
        return False
    x = lx + round(180 * scale)
    y = ly + round(4 * scale)
    return not near(reader.rgb(buf, x, y), spec.header_fill, 2)


def card_border_centroid(reader, buf, spec, lx, width, top, card_h, scale):
    """Sub-pixel row of the card border: weighted centroid of its coverage."""
    x = lx + width - round(16 * scale)
    total = 0.0
    weighted = 0.0
    for y in range(top, top + card_h):
        value = reader.rgb(buf, x, y)[0]
        if spec.contrast:
            weight = value / 255.0 if value >= 8 else 0.0
        elif spec.dark:
            weight = max(0.0, min(1.0, (39.0 - value) / 4.0)) if 33 <= value <= 38 else 0.0
        else:
            weight = max(0.0, min(1.0, (244.0 - value) / 14.0)) if value <= 242 else 0.0
        if weight >= 0.2:
            total += weight
            weighted += y * weight
    if total <= 0.0:
        return None
    return weighted / total


def card_bottom_row(reader, buf, spec, lx, width, content_top, card_h, scale):
    return card_border_centroid(reader, buf, spec, lx, width, content_top, card_h, scale)


def card_top_row(reader, buf, spec, lx, width, top, card_h, scale):
    return card_border_centroid(reader, buf, spec, lx, width, top, card_h, scale)


def bezier_ease(x1, y1, x2, y2, t):
    if t <= 0.0:
        return 0.0
    if t >= 1.0:
        return 1.0
    lo, hi = 0.0, 1.0
    for _ in range(40):
        mid = (lo + hi) / 2
        x = 3 * (1 - mid) ** 2 * mid * x1 + 3 * (1 - mid) * mid * mid * x2 + mid ** 3
        if x < t:
            lo = mid
        else:
            hi = mid
    mid = (lo + hi) / 2
    return 3 * (1 - mid) ** 2 * mid * y1 + 3 * (1 - mid) * mid * mid * y2 + mid ** 3


def fit_curve(samples, curve, duration_ms, min_used=4, max_offset=120):
    """Fit a cubic-bezier progress curve, allowing an input-to-render offset."""
    best = None
    for offset in range(0, max_offset + 1, 2):
        errors = []
        used = 0
        for elapsed, progress in samples:
            t = (elapsed - offset) / duration_ms
            if t <= 0.0 or t >= 1.0:
                continue
            expected = bezier_ease(*curve, t)
            errors.append((progress - expected) ** 2)
            used += 1
        if used < min_used:
            continue
        rms = math.sqrt(sum(errors) / len(errors))
        if best is None or rms < best[1]:
            best = (float(offset), rms, used)
    return best


def analyze_slide(label, frames, curve, duration_ms, min_intermediate):
    """Check a progress series against WinUI's storyboard spline."""
    samples = [(elapsed, progress) for elapsed, progress in frames if progress is not None]
    assert len(samples) >= 5, f'{label}: too few samples: {samples}'
    fit = fit_curve(samples, curve, duration_ms)
    assert fit is not None, f'{label}: could not fit the curve: {samples}'
    offset, rms, used = fit
    assert rms <= 0.07, f'{label}: trajectory RMS {rms:.3f} offset {offset}: {samples}'
    assert offset <= 120.0, f'{label}: fitted start offset {offset}ms too late'
    ordered = sorted(samples)
    for (_, a), (_, b) in zip(ordered, ordered[1:]):
        if b < a:
            assert b >= a - 0.04, f'{label}: non-monotonic progress {a} -> {b}: {samples}'
    intermediate = [s for s in samples if 0.05 < s[1] < 0.95]
    assert len(intermediate) >= min_intermediate, (
        f'{label}: too few intermediate positions: {samples}')
    first_change = next((elapsed for elapsed, progress in ordered
                         if progress > 0.01), None)
    assert first_change is not None, f'{label}: no visible movement'
    return {
        'offset_ms': offset,
        'rms': round(rms, 4),
        'fit_frames': used,
        'intermediate_frames': len(intermediate),
        'first_change_ms': round(first_change, 1),
        'samples': [(round(ms, 1), round(p, 3)) for ms, p in samples],
    }


def glyph_mask(crop):
    """Foreground mask that ignores the box background painted behind the glyph."""
    height, width, data = crop
    return bytes(1 if data[index + 2] > 128 else 0
                 for index in range(0, height * width * 4, 4))


def mask_difference(first, second):
    return sum(1 for a, b in zip(first, second) if a != b)


def analyze_chevron(label, frames, start_crop):
    """Check the delayed rotation: a hold near 250 ms, then a ~167 ms flip."""
    start_mask = glyph_mask(start_crop)
    end_mask = glyph_mask(flip_vertical(start_crop))
    distances = [(elapsed, mask_difference(glyph_mask(crop), start_mask),
                  mask_difference(glyph_mask(crop), end_mask)) for elapsed, crop in frames]
    assert distances, f'{label}: no chevron frames'
    first_change = next((ms for ms, ds, _ in distances if ds > 10), None)
    assert first_change is not None, f'{label}: chevron never changed pose'
    settled = None
    for ms, ds, de in distances:
        if de > 12:
            settled = None
        elif ms >= first_change and settled is None:
            settled = ms
    # The last frame must match the flipped pose.
    assert distances[-1][2] <= 12, (
        f'{label}: chevron did not settle at the opposite pose: '
        f'end distance {distances[-1][2]} pixels')
    assert settled is not None, f'{label}: chevron never matched the end pose'
    assert first_change >= 150.0, (
        f'{label}: rotation started before its ~250ms hold at {first_change:.1f}ms')
    assert first_change <= 420.0, f'{label}: rotation started late at {first_change:.1f}ms'
    assert settled >= 330.0, f'{label}: chevron settled early at {settled:.1f}ms'
    assert settled <= 750.0, f'{label}: chevron settled late at {settled:.1f}ms'
    assert settled - first_change >= 100.0, (
        f'{label}: chevron rotation too short: {first_change:.1f} -> {settled:.1f}ms')
    intermediate = [(ms, ds, de) for ms, ds, de in distances if ds > 15 and de > 15]
    assert intermediate, f'{label}: no intermediate chevron pose in {distances}'
    return {
        'first_change_ms': round(first_change, 1),
        'settled_ms': round(settled, 1),
        'intermediate_frames': len(intermediate),
        'max_start_diff': max(d[1] for d in distances),
        'end_diff': distances[-1][2],
    }


def sample(probe, reader, duration_ms, measure):
    """Grab PrintWindow frames at full rate; measure returns JSON-able state."""
    frames = []
    started = time.perf_counter()
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        if elapsed > duration_ms:
            break
        buf = reader.grab()
        frames.append((elapsed, measure(buf)))
        time.sleep(0.001)
    return frames


def measure_basic_motion(probe, reader, spec, geom, direction):
    """Run one pointer expand or collapse on Basic and record pixels + chevron."""
    scale = geom['scale']
    lx, ly, width, header_h = geom['rects']['basic']
    up_ly = geom['rects']['up'][1]  # initial collapsed row, before Basic pushes it down
    card_h = geom.get('basic_card_h')
    assert card_h is not None
    content_top = ly + header_h
    final_bottom = content_top + card_h - 1
    box = chevron_rect(lx, ly, width, header_h, scale, spec.border_px)
    baseline = reader.grab()
    start_crop = reader.crop(baseline, box)
    click(probe.hwnd, lx + width // 2, ly + header_h // 2)

    def measure(buf):
        expanded_layout = layout_expanded(reader, buf, spec, lx, width, up_ly, card_h, scale)
        row = (card_bottom_row(reader, buf, spec, lx, width, content_top, card_h, scale)
               if expanded_layout else None)
        crop = reader.crop(buf, box)
        return {
            'layout': expanded_layout,
            'row': row,
            'crop': crop,
        }

    frames = sample(probe, reader, 900.0, measure)
    slide = []
    chevron = []
    hide_ms = None
    for elapsed, frame in frames:
        chevron.append((elapsed, frame['crop']))
        if direction == 'expand':
            if not frame['layout']:
                continue
            row = frame['row']
            progress = 0.0 if row is None else (row - (content_top - 1)) / card_h
            slide.append((elapsed, max(0.0, min(1.0, progress))))
        else:
            if frame['layout']:
                row = frame['row']
                if row is not None:
                    progress = (final_bottom - row) / card_h
                    slide.append((elapsed, max(0.0, min(1.0, progress))))
            elif hide_ms is None:
                hide_ms = elapsed
    if direction == 'expand':
        assert any(frame['layout'] for _, frame in frames), 'expand never changed layout'
        curve = EXPAND_CURVE
        duration = EXPAND_MS
        count = 4
    else:
        assert hide_ms is not None, 'collapse never hid the content'
        curve = COLLAPSE_CURVE
        duration = COLLAPSE_MS
        count = 3
    summary = analyze_slide(f'{spec.key}-basic-{direction}', slide, curve, duration, count)
    if direction == 'collapse':
        summary['hide_ms'] = round(hide_ms, 1)
        assert abs(hide_ms - (summary['offset_ms'] + COLLAPSE_MS)) <= 70.0, (
            f'{spec.key}: collapse hid at {hide_ms:.1f}ms, offset {summary["offset_ms"]}: '
            f'expected 167ms after the fitted start')
    chevron_summary = analyze_chevron(f'{spec.key}-basic-{direction}', chevron, start_crop)
    trace = {
        'label': f'{spec.key}-basic-{direction}',
        'slide': summary,
        'chevron': chevron_summary,
        'frames': [
            {'ms': round(elapsed, 1), 'layout': frame['layout'], 'row': frame['row']}
            for elapsed, frame in frames
        ],
    }
    probe.out.joinpath(f'{spec.key}-basic-{direction}-trace.json').write_text(
        json.dumps(trace, indent=2) + '\n', encoding='utf-8')
    print(f'{spec.key} basic {direction}: slide offset={summary["offset_ms"]}ms '
          f'rms={summary["rms"]} hid={summary.get("hide_ms")} '
          f'chevron {chevron_summary}', flush=True)
    return summary, chevron_summary


def measure_basic(probe, spec):
    """Use UIA to expand and collapse Basic once, measuring the content height."""
    scale = probe.scale
    _, (lx, ly, width, header_h) = local_bounds(probe, 'basic')
    uia(probe, 'expand Basic Expander')
    wait_readout(probe, 'basic', expanded=True, changes=1)
    eventually(lambda: local_bounds(probe, 'basic')[1][3] > header_h + 10,
               'Basic did not expand through UIA', interval=0.04)
    expanded_h = local_bounds(probe, 'basic')[1][3]
    card_h = expanded_h - header_h
    assert card_h > round(48 * scale), f'Basic card height {card_h}'
    time.sleep(0.75)
    uia(probe, 'collapse Basic Expander')
    wait_readout(probe, 'basic', expanded=False, changes=2)
    wait_bounds_height(probe, 'basic', header_h, tolerance=3)
    time.sleep(0.75)
    node = button(probe, 'basic')
    assert node['expanded'] == 'Collapsed', 'UIA collapse left Basic expanded'
    return card_h


def check_keyboard_and_actions(probe, spec, geom):
    scale = geom['scale']
    lx, ly, width, header_h = geom['rects']['basic']
    _, (_, up_ly, _, _) = local_bounds(probe, 'up')
    card_h = geom['basic_card_h']
    # UIA actions: expand/collapse propose their state and ignore a request
    # for the state already shown; invoke activates (toggles) like WinUI.
    uia(probe, 'collapse Basic Expander')
    time.sleep(0.2)
    assert readout(probe, 'basic') == (False, 4), 'collapse already collapsed changed value'
    uia(probe, 'expand Basic Expander')
    wait_readout(probe, 'basic', expanded=True, changes=5)
    uia(probe, 'expand Basic Expander')
    time.sleep(0.2)
    assert readout(probe, 'basic') == (True, 5), 'repeated expand changed value'
    time.sleep(0.55)
    uia(probe, 'invoke Basic Expander')
    wait_readout(probe, 'basic', expanded=False, changes=6)
    time.sleep(0.75)
    uia(probe, 'invoke Basic Expander')
    wait_readout(probe, 'basic', expanded=True, changes=7)
    time.sleep(0.75)
    uia(probe, 'collapse Basic Expander')
    wait_readout(probe, 'basic', expanded=False, changes=8)
    time.sleep(0.75)
    assert button(probe, 'basic')['expanded'] == 'Collapsed'

    # Keyboard: focus draws the 2 DIP outline 2 DIP outside the header;
    # Space commits on key up and cancels on blur; Enter activates.
    # Earlier pointer presses already focus Basic; otherwise tab until it does.
    for _ in range(12):
        if button(probe, 'basic')['focused']:
            break
        tab_key(probe.hwnd)
        time.sleep(0.06)
    eventually(lambda: button(probe, 'basic')['focused'],
               'Basic never took focus', interval=0.04)
    buf = Reader(probe.hwnd)
    _SCALES[buf.hwnd] = probe.scale
    try:
        ring_x = lx + width // 2
        ring_y = ly - round(4 * scale)
        expected_ring = (255, 255, 0) if spec.contrast else (26, 26, 26)
        box = chevron_rect(lx, ly, width, header_h, scale, spec.border_px)
        bx, by, _, _ = box
        key_down(probe.hwnd, 0x20)

        def keyboard_pressed():
            frame = buf.grab()
            pressed = (all(near(buf.rgb(frame, lx + round(20 * scale), ly + row),
                                 spec.pressed_accent) for row in range(spec.border_px))
                       if spec.contrast else
                       near(buf.rgb(frame, bx + round(8 * scale), by + round(24 * scale)),
                            spec.pressed_chevron, 1))
            ring = near(buf.rgb(frame, ring_x, ring_y), expected_ring, 25)
            return pressed and ring

        eventually(keyboard_pressed,
                   f'{spec.key}: Space down did not show pressed state and focus outline',
                   timeout=2, interval=0.05)
        time.sleep(0.12)
        probe.capture(f'{spec.key}-focus')
        assert readout(probe, 'basic') == (False, 8), 'Space must commit on release'
        key_up(probe.hwnd, 0x20)
        wait_readout(probe, 'basic', expanded=True, changes=9)
        time.sleep(0.75)
        key_down(probe.hwnd, 0x0D)
        time.sleep(0.1)
        assert readout(probe, 'basic') == (True, 9), 'Enter must commit on release'
        key_up(probe.hwnd, 0x0D)
        wait_readout(probe, 'basic', expanded=False, changes=10)
        time.sleep(0.75)

        # Blur cancels a pending Space release: Tab moves focus off Basic.
        key_down(probe.hwnd, 0x20)
        time.sleep(0.08)
        tab_key(probe.hwnd)
        eventually(lambda: not button(probe, 'basic')['focused'],
                   'Basic never lost focus', interval=0.04)
        key_up(probe.hwnd, 0x20)
        time.sleep(0.2)
        assert readout(probe, 'basic') == (False, 10), 'blur did not cancel the pending Space'
        assert readout(probe, 'up') == (False, 0), 'key up leaked to the new focus'
    finally:
        buf.close()


def check_interruption(probe, spec, geom):
    scale = geom['scale']
    lx, ly, width, header_h = geom['rects']['basic']
    card_h = geom['basic_card_h']
    click_point = (lx + width // 2, ly + header_h // 2)
    # Expand then reverse mid-way.
    click(probe.hwnd, *click_point)
    wait_readout(probe, 'basic', expanded=True, changes=11)
    time.sleep(0.09)
    click(probe.hwnd, *click_point)
    wait_readout(probe, 'basic', expanded=False, changes=12)
    wait_bounds_height(probe, 'basic', header_h, tolerance=3)
    time.sleep(0.65)
    assert button(probe, 'basic')['expanded'] == 'Collapsed'

    # Collapse then re-expand before the collapse completes: the stale
    # completion must not hide the re-expanded content.
    click(probe.hwnd, *click_point)
    wait_readout(probe, 'basic', expanded=True, changes=13)
    time.sleep(0.09)
    click(probe.hwnd, *click_point)
    wait_readout(probe, 'basic', expanded=False, changes=14)
    time.sleep(0.07)
    click(probe.hwnd, *click_point)
    wait_readout(probe, 'basic', expanded=True, changes=15)
    time.sleep(0.6)
    assert readout(probe, 'basic') == (True, 15), 're-expand did not hold'
    eventually(lambda: local_bounds(probe, 'basic')[1][3] >= header_h + card_h - 3,
               're-expanded content is hidden (stale collapse completion)', interval=0.05)
    time.sleep(0.35)
    assert readout(probe, 'basic') == (True, 15), 're-expanded content collapsed later'
    assert local_bounds(probe, 'basic')[1][3] >= header_h + card_h - 3
    probe.capture(f'{spec.key}-re-expanded')
    # Leave Basic collapsed through UIA.
    uia(probe, 'collapse Basic Expander')
    wait_readout(probe, 'basic', expanded=False, changes=16)
    time.sleep(0.75)


def check_disabled(probe, reader, spec, geom):
    _, (lx, ly, width, header_h) = local_bounds(probe, 'disabled')
    before = reader.grab()
    pos = (lx + width // 2, ly + header_h // 2)
    post_mouse(probe.hwnd, 0x0200, 0, *pos)
    mouse_down(probe.hwnd, *pos)
    time.sleep(0.18)
    mouse_up(probe.hwnd, *pos)
    time.sleep(0.25)
    after = reader.grab()
    assert readout(probe, 'disabled') == (False, 0), 'disabled Expander changed value on click'
    assert button(probe, 'disabled')['expanded'] == 'Collapsed'
    # Press did not paint a pressed chevron or take focus.
    box = chevron_rect(lx, ly, width, header_h, geom['scale'], spec.border_px)
    bx, by, bw, bh = box
    assert near(reader.rgb(after, bx + round(8 * geom['scale']), by + round(24 * geom['scale'])),
                spec.header_fill), 'disabled press painted the chevron pressed'
    assert before == after, 'disabled press changed the header pixels'
    for command in ('invoke Disabled Expander', 'expand Disabled Expander',
                    'collapse Disabled Expander'):
        try:
            uia(probe, command)
        except AssertionError:
            pass
        time.sleep(0.2)
        assert readout(probe, 'disabled') == (False, 0), f'{command} changed disabled state'
    disabled = button(probe, 'disabled')
    assert disabled['focusable'] is False, 'disabled Expander must not be focusable'
    assert disabled['focused'] is False, 'disabled Expander took focus'


def check_custom_and_open(probe, spec, geom):
    scale = geom['scale']
    # Custom header uses the explicit accessible name and toggles on click.
    _, (cx, cy, cw, ch) = local_bounds(probe, 'custom')
    target = (cx + cw // 2, cy + ch // 2)
    assert button(probe, 'custom')['name'] == 'Custom Header Expander'
    click(probe.hwnd, *target)
    wait_readout(probe, 'custom', expanded=True, changes=1)
    eventually(lambda: button(probe, 'custom')['expanded'] == 'Expanded',
               'custom header did not expose Expanded', interval=0.04)
    time.sleep(0.7)
    click(probe.hwnd, *target)
    wait_readout(probe, 'custom', expanded=False, changes=2)
    eventually(lambda: button(probe, 'custom')['expanded'] == 'Collapsed',
               'custom header did not expose Collapsed', interval=0.04)
    time.sleep(0.7)

    # Initially open collapses on activation and comes back.
    _, (ox, oy, ow, oh) = local_bounds(probe, 'open')
    open_target = (ox + ow // 2, oy + geom['header_h'] // 2)
    click(probe.hwnd, *open_target)
    wait_readout(probe, 'open', expanded=False, changes=1)
    wait_bounds_height(probe, 'open', geom['header_h'], tolerance=3)
    time.sleep(0.75)
    click(probe.hwnd, *open_target)
    wait_readout(probe, 'open', expanded=True, changes=2)
    eventually(lambda: local_bounds(probe, 'open')[1][3] >= oh - 3,
               'initially open did not return', interval=0.04)
    time.sleep(0.75)


def check_nested_keyboard(probe, spec):
    outer = named_button(probe, 'Outer Expander')
    inner = named_button(probe, 'Inner Expander')
    assert outer['expanded'] == 'Expanded', 'nested Outer should start expanded'
    assert inner['expanded'] == 'Collapsed', 'nested Inner should start collapsed'
    assert named_readout(probe, 'Outer Expander') == (True, 0)
    assert named_readout(probe, 'Inner Expander') == (False, 0)

    for _ in range(40):
        if named_button(probe, 'Inner Expander')['focused']:
            break
        tab_key(probe.hwnd)
        time.sleep(0.06)
    eventually(lambda: named_button(probe, 'Inner Expander')['focused'],
               'nested Inner never took focus', interval=0.04)
    assert not named_button(probe, 'Outer Expander')['focused'], (
        'nested Outer stayed focused while Inner had focus')

    # Space and Enter belong to the focused Inner Expander; the Outer receives
    # the same keys along the ancestor path and must leave its state alone.
    key_down(probe.hwnd, 0x20)
    time.sleep(0.08)
    key_up(probe.hwnd, 0x20)
    wait_named_readout(probe, 'Inner Expander', True, 1)
    assert named_readout(probe, 'Outer Expander') == (True, 0), (
        'Space on nested Inner changed the Outer Expander')
    time.sleep(0.55)
    key_down(probe.hwnd, 0x0D)
    time.sleep(0.08)
    key_up(probe.hwnd, 0x0D)
    wait_named_readout(probe, 'Inner Expander', False, 2)
    assert named_readout(probe, 'Outer Expander') == (True, 0), (
        'Enter on nested Inner changed the Outer Expander')
    assert named_button(probe, 'Outer Expander')['expanded'] == 'Expanded', (
        f'{spec.key}: Outer Expander collapsed from nested keyboard input')
    time.sleep(0.55)


def light_case(probe):
    spec = SPECS['light']
    reader = Reader(probe.hwnd)
    _SCALES[reader.hwnd] = probe.scale
    try:
        geom = check_static(probe, reader, spec)
        press_check(probe, reader, spec, geom)
        geom['basic_card_h'] = measure_basic(probe, spec)
        measure_basic_motion(probe, reader, spec, geom, 'expand')
        measure_basic_motion(probe, reader, spec, geom, 'collapse')
        probe.capture('light-basic-collapsed')
        assert readout(probe, 'basic') == (False, 4), (
            f'pointer paths changed count {readout(probe, "basic")}')
        check_keyboard_and_actions(probe, spec, geom)
        check_interruption(probe, spec, geom)
        # Interruption left Basic collapsed after 14 changes; its chevron has
        # settled back to the down pose.
        probe.capture('light-basic-final')
        check_disabled(probe, reader, spec, geom)
        check_custom_and_open(probe, spec, geom)
        check_nested_keyboard(probe, spec)
        probe.capture('light-interactions')
    finally:
        reader.close()


def appearance_case(probe, key):
    spec = SPECS[key]
    reader = Reader(probe.hwnd)
    _SCALES[reader.hwnd] = probe.scale
    try:
        geom = check_static(probe, reader, spec)
        press_check(probe, reader, spec, geom)
        geom['basic_card_h'] = measure_basic(probe, spec)
        measure_basic_motion(probe, reader, spec, geom, 'expand')
        measure_basic_motion(probe, reader, spec, geom, 'collapse')
        assert readout(probe, 'basic') == (False, 4), readout(probe, 'basic')
        probe.capture(f'{key}-basic-collapsed')
        # One UIA round trip in each direction confirms the state with the theme.
        uia(probe, 'expand Basic Expander')
        wait_readout(probe, 'basic', expanded=True, changes=5)
        eventually(lambda: button(probe, 'basic')['expanded'] == 'Expanded',
                   f'{key}: UIA expand', interval=0.04)
        time.sleep(0.6)
        uia(probe, 'collapse Basic Expander')
        wait_readout(probe, 'basic', expanded=False, changes=6)
    finally:
        reader.close()


def dark_case(probe):
    appearance_case(probe, 'dark')


def contrast_case(probe):
    appearance_case(probe, 'contrast')


def up_case(probe):
    spec = SPECS['light']
    scale = probe.scale
    reader = Reader(probe.hwnd)
    _SCALES[reader.hwnd] = probe.scale
    try:
        geom = check_static(probe, reader, spec)
        lx, ly, width, header_h = geom['rects']['up']
        _, (_, _, _, _) = local_bounds(probe, 'up')
        # Measure Up's card height through UIA; collapse again before motion.
        uia(probe, 'expand Up Expander')
        wait_readout(probe, 'up', expanded=True, changes=1)
        eventually(lambda: local_bounds(probe, 'up')[1][3] > header_h + 10,
                   'Up did not expand via UIA', interval=0.04)
        expanded_h = local_bounds(probe, 'up')[1][3]
        card_h = expanded_h - header_h
        assert card_h > round(48 * scale), f'Up card height {card_h}'
        time.sleep(0.75)
        uia(probe, 'collapse Up Expander')
        wait_readout(probe, 'up', expanded=False, changes=2)
        wait_bounds_height(probe, 'up', header_h, tolerance=3)
        time.sleep(0.75)
        # Check the expanded layout from UIA-expanded pixels before collapse:
        # expand through pointer and inspect the final Up arrangement.
        box_down = chevron_rect(lx, ly, width, header_h, scale, spec.border_px)
        baseline = reader.grab()
        start_crop = reader.crop(baseline, box_down)

        def measure_expand(buf):
            layout = up_layout_expanded(reader, buf, spec, lx, ly, width, card_h, scale)
            row = (card_top_row(reader, buf, spec, lx, width, ly, card_h, scale)
                   if layout else None)
            header_top = ly + card_h if layout else ly
            crop_rect = chevron_rect(lx, header_top, width, header_h, scale, spec.border_px)
            return {'layout': layout, 'row': row, 'crop': reader.crop(buf, crop_rect)}

        click(probe.hwnd, lx + width // 2, ly + header_h // 2)
        frames = sample(probe, reader, 900.0, measure_expand)
        slide = []
        chevron = []
        for elapsed, frame in frames:
            chevron.append((elapsed, frame['crop']))
            if not frame['layout']:
                continue
            row = frame['row']
            progress = 0.0 if row is None else (ly + card_h - row) / card_h
            slide.append((elapsed, max(0.0, min(1.0, progress))))
        summary = analyze_slide('up-expand', slide, EXPAND_CURVE, EXPAND_MS, 4)
        chevron_summary = analyze_chevron('up-expand', chevron, start_crop)
        summary['chevron'] = chevron_summary
        probe.out.joinpath('up-expand-trace.json').write_text(
            json.dumps({'summary': summary,
                        'frames': [{'ms': round(ms, 1), 'layout': f['layout'], 'row': f['row']}
                                   for ms, f in frames]}, indent=2) + '\n', encoding='utf-8')
        print(f'up expand: offset={summary["offset_ms"]}ms rms={summary["rms"]} '
              f'chevron {chevron_summary}', flush=True)

        # Final Up expanded pixels: content above, header below.
        assert readout(probe, 'up') == (True, 3), f'up changes {readout(probe, "up")}'
        eventually(lambda: local_bounds(probe, 'up')[1][3] >= header_h + card_h - 3,
                   'Up did not stay expanded', interval=0.05)
        time.sleep(0.35)
        buf = reader.grab()
        probe.capture('up-expanded')
        header_top = ly + card_h
        up_fill = reader.rgb(buf, lx + spec.border_px + round(6 * scale),
                             ly + round(8 * scale))
        assert near(up_fill, spec.content_fill, 2), (
            f'Up expanded content fill {up_fill}')
        assert near(header_fill_pixel(reader, buf, lx, header_top, spec), spec.header_fill), (
            'Up expanded header fill')
        corner = round(4 * scale)
        assert near(reader.rgb(buf, lx, ly), spec.canvas), 'Up card top-left corner'
        assert near(reader.rgb(buf, lx + corner, ly), spec.content_border), 'Up card top border'
        assert near(reader.rgb(buf, lx, header_top), spec.header_border), (
            'Up header top-left corner must be square')
        assert near(reader.rgb(buf, lx, ly + header_h + card_h - 1), spec.canvas), (
            'Up header bottom-left corner must round')
        assert near(reader.rgb(buf, lx + corner, ly + header_h + card_h - 1),
                    spec.header_border), 'Up header bottom border'
        assert near(reader.rgb(buf, lx + width // 2, ly + card_h - 1), spec.content_fill), (
            'Up content card must not draw a bottom border')
        # The chevron moved with the header into the expanded (down) pose.
        expanded_crop = reader.crop(
            buf, chevron_rect(lx, header_top, width, header_h, scale, spec.border_px))
        assert crop_distance(expanded_crop, flip_vertical(start_crop)) <= 1.5, (
            'Up expanded chevron should point down')

        # Collapse: 167 ms slide, then a short hold before hiding at 200 ms.
        start_crop = expanded_crop
        baseline = reader.grab()
        click(probe.hwnd, lx + width // 2, header_top + header_h // 2)

        def measure_collapse(buf):
            layout = up_layout_expanded(reader, buf, spec, lx, ly, width, card_h, scale)
            row = (card_top_row(reader, buf, spec, lx, width, ly, card_h, scale)
                   if layout else None)
            header_top_now = ly + card_h if layout else ly
            crop_rect = chevron_rect(lx, header_top_now, width, header_h, scale, spec.border_px)
            return {'layout': layout, 'row': row, 'crop': reader.crop(buf, crop_rect)}

        frames = sample(probe, reader, 900.0, measure_collapse)
        slide = []
        chevron = []
        hide_ms = None
        for elapsed, frame in frames:
            chevron.append((elapsed, frame['crop']))
            if frame['layout']:
                row = frame['row']
                if row is not None:
                    progress = (row - ly) / card_h
                    slide.append((elapsed, max(0.0, min(1.0, progress))))
            elif hide_ms is None:
                hide_ms = elapsed
        assert hide_ms is not None, 'Up collapse never hid the content'
        summary = analyze_slide('up-collapse', slide, COLLAPSE_CURVE, COLLAPSE_MS, 3)
        summary['hide_ms'] = round(hide_ms, 1)
        assert abs(hide_ms - (summary['offset_ms'] + COLLAPSE_UP_HIDE_MS)) <= 80.0, (
            f'Up collapse hid at {hide_ms:.1f}ms, offset {summary["offset_ms"]}: '
            f'expected the 200ms Visibility keyframe')
        assert hide_ms - (summary['offset_ms'] + COLLAPSE_MS) >= 10.0, (
            f'Up collapse hid at {hide_ms:.1f}ms with offset {summary["offset_ms"]}: '
            'the 167 ms slide must finish before the 200 ms hide')
        chevron_summary = analyze_chevron('up-collapse', chevron, start_crop)
        summary['chevron'] = chevron_summary
        probe.out.joinpath('up-collapse-trace.json').write_text(
            json.dumps({'summary': summary,
                        'frames': [{'ms': round(ms, 1), 'layout': f['layout'], 'row': f['row']}
                                   for ms, f in frames]}, indent=2) + '\n', encoding='utf-8')
        print(f'up collapse: offset={summary["offset_ms"]}ms rms={summary["rms"]} '
              f'hid={hide_ms:.1f}ms chevron {chevron_summary}', flush=True)
        wait_readout(probe, 'up', expanded=False, changes=4)
        wait_bounds_height(probe, 'up', header_h, tolerance=3)
        time.sleep(0.7)
        buf = reader.grab()
        probe.capture('up-collapsed')
        assert near(header_fill_pixel(reader, buf, lx, ly, spec), spec.header_fill), (
            'Up collapsed header fill')
        assert near(reader.rgb(buf, lx, ly + header_h // 2), spec.header_border, 3), (
            'Up collapsed header left border')
    finally:
        reader.close()


def reduced_case(probe):
    spec = SPECS['light']
    scale = probe.scale
    reader = Reader(probe.hwnd)
    _SCALES[reader.hwnd] = probe.scale
    try:
        geom = check_static(probe, reader, spec)
        lx, ly, width, header_h = geom['rects']['basic']
        # Measure the content height without animation (reduce motion snaps).
        uia(probe, 'expand Basic Expander')
        wait_readout(probe, 'basic', expanded=True, changes=1)
        eventually(lambda: local_bounds(probe, 'basic')[1][3] > header_h + 10,
                   'reduced: Basic did not expand', interval=0.04)
        expanded_h = local_bounds(probe, 'basic')[1][3]
        card_h = expanded_h - header_h
        time.sleep(0.12)
        uia(probe, 'collapse Basic Expander')
        wait_readout(probe, 'basic', expanded=False, changes=2)
        wait_bounds_height(probe, 'basic', header_h, tolerance=3)
        time.sleep(0.12)

        content_top = ly + header_h
        final_bottom = content_top + card_h - 1
        box = chevron_rect(lx, ly, width, header_h, scale, spec.border_px)
        baseline = reader.grab()
        down_crop = reader.crop(baseline, box)
        up_crop = flip_vertical(down_crop)

        def measure(buf):
            layout = layout_expanded(reader, buf, spec, lx, width,
                                     geom['rects']['up'][1], card_h, scale)
            row = (card_bottom_row(reader, buf, spec, lx, width, content_top, card_h, scale)
                   if layout else None)
            return layout, row, reader.crop(buf, box)

        click(probe.hwnd, lx + width // 2, ly + header_h // 2)
        frames = sample(probe, reader, 320.0, measure)
        seen_expanded = False
        for elapsed, (layout, row, crop) in frames:
            if layout:
                seen_expanded = True
                assert row is not None and abs(row - final_bottom) <= 1, (
                    f'reduced expand moved the card to row {row}, expected {final_bottom} '
                    f'at {elapsed:.1f}ms')
                assert crop_distance(crop, up_crop) <= 1.5, (
                    f'reduced expand chevron not at expanded pose at {elapsed:.1f}ms')
            else:
                assert crop_distance(crop, down_crop) <= 1.5, (
                    'reduced expand chevron outside its two canonical poses')
        assert seen_expanded, 'reduced expand never reached the final state'
        wait_readout(probe, 'basic', expanded=True, changes=3)
        assert readout(probe, 'basic') == (True, 3)

        baseline = reader.grab()
        click(probe.hwnd, lx + width // 2, ly + header_h // 2)
        frames = sample(probe, reader, 320.0, measure)
        seen_collapsed = False
        for elapsed, (layout, row, crop) in frames:
            if not layout:
                seen_collapsed = True
                assert crop_distance(crop, down_crop) <= 1.5, (
                    'reduced collapse chevron outside canonical poses')
            else:
                # While still painted expanded, the card stays at rest.
                assert row is None or abs(row - final_bottom) <= 1, (
                    f'reduced collapse moved the card to row {row} at {elapsed:.1f}ms')
                assert crop_distance(crop, up_crop) <= 1.5, (
                    'reduced collapse chevron animated before collapsing')
        assert seen_collapsed, 'reduced collapse never hid the content'
        wait_readout(probe, 'basic', expanded=False, changes=4)
        time.sleep(0.15)
        probe.capture('reduced-basic-collapsed')

        # Up reduced: header jumps to its expanded position on the same frame
        # and the card is immediately at rest (no intermediate rows).
        ulx, uly, uw, uh = geom['rects']['up']
        _, (_, _, _, _) = local_bounds(probe, 'up')
        uia(probe, 'expand Up Expander')
        wait_readout(probe, 'up', expanded=True, changes=1)
        eventually(lambda: local_bounds(probe, 'up')[1][3] > uh + 10,
                   'reduced: Up did not expand', interval=0.04)
        up_card_h = local_bounds(probe, 'up')[1][3] - uh
        time.sleep(0.12)
        uia(probe, 'collapse Up Expander')
        wait_readout(probe, 'up', expanded=False, changes=2)
        wait_bounds_height(probe, 'up', uh, tolerance=3)
        time.sleep(0.12)

        def measure_up(buf):
            layout = up_layout_expanded(reader, buf, spec, ulx, uly, uw, up_card_h, scale)
            row = (card_top_row(reader, buf, spec, ulx, uw, uly, up_card_h, scale)
                   if layout else None)
            header_top = uly + up_card_h if layout else uly
            rect = chevron_rect(ulx, header_top, uw, uh, scale, spec.border_px)
            return layout, row, reader.crop(buf, rect)

        up_down = reader.crop(reader.grab(), chevron_rect(ulx, uly, uw, uh, scale, spec.border_px))
        click(probe.hwnd, ulx + uw // 2, uly + uh // 2)
        frames = sample(probe, reader, 320.0, measure_up)
        seen = False
        for elapsed, (layout, row, crop) in frames:
            if layout:
                seen = True
                assert row is not None and abs(row - uly) <= 1, (
                    f'reduced Up expand card row {row} at {elapsed:.1f}ms')
                assert crop_distance(crop, flip_vertical(up_down)) <= 1.5, (
                    'reduced Up expand chevron not at expanded pose')
            else:
                assert crop_distance(crop, up_down) <= 1.5, (
                    'reduced Up expand chevron outside canonical poses')
        assert seen, 'reduced Up expand never reached the final state'
        wait_readout(probe, 'up', expanded=True, changes=3)
        uia(probe, 'collapse Up Expander')
        wait_readout(probe, 'up', expanded=False, changes=4)
        time.sleep(0.15)
    finally:
        reader.close()


CASES = {
    'light': light_case,
    'dark': dark_case,
    'high-contrast-preview': contrast_case,
    'reduced-motion': reduced_case,
    'up': up_case,
}

EXTRA_FLAGS = {
    case: ['--headless']
    for case in ('light', 'dark', 'high-contrast-preview', 'reduced-motion', 'up')
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    enable_hidden_desktop()
    run('expander', check, cases=tuple(CASES), extra_flags=EXTRA_FLAGS)
