"""Exercise the standalone CalendarDatePicker specimen without taking the desktop.

Every press, pointer move and key goes through PostMessageW, and frames come from
PrintWindow on the specimen window and its own NSH popup window. Nothing moves
the real cursor, activates or moves the window, or grabs the screen. UIA is used
only for labels, bounds and states between interactions; animation frames are
captured without UIA in the loop.

Cases: light (interaction, geometry, show/hide trajectories and both interrupted
directions), dark, high-contrast preview, reduced motion, disabled/enabled, and
near-bottom (flipped placement and upward motion).
"""
from datetime import date
import calendar as pycalendar
import ctypes as c
from ctypes import wintypes as w
import json
import time
from smoke_windows import capture, click, eventually, helpers, key, u
from specimen_cli import run

CALENDAR = 'Calendar'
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
CALENDAR_WIDTH = 286.0
# CalendarView's grid and header are 332 DIP tall; the flyout adds a 1 DIP border.
FLYOUT_HEIGHT = 332.0 + 2.0
FLYOUT_BORDER = 1.0
FLYOUT_GAP = 4.0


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
    return one(probe, CALENDAR, 'Button')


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


def click_node_on_popup(probe, name, role='Button'):
    bounds = one(probe, name, role)['bounds']
    popup_hwnd = popup(probe)
    assert popup_hwnd is not None, 'popup is not open'
    origin = helpers.client_origin(popup_hwnd)
    click(
        popup_hwnd,
        round(bounds[0] + bounds[2] / 2 - origin[0]),
        round(bounds[1] + bounds[3] / 2 - origin[1]),
    )


def click_node_on_main(probe, name, role):
    bounds = one(probe, name, role)['bounds']
    origin = helpers.client_origin(probe.hwnd)
    click(
        probe.hwnd,
        round(bounds[0] + bounds[2] / 2 - origin[0]),
        round(bounds[1] + bounds[3] / 2 - origin[1]),
    )


def target_dates():
    today = date.today()
    last_day = pycalendar.monthrange(today.year, today.month)[1]
    chosen = date(today.year, today.month, 15 if last_day >= 15 else last_day)
    other = date(today.year, today.month, 20 if last_day >= 20 else last_day)
    title = f'{pycalendar.month_name[today.month]} {today.year}'
    return chosen, other, title


def wait_open_settled(probe):
    """Wait until the flyout is laid out and both animation channels rest."""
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
                    # The cubic-bezier tail can hold a pixel row for >0.2 s;
                    # require the full 367 ms slide plus start latency has passed.
                    if (
                        stable_since is not None
                        and now - stable_since >= 0.20
                        and now - started >= 0.60
                    ):
                        return hwnd, image
                else:
                    last_box = box
                    stable_since = now
        time.sleep(0.02)
    raise AssertionError('CalendarView flyout did not settle open')


def window_box_on_screen(hwnd, image):
    box = image.getbbox()
    assert box is not None, 'empty popup image'
    origin = helpers.client_origin(hwnd)
    return (origin[0] + box[0], origin[1] + box[1], origin[0] + box[2], origin[1] + box[3])


def sample_from_box(box, scale):
    """A pixel in the flyout's blank left margin, inside the surface at all offsets."""
    return (box[0] + max(4, round(8 * scale)), (box[1] + box[3]) // 2)


def surface_sample(image, surface_color, scale):
    box = image.getbbox()
    assert box is not None
    point = sample_from_box(box, scale)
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
                        # Wait past the 367 ms slide plus layout latency before
                        # accepting a stable box as the final resting position.
                        if now - stable_since >= 0.20 and elapsed >= 700.0:
                            break
                    else:
                        last_box = box
                        stable_since = now
        time.sleep(0)
    assert frames, 'the popup never appeared'
    return frames


def collect_close(probe, *, max_ms=1200, point=None):
    """Post a press to close (trigger by default) and capture fade frames."""
    frames = []
    pid = pid_of(probe)
    point = point or trigger_point(probe)
    started = time.perf_counter()
    click(probe.hwnd, *point)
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
            records.append({'ms': round(elapsed, 1), 'top': None, 'sample': None})
            continue
        box = image.getbbox()
        if box is None:
            records.append({'ms': round(elapsed, 1), 'top': None, 'sample': None})
        else:
            pixel = image.getpixel(sample)
            records.append({
                'ms': round(elapsed, 1),
                'top': box[1],
                'left': box[0],
                'right': box[2],
                'bottom': box[3],
                'sample': list(pixel),
            })
    return records


def check_show(records, full, direction, *, label):
    visible = [(i, record) for i, record in enumerate(records) if record['top'] is not None]
    assert visible, f'{label}: popup never painted'
    first_index, first = visible[0]
    last = visible[-1][1]
    assert any(record['top'] is None for record in records[:first_index]), (
        f'{label}: expected invisible popup frames before the 83 ms opacity delay'
    )
    popup_first_ms = records[0]['ms']
    delay = first['ms'] - popup_first_ms
    assert delay >= 40.0, f'{label}: first paint came only {delay:.1f} ms after the popup'
    final_top = last['top']
    if direction == 'down':
        assert first['top'] <= final_top - 3, (
            f'{label}: expected an upper starting position, got {first["top"]} -> {final_top}'
        )
    else:
        assert first['top'] >= final_top + 3, (
            f'{label}: expected a lower starting position, got {first["top"]} -> {final_top}'
        )
    tops = [record['top'] for _, record in visible]
    if direction == 'down':
        assert all(b >= a for a, b in zip(tops, tops[1:])), f'{label}: top moved backward: {tops}'
    else:
        assert all(b <= a for a, b in zip(tops, tops[1:])), f'{label}: top moved backward: {tops}'
    assert len(set(tops)) >= 3, f'{label}: too few intermediate positions: {tops}'
    changes = [
        record['ms'] for (_, previous), (_, record) in zip(visible, visible[1:])
        if record['top'] != previous['top']
    ]
    assert changes, f'{label}: position never changed'
    translate_saw_motion_ms = changes[-1] - first['ms']
    assert translate_saw_motion_ms >= 80.0, (
        f'{label}: translation was only observable for {translate_saw_motion_ms:.1f} ms'
    )

    first_full = next(
        ((position, record) for position, (_, record) in enumerate(visible)
         if record['sample'][0] >= full - 3),
        None,
    )
    assert first_full is not None, f'{label}: opacity never reached the surface color'
    full_position, full_record = first_full
    fade_start_ms = first['ms']
    fade_end_ms = full_record['ms']
    fade_ms = fade_end_ms - fade_start_ms
    assert 40.0 <= fade_ms <= 260.0, f'{label}: opacity fade took {fade_ms:.1f} ms'
    mid_samples = {
        record['sample'][0] for _, record in visible
        if full * 0.12 < record['sample'][0] < full * 0.88
    }
    assert len(mid_samples) >= 2, f'{label}: too few intermediate opacity samples: {mid_samples}'
    assert last['sample'][0] >= full - 2, f'{label}: final surface sample {last["sample"]}'
    assert visible[-1][1]['ms'] > fade_end_ms + 20.0, (
        f'{label}: translation stopped before the fade finished'
    )
    # Capture latency can delay the frame where the fade reaches full, so keep
    # a small tolerance while still requiring motion into the second half of the
    # transition (the official translate ends 201 ms after the fade).
    assert changes[-1] - first['ms'] >= 120.0, (
        f'{label}: translation was only visible for {changes[-1] - first["ms"]:.1f} ms'
    )
    assert changes[-1] >= fade_end_ms - 40.0, (
        f'{label}: translation ended {fade_end_ms - changes[-1]:.1f} ms before the fade was seen complete'
    )
    return {
        'popup_first_ms': popup_first_ms,
        'first_visible_ms': first['ms'],
        'delay_ms': round(delay, 1),
        'first_top': first['top'],
        'final_top': final_top,
        'visible_travel_px': abs(first['top'] - final_top),
        'fade_start_ms': fade_start_ms,
        'fade_full_ms': fade_end_ms,
        'fade_ms': round(fade_ms, 1),
        'last_top_change_ms': changes[-1],
        'last_visible_ms': last['ms'],
        'first_frame': visible[0][0],
        'last_frame': len(records) - 1,
        'full_frame': visible[full_position][0],
    }



def check_hide(records, full, *, label):
    visible = [(i, record) for i, record in enumerate(records) if record['top'] is not None]
    assert visible, f'{label}: popup never painted before closing'
    first_index = visible[0][0]
    last_index, last = visible[-1]
    # The overlay must stay mounted from the click until the final fade ends:
    # unmounting and remounting the popup window during close is a visible blink.
    assert all(records[i]['top'] is not None for i in range(first_index, last_index + 1)), (
        f'{label}: popup window vanished while closing'
    )
    assert last_index + 1 < len(records) and records[last_index + 1]['top'] is None, (
        f'{label}: popup did not unmount after fading'
    )
    samples = [record['sample'][0] for _, record in visible]
    assert all(b <= a + 2 for a, b in zip(samples, samples[1:])), (
        f'{label}: opacity rose during hide: {samples}'
    )
    first_change = next(
        (position for position, value in enumerate(samples) if value < full - 3),
        None,
    )
    assert first_change is not None and first_change > 0, (
        f'{label}: close had no full frame before it began fading: {samples}'
    )
    assert samples[-1] <= 60, f'{label}: popup vanished without fading: {samples}'
    middle = [
        value for value in samples[first_change:]
        if full * 0.12 < value < full * 0.88
    ]
    assert len(middle) >= 1, f'{label}: no intermediate opacity frame during hide: {samples}'
    _, fade_start = visible[first_change - 1]
    fade_visible = visible[first_change - 1:]
    fade_tops = [record['top'] for _, record in fade_visible]
    # The settled open transform can sit on a 150% DPI subpixel, so snapping
    # to exact zero at close moves anti-aliased edge rows by at most 1 px.
    assert max(fade_tops) - min(fade_tops) <= 1, (
        f'{label}: hide moved the popup during the fade: {fade_tops}'
    )
    fade_ms = last['ms'] - fade_start['ms']
    assert 30.0 <= fade_ms <= 260.0, f'{label}: opacity fade took {fade_ms:.1f} ms'
    gone_ms = records[last_index + 1]['ms']
    assert gone_ms - fade_start['ms'] <= 350.0, (
        f'{label}: popup stayed mounted {gone_ms - fade_start["ms"]:.1f} ms after fading began'
    )
    mid_index = next(
        i for i, (_, record) in enumerate(visible[first_change - 1:], start=first_change - 1)
        if full * 0.12 < record['sample'][0] < full * 0.88
    )
    return {
        'first_visible_ms': visible[0][1]['ms'],
        'full_until_ms': fade_start['ms'],
        'last_visible_ms': last['ms'],
        'gone_ms': gone_ms,
        'fade_ms': round(fade_ms, 1),
        'top': fade_start['top'],
        'samples': samples,
        'first_frame': visible[0][0],
        'mid_frame': visible[mid_index][0],
        'last_frame': last_index,
        'gone_frame': last_index + 1,
    }

def save_trace(path, records, summary=None):
    document = {'summary': summary or {}, 'frames': records}
    path.write_text(json.dumps(document, indent=2) + '\n', encoding='utf-8')


def check_geometry(probe, image, *, placement='bottom'):
    scale = probe.scale
    popup_hwnd = popup(probe)
    surface = window_box_on_screen(popup_hwnd, image)
    bounds = trigger(probe)['bounds']
    trigger_box = (bounds[0], bounds[1], bounds[0] + bounds[2], bounds[1] + bounds[3])
    width = surface[2] - surface[0]
    height = surface[3] - surface[1]
    assert abs(width - (CALENDAR_WIDTH + 2 * FLYOUT_BORDER) * scale) <= 3, (
        f'flyout width {width}px is not {CALENDAR_WIDTH + 2 * FLYOUT_BORDER} DIP'
    )
    assert abs(height - FLYOUT_HEIGHT * scale) <= 4, (
        f'flyout height {height}px is not {FLYOUT_HEIGHT} DIP'
    )
    center_offset = (surface[0] + surface[2]) / 2 - (trigger_box[0] + trigger_box[2]) / 2
    assert abs(center_offset) <= 3, f'flyout is off-centre by {center_offset}px'
    if placement == 'bottom':
        gap = surface[1] - trigger_box[3]
    else:
        gap = trigger_box[1] - surface[3]
    assert abs(gap - FLYOUT_GAP * scale) <= 3, (
        f'flyout gap {gap}px is not {FLYOUT_GAP} DIP'
    )
    origin = helpers.client_origin(probe.hwnd)
    client_width, client_height = helpers.client_size(probe.hwnd)
    client = (origin[0], origin[1], origin[0] + client_width, origin[1] + client_height)
    assert client[0] <= surface[0] and surface[2] <= client[2], (
        f'flyout horizontally crosses the window: {surface} vs {client}'
    )
    assert client[1] <= surface[1] and surface[3] <= client[3], (
        f'flyout vertically crosses the window: {surface} vs {client}'
    )
    return {'surface': surface, 'trigger': trigger_box, 'gap_px': gap}


def check_calendar_tree(probe, title):
    nodes = tree(probe)
    assert any(
        node['name'] == title and node['role'] == 'ControlType.Button' for node in nodes
    ), f'month title {title!r} is missing (CalendarView is not in the flyout)'
    days = []
    for node in nodes:
        if node['role'] != 'ControlType.Button':
            continue
        try:
            parsed = date.fromisoformat(node['name'])
        except ValueError:
            continue
        days.append(parsed)
    assert len(days) == 42, f'expected the CalendarView six-week grid, found {len(days)} days'
    weekdays = {'Su', 'Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa'}
    assert weekdays <= {node['name'] for node in nodes if node['role'] == 'ControlType.Text'}, (
        'CalendarView weekday headers are missing'
    )
    return days


def check_field(probe):
    scale = probe.scale
    item = trigger(probe)
    width, height = item['bounds'][2:]
    assert item['role'] == 'ControlType.Button'
    assert item['name'] == CALENDAR
    assert item['enabled']
    assert abs(width - FIELD_WIDTH * scale) <= 2, f'field width {width}px'
    assert abs(height - FIELD_HEIGHT * scale) <= 1, f'field height {height}px'
    assert any(
        node['name'] == CALENDAR and node['role'] == 'ControlType.Text' for node in tree(probe)
    ), 'header text is missing'


def check_initial_readouts(probe):
    assert expanded(probe) == 'Collapsed'
    assert popup(probe) is None
    wait_state(probe, 'none', 0)


def check_settled_open_state(probe, chosen, title):
    wait_expanded(probe, 'Expanded', popup_expected=True)
    days = check_calendar_tree(probe, title)
    assert chosen in days, f'{chosen} is not among the CalendarView day cells'


def light_case(probe):
    scale = probe.scale
    chosen, other, title = target_dates()
    check_initial_readouts(probe)
    check_field(probe)
    capture(probe.hwnd, output_size=None).save(probe.out / 'before.png')

    frames = collect_open(probe)
    final_image = frames[-1][1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    summary = check_show(records, 255, 'down', label='show')
    save_trace(probe.out / 'show-trace.json', records, summary)
    for name, index in (
        ('show-first.png', summary['first_frame']),
        ('show-mid.png', summary['full_frame']),
        ('show-final.png', summary['last_frame']),
    ):
        frames[index][1].save(probe.out / name)
    # Pick an actual intermediate frame for the mid-evidence shot. The
    # translation and fade overlap only briefly, so accept either an
    # intermediate top or an intermediate opacity sample.
    candidates = [
        i for i, record in enumerate(records)
        if record['top'] is not None
        and record['top'] not in (summary['first_top'], summary['final_top'])
    ]
    if not candidates:
        candidates = [
            i for i, record in enumerate(records)
            if record['top'] is not None
            and 255 * 0.3 < record['sample'][0] < 255 * 0.8
        ]
    assert candidates, 'show: no intermediate frame for the mid-evidence shot'
    mid_index = min(candidates, key=lambda i: abs(records[i]['sample'][0] - 255 * 0.55))
    frames[mid_index][1].save(probe.out / 'show-mid.png')

    check_settled_open_state(probe, chosen, title)
    geometry = check_geometry(probe, final_image, placement='bottom')
    (probe.out / 'geometry.json').write_text(json.dumps(geometry, indent=2) + '\n', encoding='utf-8')
    final_image.save(probe.out / 'hide-before.png')

    # Clicking the field closes the flyout with the 83 ms fade and no movement.
    close_frames = collect_close(probe)
    close_records = record_frames(close_frames, sample)
    close_summary = check_hide(close_records, 255, label='hide')
    save_trace(probe.out / 'hide-trace.json', close_records, close_summary)
    for name, index in (
        ('hide-mid.png', close_summary['mid_frame']),
        ('hide-last.png', close_summary['last_frame']),
    ):
        close_frames[index][1].save(probe.out / name)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, 'none', 0)

    # Reopen and pick a day: the flyout closes and notifies once.
    press_trigger(probe)
    wait_open_settled(probe)
    click_node_on_popup(probe, chosen.isoformat())
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)
    capture(probe.hwnd, output_size=None).save(probe.out / 'selected.png')

    # Reopening and clicking the chosen day clears Date and keeps the flyout open.
    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    wait_open_settled(probe)
    click_node_on_popup(probe, chosen.isoformat())
    wait_state(probe, 'none', 2)
    deadline = time.monotonic() + 0.25
    while time.monotonic() < deadline:
        assert expanded(probe) == 'Expanded'
        assert popup(probe) is not None
        time.sleep(0.02)
    settled_hwnd, cleared_image = wait_open_settled(probe)
    cleared_image.save(probe.out / 'cleared-still-open.png')

    # Picking another day closes again.
    click_node_on_popup(probe, other.isoformat())
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, other.isoformat(), 3)

    # Escape closes without changing the date.
    press_trigger(probe)
    wait_open_settled(probe)
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, other.isoformat(), 3)

    # A press outside the overlay and anchor closes it with the same
    # continuously mounted fade (no window blink).
    press_trigger(probe)
    wait_open_settled(probe)
    width, height = helpers.client_size(probe.hwnd)
    outside_frames = collect_close(probe, point=(20, height - 40))
    outside_records = record_frames(outside_frames, sample)
    outside_summary = check_hide(outside_records, 255, label='outside-hide')
    save_trace(probe.out / 'outside-hide-trace.json', outside_records, outside_summary)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, other.isoformat(), 3)

    # Space and Enter on the returned focus open; Escape closes.
    for code in (0x20, 0x0D):
        key(probe.hwnd, code)
        wait_expanded(probe, 'Expanded', popup_expected=True)
        wait_open_settled(probe)
        key(probe.hwnd, 0x1B)
        wait_expanded(probe, 'Collapsed', popup_expected=False)
        wait_state(probe, other.isoformat(), 3)

    # Forward interruption: close while the show animation is still painting.
    interrupt_show(probe, scale, other)
    interrupt_hide(probe, scale, other)


def interrupt_show(probe, scale, selected):
    """Click close as soon as the opening flyout becomes visible."""
    pid = pid_of(probe)
    frames = []
    point = trigger_point(probe)
    started = time.perf_counter()
    click(probe.hwnd, *point)
    first_image = None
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
                if image.getbbox() is not None:
                    first_image = image
                    click(probe.hwnd, *point)
                    time.sleep(0.012)
                    break
        time.sleep(0)
    assert first_image is not None
    sample = sample_from_box(frames[-1][1].getbbox(), scale)
    # Continue with close frames until the popup is gone.
    gone_at = None
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        assert elapsed < 1500, 'interrupted close never finished'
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
    records = record_frames(frames, sample)
    visible = [(i, record) for i, record in enumerate(records) if record['top'] is not None]
    assert visible, 'interrupted show left no frames'
    first_index, last_index = visible[0][0], visible[-1][0]
    assert all(records[i]['top'] is not None for i in range(first_index, last_index + 1)), (
        'interrupted close vanished and remounted the popup'
    )
    visible = [record for _, record in visible]
    final_top = max(record['top'] for record in visible)
    # Translation settles to its final position and the fade only drops.
    assert any(record['top'] == final_top and record['sample'][0] < 220 for record in visible), (
        'close did not fade from the settled vertical position'
    )
    fade = [
        record for record in visible
        if record['top'] == final_top and record['sample'] is not None
    ]
    assert fade[-1]['sample'][0] <= 60, 'interrupted close did not fade out'
    assert all(b['sample'][0] <= a['sample'][0] + 2 for a, b in zip(fade, fade[1:])), (
        'interrupted close brightened during fade'
    )
    assert records[-1]['top'] is None, 'popup stayed mounted'
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, selected.isoformat(), 3)
    # No stale open task may bring the flyout back once its 367 ms would pass.
    until = time.perf_counter() + 0.45
    while time.perf_counter() < until:
        assert popup(probe) is None, 'stale show task remounted the popup'
        assert expanded(probe) == 'Collapsed'
        time.sleep(0.03)
    save_trace(probe.out / 'interrupt-show-trace.json', records)
    for index, record in enumerate(records):
        if record['top'] == final_top and 30 < (record['sample'][0] or 0) < 200:
            frames[index][1].save(probe.out / 'interrupt-show-close.png')
            break


def interrupt_hide(probe, scale, selected):
    """Reopen while the closing fade is still running."""
    press_trigger(probe)
    _, settled = wait_open_settled(probe)
    sample = surface_sample(settled, SURFACE['light'], scale)
    pid = pid_of(probe)
    frames = []
    point = trigger_point(probe)
    started = time.perf_counter()
    click(probe.hwnd, *point)
    interrupted = False
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        assert elapsed < 1500, 'close/reopen interruption stalled'
        matches = popup_windows(pid)
        if matches:
            try:
                image = capture(matches[0], output_size=None)
            except OSError:
                image = None
            if image is not None:
                frames.append((elapsed, image))
                box = image.getbbox()
                if not interrupted and box is not None:
                    value = image.getpixel(sample)[0]
                    if 25 <= value <= 205:
                        click(probe.hwnd, *point)
                        interrupted = True
                elif interrupted and box is not None and image.getpixel(sample)[0] >= 253:
                    break
        else:
            frames.append((elapsed, None))
        time.sleep(0)
    records = record_frames(frames, sample)
    final = records[-1]
    assert final['top'] is not None and final['sample'][0] >= 253, 'reopen never reached full opacity'
    fade_frames = [
        record for record in records
        if 25 <= (record['sample'][0] if record['sample'] else 0) <= 205
    ]
    assert fade_frames, 'reopen was not triggered during the closing fade'
    wait_expanded(probe, 'Expanded', popup_expected=True)
    # The cancelled close must not later clear or unmount the reopened flyout.
    until = time.perf_counter() + 0.30
    while time.perf_counter() < until:
        assert popup(probe) is not None, 'cancelled close unmounted the reopened flyout'
        assert expanded(probe) == 'Expanded'
        time.sleep(0.03)
    wait_state(probe, selected.isoformat(), 3)
    assert records[-1]['sample'][0] >= 253
    save_trace(probe.out / 'interrupt-hide-trace.json', records)
    for index, record in enumerate(records):
        if 25 <= (record['sample'][0] if record['sample'] else 0) <= 205:
            frames[index][1].save(probe.out / 'interrupt-hide-fade.png')
            break
    # Leave the specimen closed.
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)


def dark_case(probe):
    chosen, _, title = target_dates()
    check_initial_readouts(probe)
    capture(probe.hwnd, output_size=None).save(probe.out / 'dark-before.png')
    press_trigger(probe)
    hwnd, image = wait_open_settled(probe)
    check_settled_open_state(probe, chosen, title)
    image.save(probe.out / 'dark-open.png')
    colors = image.getcolors(maxcolors=1_000_000)
    accent = sum(count for count, color in colors if color == ACCENT['dark'])
    assert accent > 200, f'dark accent fill missing: {accent} pixels'
    box = image.getbbox()
    sample = image.getpixel((box[0] + 12, (box[1] + box[3]) // 2))
    assert sample == SURFACE['dark'], f'dark flyout surface is {sample}'
    check_geometry(probe, image, placement='bottom')
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, 'none', 0)


def contrast_case(probe):
    chosen, _, title = target_dates()
    check_initial_readouts(probe)
    press_trigger(probe)
    hwnd, image = wait_open_settled(probe)
    check_settled_open_state(probe, chosen, title)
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
    # CalendarDatePicker clears the generic 2 DIP high-contrast flyout border;
    # the reused CalendarView draws its own 1 DIP border.
    assert abs(run - FLYOUT_BORDER * scale) <= 1.0, f'high-contrast border is {run}px thick'
    check_geometry(probe, image, placement='bottom')
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)


def reduced_case(probe):
    chosen, _, title = target_dates()
    scale = probe.scale
    check_initial_readouts(probe)
    frames = collect_open(probe, max_ms=500)
    final_image = frames[-1][1]
    final_top = final_image.getbbox()[1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    visible = [record for record in records if record['top'] is not None]
    assert visible, 'reduced motion showed no popup'
    assert all(record['top'] == final_top for record in visible), (
        f'reduced motion translated the flyout: {[record["top"] for record in visible]}'
    )
    assert all(record['sample'][0] >= 252 for record in visible), (
        f'reduced motion faded instead of appearing: {[record["sample"] for record in visible]}'
    )
    frames[next(i for i, record in enumerate(records) if record['top'] is not None)][1].save(probe.out / 'reduced-open.png')
    save_trace(probe.out / 'reduced-show-trace.json', records)
    check_settled_open_state(probe, chosen, title)
    check_geometry(probe, final_image, placement='bottom')

    # Closing is immediate: no intermediate opacity frame.
    hide = collect_close(probe)
    hide_records = record_frames(hide, sample)
    visible_hide = [record for record in hide_records if record['top'] is not None]
    assert visible_hide, 'reduced motion never captured the pre-close frame'
    assert all(record['sample'][0] >= 252 for record in visible_hide), (
        f'reduced motion faded on close: {[record["sample"] for record in visible_hide]}'
    )
    gone = next((record['ms'] for record in hide_records if record['top'] is None), None)
    assert gone is not None and gone <= 250, f'reduced-motion close took {gone} ms'
    save_trace(probe.out / 'reduced-hide-trace.json', hide_records)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, 'none', 0)

    # Interaction does not wait for any animation.
    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    eventually(
        lambda: any(node['name'] == chosen.isoformat() for node in tree(probe)),
        'reduced-motion day cell missing',
        timeout=8,
        interval=0.05,
    )
    click_node_on_popup(probe, chosen.isoformat())
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)

    press_trigger(probe)
    wait_expanded(probe, 'Expanded', popup_expected=True)
    eventually(
        lambda: any(node['name'] == chosen.isoformat() for node in tree(probe)),
        'reduced-motion reopened day cell missing',
        timeout=8,
        interval=0.05,
    )
    click_node_on_popup(probe, chosen.isoformat())
    wait_state(probe, 'none', 2)
    assert expanded(probe) == 'Expanded' and popup(probe) is not None
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)


def disabled_case(probe):
    chosen, _, title = target_dates()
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
    check_settled_open_state(probe, chosen, title)
    capture(probe.hwnd, output_size=None).save(probe.out / 'enabled-open.png')
    click_node_on_popup(probe, chosen.isoformat())
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, chosen.isoformat(), 1)
    capture(probe.hwnd, output_size=None).save(probe.out / 'enabled-selected.png')


def move_specimen_near_work_area_bottom(probe):
    """Move this specimen's own window without activating it or changing z-order.

    NSH popups are placed against the display work area, so the specimen needs
    its trigger near the work-area bottom to exercise the upward fallback.
    """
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
    scale = probe.scale
    chosen, _, title = target_dates()
    check_initial_readouts(probe)
    target = move_specimen_near_work_area_bottom(probe)
    frames = collect_open(probe)
    final_image = frames[-1][1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    summary = check_show(records, 255, 'up', label='near-bottom')
    check_settled_open_state(probe, chosen, title)
    geometry = check_geometry(probe, final_image, placement='top')
    assert geometry['trigger'][1] == target
    final_image.save(probe.out / 'near-bottom-open.png')
    for name, index in (
        ('near-bottom-first.png', summary['first_frame']),
        ('near-bottom-final.png', summary['last_frame']),
    ):
        frames[index][1].save(probe.out / name)
    save_trace(probe.out / 'near-bottom-show-trace.json', records, {
        **summary,
        **geometry,
        'trigger_target_top': target,
    })
    click_node_on_popup(probe, chosen.isoformat())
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
    run('calendar_date_picker', check, cases=tuple(CASES))
