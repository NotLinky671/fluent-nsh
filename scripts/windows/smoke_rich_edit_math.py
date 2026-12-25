"""Exercise the RichEditBox math specimen without system input.

Uses posted window messages, PrintWindow and UI Automation only. Never moves
the desktop cursor or sends foreground input. Checks the session's math mode
and its switch behaviour, real typed UnicodeMath with Space-to-build, undo and
redo, MathML in and out, save and restore, a disabled field, and the painted
structure of fractions, superscripts, radicals and matrices in the light,
dark, high-contrast and reduced-motion appearances.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'windows'))

from smoke_windows import capture, click, eventually as _eventually, helpers, named, post, specimen


def eventually(check, description, timeout=15):
    """More than the helper's five seconds: a debug build lays math out slowly."""
    return _eventually(check, description, timeout)

LIGHT_BG = (243, 243, 243)
DARK_BG = (32, 32, 32)
CONTRAST_BG = (0, 0, 0)


def tree(probe):
    # UIA can briefly time out while a reactive update is painting.
    for attempt in range(30):
        try:
            return probe.automation.request('tree')
        except (AssertionError, TimeoutError, OSError):
            if attempt == 29:
                raise
            time.sleep(0.08)


def one(probe, name, role=None):
    for _ in range(20):
        rows = named(tree(probe), name, role)
        if len(rows) == 1:
            return rows[0]
        time.sleep(0.08)
    raise AssertionError(f'{name!r} ({role}) appears {len(rows)} times, expected 1')


def centre(probe, node):
    left, top, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left - ox + width / 2), round(top - oy + height / 2)


def press(probe, name, role):
    x, y = centre(probe, one(probe, name, role))
    click(probe.hwnd, x, y)


def point(probe, node, dx, dy):
    left, top, _, _ = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left - ox + dx), round(top - oy + dy)


def pane_for(probe, edit_name):
    """The RichEditBox Pane that holds the 1px wide Edit UIA reports."""
    edit = one(probe, edit_name, 'Edit')
    ex, ey, ew, eh = edit['bounds']
    rows = [n for n in tree(probe) if n['role'] == 'ControlType.Pane' and n['bounds'][2] > 200
            and n['bounds'][0] <= ex and n['bounds'][1] <= ey
            and n['bounds'][0] + n['bounds'][2] >= ex
            and n['bounds'][1] + n['bounds'][3] >= ey]
    rows.sort(key=lambda n: n['bounds'][2] * n['bounds'][3])
    assert rows, f'no Pane holds the Edit {edit_name!r}'
    return rows[0]


def pane_rect(probe, edit_name):
    node = pane_for(probe, edit_name)
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, w, h = node['bounds']
    return x - ox, y - oy, w, h


def click_in(probe, edit_name, dx=120, dy=40):
    node = pane_for(probe, edit_name)
    x, y = point(probe, node, dx, dy)
    click(probe.hwnd, x, y)
    time.sleep(0.25)


def status(probe, prefix):
    rows = [n['name'] for n in tree(probe) if (n.get('name') or '').startswith(prefix)]
    assert len(rows) == 1, f'expected one status starting {prefix!r}, got {rows!r}'
    return rows[0]


def wait_status(probe, prefix, expected):
    eventually(lambda: status(probe, prefix) == expected,
               f'status never became {expected!r}: {status(probe, prefix)!r}')


def scroll(probe, notches):
    for _ in range(abs(notches)):
        post(probe.hwnd, 0x020A, ((-120 if notches > 0 else 120) & 0xFFFF) << 16, 600 | (600 << 16))
        time.sleep(0.05)
    time.sleep(0.35)


def show_button(probe, name, role='Button'):
    """Scroll the gallery until the button's client top is on screen."""
    _, client_height = helpers.client_size(probe.hwnd)
    _, oy = helpers.client_origin(probe.hwnd)
    for _ in range(24):
        node = one(probe, name, role)
        top = round(node['bounds'][1] - oy)
        if top > 20 and top + 40 < client_height - 10:
            return node
        scroll(probe, 1)
    raise AssertionError(f'{name!r} never scrolled into view')


def rows_with_ink(pixels, rect, ink):
    x0, y0, w, h = rect
    return [y for y in range(y0, y0 + h) if any(ink(pixels[x, y]) for x in range(x0, x0 + w))]


def runs(values):
    """Consecutive runs of an iterable of ints: [(first, last), ...]."""
    out = []
    for value in values:
        if out and value == out[-1][1] + 1:
            out[-1][1] = value
        else:
            out.append([value, value])
    return [tuple(run) for run in out]


def ink_bbox(image, rect, ink):
    pixels = image.load()
    x0, y0, w, h = rect
    found = [(x, y) for y in range(y0 + 1, y0 + h - 1) for x in range(x0 + 1, x0 + w - 1)
             if ink(pixels[x, y])]
    assert found, 'no formula ink inside the field'
    xs = [x for x, _ in found]
    ys = [y for _, y in found]
    return min(xs), min(ys), max(xs), max(ys), len(found), pixels


def check_unclipped(box, rect, name):
    bx0, by0, bx1, by1 = box[:4]
    x0, y0, w, h = rect
    assert bx0 >= x0 + 2 and by0 >= y0 + 2 and bx1 <= x0 + w - 3 and by1 <= y0 + h - 3, (
        f'{name}: formula bbox {(bx0, by0, bx1, by1)} touches or leaves the field rect {rect}')


def shape_fraction(image, rect, ink, name):
    """The bar is the widest horizontal run; numerator above it, denominator below."""
    bx0, by0, bx1, by1, count, pixels = ink_bbox(image, rect, ink)
    check_unclipped((bx0, by0, bx1, by1), rect, name)
    width, height = bx1 - bx0 + 1, by1 - by0 + 1
    assert width > 30 and height > 30, (name, width, height)
    widest, bar_row, bar_span = 0, None, None
    for y in range(by0, by1 + 1):
        row = [x for x in range(bx0, bx1 + 1) if ink(pixels[x, y])]
        for first, last in runs(row):
            if last - first + 1 > widest:
                widest, bar_row, bar_span = last - first + 1, y, (first, last)
    assert widest >= 0.8 * width, f'{name}: no fraction bar spans the formula ({widest} of {width})'
    assert bar_span[0] <= bx0 + 2 and bar_span[1] >= bx1 - 2, f'{name}: bar {bar_span} does not span {bx0}..{bx1}'
    above = [y for y in range(by0, bar_row) if any(ink(pixels[x, y]) for x in range(bx0, bx1 + 1))]
    below = [y for y in range(bar_row + 1, by1 + 1) if any(ink(pixels[x, y]) for x in range(bx0, bx1 + 1))]
    assert above and below, f'{name}: nothing on one side of the bar at row {bar_row}'
    assert bar_row - max(above) > 1, f'{name}: numerator touches the bar'
    assert min(below) - bar_row > 1, f'{name}: denominator touches the bar'
    print(f'{name}: fraction {width}x{height} at {(bx0, by0)}, bar row {bar_row} spans {widest}px, '
          f'numerator rows {min(above)}..{max(above)}, denominator rows {min(below)}..{max(below)}', flush=True)


def shape_superscript(image, rect, ink, name):
    """Columns of raised digits sit above the baseline of the = sign."""
    bx0, by0, bx1, by1, count, pixels = ink_bbox(image, rect, ink)
    check_unclipped((bx0, by0, bx1, by1), rect, name)
    width, height = bx1 - bx0 + 1, by1 - by0 + 1
    assert width > 80 and height > 18, (name, width, height)
    columns = [x for x in range(bx0, bx1 + 1) if any(ink(pixels[x, y]) for y in range(by0, by1 + 1))]
    groups = runs(columns)
    bottoms = [max(y for y in range(by0, by1 + 1) if any(ink(pixels[x, y]) for x in range(first, last + 1)))
               for first, last in groups]
    baseline = max(bottoms)
    raised = sum(1 for bottom in bottoms if bottom <= baseline - 12)
    level = sum(1 for bottom in bottoms if bottom >= baseline - 3)
    assert len(groups) >= 6 and raised >= 3 and level >= 1, (name, groups, bottoms, raised, level)
    assert height >= 24, (name, height)
    print(f'{name}: superscript {width}x{height} at {(bx0, by0)}, {len(groups)} glyph groups, '
          f'{raised} raised >=12px above baseline {baseline}, {level} at the baseline, bottoms {bottoms}', flush=True)


def shape_radical(image, rect, ink, name):
    """An overbar covers the radicand and a tick descends at the left."""
    bx0, by0, bx1, by1, count, pixels = ink_bbox(image, rect, ink)
    check_unclipped((bx0, by0, bx1, by1), rect, name)
    width, height = bx1 - bx0 + 1, by1 - by0 + 1
    assert width > 60 and height > 20, (name, width, height)
    widest, bar_row, bar_span = 0, None, None
    for y in range(by0, by1 + 1):
        row = [x for x in range(bx0, bx1 + 1) if ink(pixels[x, y])]
        for first, last in runs(row):
            if last - first + 1 > widest:
                widest, bar_row, bar_span = last - first + 1, y, (first, last)
    assert widest >= 0.6 * width, f'{name}: no overbar ({widest} of {width})'
    assert bar_row <= by0 + 3, f'{name}: the overbar is not at the top (row {bar_row} vs {by0})'
    assert bar_span[1] >= bx1 - 1 and bar_span[0] <= bx0 + 0.4 * width, (
        f'{name}: overbar {bar_span} does not cover the radicand in {bx0}..{bx1}')
    tick_x1 = bx0 + round(0.3 * width)
    tick_bottom = max(y for y in range(by0, by1 + 1)
                      if any(ink(pixels[x, y]) for x in range(bx0, tick_x1 + 1)))
    assert tick_bottom >= bar_row + 0.5 * height, f'{name}: no descending radical tick ({tick_bottom} vs {bar_row})'
    body = sum(1 for y in range(bar_row + 2, by1 + 1) for x in range(tick_x1 + 1, bx1 + 1)
               if ink(pixels[x, y]))
    assert body > 100, f'{name}: only {body} ink px under the radical bar'
    print(f'{name}: radical {width}x{height} at {(bx0, by0)}, overbar row {bar_row} spans {widest}px '
          f'{bar_span}, tick bottom {tick_bottom}, {body} radicand px', flush=True)


def shape_matrix(image, rect, ink, name):
    """Inside the fences there are two rows and two columns with real gaps."""
    bx0, by0, bx1, by1, count, pixels = ink_bbox(image, rect, ink)
    check_unclipped((bx0, by0, bx1, by1), rect, name)
    width, height = bx1 - bx0 + 1, by1 - by0 + 1
    assert width > 50 and height > 40, (name, width, height)
    inset_x = round(0.18 * width)
    inset_y = round(0.18 * height)
    ix0, ix1, iy0, iy1 = bx0 + inset_x, bx1 - inset_x, by0 + inset_y, by1 - inset_y
    columns = [x for x in range(ix0, ix1 + 1) if any(ink(pixels[x, y]) for y in range(iy0, iy1 + 1))]
    rows = [y for y in range(iy0, iy1 + 1) if any(ink(pixels[x, y]) for x in range(ix0, ix1 + 1))]
    col_groups, row_groups = runs(columns), runs(rows)
    assert len(col_groups) == 2, (name, 'columns', col_groups)
    assert len(row_groups) == 2, (name, 'rows', row_groups)
    quadrants = 0
    for r0, r1 in row_groups:
        for c0, c1 in col_groups:
            if sum(1 for y in range(r0, r1 + 1) for x in range(c0, c1 + 1) if ink(pixels[x, y])) > 10:
                quadrants += 1
    assert quadrants == 4, (name, 'quadrants', quadrants)
    left = sum(1 for y in range(by0, by1 + 1) for x in range(bx0, ix0) if ink(pixels[x, y]))
    right = sum(1 for y in range(by0, by1 + 1) for x in range(ix1, bx1 + 1) if ink(pixels[x, y]))
    assert left > 10 and right > 10, (name, 'fences', left, right)
    print(f'{name}: matrix {width}x{height} at {(bx0, by0)}, rows {row_groups}, columns {col_groups}, '
          f'4 cells, fence px {left}/{right}', flush=True)


SHAPES = [
    ('Shapes: fraction', 'fraction', shape_fraction),
    ('Shapes: superscript', 'superscript', shape_superscript),
    ('Shapes: radical', 'radical', shape_radical),
    ('Shapes: matrix', 'matrix', shape_matrix),
]


def deselect_shapes(probe):
    """The inserted node arrives selected (white on the selection); click past it to see plain ink."""
    rect = pane_rect(probe, 'Probe shapes')
    x0, y0, w, h = rect
    click(probe.hwnd, x0 + min(w - 20, 700), y0 + h - 18)
    time.sleep(0.35)


def capture_without_caret(probe, path, rect, ink):
    """Wait for the caret to blink off, after seeing it once: its presence proves the node is deselected."""
    x0, y0, w, h = rect
    seen_caret = False
    for _ in range(40):
        image = capture(probe.hwnd, output_size=None)
        pixels = image.load()
        caret = any(ink(pixels[x, y]) for y in range(y0, y0 + h) for x in range(x0, x0 + 40))
        if seen_caret and not caret:
            image.save(path)
            return image
        seen_caret = seen_caret or caret
        time.sleep(0.07)
    raise AssertionError(f'the caret never appeared (or never blinked off) in {path.name}: the formula may still be selected')


def check_shapes(probe, out, label, ink):
    images = {}
    for button, name, measure in SHAPES:
        press(probe, button, 'Button')
        wait_status(probe, 'probe shapes = ', f'probe shapes = {name}; mathml = yes')
        time.sleep(0.15)
        deselect_shapes(probe)
        rect = pane_rect(probe, 'Probe shapes')
        image = capture_without_caret(probe, out / f'{label}-shape-{name}.png', rect, ink)
        images[name] = image
        measure(image, rect, ink, f'{label}/{name}')
    return images


def wipe_math(probe):
    press(probe, 'Math clear', 'Button')
    eventually(lambda: status(probe, 'probe math = ').startswith('probe math = ""; calls = '),
               f'math field did not clear: {status(probe, "probe math = ")!r}')


def check_typing(probe):
    math = lambda: status(probe, 'probe math = ')
    initial = math()
    assert initial.startswith('probe math = ""; calls = 0; formula = no'), initial

    # Real posted characters, typed one by one. Incomplete input stays text.
    click_in(probe, 'Probe math')
    probe.type_text('1/')
    eventually(lambda: math().startswith('probe math = "1/"; ') and math().endswith('; formula = no'),
               f'incomplete 1/ changed unexpectedly: {math()!r}')
    press(probe, 'Math clear', 'Button')
    click_in(probe, 'Probe math')
    # One burst of typing, one undo event: a person types 1/2, not one digit at a time.
    probe.type_text('1/2')
    eventually(lambda: math().startswith('probe math = "1/2"; ') and math().endswith('; formula = no'),
               f'1/2 must stay linear until the builder runs: {math()!r}')
    before = int(math().split('calls = ')[1].split(';')[0])
    probe.type_text(' ')
    eventually(lambda: math().startswith('probe math = "$1/2$ "; ') and math().endswith('; formula = yes'),
               f'Space did not build the fraction: {math()!r}')
    after = int(math().split('calls = ')[1].split(';')[0])
    assert after > before, f'typing/building fired no change callback ({before} -> {after})'
    print(f'typing: 1/ -> 1/2 (linear) -> Space built the fraction; calls {before} -> {after}; {math()}', flush=True)

    # Undo takes the build back to the linear text first, then the typing.
    press(probe, 'Math undo', 'Button')
    eventually(lambda: math().startswith('probe math = "1/2"; ') and math().endswith('; formula = no'),
               f'undo did not return the linear text: {math()!r}')
    press(probe, 'Math undo', 'Button')
    eventually(lambda: math().startswith('probe math = ""; ') and math().endswith('; formula = no'),
               f'second undo did not remove the typed text: {math()!r}')
    press(probe, 'Math redo', 'Button')
    eventually(lambda: math().startswith('probe math = "1/2"; '), f'redo did not restore 1/2: {math()!r}')
    press(probe, 'Math redo', 'Button')
    eventually(lambda: math().startswith('probe math = "$1/2$ "; ') and math().endswith('; formula = yes'),
               f'redo did not rebuild the fraction: {math()!r}')
    print('undo/redo: build -> 1/2 -> empty -> 1/2 -> $1/2$ ', flush=True)

    # More of the promised UnicodeMath: scripts, grouping, chained fraction.
    for typed, built in [('4^2 ', '$4^2$ '), ('x_1 ', '$x_1$ '), ('(a+b)/(c+d) ', '$(a+b)/(c+d)$ '),
                         ('1/23 ', '$1/23$ ')]:
        wipe_math(probe)
        click_in(probe, 'Probe math')
        probe.type_text(typed)
        eventually(lambda: math().startswith(f'probe math = "{built}"; ') and math().endswith('; formula = yes'),
                   f'{typed!r} did not build as {built!r}: {math()!r}')
        print(f'typed {typed!r} -> {math().split("; ")[0]}', flush=True)

    # Incomplete and unknown input is kept, not turned into an error node.
    wipe_math(probe)
    click_in(probe, 'Probe math')
    probe.type_text('x^')
    eventually(lambda: math().startswith('probe math = "x^"; ') and math().endswith('; formula = no'),
               f'incomplete exponent was not kept as text: {math()!r}')
    probe.type_text('2 ')
    eventually(lambda: math().startswith('probe math = "$x^2$ "; ') and math().endswith('; formula = yes'),
               f'completing x^2 did not build: {math()!r}')
    print('incomplete: x^ stays text until completed to x^2 and Space builds it', flush=True)
    wipe_math(probe)


def check_mathml(probe, out):
    ml = lambda: status(probe, 'probe mathml = ')
    initial = ml()
    assert initial.startswith('probe mathml = 0 chars; fractions = 0; calls = 0'), initial
    press(probe, 'Probe set fraction', 'Button')
    eventually(lambda: 'fractions = 1' in ml() and 'mathml = 0 chars' not in ml(),
               f'SetMathML did not install one fraction: {ml()!r}')
    first = ml()
    chars = int(first.split('probe mathml = ')[1].split(' chars')[0])
    calls = int(first.split('calls = ')[1].split(';')[0])
    assert chars > 60 and calls >= 1, first
    image = capture(probe.hwnd, output_size=None)
    image.save(out / 'light-mathml-fraction.png')
    # Setting the same formula again replaces it: still one fraction, same code length.
    press(probe, 'Probe set fraction', 'Button')
    eventually(lambda: 'fractions = 1' in ml() and int(ml().split('calls = ')[1].split(';')[0]) > calls,
               f'second SetMathML appended: {ml()!r}')
    second = ml()
    assert second.split(' chars')[0] == first.split(' chars')[0], (first, second)
    press(probe, 'Probe clear MathML', 'Button')
    eventually(lambda: ml().startswith('probe mathml = 0 chars; fractions = 0; '),
               f'clearing did not empty GetMathML: {ml()!r}')
    press(probe, 'Probe set fraction', 'Button')
    eventually(lambda: 'fractions = 1' in ml() and 'mathml = 0 chars' not in ml(),
               f'SetMathML after empty did not insert: {ml()!r}')
    print(f'MathML: set -> {chars} chars / 1 fraction, set again -> 1 fraction (replace), clear -> 0 chars, set -> 1', flush=True)


def mode_status(probe):
    return status(probe, 'probe mode = ')


def check_mode(probe, out):
    initial = mode_status(probe)
    assert initial.startswith('probe mode = NoMath; text = "Mode probe body"; saved = 0 bytes; locked = '), initial
    assert initial.endswith('locked calls = 0'), initial
    print('mode: new sessions start in NoMath with their text; locked =', initial.split('locked = ')[1], flush=True)

    # Read-only shared view and disabled math field are exposed as read-only.
    assert one(probe, 'Probe shared view', 'Edit')['readonly'] is True
    assert one(probe, 'Probe locked', 'Edit')['readonly'] is True

    # NoMath: rich text, no interpretation.
    click_in(probe, 'Probe mode', 300, 40)
    probe.type_text(' 1/2 ')
    eventually(lambda: mode_status(probe).startswith('probe mode = NoMath; text = "Mode probe body 1/2 "; '),
               f'NoMath typing did not stay rich text: {mode_status(probe)!r}')
    print('NoMath: typed 1/2 without building ->', mode_status(probe).split('; saved')[0], flush=True)

    # Saving in NoMath, then switching mode: the document, selection and history go.
    press(probe, 'Probe save', 'Button')
    eventually(lambda: 'saved = 0 bytes' not in mode_status(probe), 'save did not store the document')
    saved_no_math = int(mode_status(probe).split('saved = ')[1].split(' bytes')[0])
    assert saved_no_math > 20, saved_no_math
    press(probe, 'Probe MathOnly', 'Button')
    eventually(lambda: mode_status(probe).startswith('probe mode = MathOnly; text = ""; saved = '),
               f'MathOnly did not clear the document: {mode_status(probe)!r}')
    press(probe, 'Probe undo', 'Button')
    time.sleep(0.3)
    assert 'text = ""' in mode_status(probe), f'undo after a mode switch restored the old document: {mode_status(probe)!r}'
    press(probe, 'Probe redo', 'Button')
    time.sleep(0.3)
    assert 'text = ""' in mode_status(probe), f'redo after a mode switch restored the old document: {mode_status(probe)!r}'

    # Typing in MathOnly builds; saving stores the mode and the formula.
    click_in(probe, 'Probe mode', 120, 40)
    probe.type_text('1/2 ')
    eventually(lambda: mode_status(probe).startswith('probe mode = MathOnly; text = "$1/2$ "; '),
               f'MathOnly typing did not build: {mode_status(probe)!r}')
    press(probe, 'Probe save', 'Button')
    eventually(lambda: int(mode_status(probe).split('saved = ')[1].split(' bytes')[0]) > 0,
               'save did not store the math document')
    saved_math = int(mode_status(probe).split('saved = ')[1].split(' bytes')[0])
    assert saved_math != saved_no_math

    # Switching to NoMath clears. The same mode again must keep the content.
    press(probe, 'Probe MathOnly', 'Button')
    time.sleep(0.35)
    after_same = mode_status(probe)
    assert 'text = "$1/2$ "' in after_same, f'setting the same mode cleared the content: {after_same!r}'
    press(probe, 'Probe NoMath', 'Button')
    eventually(lambda: mode_status(probe).startswith('probe mode = NoMath; text = ""; '),
               f'NoMath did not clear the math document: {mode_status(probe)!r}')

    # Restore brings back mode, document and selection without clearing.
    press(probe, 'Probe restore', 'Button')
    eventually(lambda: mode_status(probe).startswith('probe mode = MathOnly; text = "$1/2$ "; '),
               f'restore did not bring back MathOnly + formula: {mode_status(probe)!r}')
    restored = capture(probe.hwnd, output_size=None)
    restored.save(out / 'light-mode-restored.png')
    shared = pane_rect(probe, 'Probe shared view')
    shared_ink = sum(1 for y in range(shared[1] + 1, shared[1] + shared[3] - 1)
                     for x in range(shared[0] + 1, shared[0] + shared[2] - 1)
                     if max(restored.getpixel((x, y))) <= 120)
    assert shared_ink > 10, f'the shared read-only view did not paint the restored formula ({shared_ink})'
    print(f'mode: NoMath rich text -> save {saved_no_math}B -> MathOnly clears & history gone -> '
          f'typed 1/2 -> save {saved_math}B -> same mode keeps -> NoMath clears -> restore MathOnly with formula '
          f'({shared_ink} shared-view ink px)', flush=True)

    # Readonly and disabled refuse input and fire no change callback.
    before = mode_status(probe)
    click_in(probe, 'Probe shared view', 100, 30)
    probe.type_text('9')
    time.sleep(0.35)
    assert mode_status(probe) == before, f'read-only shared view accepted typing: {mode_status(probe)!r}'
    locked_before = mode_status(probe).split('locked = ')[1]
    click_in(probe, 'Probe locked', 100, 30)
    probe.type_text('zz')
    time.sleep(0.35)
    locked_after = mode_status(probe).split('locked = ')[1]
    assert locked_after == locked_before, f'disabled field changed: {locked_before!r} -> {locked_after!r}'
    assert locked_after.endswith('locked calls = 0'), f'disabled field fired change: {locked_after!r}'
    print('readonly/disabled: production input ignored, disabled change callback never fired', flush=True)


def check_gallery(exe, out, log, label):
    with specimen(exe, ['--' + label], out, log) as probe:
        image = capture(probe.hwnd, output_size=None)
        image.save(out / f'gallery-{label}.png')
        background = LIGHT_BG if label == 'light' else DARK_BG
        assert image.getpixel((4, 4)) == background, (label, image.getpixel((4, 4)))
        # Math Mode: real typing into the MathOnly gallery field.
        click_in(probe, 'Math mode', 120, 40)
        probe.type_text('1/2 ')
        eventually(lambda: any((n.get('name') or '').startswith('MathOnly · text = "$1/2$ " · MathML ready')
                               for n in tree(probe)), 'gallery Math Mode did not build the typed fraction')
        print(f'gallery-{label}: Math Mode typed 1/2 + Space -> MathOnly formula, MathML ready', flush=True)
        # Working with MathML: Set MathML fills the editor and the code area.
        node = show_button(probe, 'Set MathML')
        x, y = point(probe, node, 24, 20)
        click(probe.hwnd, x, y)
        eventually(lambda: any((n.get('name') or '').startswith('MathML: ') and 'characters' in n.get('name', '')
                               and n['name'] != 'MathML: 26 characters' for n in tree(probe)),
                   'gallery Set MathML did not fill the editor')
        names = [n.get('name') or '' for n in tree(probe)]
        code = [name for name in names if name.startswith('<math')]
        assert code and 'xmlns="http://www.w3.org/1998/Math/MathML"' in code[0], code[:1]
        assert ('mathcolor="#000000"' if label == 'light' else 'mathcolor="#FFFFFF"') in code[0], code[0][:300]
        status_line = [name for name in names if name.startswith('MathML: ') and 'characters' in name][0]
        print(f'gallery-{label}: Set MathML -> {status_line}; code {code[0][:72]}...', flush=True)
        shot = capture(probe.hwnd, output_size=None)
        shot.save(out / f'gallery-{label}-mathml.png')
        # Clearing refreshes the code area to the empty placeholder.
        node = show_button(probe, 'Clear formula')
        x, y = point(probe, node, 24, 20)
        click(probe.hwnd, x, y)
        eventually(lambda: any((n.get('name') or '').startswith('MathML: 26 characters')
                               for n in tree(probe)) and any((n.get('name') or '') == '<!-- No MathML content -->'
                                                            for n in tree(probe)),
                   'gallery Clear formula did not reset the MathML code area')
        print(f'gallery-{label}: Clear formula -> 26 characters, <!-- No MathML content -->', flush=True)


def tone(label):
    """The ink predicate for each appearance."""
    if label in ('light', 'reduced-motion'):
        return lambda c: max(c) <= 120
    return lambda c: min(c) >= 150


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--exe', default=str(ROOT / 'target' / 'debug' / 'rich_edit_math.exe'))
    parser.add_argument('--out', default=str(ROOT / 'target' / 'rich-edit-math-probe'))
    args = parser.parse_args()
    exe = Path(args.exe).resolve()
    assert exe.is_file(), f'missing executable: {exe}'
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    log = (out / 'app.log').open('w', encoding='utf-8')
    with log:
        light_image = None
        for label in ['light', 'dark', 'high-contrast-preview', 'reduced-motion']:
            flags = ['--' + label, '--probe']
            with specimen(exe, flags, out, log) as probe:
                image = capture(probe.hwnd, output_size=None)
                image.save(out / f'{label}.png')
                colours = image.getcolors(maxcolors=1 << 24) or []
                background = {'light': LIGHT_BG, 'dark': DARK_BG, 'high-contrast-preview': CONTRAST_BG,
                              'reduced-motion': LIGHT_BG}[label]
                assert len(colours) > 100, f'{label}: only {len(colours)} colours'
                assert image.getpixel((4, 4)) == background, (label, image.getpixel((4, 4)))
                print(f'{label}: {image.size}, {len(colours)} colours, background {background}', flush=True)
                if label == 'light':
                    light_image = image.copy()
                    check_typing(probe)
                    check_mathml(probe, out)
                    check_shapes(probe, out, 'light', tone('light'))
                    check_mode(probe, out)
                elif label == 'reduced-motion':
                    changed = sum(1 for y in range(image.height) for x in range(image.width)
                                  if image.getpixel((x, y)) != light_image.getpixel((x, y)))
                    assert changed <= 8, f'reduced-motion probe differs from light at {changed} pixels'
                    print(f'reduced-motion: same layout and colours as light ({changed} blinking caret px)', flush=True)
                else:
                    ink = tone(label)
                    images = check_shapes(probe, out, label, ink)
                    image = images['superscript']
                    # No unreadable ink: in dark, no near-black document pixel, and in
                    # high contrast the formula is light on black.
                    rect = pane_rect(probe, 'Probe shapes')
                    x0, y0, w, h = rect
                    pixels = image.load()
                    if label == 'dark':
                        # The field fill is a dark grey; glyph antialias fringes are lighter greys.
                        # A black glyph would paint pixels darker than the fill itself.
                        seen = {}
                        for y in range(y0 + 1, y0 + h - 1):
                            for x in range(x0 + 1, x0 + w - 1):
                                colour = pixels[x, y]
                                seen[colour] = seen.get(colour, 0) + 1
                        fill = max(seen, key=seen.get)
                        assert max(fill) <= 90, f'dark: the field fill is not dark ({fill})'
                        darker = sum(count for colour, count in seen.items() if max(colour) <= max(fill) - 15)
                        assert darker == 0, f'dark: {darker} pixels darker than the field fill {fill}: a formula drawn in black'
                    things = image.getcolors(maxcolors=1 << 24) or []
                    light = sum(count for count, colour in things if min(colour) >= 200)
                    assert light > 100, f'{label}: no light ink painted ({light})'
                    print(f'{label}: formula ink is light on the dark/black field, no dark formula pixels', flush=True)
        check_gallery(exe, out, log, 'light')
        check_gallery(exe, out, log, 'dark')
    print('RichEditBox math specimen: mode, typing, undo/redo, MathML, save/restore, shapes and appearances passed', flush=True)


if __name__ == '__main__':
    main()
