"""Exercise the standalone DatePicker specimen without taking the desktop.

Every press, pointer move and key goes through PostMessageW, and frames come
from PrintWindow on the specimen window and its own NSH popup window. Nothing
moves the real cursor, activates or moves the window, or grabs the screen. UIA
is used only for labels, bounds and states between interactions; animation
frames are captured without UIA in the loop.

Cases: light (interaction, geometry, opening clip, immediate close and
reopen), dark, high-contrast preview, reduced motion, disabled/enabled,
and near-bottom.
"""
from datetime import date
import calendar as pycalendar
import ctypes as c
from ctypes import wintypes as w
import json
import time
import numpy as np
from smoke_windows import capture, click, eventually, helpers, key, u
from specimen_cli import run

FIELD = 'Date'
POPUP_CLASS = 'NshPopup'

ACCENT = {
    'light': (0, 103, 192),
    'dark': (76, 194, 255),
    'high-contrast-preview': (255, 255, 0),
}
SURFACE = {
    'light': (255, 255, 255),
    'dark': (0x29, 0x29, 0x29),
}
FIELD_WIDTH = 300.0
FIELD_HEIGHT = 32.0
FLYOUT_HEIGHT = 398.0
FLYOUT_BORDER = 1.0
# WinUI positions the presenter so the 40 DIP highlight row is centred on the
# 32 DIP field: the flyout centre sits 20.5 DIP below the field centre.
FLYOUT_CENTER_FROM_FIELD_CENTER = 20.5
FLYOUT_TOP_FROM_FIELD_TOP = -(FLYOUT_HEIGHT / 2.0 - 16.0 - FLYOUT_CENTER_FROM_FIELD_CENTER)
# Inside the 398 DIP presenter, the highlight row spans 158.5..198.5 DIP
# (1 DIP border + 157.5 DIP host offset); 153 DIP is above the highlight row,
# so the sample point stays on the plain surface through the opening clip.
SAMPLE_X = 12.0
SAMPLE_Y = 153.0


def pid_of(probe):
    owner = w.DWORD()
    u.GetWindowThreadProcessId(probe.hwnd, c.byref(owner))
    return owner.value


def popup_windows(pid):
    found = []
    proc = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)

    def visit(hwnd, _):
        owner = w.DWORD()
        u.GetWindowThreadProcessId(hwnd, c.byref(owner))
        if owner.value == pid and u.IsWindowVisible(hwnd):
            name = c.create_unicode_buffer(64)
            u.GetClassNameW(hwnd, name, 64)
            if name.value == POPUP_CLASS:
                found.append(hwnd)
        return True

    u.EnumWindows(proc(visit), 0)
    return found


def popup(probe):
    matches = popup_windows(pid_of(probe))
    assert len(matches) <= 1, f'expected one NSH popup, found {len(matches)}'
    return matches[0] if matches else None


def tree(probe):
    last = None
    for _ in range(12):
        try:
            return probe.automation.request('tree', timeout=15)
        except AssertionError as error:
            last = error
            time.sleep(0.05)
    raise last


def one(probe, name, role=None):
    matches = [
        node for node in tree(probe)
        if node['name'] == name and (role is None or node['role'] == 'ControlType.' + role)
    ]
    assert len(matches) == 1, f'{name!r} ({role}) appears {len(matches)} times'
    return matches[0]


def trigger(probe):
    return one(probe, FIELD, 'Button')


def expanded(probe):
    return trigger(probe)['expanded']


def readout(probe, prefix):
    names = [
        node['name'] for node in tree(probe)
        if node['role'] == 'ControlType.Text' and node['name'].startswith(prefix)
    ]
    assert len(names) == 1, f'expected one {prefix!r} readout, got {names}'
    return names[0][len(prefix):]


def wait_state(probe, selected, changes):
    eventually(
        lambda: readout(probe, 'Selected: ') == selected
        and readout(probe, 'Changes: ') == str(changes),
        f'state never became Selected: {selected!r}, Changes: {changes}',
        timeout=8,
        interval=0.08,
    )


def wait_expanded(probe, expected, *, popup_expected=None):
    def current():
        if expanded(probe) != expected:
            return False
        if popup_expected is None:
            return True
        return (popup(probe) is not None) == popup_expected

    eventually(
        current,
        f'trigger never reached {expected} with popup={popup_expected}',
        timeout=8,
        interval=0.05,
    )


def trigger_point(probe):
    bounds = trigger(probe)['bounds']
    origin = helpers.client_origin(probe.hwnd)
    return (
        round(bounds[0] + bounds[2] / 2 - origin[0]),
        round(bounds[1] + bounds[3] / 2 - origin[1]),
    )


def press_trigger(probe):
    click(probe.hwnd, *trigger_point(probe))


def node_on_popup(probe, name, role):
    node = one(probe, name, role)
    popup_hwnd = popup(probe)
    assert popup_hwnd is not None, 'popup is not open'
    origin = helpers.client_origin(popup_hwnd)
    width, height = helpers.client_size(popup_hwnd)
    x = round(node['bounds'][0] + node['bounds'][2] / 2 - origin[0])
    y = round(node['bounds'][1] + node['bounds'][3] / 2 - origin[1])
    assert 0 <= x < width and 0 <= y < height, (
        f'{name!r} at ({x}, {y}) is outside the popup client ({width}x{height})'
    )
    return popup_hwnd, x, y


def click_node_on_popup(probe, name, role='Button'):
    popup_hwnd, x, y = node_on_popup(probe, name, role)
    click(popup_hwnd, x, y)


def click_node_on_main(probe, name, role):
    bounds = one(probe, name, role)['bounds']
    origin = helpers.client_origin(probe.hwnd)
    click(
        probe.hwnd,
        round(bounds[0] + bounds[2] / 2 - origin[0]),
        round(bounds[1] + bounds[3] / 2 - origin[1]),
    )


def key_popup(probe, vk):
    # NSH popups are non-activating: the owner window keeps OS keyboard focus
    # and routes keys to the focused element inside the overlay.
    assert popup(probe) is not None, 'popup is not open'
    key(probe.hwnd, vk)


def selected_items(probe):
    return [
        node['name'] for node in tree(probe)
        if node['role'] == 'ControlType.ListItem' and node['selected'] is True
    ]


def wait_selected(probe, expected):
    eventually(
        lambda: sorted(selected_items(probe)) == sorted(expected),
        f'selected items never became {sorted(expected)}; got {sorted(selected_items(probe))}',
        timeout=8,
        interval=0.05,
    )


def wait_focus(probe, column):
    eventually(
        lambda: any(
            node['name'] == column and node['role'] == 'ControlType.List' and node['focused']
            for node in tree(probe)
        ),
        f'{column} selector never took keyboard focus',
        timeout=8,
        interval=0.03,
    )


def month_name(month):
    return pycalendar.month_name[month]


def today_parts():
    today = date.today()
    return today.year, today.month, today.day


def wait_open_settled(probe):
    """Wait until the flyout is laid out and the opening clip rest."""
    started = time.monotonic()
    wait_expanded(probe, 'Expanded', popup_expected=True)
    last_box = None
    stable_since = None
    deadline = time.monotonic() + 2.5
    image = None
    while time.monotonic() < deadline:
        hwnd = popup(probe)
        if hwnd is not None:
            try:
                image = capture(hwnd, output_size=None)
            except OSError:
                image = None
            box = image.getbbox() if image is not None else None
            if box is not None:
                now = time.monotonic()
                if box == last_box:
                    if (
                        stable_since is not None
                        and now - stable_since >= 0.20
                        and now - started >= 0.35
                    ):
                        return hwnd, image
                else:
                    last_box = box
                    stable_since = now
        time.sleep(0.02)
    raise AssertionError('DatePicker flyout did not settle open')


def window_box_on_screen(hwnd, image):
    box = image.getbbox()
    assert box is not None, 'empty popup image'
    origin = helpers.client_origin(hwnd)
    return (origin[0] + box[0], origin[1] + box[1], origin[0] + box[2], origin[1] + box[3])


def sample_point(final_box, scale, y=SAMPLE_Y):
    """A fixed window-image point inside the closing band and on the surface."""
    return (
        final_box[0] + round(SAMPLE_X * scale),
        final_box[1] + round(y * scale),
    )


def work_area():
    area = w.RECT()
    assert u.SystemParametersInfoW(0x30, 0, c.byref(area), 0)
    return area


def surface_sample(image, surface_color, scale):
    box = image.getbbox()
    assert box is not None
    point = sample_point(box, scale)
    assert image.getpixel(point) == surface_color, (
        f'sample {image.getpixel(point)} is not surface {surface_color}'
    )
    return point


def collect_open(probe, *, max_ms=1500, stop_on_settle=True):
    """Post the trigger press and capture every visible popup frame."""
    frames = []
    pid = pid_of(probe)
    point = trigger_point(probe)
    started = time.perf_counter()
    click(probe.hwnd, *point)
    last_box = None
    stable_since = None
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        if elapsed > max_ms:
            break
        matches = popup_windows(pid)
        if matches:
            try:
                image = capture(matches[0], output_size=None)
            except OSError:
                image = None
            if image is not None:
                frames.append((elapsed, image))
                box = image.getbbox()
                if box is not None and stop_on_settle:
                    now = time.perf_counter()
                    if box == last_box and stable_since is not None:
                        if now - stable_since >= 0.20 and elapsed >= 380.0:
                            break
                    else:
                        last_box = box
                        stable_since = now
        time.sleep(0)
    assert frames, 'the popup never appeared'
    return frames


def collect_close(probe, *, max_ms=1200, point=None):
    """Post a press to close (Dismiss by default) and capture clip/fade frames."""
    frames = []
    pid = pid_of(probe)
    if point is None:
        popup_hwnd, x, y = node_on_popup(probe, 'Dismiss', 'Button')
        point = (popup_hwnd, x, y)
    started = time.perf_counter()
    click(*point)
    gone_at = None
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        if elapsed > max_ms:
            break
        matches = popup_windows(pid)
        if matches:
            gone_at = None
            try:
                image = capture(matches[0], output_size=None)
            except OSError:
                image = None
            frames.append((elapsed, image))
        else:
            frames.append((elapsed, None))
            if gone_at is None:
                gone_at = time.perf_counter()
            elif time.perf_counter() - gone_at >= 0.06:
                break
        time.sleep(0)
    return frames


def record_frames(frames, sample):
    records = []
    for elapsed, image in frames:
        if image is None:
            records.append({'ms': round(elapsed, 1), 'top': None, 'bottom': None, 'sample': None})
            continue
        box = image.getbbox()
        if box is None:
            records.append({'ms': round(elapsed, 1), 'top': None, 'bottom': None, 'sample': None})
        else:
            pixel = image.getpixel(sample)
            records.append({
                'ms': round(elapsed, 1),
                'top': box[1],
                'left': box[0],
                'right': box[2],
                'bottom': box[3],
                'height': box[3] - box[1],
                'sample': list(pixel),
            })
    return records


def check_show(records, full_height, *, label):
    visible = [(i, record) for i, record in enumerate(records) if record['top'] is not None]
    assert visible, f'{label}: popup never painted'
    first_index, first = visible[0]
    last = visible[-1][1]
    heights = [record['height'] for _, record in visible]
    assert all(b >= a - 1 for a, b in zip(heights, heights[1:])), (
        f'{label}: clip height moved backward: {heights}'
    )
    assert len(set(heights)) >= 3, f'{label}: too few intermediate clip heights: {heights}'
    assert first['height'] <= full_height * 0.65, (
        f'{label}: expected a 50% starting clip, got {first["height"]} of {full_height}'
    )
    assert abs(last['height'] - full_height) <= 2, (
        f'{label}: final height {last["height"]} is not {full_height}'
    )
    tops = [record['top'] for _, record in visible]
    bottoms = [record['bottom'] for _, record in visible]
    assert all(b <= a + 1 for a, b in zip(tops, tops[1:])), (
        f'{label}: clip top moved down during open: {tops}'
    )
    assert all(b >= a - 1 for a, b in zip(bottoms, bottoms[1:])), (
        f'{label}: clip bottom moved up during open: {bottoms}'
    )
    assert tops[-1] <= tops[0] and bottoms[-1] >= bottoms[0]
    samples = [record['sample'][0] for _, record in visible]
    assert all(value >= 252 for value in samples), (
        f'{label}: opening faded instead of clipping: {samples}'
    )
    changes = [
        record['ms'] for (_, previous), (_, record) in zip(visible, visible[1:])
        if record['height'] != previous['height']
    ]
    assert changes, f'{label}: clip height never changed'
    motion_ms = changes[-1] - first['ms']
    assert 90.0 <= motion_ms <= 450.0, (
        f'{label}: clip transition took {motion_ms:.1f} ms'
    )
    return {
        'first_visible_ms': first['ms'],
        'first_height': first['height'],
        'final_height': last['height'],
        'motion_ms': round(motion_ms, 1),
        'last_change_ms': changes[-1],
        'first_frame': visible[0][0],
        'last_frame': len(records) - 1,
    }


def check_hide(records, full, full_height, *, label):
    """Closing is immediate: no clip contraction, no fade, quick unmount."""
    visible = [(i, record) for i, record in enumerate(records) if record['top'] is not None]
    assert visible, f'{label}: popup never painted before closing'
    last_index, last = visible[-1]
    assert last_index + 1 < len(records) and records[last_index + 1]['top'] is None, (
        f'{label}: popup did not unmount after closing'
    )
    heights = [record['height'] for _, record in visible]
    samples = [record['sample'][0] for _, record in visible]
    assert all(abs(height - full_height) <= 2 for height in heights), (
        f'{label}: closing animated the clip height: {heights}'
    )
    assert all(sample >= full - 3 for sample in samples), (
        f'{label}: closing faded the flyout: {samples}'
    )
    gone_ms = records[last_index + 1]['ms']
    assert gone_ms <= 150.0, (
        f'{label}: popup stayed mounted {gone_ms:.1f} ms after closing'
    )
    return {
        'first_visible_ms': visible[0][1]['ms'],
        'last_visible_ms': last['ms'],
        'gone_ms': gone_ms,
        'visible_frames': len(visible),
        'first_height': heights[0],
        'last_height': last['height'],
        'samples': samples,
        'first_frame': visible[0][0],
        'last_frame': last_index,
        'gone_frame': last_index + 1,
    }

def save_trace(path, records, summary=None):
    document = {'summary': summary or {}, 'frames': records}
    path.write_text(json.dumps(document, indent=2) + '\n', encoding='utf-8')


def check_geometry(probe, image, *, placement='center'):
    scale = probe.scale
    popup_hwnd = popup(probe)
    surface = window_box_on_screen(popup_hwnd, image)
    bounds = trigger(probe)['bounds']
    trigger_box = (bounds[0], bounds[1], bounds[0] + bounds[2], bounds[1] + bounds[3])
    width = surface[2] - surface[0]
    height = surface[3] - surface[1]
    assert abs(width - FIELD_WIDTH * scale) <= 3, (
        f'flyout width {width}px is not {FIELD_WIDTH} DIP'
    )
    assert abs(height - FLYOUT_HEIGHT * scale) <= 4, (
        f'flyout height {height}px is not {FLYOUT_HEIGHT} DIP'
    )
    center_offset = (surface[0] + surface[2]) / 2 - (trigger_box[0] + trigger_box[2]) / 2
    assert abs(center_offset) <= 3, f'flyout is off-centre horizontally by {center_offset}px'
    field_center = (trigger_box[1] + trigger_box[3]) / 2
    flyout_center = (surface[1] + surface[3]) / 2
    vertical = flyout_center - field_center
    if placement == 'center':
        expected = FLYOUT_CENTER_FROM_FIELD_CENTER * scale
        assert abs(vertical - expected) <= 3, (
            f'flyout centre offset {vertical}px is not {expected}px'
        )
        top_delta = surface[1] - trigger_box[1]
        expected_top = FLYOUT_TOP_FROM_FIELD_TOP * scale
        assert abs(top_delta - expected_top) <= 3, (
            f'flyout top offset {top_delta}px is not {expected_top}px'
        )
    elif placement == 'clamped':
        # A bottom-edge field's flyout is clamped inside the work area with
        # the 4 DIP overlay margin, staying horizontally centred on the field.
        area = work_area()
        margin = round(4.0 * scale)
        assert abs(area.bottom - margin - surface[3]) <= 3, (
            f'clamped flyout bottom {surface[3]}px is not {area.bottom - margin}px'
        )
        assert vertical < 0, (
            f'clamped flyout should sit above the field, got {vertical}px'
        )
    return {
        'surface': surface,
        'trigger': trigger_box,
        'vertical_offset_px': vertical,
        'placement': placement,
    }


def check_field(probe):
    scale = probe.scale
    item = trigger(probe)
    width, height = item['bounds'][2:]
    assert item['role'] == 'ControlType.Button'
    assert item['name'] == FIELD
    assert item['enabled']
    assert abs(width - FIELD_WIDTH * scale) <= 2, f'field width {width}px'
    assert abs(height - FIELD_HEIGHT * scale) <= 1, f'field height {height}px'
    assert any(
        node['name'] == FIELD and node['role'] == 'ControlType.Text' for node in tree(probe)
    ), 'header text is missing'


def check_initial_readouts(probe):
    assert expanded(probe) == 'Collapsed'
    assert popup(probe) is None
    wait_state(probe, 'none', 0)


def check_open_tree(probe, expected_date):
    nodes = tree(probe)
    for column in ('Month', 'Day', 'Year'):
        assert any(
            node['name'] == column and node['role'] == 'ControlType.List' for node in nodes
        ), f'{column} selector list is missing'
    for button in ('Accept', 'Dismiss'):
        assert any(
            node['name'] == button and node['role'] == 'ControlType.Button' for node in nodes
        ), f'{button} button is missing'
    selected = selected_items(probe)
    assert sorted(selected) == sorted([
        month_name(expected_date.month), str(expected_date.day), str(expected_date.year)
    ]), f'selected items {selected} do not match preview {expected_date}'


def adjacent_day(today):
    if today.day > 1:
        return date(today.year, today.month, today.day - 1)
    return date(today.year, today.month, today.day + 1)


def previous_month(year, month):
    if month == 1:
        return year - 1, 12
    return year, month - 1


def light_case(probe):
    scale = probe.scale
    today = date.today()
    chosen = adjacent_day(today)
    other = today
    check_initial_readouts(probe)
    check_field(probe)
    capture(probe.hwnd, output_size=None).save(probe.out / 'before.png')

    frames = collect_open(probe)
    final_image = frames[-1][1]
    final_box = final_image.getbbox()
    sample = sample_point(final_box, scale)
    records = record_frames(frames, sample)
    summary = check_show(records, round(FLYOUT_HEIGHT * scale), label='show')
    save_trace(probe.out / 'show-trace.json', records, summary)
    for name, index in (
        ('show-first.png', summary['first_frame']),
        ('show-mid.png', summary['last_frame']),
        ('show-final.png', summary['last_frame']),
    ):
        frames[index][1].save(probe.out / name)
    candidates = [
        i for i, record in enumerate(records)
        if record['top'] is not None
        and record['height'] not in (summary['first_height'], summary['final_height'])
    ]
    assert candidates, 'show: no intermediate frame for the mid-evidence shot'
    mid_index = min(
        candidates,
        key=lambda i: abs(records[i]['height'] - round(FLYOUT_HEIGHT * scale) * 0.75),
    )
    frames[mid_index][1].save(probe.out / 'show-mid.png')

    check_open_tree(probe, today)
    geometry = check_geometry(probe, final_image)
    (probe.out / 'geometry.json').write_text(json.dumps(geometry, indent=2) + '\n', encoding='utf-8')
    final_image.save(probe.out / 'hide-before.png')

    # Selecting a day previews without committing; Accept commits once.
    click_node_on_popup(probe, str(chosen.day), 'ListItem')
    wait_selected(probe, [month_name(chosen.month), str(chosen.day), str(chosen.year)])
    wait_state(probe, 'none', 0)
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)
    capture(probe.hwnd, output_size=None).save(probe.out / 'selected.png')

    # Reopening previews the committed date; Dismiss discards a new preview.
    press_trigger(probe)
    wait_open_settled(probe)
    check_open_tree(probe, chosen)
    click_node_on_popup(probe, str(other.day), 'ListItem')
    wait_selected(probe, [month_name(other.month), str(other.day), str(other.year)])
    close_frames = collect_close(probe)
    close_records = record_frames(close_frames, sample)
    close_summary = check_hide(
        close_records, 255, round(FLYOUT_HEIGHT * scale), label='hide'
    )
    save_trace(probe.out / 'hide-trace.json', close_records, close_summary)
    for name, index in (
        ('hide-first.png', close_summary['first_frame']),
        ('hide-last.png', close_summary['last_frame']),
    ):
        close_frames[index][1].save(probe.out / name)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)

    # Escape discards the preview too.
    press_trigger(probe)
    wait_open_settled(probe)
    click_node_on_popup(probe, str(other.day), 'ListItem')
    wait_selected(probe, [month_name(other.month), str(other.day), str(other.year)])
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)

    # Keyboard: Down wraps the month, Right/Left moves focus, Home/End jump,
    # Enter accepts.
    press_trigger(probe)
    wait_open_settled(probe)
    year, month, _ = today.year, today.month, today.day
    next_month = 1 if month == 12 else month + 1
    last_day = pycalendar.monthrange(year, month)[1]
    key_popup(probe, 0x28)  # Down
    wait_selected(probe, [month_name(next_month), str(chosen.day), str(year)])
    key_popup(probe, 0x27)  # Right -> Day
    wait_focus(probe, 'Day')
    key_popup(probe, 0x24)  # Home -> day 1
    wait_selected(probe, [month_name(next_month), '1', str(year)])
    key_popup(probe, 0x23)  # End -> last day of next month
    next_last = pycalendar.monthrange(year, next_month)[1]
    wait_selected(probe, [month_name(next_month), str(next_last), str(year)])
    key_popup(probe, 0x25)  # Left -> Month
    wait_focus(probe, 'Month')
    key_popup(probe, 0x26)  # Up -> previous month (original)
    wait_selected(probe, [month_name(month), str(min(next_last, last_day)), str(year)])
    key_popup(probe, 0x27)  # Right -> Day
    wait_focus(probe, 'Day')
    key_popup(probe, 0x24)  # Home
    key_popup(probe, 0x23)  # End -> last day of the original month
    wait_selected(probe, [month_name(month), str(last_day), str(year)])
    key_popup(probe, 0x0D)  # Enter accepts
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    final_date = date(year, month, last_day)
    wait_state(probe, final_date.isoformat(), 2)

    # A press outside the flyout closes it and discards the preview.
    press_trigger(probe)
    wait_open_settled(probe)
    click_node_on_popup(probe, str(chosen.day), 'ListItem')
    width, height = helpers.client_size(probe.hwnd)
    outside_frames = collect_close(probe, point=(probe.hwnd, 20, height - 40))
    outside_records = record_frames(outside_frames, sample)
    outside_summary = check_hide(
        outside_records, 255, round(FLYOUT_HEIGHT * scale), label='outside-hide'
    )
    save_trace(probe.out / 'outside-hide-trace.json', outside_records, outside_summary)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, final_date.isoformat(), 2)

    interrupt_show(probe, scale, final_date)
    reopen_after_close(probe, scale, final_date)
    check_month_wrap_animation(probe, scale, final_date)



def selected_row_y(image, column_bounds, origin, scale):
    """Mean y of the moving selected-row band inside a light selector column."""
    x0, y0, w, h = column_bounds
    x = round(x0 - origin[0] + 8 * scale)
    top = max(0, round(y0 - origin[1]))
    bottom = min(image.height, round(y0 - origin[1] + h))
    ys = []
    for y in range(top, bottom):
        r, g, b = image.getpixel((x, y))[:3]
        gray = 240 <= r <= 251 and r == g == b
        over_highlight = r == 0 and 95 <= g <= 101 and 180 <= b <= 188
        if gray or over_highlight:
            ys.append(y)
    return None if not ys else sum(ys) / len(ys)


def column_darkness(image, column_bounds, origin, scale):
    """Mean ink darkness per row inside the column, plus its image top."""
    arr = np.asarray(image.convert('RGB'), dtype=np.int16)
    x0, y0, w, h = column_bounds
    left = max(0, round(x0 - origin[0] + 8 * scale))
    right = min(arr.shape[1], round(x0 - origin[0] + w - 8 * scale))
    top = max(0, round(y0 - origin[1]))
    bottom = min(arr.shape[0], round(y0 - origin[1] + h))
    crop = arr[top:bottom, left:right, :]
    profile = 255.0 - crop.mean(axis=2).mean(axis=1)
    return top, profile


def profile_shift(frame_profile, settled_profile, band_mask, max_shift):
    """Vertical pixel shift that best aligns a frame's text with the settled frame."""
    n = len(settled_profile)
    best_s = 0
    best_score = None
    for shift in range(-max_shift, max_shift + 1):
        if shift >= 0:
            a = frame_profile[shift:]
            b = settled_profile[:n - shift]
            mask_a = band_mask[shift:]
            mask_b = band_mask[:n - shift]
        else:
            a = frame_profile[:n + shift]
            b = settled_profile[-shift:]
            mask_a = band_mask[:n + shift]
            mask_b = band_mask[-shift:]
        valid = ~(mask_a | mask_b)
        if valid.sum() < 10:
            continue
        diff = a[valid] - b[valid]
        score = float((diff * diff).mean())
        if best_score is None or score < best_score:
            best_score, best_s = score, shift
    return best_s


def stray_gray_pixels(image, column_bounds, origin, scale, band_mask, top):
    """Count grey hover-like row pixels outside the fixed highlight band."""
    arr = np.asarray(image.convert('RGB'), dtype=np.int16)
    x0, y0, w, h = column_bounds
    x = round(x0 - origin[0] + 8 * scale)
    start = max(0, round(y0 - origin[1]))
    end = min(arr.shape[0], round(y0 - origin[1] + h))
    col = arr[start:end, x, :]
    gray = (
        (col[:, 0] == col[:, 1])
        & (col[:, 1] == col[:, 2])
        & (col[:, 0] >= 240)
        & (col[:, 0] <= 251)
    )
    offset = start - top
    mask = band_mask[offset:offset + len(col)]
    return int((gray & ~mask).sum())


def collect_month_step(probe, hwnd, column, origin, scale, vk, expected):
    """Press a month step key and sample the scrolling text's vertical motion."""
    frames = []
    started = time.perf_counter()
    key(probe.hwnd, vk)
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        frames.append((elapsed, capture(hwnd, output_size=None)))
        if elapsed > 380.0:
            break
        time.sleep(0.005)
    wait_selected(probe, expected)
    settled_image = capture(hwnd, output_size=None)
    settled = selected_row_y(settled_image, column['bounds'], origin, scale)
    assert settled is not None, f'month step {expected}: no selected row band'
    top, settled_profile = column_darkness(settled_image, column['bounds'], origin, scale)
    ys = top + np.arange(len(settled_profile))
    band_mask = np.abs(ys - settled) <= 20.0 * scale + 4.0
    row_px = 40.0 * scale
    max_shift = round(row_px * 1.4)
    deviations = []
    trace_frames = []
    stray_max = 0
    for elapsed, image in frames:
        _, profile = column_darkness(image, column['bounds'], origin, scale)
        shift = profile_shift(profile, settled_profile, band_mask, max_shift)
        deviations.append((elapsed, abs(shift)))
        trace_frames.append((elapsed, shift))
        stray_max = max(
            stray_max,
            stray_gray_pixels(image, column['bounds'], origin, scale, band_mask, top),
        )
    trace = {
        'expected': expected,
        'settled_y': round(settled, 1),
        'stray_gray_px': stray_max,
        'frames': [(round(ms, 1), shift) for ms, shift in trace_frames],
    }
    return check_month_step_trace(trace, row_px)


def check_month_step_trace(trace, row_px):
    """Assert a month step animated smoothly without a travelling grey band."""
    expected = trace['expected']
    assert trace['stray_gray_px'] == 0, (
        f'month step {expected}: grey row fill visible during scroll '
        f"({trace['stray_gray_px']} px outside highlight)"
    )
    deviations = [(ms, abs(shift)) for ms, shift in trace['frames']]
    peak = max(dev for _, dev in deviations)
    assert peak >= row_px * 0.45, (
        f'month step {expected}: selected row jumped instead of animating '
        f'(peak {peak:.1f}px, row {row_px:.1f}px)'
    )
    moving = [ms for ms, dev in deviations if dev >= row_px * 0.08]
    assert len(moving) >= 4, f'month step {expected}: too few moving frames ({len(moving)})'
    span = moving[-1] - moving[0]
    assert 80.0 <= span <= 450.0, (
        f'month step {expected}: motion span {span:.1f} ms'
    )
    return {
        **trace,
        'peak_px': round(peak, 1),
        'moving_frames': len(moving),
        'span_ms': round(span, 1),
    }


def check_month_wrap_animation(probe, scale, selected):
    """Dec -> Jan and Jan -> Dec wrap steps must animate like Jan -> Feb."""
    press_trigger(probe)
    wait_open_settled(probe)
    wait_focus(probe, 'Month')
    # Reach December with keyboard steps so the check works on any run date.
    current = selected
    while current.month != 12:
        next_month = current.month + 1
        last = pycalendar.monthrange(current.year, next_month)[1]
        current = date(current.year, next_month, min(current.day, last))
        key_popup(probe, 0x28)
        wait_selected(probe, [month_name(current.month), str(current.day), str(current.year)])
    hwnd = popup(probe)
    origin = helpers.client_origin(hwnd)
    column = next(
        node for node in tree(probe)
        if node['role'] == 'ControlType.List' and node['name'] == 'Month'
    )
    day, year = str(current.day), str(current.year)
    feb_day = str(min(current.day, pycalendar.monthrange(current.year, 2)[1]))
    traces = [
        collect_month_step(probe, hwnd, column, origin, scale, 0x28, ['January', day, year]),
        collect_month_step(probe, hwnd, column, origin, scale, 0x26, ['December', day, year]),
        collect_month_step(probe, hwnd, column, origin, scale, 0x28, ['January', day, year]),
        collect_month_step(probe, hwnd, column, origin, scale, 0x28, ['February', feb_day, year]),
    ]
    (probe.out / 'wrap-animation.json').write_text(
        json.dumps(traces, indent=2) + '\n', encoding='utf-8'
    )
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, selected.isoformat(), 2)


def interrupt_show(probe, scale, selected):
    """Close while the opening clip is still growing."""
    pid = pid_of(probe)
    frames = []
    point = trigger_point(probe)
    started = time.perf_counter()
    click(probe.hwnd, *point)
    interrupted = False
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        assert elapsed < 1000, 'interrupted open never painted'
        matches = popup_windows(pid)
        if matches:
            try:
                image = capture(matches[0], output_size=None)
            except OSError:
                image = None
            if image is not None:
                frames.append((elapsed, image))
                box = image.getbbox()
                if not interrupted and box is not None and box[3] - box[1] < round(FLYOUT_HEIGHT * scale * 0.9):
                    key_popup(probe, 0x1B)
                    interrupted = True
        else:
            frames.append((elapsed, None))
            if interrupted and len(frames) > 1:
                break
        time.sleep(0)
    assert interrupted, 'never interrupted the opening transition'
    final_box = max(
        (image.getbbox() for _, image in frames if image is not None and image.getbbox()),
        key=lambda box: box[3] - box[1],
    )
    sample = sample_point(final_box, scale)
    records = record_frames(frames, sample)
    visible = [(i, record) for i, record in enumerate(records) if record['top'] is not None]
    assert visible, 'interrupted show left no frames'
    first_index, last_index = visible[0][0], visible[-1][0]
    assert all(records[i]['top'] is not None for i in range(first_index, last_index + 1)), (
        'interrupted close vanished and remounted the popup'
    )
    heights = [record['height'] for _, record in visible]
    assert max(heights) <= round(FLYOUT_HEIGHT * scale) + 2, 'clip grew past the flyout'
    assert records[-1]['top'] is None, 'popup stayed mounted'
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, selected.isoformat(), 2)
    until = time.perf_counter() + 0.45
    while time.perf_counter() < until:
        assert popup(probe) is None, 'stale open task remounted the popup'
        assert expanded(probe) == 'Collapsed'
        time.sleep(0.03)
    save_trace(probe.out / 'interrupt-show-trace.json', records)


def reopen_after_close(probe, scale, selected):
    """Reopen right after Dismiss; no stale close work may unmount it."""
    press_trigger(probe)
    wait_open_settled(probe)
    popup_hwnd, x, y = node_on_popup(probe, 'Dismiss', 'Button')
    click(popup_hwnd, x, y)
    # Press the trigger immediately, before waiting for the close commit.
    press_trigger(probe)
    wait_open_settled(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    until = time.perf_counter() + 0.45
    while time.perf_counter() < until:
        assert popup(probe) is not None, 'stale close work unmounted the reopened flyout'
        assert expanded(probe) == 'Expanded'
        time.sleep(0.03)
    wait_state(probe, selected.isoformat(), 2)
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)

def dark_case(probe):
    check_initial_readouts(probe)
    capture(probe.hwnd, output_size=None).save(probe.out / 'dark-before.png')
    press_trigger(probe)
    hwnd, image = wait_open_settled(probe)
    check_open_tree(probe, date.today())
    image.save(probe.out / 'dark-open.png')
    colors = image.getcolors(maxcolors=1_000_000)
    accent = sum(count for count, color in colors if color == ACCENT['dark'])
    assert accent > 200, f'dark accent fill missing: {accent} pixels'
    box = image.getbbox()
    sample = image.getpixel(sample_point(box, probe.scale))
    assert sample == SURFACE['dark'], f'dark flyout surface is {sample}'
    check_geometry(probe, image)
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, 'none', 0)


def contrast_case(probe):
    check_initial_readouts(probe)
    press_trigger(probe)
    hwnd, image = wait_open_settled(probe)
    check_open_tree(probe, date.today())
    image.save(probe.out / 'contrast-open.png')
    colors = image.getcolors(maxcolors=1_000_000)
    accent = sum(count for count, color in colors if color == ACCENT['high-contrast-preview'])
    assert accent > 200, f'high-contrast accent fill missing: {accent} pixels'
    box = image.getbbox()
    scale = probe.scale
    mid_y = (box[1] + box[3]) // 2
    run = 0
    for x in range(box[0], min(box[0] + round(6 * scale), box[2])):
        if image.getpixel((x, mid_y)) == (255, 255, 255):
            run += 1
        else:
            break
    assert abs(run - FLYOUT_BORDER * scale) <= 1.0, f'high-contrast border is {run}px thick'
    check_geometry(probe, image)
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)


def reduced_case(probe):
    scale = probe.scale
    check_initial_readouts(probe)
    frames = collect_open(probe, max_ms=500)
    final_image = frames[-1][1]
    final_box = final_image.getbbox()
    sample = sample_point(final_box, scale)
    records = record_frames(frames, sample)
    visible = [record for record in records if record['top'] is not None]
    assert visible, 'reduced motion showed no popup'
    assert all(record['height'] == visible[0]['height'] for record in visible), (
        f'reduced motion clipped the flyout: {[record["height"] for record in visible]}'
    )
    assert abs(visible[0]['height'] - round(FLYOUT_HEIGHT * scale)) <= 2, (
        f'reduced motion did not open at full height: {visible[0]["height"]}'
    )
    assert all(record['sample'][0] >= 252 for record in visible), (
        f'reduced motion faded instead of appearing: {[record["sample"] for record in visible]}'
    )
    final_image.save(probe.out / 'reduced-open.png')
    save_trace(probe.out / 'reduced-show-trace.json', records)
    check_open_tree(probe, date.today())
    check_geometry(probe, final_image)

    hide = collect_close(probe)
    hide_records = record_frames(hide, sample)
    visible_hide = [record for record in hide_records if record['top'] is not None]
    assert visible_hide, 'reduced motion never captured the pre-close frame'
    assert all(record['sample'][0] >= 252 for record in visible_hide), (
        f'reduced motion faded on close: {[record["sample"] for record in visible_hide]}'
    )
    gone = next((record['ms'] for record in hide_records if record['top'] is None), None)
    assert gone is not None and gone <= 150, f'reduced-motion close took {gone} ms'
    assert all(
        abs(record['height'] - round(FLYOUT_HEIGHT * scale)) <= 2
        for record in visible_hide
    ), 'reduced motion animated the close clip'
    save_trace(probe.out / 'reduced-hide-trace.json', hide_records)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, 'none', 0)

    # Interaction does not wait for any animation.
    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    eventually(
        lambda: any(node['role'] == 'ControlType.ListItem' and node['selected'] for node in tree(probe)),
        'reduced-motion selectors missing',
        timeout=8,
        interval=0.05,
    )
    chosen = adjacent_day(date.today())
    click_node_on_popup(probe, str(chosen.day), 'ListItem')
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)


def disabled_case(probe):
    check_initial_readouts(probe)
    assert not trigger(probe)['enabled'], 'disabled specimen started enabled'
    capture(probe.hwnd, output_size=None).save(probe.out / 'disabled.png')
    press_trigger(probe)
    until = time.monotonic() + 0.25
    while time.monotonic() < until:
        assert expanded(probe) == 'Collapsed'
        assert popup(probe) is None
        time.sleep(0.03)
    wait_state(probe, 'none', 0)

    click_node_on_main(probe, 'IsEnabled', 'CheckBox')
    eventually(lambda: trigger(probe)['enabled'], 'IsEnabled did not enable the field', timeout=8, interval=0.05)
    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    wait_open_settled(probe)
    check_open_tree(probe, date.today())
    capture(probe.hwnd, output_size=None).save(probe.out / 'enabled-open.png')
    chosen = adjacent_day(date.today())
    click_node_on_popup(probe, str(chosen.day), 'ListItem')
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)
    capture(probe.hwnd, output_size=None).save(probe.out / 'enabled-selected.png')


def move_specimen_near_work_area_bottom(probe):
    """Move this specimen's own window without activating it or changing z-order."""
    area, frame = w.RECT(), w.RECT()
    assert u.SystemParametersInfoW(0x30, 0, c.byref(area), 0)
    assert u.GetWindowRect(probe.hwnd, c.byref(frame))
    top = trigger(probe)['bounds'][1]
    height = trigger(probe)['bounds'][3]
    target = area.bottom - height - round(24 * probe.scale)
    assert u.SetWindowPos(
        probe.hwnd,
        None,
        area.left + 32,
        frame.top + target - top,
        0,
        0,
        0x0001 | 0x0004,  # NOSIZE | NOZORDER
    ), c.WinError()
    eventually(
        lambda: abs(trigger(probe)['bounds'][1] - target) <= 1,
        'specimen did not move the trigger near the work-area bottom',
        timeout=8,
        interval=0.05,
    )
    return target


def near_bottom_case(probe):
    check_initial_readouts(probe)
    target = move_specimen_near_work_area_bottom(probe)
    frames = collect_open(probe)
    final_image = frames[-1][1]
    final_box = final_image.getbbox()
    # Near the bottom edge the flyout is clamped upward, so the field centre
    # sits near the flyout's bottom: sample inside the bottom-anchored
    # opening band there.
    sample = sample_point(final_box, probe.scale, y=340.0)
    records = record_frames(frames, sample)
    summary = check_show(records, round(FLYOUT_HEIGHT * probe.scale), label='near-bottom')
    visible = [record for record in records if record['top'] is not None]
    first = visible[0]
    first_top_dip = (first['top'] - final_box[1]) / probe.scale
    assert first_top_dip >= 150.0, (
        f'near-bottom open clip is not anchored to the field near the bottom: '
        f'top {first_top_dip:.1f} DIP'
    )
    assert abs(first['bottom'] - final_box[3]) <= 3, (
        f'near-bottom open clip bottom {first["bottom"]} is not the flyout bottom {final_box[3]}'
    )
    check_open_tree(probe, date.today())
    geometry = check_geometry(probe, final_image, placement='clamped')
    assert geometry['trigger'][1] == target
    final_image.save(probe.out / 'near-bottom-open.png')
    save_trace(probe.out / 'near-bottom-show-trace.json', records, {
        **summary,
        **geometry,
        'trigger_target_top': target,
    })
    close_frames = collect_close(probe)
    close_records = record_frames(close_frames, sample)
    close_summary = check_hide(
        close_records, 255, round(FLYOUT_HEIGHT * probe.scale), label='near-bottom-hide'
    )
    save_trace(probe.out / 'near-bottom-hide-trace.json', close_records, close_summary)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, 'none', 0)
    press_trigger(probe)
    wait_open_settled(probe)
    check_open_tree(probe, date.today())
    chosen = adjacent_day(date.today())
    click_node_on_popup(probe, str(chosen.day), 'ListItem')
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)


CASES = {
    'light': light_case,
    'dark': dark_case,
    'high-contrast-preview': contrast_case,
    'reduced-motion': reduced_case,
    'disabled': disabled_case,
    'near-bottom': near_bottom_case,
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    run('date_picker', check, cases=tuple(CASES))
