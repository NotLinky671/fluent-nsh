"""Exercise the standalone TimePicker specimen without taking the desktop.

Every press, pointer move and key goes through PostMessageW, and frames come
from PrintWindow on the specimen window and its own NSH popup window. Nothing
moves the real cursor, activates or moves the window, or grabs the screen. UIA
is used only for labels, bounds and states between interactions; animation
frames are captured without UIA in the loop.

Cases: light (interaction, geometry, open/close trajectories and interrupted
directions), dark, high-contrast preview, reduced motion, disabled/enabled,
near-bottom, 24-hour, minute-increment and Chinese locale.
"""
import ctypes as c
from ctypes import wintypes as w
import json
import time
import numpy as np
from smoke_windows import capture, click, eventually, helpers, key, u
from specimen_cli import run

FIELD = 'Time'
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
# (1 DIP border + 157.5 DIP host offset); 153 DIP is above the highlight row
# and on the plain surface for the opening clip and immediate close.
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
    raise AssertionError('TimePicker flyout did not settle open')


def window_box_on_screen(hwnd, image):
    box = image.getbbox()
    assert box is not None, 'empty popup image'
    origin = helpers.client_origin(hwnd)
    return (origin[0] + box[0], origin[1] + box[1], origin[0] + box[2], origin[1] + box[3])


def sample_point(final_box, scale, y=SAMPLE_Y):
    """A fixed window-image point inside the opening band and on the surface."""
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
    assert box is not None, 'empty popup image'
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


def check_initial_readouts(probe, selected, changes):
    assert expanded(probe) == 'Collapsed'
    assert popup(probe) is None
    wait_state(probe, selected, changes)


def check_open_tree(probe, expected_selected, columns=('Hour', 'Minute', 'Period')):
    nodes = tree(probe)
    for column in columns:
        assert any(
            node['name'] == column and node['role'] == 'ControlType.List' for node in nodes
        ), f'{column} selector list is missing'
    for button in ('Accept', 'Dismiss'):
        assert any(
            node['name'] == button and node['role'] == 'ControlType.Button' for node in nodes
        ), f'{button} button is missing'
    selected = selected_items(probe)
    assert sorted(selected) == sorted(expected_selected), (
        f'selected items {selected} do not match preview {expected_selected}'
    )


def light_case(probe):
    scale = probe.scale
    check_initial_readouts(probe, '13:45', 0)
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

    check_open_tree(probe, ['1', '45', 'PM'])
    geometry = check_geometry(probe, final_image)
    (probe.out / 'geometry.json').write_text(json.dumps(geometry, indent=2) + '\n', encoding='utf-8')
    final_image.save(probe.out / 'hide-before.png')

    # Selecting a minute previews without committing; Accept commits once.
    click_node_on_popup(probe, '44', 'ListItem')
    wait_selected(probe, ['1', '44', 'PM'])
    wait_state(probe, '13:45', 0)
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:44', 1)
    capture(probe.hwnd, output_size=None).save(probe.out / 'selected.png')

    # Reopening previews the committed time; Dismiss discards a new preview.
    press_trigger(probe)
    wait_open_settled(probe)
    check_open_tree(probe, ['1', '44', 'PM'])
    click_node_on_popup(probe, '3', 'ListItem')
    wait_selected(probe, ['3', '44', 'PM'])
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
    wait_state(probe, '13:44', 1)

    # Escape discards the preview too.
    press_trigger(probe)
    wait_open_settled(probe)
    click_node_on_popup(probe, 'AM', 'ListItem')
    wait_selected(probe, ['1', '44', 'AM'])
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:44', 1)

    # Keyboard: Down steps the hour, Right/Left moves focus, Home/End jump,
    # period is non-looping, Enter accepts.
    press_trigger(probe)
    wait_open_settled(probe)
    key_popup(probe, 0x28)  # Down: 1 -> 2 PM
    wait_selected(probe, ['2', '44', 'PM'])
    key_popup(probe, 0x27)  # Right -> Minute
    wait_focus(probe, 'Minute')
    key_popup(probe, 0x24)  # Home -> 00
    wait_selected(probe, ['2', '00', 'PM'])
    key_popup(probe, 0x23)  # End -> 59
    wait_selected(probe, ['2', '59', 'PM'])
    key_popup(probe, 0x25)  # Left -> Hour
    wait_focus(probe, 'Hour')
    key_popup(probe, 0x28)  # Down: 2 -> 3 PM
    wait_selected(probe, ['3', '59', 'PM'])
    key_popup(probe, 0x27)  # Right -> Minute
    wait_focus(probe, 'Minute')
    key_popup(probe, 0x27)  # Right -> Period
    wait_focus(probe, 'Period')
    key_popup(probe, 0x28)  # Down stays on PM (non-looping)
    wait_selected(probe, ['3', '59', 'PM'])
    key_popup(probe, 0x26)  # Up -> AM
    wait_selected(probe, ['3', '59', 'AM'])
    key_popup(probe, 0x0D)  # Enter accepts
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '03:59', 2)

    # A press outside the flyout closes it and discards the preview.
    press_trigger(probe)
    wait_open_settled(probe)
    click_node_on_popup(probe, '4', 'ListItem')
    wait_selected(probe, ['4', '59', 'AM'])
    width, height = helpers.client_size(probe.hwnd)
    outside_frames = collect_close(probe, point=(probe.hwnd, 20, height - 40))
    outside_records = record_frames(outside_frames, sample)
    outside_summary = check_hide(
        outside_records, 255, round(FLYOUT_HEIGHT * scale), label='outside-hide'
    )
    save_trace(probe.out / 'outside-hide-trace.json', outside_records, outside_summary)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '03:59', 2)

    interrupt_show(probe, scale, '03:59', 2)
    reopen_after_close(probe, scale, '03:59', 2)
    check_hour_wrap_animation(probe, scale, '03:59', 2)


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


def collect_hour_step(probe, hwnd, column, origin, scale, vk, expected):
    """Press an hour step key and sample the scrolling text's vertical motion."""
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
    assert settled is not None, f'hour step {expected}: no selected row band'
    top, settled_profile = column_darkness(settled_image, column['bounds'], origin, scale)
    ys = top + np.arange(len(settled_profile))
    band_mask = np.abs(ys - settled) <= 20.0 * scale + 4.0
    row_px = 40.0 * scale
    max_shift = round(row_px * 1.4)
    trace_frames = []
    stray_max = 0
    for elapsed, image in frames:
        _, profile = column_darkness(image, column['bounds'], origin, scale)
        shift = profile_shift(profile, settled_profile, band_mask, max_shift)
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
    return check_hour_step_trace(trace, row_px)


def check_hour_step_trace(trace, row_px):
    """Assert an hour step animated smoothly without a travelling grey band."""
    expected = trace['expected']
    assert trace['stray_gray_px'] == 0, (
        f'hour step {expected}: grey row fill visible during scroll '
        f"({trace['stray_gray_px']} px outside highlight)"
    )
    deviations = [(ms, abs(shift)) for ms, shift in trace['frames']]
    peak = max(dev for _, dev in deviations)
    assert peak >= row_px * 0.45, (
        f'hour step {expected}: selected row jumped instead of animating '
        f'(peak {peak:.1f}px, row {row_px:.1f}px)'
    )
    moving = [ms for ms, dev in deviations if dev >= row_px * 0.08]
    assert len(moving) >= 4, f'hour step {expected}: too few moving frames ({len(moving)})'
    span = moving[-1] - moving[0]
    assert 80.0 <= span <= 450.0, (
        f'hour step {expected}: motion span {span:.1f} ms'
    )
    return {
        **trace,
        'peak_px': round(peak, 1),
        'moving_frames': len(moving),
        'span_ms': round(span, 1),
    }


def check_hour_wrap_animation(probe, scale, selected, changes):
    """11 -> 12 and 12 -> 11 wrap steps must animate like 12 -> 1."""
    press_trigger(probe)
    wait_open_settled(probe)
    wait_focus(probe, 'Hour')
    # Reach 11 AM from the committed 3:59 AM preview with keyboard steps.
    for hour in ('2', '1', '12', '11'):
        key_popup(probe, 0x26)
        wait_selected(probe, [hour, '59', 'AM'])
    hwnd = popup(probe)
    origin = helpers.client_origin(hwnd)
    column = next(
        node for node in tree(probe)
        if node['role'] == 'ControlType.List' and node['name'] == 'Hour'
    )
    traces = [
        collect_hour_step(probe, hwnd, column, origin, scale, 0x28, ['12', '59', 'AM']),
        collect_hour_step(probe, hwnd, column, origin, scale, 0x26, ['11', '59', 'AM']),
        collect_hour_step(probe, hwnd, column, origin, scale, 0x28, ['12', '59', 'AM']),
        collect_hour_step(probe, hwnd, column, origin, scale, 0x28, ['1', '59', 'AM']),
    ]
    (probe.out / 'wrap-animation.json').write_text(
        json.dumps(traces, indent=2) + '\n', encoding='utf-8'
    )
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, selected, changes)


def interrupt_show(probe, scale, selected, changes):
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
    wait_state(probe, selected, changes)
    until = time.perf_counter() + 0.45
    while time.perf_counter() < until:
        assert popup(probe) is None, 'stale open task remounted the popup'
        assert expanded(probe) == 'Collapsed'
        time.sleep(0.03)
    save_trace(probe.out / 'interrupt-show-trace.json', records)


def reopen_after_close(probe, scale, selected, changes):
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
    wait_state(probe, selected, changes)
    key_popup(probe, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)


def dark_case(probe):
    check_initial_readouts(probe, '13:45', 0)
    capture(probe.hwnd, output_size=None).save(probe.out / 'dark-before.png')
    press_trigger(probe)
    hwnd, image = wait_open_settled(probe)
    check_open_tree(probe, ['1', '45', 'PM'])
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
    wait_state(probe, '13:45', 0)


def contrast_case(probe):
    check_initial_readouts(probe, '13:45', 0)
    press_trigger(probe)
    hwnd, image = wait_open_settled(probe)
    check_open_tree(probe, ['1', '45', 'PM'])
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
    check_initial_readouts(probe, '13:45', 0)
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
    check_open_tree(probe, ['1', '45', 'PM'])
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
    wait_state(probe, '13:45', 0)

    # Interaction does not wait for any animation.
    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    eventually(
        lambda: any(node['role'] == 'ControlType.ListItem' and node['selected'] for node in tree(probe)),
        'reduced-motion selectors missing',
        timeout=8,
        interval=0.05,
    )
    click_node_on_popup(probe, '44', 'ListItem')
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:44', 1)


def disabled_case(probe):
    check_initial_readouts(probe, '13:45', 0)
    assert not trigger(probe)['enabled'], 'disabled specimen started enabled'
    capture(probe.hwnd, output_size=None).save(probe.out / 'disabled.png')
    press_trigger(probe)
    until = time.monotonic() + 0.25
    while time.monotonic() < until:
        assert expanded(probe) == 'Collapsed'
        assert popup(probe) is None
        time.sleep(0.03)
    wait_state(probe, '13:45', 0)

    click_node_on_main(probe, 'IsEnabled', 'CheckBox')
    eventually(lambda: trigger(probe)['enabled'], 'IsEnabled did not enable the field', timeout=8, interval=0.05)
    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    wait_open_settled(probe)
    check_open_tree(probe, ['1', '45', 'PM'])
    capture(probe.hwnd, output_size=None).save(probe.out / 'enabled-open.png')
    click_node_on_popup(probe, '44', 'ListItem')
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:44', 1)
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
    check_initial_readouts(probe, '13:45', 0)
    target = move_specimen_near_work_area_bottom(probe)
    frames = collect_open(probe)
    final_image = frames[-1][1]
    final_box = final_image.getbbox()
    # Near the bottom edge the flyout is clamped upward, so the field centre
    # sits near the flyout's bottom: sample inside both the 15% closing band
    # and the bottom-anchored opening band there.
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
    check_open_tree(probe, ['1', '45', 'PM'])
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
    wait_state(probe, '13:45', 0)
    press_trigger(probe)
    wait_open_settled(probe)
    check_open_tree(probe, ['1', '45', 'PM'])
    click_node_on_popup(probe, '44', 'ListItem')
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:44', 1)


def twenty_four_hour_case(probe):
    check_initial_readouts(probe, '13:45', 0)
    check_field(probe)
    press_trigger(probe)
    wait_open_settled(probe)
    nodes = tree(probe)
    assert not any(
        node['name'] == 'Period' and node['role'] == 'ControlType.List' for node in nodes
    ), '24-hour TimePicker still shows the Period selector'
    check_open_tree(probe, ['13', '45'], columns=('Hour', 'Minute'))
    capture(popup(probe), output_size=None).save(probe.out / '24-hour-open.png')
    key_popup(probe, 0x28)  # Down: 13 -> 14
    wait_selected(probe, ['14', '45'])
    wait_state(probe, '13:45', 0)
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '14:45', 1)
    capture(probe.hwnd, output_size=None).save(probe.out / '24-hour-selected.png')


def minute_increment_case(probe):
    # 13:47 is coerced to 13:45 on launch and reported through the change callback.
    check_initial_readouts(probe, '13:45', 1)
    press_trigger(probe)
    wait_open_settled(probe)
    check_open_tree(probe, ['1', '45', 'PM'])
    names = [
        node['name'] for node in tree(probe)
        if node['role'] == 'ControlType.ListItem'
    ]
    for minute in ('00', '15', '30', '45'):
        assert minute in names, f'minute increment 15 is missing item {minute}'
    for minute in ('01', '05', '59'):
        assert minute not in names, f'minute increment 15 unexpectedly lists {minute}'
    click_node_on_popup(probe, '30', 'ListItem')
    wait_selected(probe, ['1', '30', 'PM'])
    wait_state(probe, '13:45', 1)
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:30', 2)


def chinese_case(probe):
    check_initial_readouts(probe, '13:45', 0)
    press_trigger(probe)
    wait_open_settled(probe)
    check_open_tree(probe, ['1', '45', '下午'], columns=('时段', '小时', '分钟'))
    names = [
        node['name'] for node in tree(probe)
        if node['role'] == 'ControlType.ListItem'
    ]
    assert '上午' in names and '下午' in names, f'Chinese period items missing: {names[:10]}'
    capture(popup(probe), output_size=None).save(probe.out / 'chinese-open.png')
    click_node_on_popup(probe, '44', 'ListItem')
    wait_selected(probe, ['1', '44', '下午'])
    wait_state(probe, '13:45', 0)
    click_node_on_popup(probe, 'Accept')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '13:44', 1)
    capture(probe.hwnd, output_size=None).save(probe.out / 'chinese-selected.png')


CASES = {
    'light': light_case,
    'dark': dark_case,
    'high-contrast-preview': contrast_case,
    'reduced-motion': reduced_case,
    'disabled': disabled_case,
    'near-bottom': near_bottom_case,
    '24-hour': twenty_four_hour_case,
    'minute-increment': minute_increment_case,
    'chinese': chinese_case,
}

EXTRA_FLAGS = {
    'light': ['--12-hour', '--preset'],
    'dark': ['--12-hour', '--preset'],
    'high-contrast-preview': ['--12-hour', '--preset'],
    'reduced-motion': ['--12-hour', '--preset'],
    'disabled': ['--12-hour', '--preset'],
    'near-bottom': ['--12-hour', '--preset'],
    '24-hour': ['--24-hour', '--preset'],
    'minute-increment': ['--12-hour', '--minute-increment', '--preset-odd'],
    'chinese': ['--chinese', '--12-hour', '--preset'],
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    run('time_picker', check, cases=tuple(CASES), extra_flags=EXTRA_FLAGS)
