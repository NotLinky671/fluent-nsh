"""Exercise the standalone TextBlock specimen in its native window.

The TextBlock is static text: it has no pointer, keyboard or focus states and
no animation to sample. The probe therefore reads the text the user sees — the
UI Automation name, role and bounds, and the painted pixels — and checks:

* every sample is a non-focusable, enabled `Text` node whose UIA name is the
  complete string, never the visually shortened (trimmed) one;
* the ten typography roles: single-line heights scale with the style's
  FontSize relative to the Body sample, and the default ink is the theme ink;
* wrapping and trimming: NoWrap stays one line high, Wrap with MaxLines 2 is
  two lines high; an ellipsis reaches further right than clipping the same
  string; WrapWholeWords with MaxLines 1 is one line; the named Body style
  wraps and an unlimited wrap shows every line;
* LineHeight 32 DIP makes the same two-line paragraph taller than its natural
  two-line rendering (2 x 32 DIP), and CharacterSpacing 200 widens the same
  string at 24 DIP;
* NORMAL, SEMIBOLD and BOLD of one string differ in ink density; italic and
  the Consolas FontFamily paint text; the accent text core is the theme accent;
  Padding shows as the difference between the text bounds and the painted ink;
* Left / Center / Right / Justify place the wrapped lines differently;
* the reactive sample: expanding it changes the text, font size and foreground
  color at once. Every frame sampled around the click is either the complete
  old rendering or the complete new one - no intermediate frame exists, in
  normal and in `--reduced-motion` runs alike;
* selection: dragging over the selectable text paints the custom warm highlight,
  dragging over a non-selectable block does not;
* light, dark and `--high-contrast-preview` colours.

Run `python scripts/windows/smoke_text_block.py` from the repository root; the
probe builds the showcase target itself unless `--exe` points at a prebuilt one.
"""

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

from smoke_windows import ROOT, capture, click, helpers, named, post, specimen, u
from specimen_cli import read_tree

TEXT = 'ControlType.Text'
CHECK = 'CheckBox'

WEIGHT_SAMPLE = 'The quick brown fox jumps over the lazy dog'
SPACING_SAMPLE = 'Spaced text'
LINE_HEIGHT_SAMPLE = (
    'A wrapped sentence inside a narrow column that occupies two lines.'
)
LONG_ONE = (
    'The quick brown fox jumps over the lazy dog and then keeps on running '
    'past the edge of the window'
)
LONG_TWO = (
    'A much longer paragraph that is meant to occupy at least three lines '
    'inside a narrow three hundred DIP column so its second line can be seen '
    'to end cleanly when the maximum line count is two'
)

# (label, FontSize, sample) in the order the specimen lays them out.
ROLES = [
    ('Default', 14.0, 'TextBlock default · 14 DIP Regular'),
    ('Caption', 12.0, 'Caption · 12 DIP Regular'),
    ('Body', 14.0, 'Body · 14 DIP Regular'),
    ('BodyStrong', 14.0, 'Body Strong · 14 DIP Semibold'),
    ('BodyLarge', 18.0, 'Body Large · 18 DIP Regular'),
    ('BodyLargeStrong', 18.0, 'Body Large Strong · 18 DIP Semibold'),
    ('Subtitle', 20.0, 'Subtitle · 20 DIP Semibold'),
    ('Title', 28.0, 'Title · 28 DIP Semibold'),
    ('TitleLarge', 40.0, 'Title Large · 40 DIP Semibold'),
    ('Display', 68.0, 'Display · 68 DIP Semibold'),
]

WRAP_ELLIPSIS = 'Wrap max-2 ellipsis: ' + LONG_TWO
WRAP_CLIP = 'Wrap max-2 clip: ' + LONG_TWO
WRAP_UNLIMITED = 'Wrap unlimited: ' + LONG_TWO
BODY_STYLE = 'Body style wraps: ' + LONG_TWO
WHOLE_WORDS = 'WrapWholeWords max-1 ellipsis: ' + LONG_ONE
NOWRAP_ELLIPSIS = 'NoWrap ellipsis: ' + LONG_ONE
NOWRAP_CLIP = 'NoWrap clip: ' + LONG_ONE

ITALIC_SAMPLE = 'Italic semibold text'
CONSOLAS_SAMPLE = 'Consolas monospace 16'
ACCENT_SAMPLE = 'Accent text'
PADDED_SAMPLE = 'Padded text'
SELECTABLE = 'Selectable text: drag across this sentence to copy it'
EXPLICIT_LINES = 'First explicit line\nSecond explicit line\nThird explicit line'
STYLE_RESET_SAMPLE = 'Style reset upright: llllllllllllllllllllllllll'
GROUP_SELECTABLE = 'Group selection · enabled block'
GROUP_EXCLUDED = 'Group selection · disabled block'

LEFT = ('Left aligned text inside a fixed-width column that wraps onto '
        'another line')
CENTER = ('Centered text inside a fixed-width column that wraps onto '
          'another line')
RIGHT = ('Right aligned text inside a fixed-width column that wraps onto '
         'another line')
JUSTIFY = ('Justified text inside a fixed-width column that wraps onto '
           'another line')
ALIGNMENTS = [('left', LEFT), ('center', CENTER), ('right', RIGHT),
              ('justify', JUSTIFY)]

REACTIVE_STANDARD = 'Reactive text · standard state'
REACTIVE_EXPANDED = 'Reactive text · expanded state'
EXPAND = 'Expand text'

PALETTES = {
    'light': {'canvas': (243, 243, 243), 'ink': (26, 26, 26),
              'accent': (0, 103, 192)},
    'dark': {'canvas': (32, 32, 32), 'ink': (255, 255, 255),
             'accent': (76, 194, 255)},
    'contrast': {'canvas': (0, 0, 0), 'ink': (255, 255, 255),
                 'accent': (255, 255, 0)},
}

REPORT = []


def report(line):
    REPORT.append(line)
    print(line, flush=True)


# --------------------------------------------------------------------------
# UI Automation and scrolling
# --------------------------------------------------------------------------

def client(probe):
    ox, oy = helpers.client_origin(probe.hwnd)
    width, height = helpers.client_size(probe.hwnd)
    return ox, oy, width, height


def local_box(probe, node):
    ox, oy, _, _ = client(probe)
    x, y, width, height = node['bounds']
    return x - ox, y - oy, width, height


def inside(probe, node, margin=0):
    ox, oy, cw, ch = client(probe)
    x, y, width, height = node['bounds']
    return (x >= ox + margin and y >= oy + margin
            and x + width <= ox + cw - margin
            and y + height <= oy + ch - margin)


def full_tree(probe, timeout=3.0):
    """A populated UIA snapshot; enumeration can transiently be partial."""
    deadline = time.monotonic() + timeout
    tree = read_tree(probe)
    while time.monotonic() < deadline:
        if tree is not None and any(n['role'] == TEXT for n in tree):
            return tree
        time.sleep(0.05)
        tree = read_tree(probe)
    assert tree is not None, 'UI Automation tree unavailable'

    return tree


def names(probe, name, role='Text'):
    return named(full_tree(probe), name, role)


def sorted_names(probe, name, role='Text'):
    return sorted(names(probe, name, role), key=lambda n: n['bounds'][1])


def wheel(probe, notches):
    """Scroll the page: positive notches move down the document, negative up.

    The wheel messages are posted to the probe's own window with the client
    centre as their screen point; the real cursor is never moved, so the
    user's mouse keeps working while the probe runs.
    """
    ox, oy, cw, ch = client(probe)
    x, y = ox + cw // 2, oy + ch // 2
    point = (x & 0xFFFF) | ((y & 0xFFFF) << 16)
    delta = -120 if notches > 0 else 120
    for _ in range(abs(notches)):
        post(probe.hwnd, 0x020A, (delta & 0xFFFF) << 16, point)
        time.sleep(0.015)
    time.sleep(0.2)


def scroll_top(probe):
    wheel(probe, -40)


def check_text_node(probe, node):
    name = node['name']
    assert node['enabled'], f'text {name!r} is disabled'
    assert node.get('focusable') is False, f'read-only text {name!r} claims to be focusable'
    assert node.get('focused') is False, f'text {name!r} holds focus'
    assert node['bounds'][2] > 0 and node['bounds'][3] > 0, f'text {name!r} has no layout box'


def reveal(probe, name, count=1, role='Text'):
    """Scroll from the top until `count` nodes with this name sit in the client area.

    A wheel notch glides for 150 ms and the scroll position can be disturbed
    while the probe is between reads (the desktop is shared).  Counting
    notches blindly would then step over the target, so each pass steers by
    the wanted node's own UIA bounds: one notch moves the page by 48 DIP.
    """
    scroll_top(probe)
    step = 48.0 * probe.scale

    def ready(found):
        return len(found) >= count and all(inside(probe, n, 1) for n in found[:count])

    # A wheel notch glides for about 150 ms. Steer only from a reading that two
    # consecutive UIA snapshots agree on: a reading taken mid-glide can name a
    # position the page has already left, and steering from it sends the next
    # burst the wrong way. Steering is also capped per burst, so a stale reading
    # can never fling the page across the viewport in one go.
    previous = None
    for attempt in range(90):
        tree = read_tree(probe)
        if tree is None:
            previous = None
            time.sleep(0.05)
            continue
        found = sorted(named(tree, name, role), key=lambda n: n['bounds'][1])[:count]
        position = [node['bounds'] for node in found]
        if position != previous:
            previous = position
            time.sleep(0.05)
            continue
        if ready(found):
            for node in found:
                if node['role'] == TEXT:
                    check_text_node(probe, node)
            return found
        ox, oy, _, ch = client(probe)
        notches = 0
        target = next((n for n in found if not inside(probe, n, 1)), None)
        if target is not None:
            x, y, w, h = target['bounds']
            if y < oy + 1:
                notches = -min(12, max(1, round((oy + 4 - y) / step)))
            elif y + h > oy + ch - 1:
                notches = min(12, max(1, round((y + h - (oy + ch - 4)) / step)))
        # An empty or already-inside reading that is still not `ready` means
        # this scroll position exposes fewer instances than wanted: page down.
        wheel(probe, notches or 2)
        previous = None
    raise AssertionError(f'could not scroll {count} × {name!r} into view')


def reveal_adjacent(probe, first, second, role='Text'):
    """Reveal `first`, then nudge the page until `second` (right below it) is
    inside the client area too.  Both nodes come from the same settled tree."""
    reveal(probe, first, role=role)
    for notches in (0, 1, 1, 1, 1, 1, 1):
        if notches:
            wheel(probe, notches)
        time.sleep(0.25)
        tree = read_tree(probe)
        if tree is None:
            continue
        one = named(tree, first, role)
        two = named(tree, second, role)
        if one and two and inside(probe, one[0], 1) and inside(probe, two[0], 1):
            return one[0], two[0]
    raise AssertionError(f'could not bring {second!r} next to {first!r} into view')


def check_tree(probe):
    """Every sample is a non-empty enabled non-focusable UIA Text node.

    The accessibility tree only exposes the part of the page near the viewport,
    so walk the page from the top and collect the nodes seen on the way.
    Enumeration can transiently return a partial tree, so a walk that stops
    producing new samples before the page bottom is repeated once from the top
    instead of being reported as missing samples.
    """
    expected = {sample: 1 for _, _, sample in ROLES}
    expected.update({
        NOWRAP_ELLIPSIS: 1, NOWRAP_CLIP: 1, WRAP_ELLIPSIS: 1, WRAP_CLIP: 1,
        WRAP_UNLIMITED: 1, BODY_STYLE: 1, WHOLE_WORDS: 1, LINE_HEIGHT_SAMPLE: 2,
        EXPLICIT_LINES: 3, STYLE_RESET_SAMPLE: 2, GROUP_SELECTABLE: 1,
        GROUP_EXCLUDED: 1,
        WEIGHT_SAMPLE: 3, ITALIC_SAMPLE: 1, SPACING_SAMPLE: 2,
        CONSOLAS_SAMPLE: 1, ACCENT_SAMPLE: 1, PADDED_SAMPLE: 1, SELECTABLE: 1,
        LEFT: 1, CENTER: 1, RIGHT: 1, JUSTIFY: 1, REACTIVE_STANDARD: 1,
    })
    for _ in range(3):
        scroll_top(probe)
        seen = {}
        boxes = {}
        last = None
        for _ in range(80):
            tree = full_tree(probe)
            texts = [n for n in tree if n['role'] == TEXT]
            assert texts, 'no Text nodes in the UIA tree'
            for node in texts:
                check_text_node(probe, node)
                assert node['name'], 'a Text node has no name'
            here = {}
            for node in texts:
                here[node['name']] = here.get(node['name'], 0) + 1
            for name, count in here.items():
                seen[name] = max(seen.get(name, 0), count)
            for box in tree:
                if box['role'] == 'ControlType.CheckBox':
                    boxes[box['name']] = boxes.get(box['name'], False) or box['enabled']
            signature = sorted((n['name'], tuple(n['bounds'])) for n in texts)
            if signature == last:
                # Require the still page to be observed twice with a real pause
                # before accepting it as the bottom of the document.
                time.sleep(0.3)
                signature = sorted((n['name'], tuple(n['bounds']))
                                   for n in full_tree(probe) if n['role'] == TEXT)
                if signature == last:
                    break
                continue
            last = signature
            wheel(probe, 2)
        missing = [name for name, count in expected.items()
                   if seen.get(name, 0) < count]
        if not missing:
            break
    else:
        name = missing[0]
        assert seen.get(name, 0) >= expected[name], (
            f'{name!r} appeared at most {seen.get(name, 0)} times as a Text node, '
            f'expected {expected[name]}')
    assert REACTIVE_EXPANDED not in seen, 'the reactive block already shows its expanded text'
    assert boxes.get(EXPAND), 'the Expand text CheckBox is missing or disabled'
    report(f'[tree] {len(seen)} distinct Text names while scrolling, all enabled and '
           f'not focusable; {len(expected)} sample names complete')


# --------------------------------------------------------------------------
# Pixels
# --------------------------------------------------------------------------

def lum(pixel):
    return 0.299 * pixel[0] + 0.587 * pixel[1] + 0.114 * pixel[2]


def crop(image, box):
    x, y, width, height = box
    assert x >= 0 and y >= 0 and x + width <= image.width and y + height <= image.height, (
        f'crop {box} outside {image.size}')
    return image.crop((x, y, x + width, y + height))


def ink_columns(cropped, background, threshold=60.0):
    """Ink pixels per column: anything whose luminance departs from the page."""
    width, height = cropped.size
    px = cropped.load()
    page = lum(background)
    cols = [0] * width
    for y in range(height):
        for x in range(width):
            if abs(lum(px[x, y]) - page) > threshold:
                cols[x] += 1
    return cols


def ink_rows(cropped, background, threshold=60.0):
    width, height = cropped.size
    px = cropped.load()
    page = lum(background)
    rows = []
    for y in range(height):
        rows.append(any(abs(lum(px[x, y]) - page) > threshold for x in range(width)))
    return rows


def right_stem_lean(cropped, background):
    """Least-squares slant of the rightmost ink edge: pixels right per pixel
    down, positive when the top of the stroke leans right (italic).

    STYLE_RESET_SAMPLE ends in a long run of lowercase 'l' stems.  Only rows
    whose rightmost ink reaches the last 8% of the painted width can be the
    last stem: descender rows (y, p, g) have no ink there.  On an upright face
    that edge is vertical (slope 0); on an italic face it slants right toward
    the top (slope about tan of the italic angle).
    """
    width, height = cropped.size
    px = cropped.load()
    page = lum(background)
    rows = []
    for y in range(height):
        xs = [x for x in range(width) if abs(lum(px[x, y]) - page) > 60.0]
        if xs:
            rows.append((y, max(xs)))
    if not rows:
        return None
    rightmost_x = max(x for _, x in rows)
    limit = rightmost_x - max(2, round(0.08 * width))
    stems = [(y, x) for y, x in rows if x >= limit]
    if len(stems) < 6:
        return None
    n = len(stems)
    mean_y = sum(y for y, _ in stems) / n
    mean_x = sum(x for _, x in stems) / n
    variance_y = sum((y - mean_y) ** 2 for y, _ in stems)
    if variance_y == 0:
        return None
    slope = (sum((y - mean_y) * (x - mean_x) for y, x in stems) / variance_y)
    return -slope


def spans(flags):
    """Contiguous runs of True, merging gaps of one pixel (glyph internals)."""
    runs = []
    start = None
    for i, flag in enumerate(flags):
        if flag and start is None:
            start = i
        elif not flag and start is not None:
            runs.append([start, i])
            start = None
    if start is not None:
        runs.append([start, len(flags)])
    merged = []
    for run in runs:
        if merged and run[0] - merged[-1][1] <= 1:
            merged[-1][1] = run[1]
        else:
            merged.append(run)
    return [tuple(r) for r in merged]


def rightmost(cols):
    return max((i for i, n in enumerate(cols) if n), default=-1)


def leftmost(cols):
    return min((i for i, n in enumerate(cols) if n), default=-1)


def core_color(cropped, background):
    """The painted core: the pixel furthest from the page colour."""
    bg = background
    best, distance = None, -1.0
    for pixel in cropped.getdata():
        d = ((pixel[0] - bg[0]) ** 2 + (pixel[1] - bg[1]) ** 2
             + (pixel[2] - bg[2]) ** 2)
        if d > distance:
            best, distance = pixel, d
    return best


def close(a, b, tolerance):
    return all(abs(a[i] - b[i]) <= tolerance for i in range(3))


def frame(probe):
    return capture(probe.hwnd, output_size=None)


def node_crop(probe, node, background):
    cropped = crop(frame(probe), local_box(probe, node))
    cols = ink_columns(cropped, background)
    return cropped, cols


# --------------------------------------------------------------------------
# Typography roles
# --------------------------------------------------------------------------

def check_roles(probe, theme, state):
    palette = PALETTES[theme]
    background = palette['canvas']
    heights, widths = {}, {}
    for label, size, sample in ROLES:
        node = reveal(probe, sample)[0]
        _, _, width, height = node['bounds']
        heights[label], widths[label] = height, width
        if label == 'Default':
            cropped, cols = node_crop(probe, node, background)
            painted = core_color(cropped, background)
            assert close(painted, palette['ink'], 10), (
                f'{theme}: TextBlock default ink is {painted}, expected {palette["ink"]}')
            assert rightmost(cols) > width * 0.5, (
                f'{theme}: the default role paints almost no ink: {rightmost(cols)} of {width}')

    body = heights['Body']
    for label, size, _ in ROLES:
        expected = body * size / 14.0
        assert abs(heights[label] - expected) <= 0.10 * expected, (
            f'{theme}: {label} ({size} DIP) is {heights[label]} px tall against '
            f'{body} px for Body (expected {expected:.1f})')
    assert widths['Display'] > 2.0 * widths['Title'] > widths['Body'] * 1.5, (
        f'{theme}: role widths do not grow with FontSize: {widths}')
    state['one_line'] = body
    report(f'[{theme}] roles  heights(px)={heights}')
    report(f'[{theme}] roles  widths(px)={widths}')


# --------------------------------------------------------------------------
# Wrapping, trimming and line spacing
# --------------------------------------------------------------------------

def measure(probe, node, background):
    cropped, cols = node_crop(probe, node, background)
    return {'cropped': cropped, 'cols': cols, 'w': node['bounds'][2],
            'h': node['bounds'][3], 'right': rightmost(cols), 'ink': sum(cols)}


def ends_with_ellipsis(measured, background, scale, line_height):
    """True when the final glyph of the last line is a tiny ellipsis mark.

    Ink runs are projected over the whole block, so for wrapped text the last
    run may also contain strokes of the glyph before the ellipsis; only the
    bottom line band is considered. Letters in that band are 10+ px tall at
    1.5x, while the ellipsis dots measure 2-3 px.
    """
    runs = spans([count > 0 for count in measured['cols']])
    if not runs:
        return False
    start, stop = runs[-1]
    cropped = measured['cropped']
    pixels = cropped.load()
    page = lum(background)
    top = max(0, cropped.size[1] - int(round(line_height)))
    rows = [y for y in range(top, cropped.size[1])
            if any(abs(lum(pixels[x, y]) - page) > 60 for x in range(start, stop))]
    if not rows:
        return False
    extent = rows[-1] - rows[0] + 1
    return extent <= max(4, round(4 * scale)) and stop - start <= round(10 * scale)


def check_wrapping(probe, theme, state):
    palette = PALETTES[theme]
    background = palette['canvas']
    scale = probe.scale
    one_line = state['one_line']
    column = round(340 * scale) + 1

    ell_nowrap = measure(probe, reveal(probe, NOWRAP_ELLIPSIS)[0], background)
    clip_nowrap = measure(probe, reveal(probe, NOWRAP_CLIP)[0], background)
    assert ell_nowrap['h'] <= 1.25 * one_line and clip_nowrap['h'] <= 1.25 * one_line, (
        f'{theme}: NoWrap blocks are not single-line tall: {ell_nowrap["h"]}, '
        f'{clip_nowrap["h"]} against one line {one_line}')
    assert ell_nowrap['w'] <= column and clip_nowrap['w'] <= column, (
        f'{theme}: NoWrap blocks overflow the 340 DIP column: {ell_nowrap["w"]}, '
        f'{clip_nowrap["w"]} > {column}')
    assert column - round(12 * scale) <= ell_nowrap['right'] <= column, (
        f'{theme}: the NoWrap CharacterEllipsis text ends at {ell_nowrap["right"]}, not just '
        f'inside the column edge at {column}')
    assert ends_with_ellipsis(ell_nowrap, background, scale, one_line), (
        f'{theme}: the NoWrap CharacterEllipsis text does not end in three narrow ellipsis '
        f'marks: {spans([c > 0 for c in ell_nowrap["cols"]])[-4:]}')
    assert clip_nowrap['right'] >= column - 2 * scale and not ends_with_ellipsis(clip_nowrap, background, scale, one_line), (
        f'{theme}: NoWrap clipping reaches {clip_nowrap["right"]} and must not paint an ellipsis: '
        f'{spans([c > 0 for c in clip_nowrap["cols"]])[-4:]}')

    ell = measure(probe, reveal(probe, WRAP_ELLIPSIS)[0], background)
    clip = measure(probe, reveal(probe, WRAP_CLIP)[0], background)
    for name, measured in (('ellipsis', ell), ('clip', clip)):
        assert 1.7 * one_line <= measured['h'] <= 2.7 * one_line, (
            f'{theme}: Wrap MaxLines=2 ({name}) is {measured["h"]} px tall, not two lines '
            f'(one line {one_line})')
    assert ell['w'] <= column and clip['w'] <= column, (
        f'{theme}: wrap MaxLines=2 blocks overflow the 340 DIP column: '
        f'{ell["w"]}, {clip["w"]} > {column}')
    assert ends_with_ellipsis(ell, background, scale, one_line), (
        f'{theme}: the wrapped CharacterEllipsis text does not end in an ellipsis: '
        f'{spans([c > 0 for c in ell["cols"]])[-4:]}')
    assert not ends_with_ellipsis(clip, background, scale, one_line), (
        f'{theme}: wrapped clipping must not paint an ellipsis: '
        f'{spans([c > 0 for c in clip["cols"]])[-4:]}')

    whole = measure(probe, reveal(probe, WHOLE_WORDS)[0], background)
    assert whole['h'] <= 1.3 * one_line, (
        f'{theme}: WrapWholeWords MaxLines=1 is {whole["h"]} px tall, not one line {one_line}')
    assert whole['w'] <= column, f'{theme}: WrapWholeWords overflows: {whole["w"]} > {column}'

    # Explicit newlines are lines of their own even with NoWrap: MaxLines 0
    # shows all three, MaxLines 2 cuts after the second line (ellipsis) and
    # MaxLines 1 cuts after the first.
    all_three_node, two_lines_node, one_line_node = reveal(probe, EXPLICIT_LINES, count=3)
    explicit = {
        'all three': (measure(probe, all_three_node, background), 3, False),
        'max 2': (measure(probe, two_lines_node, background), 2, True),
        'max 1': (measure(probe, one_line_node, background), 1, True),
    }
    for label, (measured, bands, ellipsis) in explicit.items():
        rows = span_rows(measured['cropped'], background)
        assert len(rows) == bands, (
            f'{theme}: NoWrap explicit-newline text ({label}) shows {len(rows)} line band(s) '
            f'{rows}, expected {bands}')
        assert measured['w'] <= column, (
            f'{theme}: NoWrap explicit-newline text ({label}) overflows: '
            f'{measured["w"]} > {column}')
        painted_ellipsis = ends_with_ellipsis(measured, background, scale, one_line)
        assert painted_ellipsis is ellipsis, (
            f'{theme}: NoWrap explicit-newline text ({label}) expected ellipsis='
            f'{ellipsis}, measured {painted_ellipsis}; last runs '
            f'{spans([c > 0 for c in measured["cols"]])[-4:]}')
    three_h = explicit['all three'][0]['h']
    two_h = explicit['max 2'][0]['h']
    one_h = explicit['max 1'][0]['h']
    assert 2.6 * one_line <= three_h <= 3.4 * one_line, (
        f'{theme}: three explicit NoWrap lines measure {three_h} px against one line '
        f'{one_line}: newlines were lost or wrapped')
    assert 1.7 * one_line <= two_h <= 2.7 * one_line, (
        f'{theme}: two explicit lines with MaxLines=2 measure {two_h} px against one line '
        f'{one_line}')
    assert one_h <= 1.3 * one_line, (
        f'{theme}: one explicit line with MaxLines=1 measures {one_h} px against one line '
        f'{one_line}')
    assert three_h > two_h > one_h, (
        f'{theme}: MaxLines did not decrease the height of explicit lines: '
        f'{three_h} / {two_h} / {one_h}')
    report(f'[{theme}] explicit newlines with NoWrap: heights unlimited/max2/max1='
           f'{three_h}/{two_h}/{one_h}px, last-line ellipsis for the two limited blocks')
    state['explicit_lines'] = {'three': three_h, 'two': two_h, 'one': one_h}

    body_style = measure(probe, reveal(probe, BODY_STYLE)[0], background)
    unlimited = measure(probe, reveal(probe, WRAP_UNLIMITED)[0], background)
    for name, measured in (('Body style', body_style), ('Wrap unlimited', unlimited)):
        assert measured['h'] > 3 * one_line, (
            f'{theme}: {name} is only {measured["h"]} px tall; the long paragraph did not wrap')
        assert measured['w'] <= column, f'{theme}: {name} overflows: {measured["w"]} > {column}'
    assert abs(body_style['h'] - unlimited['h']) <= 4, (
        f'{theme}: the Body style and an unlimited wrap show a different number of lines: '
        f'{body_style["h"]} vs {unlimited["h"]}')

    natural, explicit = reveal(probe, LINE_HEIGHT_SAMPLE, count=2)
    natural = measure(probe, natural, background)
    explicit = measure(probe, explicit, background)
    assert 1.7 * one_line <= natural['h'] <= 2.7 * one_line, (
        f'{theme}: the natural LineHeight paragraph is {natural["h"]} px tall, not two lines '
        f'(one line {one_line})')
    expected = 2 * 32.0 * scale
    assert abs(explicit['h'] - expected) <= 0.06 * expected, (
        f'{theme}: LineHeight 32 DIP over two lines measures {explicit["h"]} px, expected '
        f'{expected:.1f} px (natural was {natural["h"]})')
    assert explicit['h'] > natural['h'] + 0.3 * natural['h'], (
        f'{theme}: LineHeight 32 DIP ({explicit["h"]}) is not taller than the natural '
        f'line height ({natural["h"]})')
    assert abs(explicit['w'] - natural['w']) <= 4, (
        f'{theme}: the LineHeight sample changed the line breaks: {natural["w"]} vs '
        f'{explicit["w"]}')
    state['wrap'] = {'nowrap_ellipsis_right': ell_nowrap['right'],
                     'nowrap_clip_right': clip_nowrap['right']}
    report(f'[{theme}] wrapping: one_line={one_line}px; '
           f'nowrap ellipsis/clip right={ell_nowrap["right"]}/{clip_nowrap["right"]}; '
           f'wrap-2 ellipsis/clip right={ell["right"]}/{clip["right"]}; '
           f'Body/unlimited heights={body_style["h"]}/{unlimited["h"]}px; '
           f'LineHeight natural/explicit={natural["h"]}/{explicit["h"]}px')


# --------------------------------------------------------------------------
# Formatting, padding and selection
# --------------------------------------------------------------------------

def warm(pixel):
    r, g, b = pixel[:3]
    return r > g > b and r - b >= 25


def count_warm(cropped):
    return sum(1 for pixel in cropped.getdata() if warm(pixel))


def dominant_warm(cropped):
    counts = {}
    for pixel in cropped.getdata():
        if warm(pixel):
            counts[pixel] = counts.get(pixel, 0) + 1
    return max(counts, key=counts.get) if counts else None


def drag(probe, box, *, start_in=8.0, end_in=8.0):
    """Post a left-button drag across the horizontal middle of `box` (client px)."""
    x, y, width, height = box
    line = y + height // 2
    start = round(x + start_in) | (line << 16)
    end = round(x + width - end_in) | (line << 16)
    post(probe.hwnd, 0x0201, 1, start)
    try:
        post(probe.hwnd, 0x0200, 1, end)
    finally:
        post(probe.hwnd, 0x0202, 0, end)


def check_formatting(probe, theme, state):
    palette = PALETTES[theme]
    background = palette['canvas']
    scale = probe.scale

    normal, semibold, bold = reveal(probe, WEIGHT_SAMPLE, count=3)
    densities = {}
    for label, node in (('NORMAL', normal), ('SEMIBOLD', semibold), ('BOLD', bold)):
        cropped, cols = node_crop(probe, node, background)
        densities[label] = sum(cols) / (cropped.width * cropped.height)
    assert densities['SEMIBOLD'] > densities['NORMAL'] * 1.06, (
        f'{theme}: SEMIBOLD paints {densities["SEMIBOLD"]:.3f} ink vs NORMAL '
        f'{densities["NORMAL"]:.3f}: the weight did not change the glyphs')
    assert densities['BOLD'] > densities['SEMIBOLD'] * 1.06, (
        f'{theme}: BOLD paints {densities["BOLD"]:.3f} ink vs SEMIBOLD '
        f'{densities["SEMIBOLD"]:.3f}: the weight did not change the glyphs')
    report(f'[{theme}] weights ink/area: NORMAL={densities["NORMAL"]:.3f} '
           f'SEMIBOLD={densities["SEMIBOLD"]:.3f} BOLD={densities["BOLD"]:.3f}')

    italic = reveal(probe, ITALIC_SAMPLE)[0]
    cropped, cols = node_crop(probe, italic, background)
    assert sum(cols) > 100, f'{theme}: the italic sample paints no text'
    ital = densities['NORMAL']
    assert sum(cols) / (cropped.width * cropped.height) > ital * 0.9, (
        f'{theme}: italic semibold text is sparsely painted')

    # Both of these sit in the same italic parent view.  Their FontStyle
    # values must be applied explicitly: Normal resets the inherited slant to
    # an upright face, Italic keeps it slanting.
    upright_node, slanted_node = reveal(probe, STYLE_RESET_SAMPLE, count=2)
    upright = right_stem_lean(node_crop(probe, upright_node, background)[0], background)
    slanted = right_stem_lean(node_crop(probe, slanted_node, background)[0], background)
    assert upright is not None and slanted is not None, (
        f'{theme}: the style reset sample has too few stem rows to measure: '
        f'{upright}, {slanted}')
    assert abs(upright) <= 0.04, (
        f'{theme}: a Normal FontStyle block inside an italic parent still leans '
        f'(stem slope {upright:+.3f} px/px); inherited italic was not reset')
    assert slanted >= 0.09, (
        f'{theme}: the Italic sibling inside the italic parent does not lean '
        f'(stem slope {slanted:+.3f} px/px)')
    report(f'[{theme}] FontStyle reset: upright stem lean={upright:+.3f} px/px, '
           f'italic={slanted:+.3f} px/px')
    state['style_reset'] = {'normal_lean': upright, 'italic_lean': slanted}

    base, spaced = reveal(probe, SPACING_SAMPLE, count=2)
    base = measure(probe, base, background)
    spaced = measure(probe, spaced, background)
    assert spaced['w'] > base['w'] * 1.25, (
        f'{theme}: CharacterSpacing 200 gives width {spaced["w"]} px against {base["w"]} px')
    assert spaced['right'] > base['right'] + round(10 * scale), (
        f'{theme}: CharacterSpacing 200 did not move the last glyph: {spaced["right"]} '
        f'vs {base["right"]}')
    report(f'[{theme}] CharacterSpacing 0/200 widths={base["w"]}/{spaced["w"]}px')

    consolas = reveal(probe, CONSOLAS_SAMPLE)[0]
    cropped, cols = node_crop(probe, consolas, background)
    assert sum(cols) > 100, f'{theme}: the Consolas sample paints no text'

    accent_node = reveal(probe, ACCENT_SAMPLE)[0]
    cropped, cols = node_crop(probe, accent_node, background)
    painted = core_color(cropped, background)
    assert close(painted, palette['accent'], 10), (
        f'{theme}: Accent text core is {painted}, expected {palette["accent"]}')
    report(f'[{theme}] accent core={painted}')

    padded_node = reveal(probe, PADDED_SAMPLE)[0]
    padded_box = local_box(probe, padded_node)
    cropped = crop(frame(probe), padded_box)
    width, height = cropped.size
    # 18 DIP text with natural 24 DIP lines + 8 DIP top + 12 DIP bottom padding.
    expected = (24 + 8 + 12) * scale
    assert abs(height - expected) <= 3, (
        f'{theme}: the padded 18 DIP line measures {height} px, expected {expected:.1f} px '
        f'(natural 24 DIP line + 8/12 DIP vertical padding)')
    # The specimen draws the 1 px Fluent border on its surface; crop inside the
    # border so that in High Contrast its bright line is not counted as text ink.
    inset = 2
    inner = cropped.crop((inset, inset, width - inset, height - inset))
    cols = ink_columns(inner, background)
    inner_width, inner_height = inner.size
    rows = span_rows(inner, background)
    first_ink, last_ink = rows[0][0], rows[-1][1] - 1
    top_gap, bottom_gap = first_ink, inner_height - 1 - last_ink
    left_gap, right_gap = leftmost(cols), inner_width - 1 - rightmost(cols)
    assert abs(left_gap - (24 * scale - inset)) <= 3, (
        f'{theme}: left padding paints {left_gap} px of space, expected '
        f'{24 * scale - inset:.1f} px inside the border')
    assert abs(right_gap - (16 * scale - inset)) <= 3, (
        f'{theme}: right padding paints {right_gap} px of space, expected '
        f'{16 * scale - inset:.1f} px inside the border')
    # The ink gap also contains the font's internal leading above the glyphs
    # and the descender room below them, so it is the padding plus a few DIP.
    assert 8 * scale + 3 - inset <= top_gap <= 8 * scale + 12 - inset, (
        f'{theme}: top ink gap is {top_gap} px; expected 8 DIP padding plus internal leading '
        f'({8 * scale + 3 - inset:.1f} .. {8 * scale + 12 - inset} px)')
    assert 12 * scale + 2 - inset <= bottom_gap <= 12 * scale + 12 - inset, (
        f'{theme}: bottom ink gap is {bottom_gap} px; expected 12 DIP padding plus descender '
        f'room ({12 * scale + 2 - inset:.1f} .. {12 * scale + 12 - inset} px)')
    report(f'[{theme}] padding: size={width}x{height}px gaps left/right/top/bottom='
           f'{left_gap}/{right_gap}/{top_gap}/{bottom_gap}px (inside {inset}px inset)')

    # A drag over plain text must not select anything: no warm highlight appears.
    before = frame(probe)
    drag(probe, padded_box, start_in=10 * scale, end_in=10 * scale)
    time.sleep(0.25)
    after = frame(probe)
    warm_before = count_warm(crop(before, padded_box))
    warm_after = count_warm(crop(after, padded_box))
    assert warm_after == warm_before == 0, (
        f'{theme}: dragging over non-selectable text painted {warm_after} highlight pixels')

    selectable = reveal(probe, SELECTABLE)[0]
    box = local_box(probe, selectable)
    before = frame(probe)
    assert count_warm(crop(before, box)) == 0, (
        f'{theme}: the selectable text is highlighted before any drag')
    drag(probe, box, start_in=6 * scale, end_in=6 * scale)
    time.sleep(0.35)
    after = frame(probe)
    highlighted = count_warm(crop(after, box))
    assert highlighted > 500, (
        f'{theme}: dragging across the selectable text painted only {highlighted} warm pixels')
    band = dominant_warm(crop(after, box))
    report(f'[{theme}] selection: warm pixels {count_warm(crop(before, box))} -> '
           f'{highlighted}, dominant band colour={band}')
    state['selection_band'] = band

    # A selectable view selects across its texts.  The enabled block opted in
    # (select_text); the excluded block kept selectable(false) (select_none),
    # so a drag on it must not paint any highlight and a drag on the enabled
    # block must not leak into it.
    enabled_node, excluded_node = reveal_adjacent(probe, GROUP_SELECTABLE, GROUP_EXCLUDED)
    enabled_box = local_box(probe, enabled_node)
    excluded_box = local_box(probe, excluded_node)
    before = frame(probe)
    assert count_warm(crop(before, enabled_box)) == 0 and count_warm(crop(before, excluded_box)) == 0, (
        f'{theme}: a group selection block is highlighted before any drag')
    drag(probe, excluded_box, start_in=10 * scale, end_in=10 * scale)
    time.sleep(0.3)
    after_excluded_drag = frame(probe)
    warm_enabled, warm_excluded = (
        count_warm(crop(after_excluded_drag, enabled_box)),
        count_warm(crop(after_excluded_drag, excluded_box)))
    assert warm_enabled == 0 and warm_excluded == 0, (
        f'{theme}: dragging the non-selectable block inside a selectable view painted '
        f'{warm_enabled} warm pixels on the enabled block and {warm_excluded} on the '
        f'excluded block; selectable(false) did not reset the inherited selection')
    drag(probe, enabled_box, start_in=8 * scale, end_in=8 * scale)
    time.sleep(0.35)
    after_enabled_drag = frame(probe)
    group_warm = count_warm(crop(after_enabled_drag, enabled_box))
    leaked_warm = count_warm(crop(after_enabled_drag, excluded_box))
    assert group_warm > 500, (
        f'{theme}: dragging the enabled block of the selectable view painted only '
        f'{group_warm} warm pixels')
    assert leaked_warm == 0, (
        f'{theme}: the selectable view highlight leaked {leaked_warm} warm pixels into '
        f'the non-selectable block beside it')
    report(f'[{theme}] group selection: non-selectable drag warm=0/0; enabled drag warm='
           f'{group_warm}, excluded={leaked_warm}')
    state['group_selection'] = {'enabled_warm': group_warm, 'excluded_warm': leaked_warm}


def span_rows(cropped, background, threshold=60.0):
    return spans(ink_rows(cropped, background, threshold))


# --------------------------------------------------------------------------
# Alignment
# --------------------------------------------------------------------------

def check_alignments(probe, theme):
    background = PALETTES[theme]['canvas']
    for key, name in ALIGNMENTS:
        node = reveal(probe, name)[0]
        box = local_box(probe, node)
        cropped = crop(frame(probe), box)
        width = box[2]
        bands = span_rows(cropped, background)
        assert len(bands) >= 2, (
            f'{theme}: the {key} aligned paragraph shows {len(bands)} line band(s), expected 2')
        px = cropped.load()
        page = lum(background)
        extents = []
        for top, bottom in bands:
            columns = [x for x in range(width)
                       if any(abs(lum(px[x, y]) - page) > 60.0 for y in range(top, bottom))]
            extents.append((min(columns), max(columns)))
        first, second = extents[0], extents[1]
        gap_first_right = width - 1 - first[1]
        gap_second_left = second[0]
        gap_second_right = width - 1 - second[1]
        if key == 'left':
            assert gap_second_left <= 6, f'{theme}: left line 2 starts {gap_second_left} px in'
            assert gap_first_right >= 8, (
                f'{theme}: left-aligned line 1 runs to {gap_first_right} px from the right edge')
            assert second[1] < width * 0.5, (
                f'{theme}: left-aligned short line 2 is stretched to {second[1]} px')
        elif key == 'center':
            middle = (second[0] + second[1]) / 2
            assert abs(middle - width / 2) <= 4, (
                f'{theme}: centered short line 2 spans {second} in width {width}, '
                f'midpoint {middle:.1f} is not the centre')
            assert second[0] > 20, f'{theme}: centered short line starts at {second[0]} px'
        elif key == 'right':
            assert gap_second_right <= 4, (
                f'{theme}: right-aligned line 2 ends {gap_second_right} px short of the right edge')
            assert gap_first_right <= 4, (
                f'{theme}: right-aligned line 1 ends {gap_first_right} px short of the right edge')
            assert second[0] > width * 0.5, (
                f'{theme}: right-aligned short line starts at {second[0]} px, not right of centre')
        elif key == 'justify':
            assert gap_second_left <= 6, (
                f'{theme}: justified short line 2 starts {gap_second_left} px in')
            assert gap_first_right <= 4 and first[0] <= 6, (
                f'{theme}: justified line 1 spans {first} in width {width}, not both edges')
            assert second[1] < width * 0.5, (
                f'{theme}: justified short final line 2 spans {second}, it was stretched')
        report(f'[{theme}] align {key}: width={width} line spans={extents}')


# --------------------------------------------------------------------------
# Reactive text and the absence of a transition
# --------------------------------------------------------------------------

def reveal_reactive(probe):
    """Reveal the reactive TextBlock and its Expand CheckBox in one settled tree.

    Both nodes must come from the same UIA snapshot: reading their bounds in two
    separate reveals leaves the first pair of coordinates stale after the
    second reveal scrolls the page.  The pair is only accepted when both sit
    clear of the client edge (the reactive block is the last thing on the page,
    so at the maximum scroll offset its CheckBox rests 36 px above the bottom
    edge at 150% scale; the 20 px margin still leaves the sampled text region
    clear of the edges).
    """
    scroll_top(probe)

    def pair(tree):
        if tree is None:
            return None
        texts = named(tree, REACTIVE_STANDARD, 'Text')  # named() adds the ControlType. prefix
        boxes = named(tree, EXPAND, 'CheckBox')
        if not texts or not boxes:
            return None
        text, box = texts[0], boxes[0]
        if inside(probe, text, 20) and inside(probe, box, 20):
            return text, box
        return None

    for _ in range(80):
        found = pair(read_tree(probe))
        if found is not None:
            time.sleep(0.35)
            settled = pair(read_tree(probe))
            if settled is not None:
                return settled
        wheel(probe, 1)
    raise AssertionError('could not scroll the reactive TextBlock and its CheckBox into view')


def check_reactive(probe, theme, reduced):
    palette = PALETTES[theme]
    background = palette['canvas']
    accent = PALETTES[theme]['accent']
    scale = probe.scale
    st, cb = reveal_reactive(probe)
    assert st['role'] == TEXT and not st.get('focusable') and st['enabled'], (
        'the reactive TextBlock is not an enabled, non-focusable Text node')
    assert cb['enabled'] and cb.get('toggle') in (None, 'Off'), (
        f'the Expand text CheckBox starts as {cb.get("toggle")}')

    sx, sy, sw, sh = local_box(probe, st)
    cbx, cby, _, _ = local_box(probe, cb)
    # The ROI covers the standard text and the top of the expanded (28 DIP)
    # text, and stops just above the CheckBox so its own check animation is
    # never sampled. Both texts and the checkbox are vertically in order.
    roi = (sx - 3, sy - 4, round(380 * scale), cby - 2 - (sy - 4))
    assert roi[2] > sw and roi[3] > sh and roi[0] >= 0 and roi[1] >= 0, (
        f'unexpected reactive layout: text box {sx, sy, sw, sh}, checkbox top {cby}')

    def text_kind(sample):
        """Classify the sampled text as the dark standard or the accent expanded look.

        Only the text colours are compared: no accent-coloured glyph means the
        14 DIP standard text, a majority of accent-coloured glyph pixels means
        the 28 DIP expanded text. Anything else is an unclassified frame.
        """
        accent = palette['accent']
        ink = palette['ink']
        page = palette['canvas']

        def along(pixel, target):
            delta = [target[i] - page[i] for i in range(3)]
            vector = [pixel[i] - page[i] for i in range(3)]
            denom = sum(value * value for value in delta)
            if denom == 0:
                return 0.0, 1e9
            t = sum(vector[i] * delta[i] for i in range(3)) / denom
            residue = sum((vector[i] - t * delta[i]) ** 2 for i in range(3)) ** 0.5
            return t, residue

        accent_pixels = ink_pixels = 0
        pixels = sample.load()
        for y in range(sample.height):
            for x in range(sample.width):
                pixel = pixels[x, y]
                if max(abs(pixel[i] - page[i]) for i in range(3)) < 20:
                    continue
                t, residue = along(pixel, accent)
                if residue <= 25 and t >= 0.25:
                    accent_pixels += 1
                    continue
                t, residue = along(pixel, ink)
                if residue <= 25 and t >= 0.25:
                    ink_pixels += 1
        if accent_pixels > 100 and accent_pixels > ink_pixels:
            return 'expanded'
        if ink_pixels > 100 and accent_pixels < 20:
            return 'standard'
        return 'other'

    before = frame(probe).crop((roi[0], roi[1], roi[0] + roi[2], roi[1] + roi[3]))
    assert text_kind(before) == 'standard', (
        f'the reactive TextBlock does not start as the dark 14 DIP standard text: '
        f'{text_kind(before)}')

    def switch(target_name, gone_name, button_node, first_frame, before_kind, after_kind):
        bx, by, bw, bh = local_box(probe, button_node)
        started = time.monotonic()
        # click() posts WM_LBUTTON* which carries client coordinates.
        click(probe.hwnd, round(bx + bw / 2), round(by + bh / 2))
        frames = []
        while time.monotonic() - started < 0.7:
            sample = frame(probe).crop((roi[0], roi[1], roi[0] + roi[2], roi[1] + roi[3]))
            frames.append((round((time.monotonic() - started) * 1000), sample))
        deadline = time.monotonic() + 1.5
        while time.monotonic() < deadline:
            if names(probe, target_name) and not names(probe, gone_name):
                break
            time.sleep(0.02)
        else:
            raise AssertionError(f'{target_name!r} never replaced {gone_name!r}')
        time.sleep(0.2)
        final = frame(probe).crop((roi[0], roi[1], roi[0] + roi[2], roi[1] + roi[3]))
        assert text_kind(final) == after_kind, (
            f'{after_kind}: the settled frame is classified {text_kind(final)}')
        assert final.tobytes() != first_frame.tobytes(), (
            f'{theme}: the text did not repaint after switching to {target_name!r}')
        old = new = other = 0
        first_new_ms = None
        other_ms = []
        kinds = []
        for ms, sample in frames:
            kind = text_kind(sample)
            if kind == before_kind:
                old += 1
                kinds.append('old')
            elif kind == after_kind:
                new += 1
                kinds.append('new')
                if first_new_ms is None:
                    first_new_ms = ms
            else:
                other += 1
                other_ms.append(ms)
                kinds.append('other')
                sample.save(probe.out / f'unexpected-frame-{theme}-{ms}.png')
        return final, {'frames': len(frames), 'old': old, 'new': new, 'other': other,
                       'first_new_ms': first_new_ms, 'other_ms': other_ms, 'kinds': kinds}

    expanded, expand_trace = switch(REACTIVE_EXPANDED, REACTIVE_STANDARD, cb, before,
                                     'standard', 'expanded')
    ex = reveal(probe, REACTIVE_EXPANDED)[0]
    ex_crop = crop(frame(probe), local_box(probe, ex))
    ex_cols = ink_columns(ex_crop, background)
    painted = core_color(ex_crop, background)
    ex_x, ex_y, ex_w, ex_h = local_box(probe, ex)
    ex_box = local_box(probe, ex)
    assert close(painted, accent, 10), (
        f'{theme}: expanded reactive text core is {painted}, expected accent {accent}')
    assert ex_w > sw * 1.6 and abs(ex_h - sh * 2.0) <= 0.25 * sh * 2.0, (
        f'{theme}: expanded text bounds {ex_w}x{ex_h} do not show a larger 28 DIP font '
        f'(standard was {sw}x{sh})')
    assert sum(ex_cols) > 500, f'{theme}: expanded reactive text paints almost no ink'

    # Reverse: collapse back and sample again around the click.
    cb_after = reveal(probe, EXPAND, 1, role='CheckBox')[0]
    standard_again, collapse_trace = switch(
        REACTIVE_STANDARD, REACTIVE_EXPANDED, cb_after, expanded, 'expanded', 'standard')

    assert expand_trace['other'] == 0, (
        f'{theme}: {expand_trace["other"]} frame(s) between the standard and expanded text '
        f'were a partial rendering: {expand_trace}')
    assert collapse_trace['other'] == 0, (
        f'{theme}: {collapse_trace["other"]} frame(s) between the expanded and standard text '
        f'were a partial rendering: {collapse_trace}')
    assert expand_trace['old'] + expand_trace['new'] == expand_trace['frames'] >= 3
    assert collapse_trace['old'] + collapse_trace['new'] == collapse_trace['frames'] >= 3
    report(f'[{theme}{" reduced-motion" if reduced else ""}] reactive expand: '
           f'{expand_trace} ; collapse: {collapse_trace} ; no intermediate frame; '
           f'standard {sw}x{sh} -> expanded {ex_w}x{ex_h}, accent core={painted}')
    state_results = {'expand': expand_trace, 'collapse': collapse_trace}
    return state_results


def exercise(probe, theme, reduced=False):
    state = {}
    check_tree(probe)
    check_roles(probe, theme, state)
    check_wrapping(probe, theme, state)
    check_formatting(probe, theme, state)
    check_alignments(probe, theme)
    state['motion'] = check_reactive(probe, theme, reduced)
    return state


# --------------------------------------------------------------------------
# Runner
# --------------------------------------------------------------------------

def build_executable():
    command = ['cargo', 'build', '--locked', '-p', 'fluent-nsh-showcase',
               '--bin', 'text_block', '--message-format=json-render-diagnostics']
    lines = subprocess.check_output(command, cwd=ROOT, stderr=subprocess.DEVNULL).splitlines()
    artifacts = (json.loads(line) for line in lines)
    executable, = [Path(item['executable']) for item in artifacts
                   if item['reason'] == 'compiler-artifact'
                   and item['target']['name'] == 'text_block' and item.get('executable')]
    return executable.resolve(strict=True), command


def render(exe, flags, out, name, theme, reduced=False):
    """Run one theme case in its own specimen window.

    The probe only posts messages to its own window, reads UI Automation and
    captures with PrintWindow. It never moves the cursor, never activates the
    window and leaves its close button working: if the window is closed while
    the case is running, the case fails with a clear message rather than
    reopening a window someone chose to close.
    """
    directory = out / name
    directory.mkdir(parents=True, exist_ok=True)
    log = directory / 'app.log'
    with log.open('w', encoding='utf-8') as errors:
        with specimen(exe, flags, directory, errors) as probe:
            try:
                state = exercise(probe, theme, reduced)
            except Exception:
                if not u.IsWindow(probe.hwnd) or not u.IsWindowVisible(probe.hwnd):
                    raise AssertionError(
                        f'[{theme}] the specimen window was closed from outside the probe; '
                        f'case abandoned, not reopened') from None
                raise
            frame(probe).save(directory / f'{name}.png')
            (directory / 'trace.json').write_text(
                json.dumps({'theme': theme, 'flags': flags,
                            'motion': state.get('motion')}, ensure_ascii=False,
                           indent=2, default=str) + '\n', encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--exe', type=Path,
                        help='Use a prebuilt text_block executable instead of building')
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-text-block')
    arguments = parser.parse_args()
    out = arguments.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if arguments.exe is None:
        exe, _ = build_executable()
    else:
        exe = arguments.exe.resolve(strict=True)
    print('text_block', exe, flush=True)

    cases = [
        ('light', ['--light'], False),
        ('dark', ['--dark'], False),
        ('contrast', ['--high-contrast-preview'], False),
        ('reduced-motion', ['--light', '--reduced-motion'], True),
    ]
    for name, flags, reduced in cases:
        theme = 'contrast' if name == 'contrast' else ('light' if name == 'reduced-motion' else name)
        render(exe, flags, out, name, theme, reduced)
    (out / 'trace.txt').write_text('\n'.join(REPORT) + '\n', encoding='utf-8')
    print('TextBlock specimen: roles, wrap/trim, formatting, padding, selection, '
          'alignment, reactive frames and themes passed')


if __name__ == '__main__':
    main()
