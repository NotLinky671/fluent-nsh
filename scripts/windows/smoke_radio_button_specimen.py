"""Exercise the standalone RadioButton specimen on Windows (no Gallery required)."""

import argparse
import base64
import ctypes as c
from ctypes import wintypes as w
import json
from contextlib import contextmanager
from pathlib import Path
from queue import Empty, Queue
import subprocess
from threading import Thread
import time

from smoke_windows import Automation, Probe, ROOT, capture, close_app, eventually, helpers, key, named, post, u

OPTIONS = ('Option 1', 'Option 2', 'Option 3')
COLOURS = ('Green', 'Yellow', 'White')
GROUPS = ('Background', 'Border')
ENABLED = 'Enabled option'
DISABLED = 'Disabled option'
DISABLED_ON = 'Disabled selected option'
ANOTHER = 'Another enabled option'
DISABLED_STATUS = 'Disabled activations: 0'
WRAPPED = ('This is a longer radio label that wraps onto a second line while the '
           'ring stays at the top of the row')
MARK = 20  # Outer ellipse, DIP
MARK_OFFSET = 6  # Top offset in the row, DIP
REST, HOVER, PRESSED = 10, 12, 8  # Visible widths after the glyph stroke
PIXEL_TOLERANCE = 2
ACCENT = (0, 103, 192)
BLACK, WHITE = (0, 0, 0), (255, 255, 255)
GREEN, YELLOW = (0, 128, 0), (255, 255, 0)
DARK_GREEN, GOLD = (0, 100, 0), (255, 215, 0)

TAB, LEFT, UP, RIGHT, DOWN = 0x09, 0x25, 0x26, 0x27, 0x28
WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP = 0x0200, 0x0201, 0x0202


class BoundedAutomation(Automation):
    """Use the shared tree protocol without blocking indefinitely on one UIA call."""

    def __init__(self, hwnd, log):
        self.responses = Queue()
        super().__init__(hwnd, log)

    def start(self):
        def read_responses():
            try:
                for line in self.process.stdout:
                    self.responses.put(line)
            finally:
                self.responses.put(None)

        Thread(target=read_responses, daemon=True).start()

    def request(self, command):
        self.process.stdin.write(command + '\n')
        self.process.stdin.flush()
        try:
            response = self.responses.get(timeout=5)
        except Empty as exc:
            raise AssertionError(f'UI Automation timed out: {command}') from exc
        assert response is not None, f'UI Automation closed its output: {command}'
        message = json.loads(response)
        assert 'error' not in message, message.get('error')
        return message['result']


def tree(probe):
    return probe.automation.request('tree')


def exactly(snapshot, name, role=None):
    found = named(snapshot, name, role)
    assert len(found) == 1, f'{name!r} ({role}) appears {len(found)} times in UI Automation'
    return found[0]


def radio(snapshot, name):
    item = exactly(snapshot, name, 'RadioButton')
    assert isinstance(item['selected'], bool), f'{name} has no UIA SelectionItem state'
    return item


def names_with(rows, field):
    return tuple(row['name'] for row in rows if row[field])


def option_state(snapshot, selected, focused=None):
    rows = [radio(snapshot, name) for name in OPTIONS]
    status = f'You selected {selected}' if selected else 'Select an option.'
    return (names_with(rows, 'selected') == ((selected,) if selected else ())
            and (focused is None or names_with(rows, 'focused') == (focused,))
            and bool(named(snapshot, status, 'Text')))


def wait_options(probe, selected, focused=None):
    eventually(lambda: option_state(tree(probe), selected, focused),
               f'Options: expected selection/status {selected!r}, focus {focused!r}')


def stays(probe, check, description):
    """Negative assertions must cover input dispatch, not just a stale snapshot."""
    deadline = time.monotonic() + 0.2
    while True:
        snapshot = tree(probe)
        assert check(snapshot), description
        if time.monotonic() >= deadline:
            return
        time.sleep(0.025)


def point_in_client(probe, node, origin=None):
    left, top, width, height = node['bounds']
    ox, oy = origin if origin is not None else helpers.client_origin(probe.hwnd)
    x, y = round(left + width / 2 - ox), round(top + height / 2 - oy)
    cw, ch = helpers.client_size(probe.hwnd)
    assert width > 0 and height > 0 and 0 <= x < cw and 0 <= y < ch, (
        f'{node["name"]!r} has no usable point in the client: {node["bounds"]}')
    return x, y


def lparam(point):
    x, y = point
    return (x & 0xffff) | ((y & 0xffff) << 16)


@contextmanager
def held_click(probe, point, *, native_pointer=False):
    if native_pointer:
        # Windows can cancel a posted press while its real mouse state is up.
        # Hold the real button only for the scoped visual sample, always release.
        try:
            u.mouse_event(0x0002, 0, 0, 0, None)
            yield
        finally:
            u.mouse_event(0x0004, 0, 0, 0, None)
        return
    position = lparam(point)
    try:
        post(probe.hwnd, WM_LBUTTONDOWN, 1, position)
        yield
    finally:
        if u.IsWindow(probe.hwnd):
            post(probe.hwnd, WM_LBUTTONUP, 0, position)


def click_item(probe, node):
    point = point_in_client(probe, node)
    post(probe.hwnd, WM_MOUSEMOVE, 0, lparam(point))
    with held_click(probe, point):
        pass


def topmost(hwnd, enabled):
    set_window_pos = u.SetWindowPos
    set_window_pos.argtypes = [w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT]
    set_window_pos.restype = w.BOOL
    if not set_window_pos(hwnd, -1 if enabled else -2, 0, 0, 0, 0, 0x0013):
        raise c.WinError(c.get_last_error())


def cursor_at(x, y):
    if not u.SetCursorPos(x, y):
        raise c.WinError(c.get_last_error())


@contextmanager
def pointer_window(hwnd):
    saved = w.POINT()
    if not u.GetCursorPos(c.byref(saved)):
        raise c.WinError(c.get_last_error())
    topmost(hwnd, True)
    try:
        yield
    finally:
        try:
            cursor_at(saved.x, saved.y)
        finally:
            if u.IsWindow(hwnd):
                topmost(hwnd, False)


def clear_hover(hwnd, origin):
    cursor_at(origin[0] + 2, origin[1] + 2)
    post(hwnd, WM_MOUSEMOVE, 0, lparam((-1, -1)))


def hover_at(point, origin):
    cursor_at(origin[0] + point[0], origin[1] + point[1])


def ring_rect(probe, row, origin):
    left, top, _, _ = row['bounds']
    ox, oy = origin
    return round(left - ox), round(top - oy + MARK_OFFSET * probe.scale), round(MARK * probe.scale)


def frame(probe):
    return capture(probe.hwnd, output_size=None)


def ring_sample(image, rect, scale):
    """One frame: lower interior fill and the contiguous white centre span."""
    x, y, size = rect
    cx, cy = x + size // 2, y + size // 2
    fill = image.getpixel((cx, y + size - round(2 * scale)))
    left = right = cx
    if min(image.getpixel((cx, cy))) >= 240:
        while left > x and min(image.getpixel((left - 1, cy))) >= 240:
            left -= 1
        while right + 1 < x + size and min(image.getpixel((right + 1, cy))) >= 240:
            right += 1
        return fill, right - left + 1
    return fill, 0


def distance(a, b):
    return max(abs(x - y) for x, y in zip(a, b))


def blend(ink, page, alpha):
    return tuple(round(a * alpha + b * (1 - alpha)) for a, b in zip(ink, page))


def near_width(width, dip, scale):
    return abs(width - round(dip * scale)) <= PIXEL_TOLERANCE


def checked_pose(probe, sample, pose, color):
    fill, width = sample
    return distance(fill, color) <= 8 and near_width(width, pose, probe.scale)


def wait_sample(probe, rect, check, description):
    def observed():
        sample = ring_sample(frame(probe), rect, probe.scale)
        return sample if check(sample) else None

    return eventually(observed, description)


def pressed_samples(probe, rect, color, started):
    """Do no UIA or coordinate conversions in the frame-measurement loop."""
    samples = []
    while time.perf_counter() - started < 0.42:
        fill, width = ring_sample(frame(probe), rect, probe.scale)
        samples.append((round((time.perf_counter() - started) * 1000), fill, width))
        time.sleep(0.008)
    pressed = [(ms, width) for ms, fill, width in samples if distance(fill, color) <= 8]
    assert len(pressed) >= 2, f'did not capture the checked pressed fill: {samples}'
    return pressed


def check_checked_ring(probe, *, reduced=False):
    row = radio(tree(probe), 'Option 1')
    origin = helpers.client_origin(probe.hwnd)
    rect = ring_rect(probe, row, origin)
    point = point_in_client(probe, row, origin)
    with pointer_window(probe.hwnd):
        clear_hover(probe.hwnd, origin)
        image = frame(probe)
        page = image.getpixel((image.width - 8, 8))
        hover_color = blend(ACCENT, page, 0.9)
        press_color = blend(ACCENT, page, 0.8)
        _, resting = wait_sample(probe, rect, lambda s: checked_pose(probe, s, REST, ACCENT),
                                 'checked resting fill or glyph width is wrong')
        hover_started = time.perf_counter()
        hover_at(point, origin)
        first_hover = None
        stable = []

        def stable_hover():
            nonlocal first_hover
            fill, width = ring_sample(frame(probe), rect, probe.scale)
            if distance(fill, hover_color) <= 8 and first_hover is None:
                first_hover = round((time.perf_counter() - hover_started) * 1000), width
            # A single width in range can be an intermediate frame.
            if not checked_pose(probe, (fill, width), HOVER, hover_color) or width <= resting:
                stable.clear()
                return None
            if stable and width != stable[-1]:
                stable.clear()
            stable.append(width)
            return width if len(stable) == 3 else None

        hovered = eventually(stable_hover, 'the checked hover fill or glyph did not settle')
        started = time.perf_counter()
        with held_click(probe, point, native_pointer=True):
            samples = pressed_samples(probe, rect, press_color, started)
        pressed = samples[-1][1]
        print(f'{"Reduced motion" if reduced else "Normal motion"}: scale={probe.scale:g}, '
              f'rest/hover/press={resting}/{hovered}/{pressed}px, '
              f'first hover frame={first_hover}, press frames={samples}', flush=True)
        assert near_width(pressed, PRESSED, probe.scale), f'wrong settled pressed width: {samples}'
        assert pressed < resting < hovered, f'wrong glyph width ordering: {pressed}, {resting}, {hovered}'
        if reduced:
            # The new fill identifies that the input arrived. A late first
            # capture can verify the endpoint but not the speed of reaching it.
            for name, (first_ms, first_width), previous, endpoint in (
                ('hover', first_hover, resting, hovered), ('press', samples[0], hovered, pressed),
            ):
                if first_ms <= 75:
                    assert first_width != previous and abs(first_width - endpoint) <= 1, (
                        f'early reduced-motion {name} frame still scaled: {first_width} vs {endpoint}px')
                else:
                    print(f'Reduced-motion {name} timing inconclusive: first frame took {first_ms} ms',
                          flush=True)
        else:
            minimum = hovered
            for _, width in samples:
                assert pressed - PIXEL_TOLERANCE <= width <= minimum + PIXEL_TOLERANCE, (
                    f'checked hover-to-press glyph was not monotonic: {samples}')
                minimum = min(minimum, width)
            if samples[0][0] <= 75:
                assert any(pressed < width < hovered for _, width in samples), (
                    f'checked hover-to-press glyph never showed an intermediate width: {samples}')
            elif not any(pressed < width < hovered for _, width in samples):
                print('Normal-motion interpolation inconclusive: first pressed frame was late', flush=True)
        clear_hover(probe.hwnd, origin)
        wait_sample(probe, rect, lambda s: checked_pose(probe, s, REST, ACCENT) and s[1] == resting,
                    'checked ring did not return to rest after release')
    wait_options(probe, 'Option 1')


def check_unchecked_ring(probe):
    row = radio(tree(probe), 'Option 2')
    origin = helpers.client_origin(probe.hwnd)
    rect = ring_rect(probe, row, origin)
    point = point_in_client(probe, row, origin)
    with pointer_window(probe.hwnd):
        clear_hover(probe.hwnd, origin)
        image = frame(probe)
        page = image.getpixel((image.width - 8, 8))
        expected = [blend(BLACK, page, alpha / 255) for alpha in (6, 15, 24)]
        resting, _ = wait_sample(probe, rect, lambda s: distance(s[0], expected[0]) <= 5,
                                 'unchecked rest fill is not the 2.4% wash')
        hover_at(point, origin)
        hovered, width = wait_sample(probe, rect, lambda s: distance(s[0], expected[1]) <= 5,
                                     'unchecked hover fill is not the 6% wash')
        assert width == 0, 'unchecked hover incorrectly showed a white glyph'
        wait_options(probe, 'Option 1')
        with held_click(probe, point, native_pointer=True):
            pressed, _ = wait_sample(probe, rect, lambda s: distance(s[0], expected[2]) <= 5
                                     and near_width(s[1], PRESSED, probe.scale),
                                     'unchecked press did not show the 9.4% wash and 8 DIP dot')
            assert option_state(tree(probe), 'Option 1'), 'press selected the option before release'
        assert sum(pressed) < sum(hovered) < sum(resting), (resting, hovered, pressed)
        # Keep the pointer on the row until Windows dispatches the release.
        wait_options(probe, 'Option 2')
        clear_hover(probe.hwnd, origin)
    wait_options(probe, 'Option 2')


def check_structure(probe):
    snapshot = tree(probe)
    exactly(snapshot, 'Options:', 'Text')
    exactly(snapshot, 'Options:', 'Group')
    assert option_state(snapshot, None), 'the Options group must open unselected with its prompt'
    assert all(radio(snapshot, name)['enabled'] for name in OPTIONS)


def check_tab_entry_and_exit(probe):
    before = tree(probe)
    assert not any(radio(before, name)['focused'] for name in OPTIONS), (
        'Options was already focused before the first Tab')
    key(probe.hwnd, TAB)
    wait_options(probe, None, 'Option 1')
    key(probe.hwnd, TAB)

    def exits():
        snapshot = tree(probe)
        return (option_state(snapshot, None)
                and not any(radio(snapshot, name)['focused'] for name in OPTIONS)
                and colour_rows(snapshot, 'Background')[0]['focused'])

    eventually(exits, 'one Tab from Options must reach Background/Green without selecting Options')
    key(probe.hwnd, TAB)
    def border_at(snapshot, name):
        rows = colour_rows(snapshot, 'Border')
        return names_with(rows, 'focused') == names_with(rows, 'selected') == (name,)

    eventually(lambda: border_at(tree(probe), 'Yellow'),
               'one Tab from Background must reach the checked Border/Yellow item')
    for vk, name in ((RIGHT, 'White'), (LEFT, 'Yellow'), (UP, 'Green')):
        key(probe.hwnd, vk)
        eventually(lambda: border_at(tree(probe), name), f'could not move within Border to {name}')
    key(probe.hwnd, LEFT)
    stays(probe, lambda s: border_at(s, 'Green'), 'horizontal group wrapped from Green')
    key(probe.hwnd, DOWN)
    eventually(lambda: border_at(tree(probe), 'Yellow'), 'could not restore Border/Yellow')
    probe.automation.request('focus Option 1')
    wait_options(probe, None, 'Option 1')
    key(probe.hwnd, 0x20)  # Space
    wait_options(probe, 'Option 1', 'Option 1')


def check_arrows(probe):
    def unchanged(name):
        stays(probe, lambda s: option_state(s, name, name),
              f'vertical group moved focus or selection away from {name}')

    probe.automation.request('focus Option 1')
    wait_options(probe, 'Option 1', 'Option 1')
    for vk in (LEFT, RIGHT, UP):
        key(probe.hwnd, vk)
        unchanged('Option 1')
    for vk, name in ((DOWN, 'Option 2'), (DOWN, 'Option 3')):
        key(probe.hwnd, vk)
        wait_options(probe, name, name)
    key(probe.hwnd, DOWN)
    unchanged('Option 3')
    key(probe.hwnd, UP)
    wait_options(probe, 'Option 2', 'Option 2')
    key(probe.hwnd, UP)
    wait_options(probe, 'Option 1', 'Option 1')


def centre_inside(item, parent):
    x, y, width, height = item['bounds']
    left, top, group_width, group_height = parent['bounds']
    return (left <= x + width / 2 < left + group_width
            and top <= y + height / 2 < top + group_height)


def colour_rows(snapshot, group):
    bounds = exactly(snapshot, group, 'Group')
    rows = []
    for name in COLOURS:
        matches = named(snapshot, name, 'RadioButton')
        assert len(matches) == 2, f'expected one {name} per colour group'
        item, = [row for row in matches if centre_inside(row, bounds)]
        assert isinstance(item['selected'], bool) and item['enabled'], item
        rows.append(item)
    return rows


def preview_rect(snapshot):
    return exactly(snapshot, 'Color preview', 'Group')['bounds']


def check_colours(probe):
    """Exercise every mapping on the same UIA-identified swatch, not page bands."""
    snapshot = tree(probe)
    for group in GROUPS:
        exactly(snapshot, group, 'Text')
    panel = preview_rect(snapshot)
    left, top, width, height = panel
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, right, bottom = round(left - ox), round(top - oy), round(left + width - ox), round(top + height - oy)
    cw, ch = helpers.client_size(probe.hwnd)
    thickness = round(10 * probe.scale)
    assert abs(height - 50 * probe.scale) <= 1, f'Color preview is not 50 DIP high: {panel}'
    assert right - x > 2 * thickness and 0 <= x < right <= cw and 0 <= y < bottom <= ch, panel
    cx, cy = (x + right) // 2, (y + bottom) // 2
    border_points = ((cx, y + thickness // 2), (cx, bottom - 1 - thickness // 2),
                     (x + thickness // 2, cy), (right - 1 - thickness // 2, cy))
    interior_points = ((cx, cy), (cx, y + thickness + 2), (cx, bottom - thickness - 3))

    def paint_matches(image, fill, stroke):
        return (all(distance(image.getpixel(p), fill) <= 5 for p in interior_points)
                and all(distance(image.getpixel(p), stroke) <= 5 for p in border_points))

    def check_preview(background, border, fill, stroke):
        def observed():
            current = tree(probe)
            assert preview_rect(current) == panel, 'the shared Color preview moved during selection'
            if (names_with(colour_rows(current, 'Background'), 'selected') != (background,)
                    or names_with(colour_rows(current, 'Border'), 'selected') != (border,)
                    or not option_state(current, 'Option 3')):
                return None
            image = frame(probe)
            return image if paint_matches(image, fill, stroke) else None
        return eventually(observed, f'Color preview: expected {background}/{border} with {fill}/{stroke}')

    initial = check_preview('Green', 'Yellow', WHITE, GOLD)
    for delta in (1, -1):
        edge = y if delta == 1 else bottom - 1
        run = 0
        while run < bottom - y and distance(initial.getpixel((cx, edge + delta * run)), GOLD) <= 5:
            run += 1
        assert abs(run - thickness) <= 1, f'Color preview does not have a 10 DIP border: {run}px'

    # Change one radio group at a time; retain the other selection and paint.
    for group, selected, background, border, fill, stroke in (
        ('Background', 'Yellow', 'Yellow', 'Yellow', YELLOW, GOLD),
        ('Border', 'Green', 'Yellow', 'Green', YELLOW, DARK_GREEN),
        ('Background', 'Green', 'Green', 'Green', GREEN, DARK_GREEN),
        ('Border', 'White', 'Green', 'White', GREEN, WHITE),
        ('Background', 'White', 'White', 'White', WHITE, WHITE),
        ('Border', 'Yellow', 'White', 'Yellow', WHITE, GOLD),
    ):
        rows = colour_rows(tree(probe), group)
        click_item(probe, rows[COLOURS.index(selected)])
        check_preview(background, border, fill, stroke)


def select_via_uia(hwnd, name):
    """The shared tree helper reads SelectionItemPattern but cannot call Select."""
    literal = "'" + name.replace("'", "''") + "'"
    script = f'''
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$root = [Windows.Automation.AutomationElement]::FromHandle([IntPtr]{hwnd})
$byName = [Windows.Automation.PropertyCondition]::new(
    [Windows.Automation.AutomationElement]::NameProperty, {literal})
$byRole = [Windows.Automation.PropertyCondition]::new(
    [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::RadioButton)
$condition = [Windows.Automation.AndCondition]::new([Windows.Automation.Condition[]]@($byName, $byRole))
$matches = $root.FindAll('Descendants', $condition)
if ($matches.Count -ne 1) {{ throw 'Expected exactly one named RadioButton' }}
$pattern = $matches[0].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern)
try {{
    $pattern.Select()
    'selected'
}} catch {{
    $errorCause = $_.Exception
    while ($errorCause -and $errorCause -isnot [Windows.Automation.ElementNotEnabledException]) {{
        $errorCause = $errorCause.InnerException
    }}
    if (-not $errorCause) {{ throw }}
    'element-not-enabled'
}}
'''
    command = base64.b64encode(script.encode('utf-16-le')).decode('ascii')
    result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-EncodedCommand', command],
                            capture_output=True, text=True, timeout=10)
    output = result.stdout.strip()
    assert result.returncode == 0 and output in ('selected', 'element-not-enabled'), (
        f'UIA Select for {name} failed: {output}\n{result.stderr}')
    return output


def check_disabled(probe):
    def disabled_state(snapshot, selection, focused=None):
        rows = [radio(snapshot, name) for name in (ENABLED, DISABLED, ANOTHER)]
        assert names_with(rows, 'enabled') == (ENABLED, ANOTHER), 'wrong disabled group UIA states'
        standalone = radio(snapshot, DISABLED_ON)
        assert not standalone['enabled'] and standalone['selected'], 'standalone disabled radio lost its state'
        assert named(snapshot, DISABLED_STATUS, 'Text'), 'a disabled callback ran'
        assert option_state(snapshot, 'Option 3'), 'the disabled group changed the Options group'
        return (names_with(rows, 'selected') == (selection,)
                and (focused is None or names_with(rows, 'focused') == (focused,)))

    snapshot = tree(probe)
    group = exactly(snapshot, 'Disabled options', 'Group')
    assert all(centre_inside(radio(snapshot, name), group) for name in (ENABLED, DISABLED, ANOTHER))
    assert not centre_inside(radio(snapshot, DISABLED_ON), group), 'disabled checked radio must be standalone'
    assert disabled_state(snapshot, ENABLED)
    for name in (DISABLED, DISABLED_ON):
        click_item(probe, radio(tree(probe), name))
        stays(probe, lambda s: disabled_state(s, ENABLED), f'disabled click on {name} changed selection')
        outcome = select_via_uia(probe.hwnd, name)
        stays(probe, lambda s: disabled_state(s, ENABLED), f'UIA Select on {name} changed selection')
        print(f'UIA Select on {name}: {outcome}; no activation', flush=True)

    probe.automation.request('focus ' + ENABLED)
    eventually(lambda: disabled_state(tree(probe), ENABLED, ENABLED), 'could not focus enabled radio')
    for vk, selection in ((DOWN, ANOTHER), (UP, ENABLED)):
        key(probe.hwnd, vk)
        eventually(lambda: disabled_state(tree(probe), selection, selection),
                   f'arrow did not skip the disabled option to {selection}')
    assert select_via_uia(probe.hwnd, ANOTHER) == 'selected', 'enabled UIA Select was rejected'
    eventually(lambda: disabled_state(tree(probe), ANOTHER), 'enabled UIA Select did not update selection')


def check_wrapped(probe):
    _, _, width, height = radio(tree(probe), WRAPPED)['bounds']
    assert round(width / probe.scale) == 260, f'the wrapped row is {width / probe.scale} DIP wide'
    assert round(height / probe.scale) > 32, 'the label did not wrap'


def select_first(probe):
    click_item(probe, radio(tree(probe), 'Option 1'))
    wait_options(probe, 'Option 1')


def exercise(probe):
    check_structure(probe)
    check_wrapped(probe)
    check_tab_entry_and_exit(probe)
    select_first(probe)
    check_checked_ring(probe)
    check_arrows(probe)
    check_unchecked_ring(probe)
    click_item(probe, radio(tree(probe), 'Option 3'))
    wait_options(probe, 'Option 3')
    check_colours(probe)
    check_disabled(probe)


def check_dark(probe):
    check_structure(probe)
    select_first(probe)
    snapshot, origin = tree(probe), helpers.client_origin(probe.hwnd)
    checked, unchecked = (ring_rect(probe, radio(snapshot, name), origin) for name in OPTIONS[:2])
    page = frame(probe)
    expected = blend(BLACK, page.getpixel((page.width - 8, 8)), 25 / 255)
    wait_sample(probe, checked, lambda s: distance(s[0], (76, 194, 255)) <= 10,
                'dark accent fill is not #4CC2FF')
    wait_sample(probe, unchecked, lambda s: distance(s[0], expected) <= 6,
                'dark unchecked fill is not the #19000000 overlay')


def check_contrast(probe):
    """Black page, Highlight ring and dot, HighlightText selected fill."""
    check_structure(probe)
    select_first(probe)
    snapshot, origin = tree(probe), helpers.client_origin(probe.hwnd)
    checked, unchecked = (ring_rect(probe, radio(snapshot, name), origin) for name in OPTIONS[:2])
    x, y, size = checked
    highlight = YELLOW

    def contrast_frame():
        image = frame(probe)
        dot = image.getpixel((x + size // 2, y + size // 2))
        return image if distance(dot, highlight) <= 24 else None

    image = eventually(contrast_frame, 'the high contrast selected dot is not Highlight')
    page = image.getpixel((x + size // 2, y - round(3 * probe.scale)))
    assert distance(page, BLACK) <= 8, f'the high contrast page is {page}'
    inner = image.getpixel((x + round(3 * probe.scale), y + size // 2))
    assert distance(inner, BLACK) <= 12, f'the selected fill is {inner}, not HighlightText'
    stroke = max((image.getpixel((x + size // 2, y + i)) for i in range(4)), key=sum)
    assert distance(stroke, highlight) <= 60, f'the selected stroke is {stroke}, not Highlight'
    dx, dy, _ = unchecked
    edge = max(image.getpixel((dx + i, dy + size // 2)) for i in range(4))
    assert min(edge) > 200, f'the unchecked ring stroke is {edge}, not ButtonText'


def check_reduced(probe):
    check_structure(probe)
    select_first(probe)
    check_checked_ring(probe, reduced=True)


def render(flags, out, name, exercise_case):
    with (out / f'{name}-stderr.txt').open('w', encoding='utf-8') as errors:
        app = subprocess.Popen([str(ROOT / 'target' / 'debug' / 'radio_button.exe'), *flags],
                               stdout=subprocess.DEVNULL, stderr=errors)
        hwnd = None
        try:
            def window():
                assert app.poll() is None, f'the specimen exited with {app.returncode}: {errors.name}'
                try:
                    return helpers.find_window(app.pid)
                except RuntimeError:
                    return None
            hwnd = eventually(window, 'the specimen never showed a window', timeout=10)
            automation = BoundedAutomation(hwnd, errors)
            try:
                automation.start()
                probe = Probe(hwnd, out, automation)
                eventually(lambda: named(tree(probe), 'Select an option.', 'Text'),
                           'initial Options prompt did not appear in UIA')
                exercise_case(probe)
                frame(probe).save(out / f'{name}.png')
            finally:
                automation.close()
        finally:
            close_app(app, hwnd)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-radio-button-specimen')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)

    render(['--light'], arguments.out, 'light', exercise)
    render(['--dark'], arguments.out, 'dark', check_dark)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    render(['--light', '--reduced-motion'], arguments.out, 'reduced-motion', check_reduced)
    print('RadioButton specimen: page, fills, glyph geometry, keyboard, disabled and colours passed')


if __name__ == '__main__':
    main()
