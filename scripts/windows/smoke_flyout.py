"""Exercise the standalone Flyout specimen without taking the desktop.

Every press, pointer move and key goes through PostMessageW, and frames come from
PrintWindow on the specimen window and its own NSH popup window. Nothing moves
the real cursor, activates or moves the window (except moving this specimen's
own window without size or z-order changes for the flip case), or grabs the
screen. UIA is used only for labels, bounds and states between interactions;
animation frames are captured without UIA in the loop.

Cases: light (interaction, focus, geometry, show/hide trajectories and both
interrupted directions), dark, high-contrast preview, reduced motion, disabled
animations, bottom, right, left, top-left alignment, near-top (flipped
placement and downward motion) and full (window-filling presenter).
"""
import ctypes as c
from ctypes import wintypes as w
import json
import time
from smoke_windows import capture, click, eventually, helpers, key, u
from specimen_cli import run

TRIGGER = 'Empty cart'
CONFIRM = 'Yes, empty my cart'
PROMPT = 'All items will be removed. Do you want to continue?'
BACKGROUND = 'Background action'
POPUP_CLASS = 'NshPopup'

SURFACE = {
    'light': (249, 249, 249),
    'dark': (0x2C, 0x2C, 0x2C),
}
LIGHT_FULL = SURFACE['light'][0]
CONTRAST_SURFACE = (0, 0, 0)
FLYOUT_BORDER = 1.0
CONTRAST_BORDER = 2.0
FLYOUT_GAP = 4.0
FLYOUT_MARGIN = 4.0
PRESENTER_MAX_WIDTH = 456.0
PRESENTER_MAX_HEIGHT = 758.0
PRESENTER_MIN_WIDTH = 96.0
PRESENTER_MIN_HEIGHT = 40.0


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
    return one(probe, TRIGGER, 'Button')


def expanded(probe):
    return trigger(probe)['expanded']


def readout(probe, prefix):
    names = [
        node['name'] for node in tree(probe)
        if node['role'] == 'ControlType.Text' and node['name'].startswith(prefix)
    ]
    assert len(names) == 1, f'expected one {prefix!r} readout, got {names}'
    return names[0][len(prefix):]


def requests(probe):
    return int(readout(probe, 'Requests: '))


def wait_state(probe, cart, background, request_count):
    eventually(
        lambda: readout(probe, 'Cart: ') == cart
        and readout(probe, 'Background: ') == str(background)
        and readout(probe, 'Requests: ') == str(request_count),
        f'state never became Cart: {cart!r}, Background: {background}, Requests: {request_count}',
        timeout=8,
        interval=0.08,
    )


def wait_expanded(probe, expected, *, popup_expected=None):
    def current():
        try:
            if expanded(probe) != expected:
                return False
        except AssertionError:
            # A UIA tree rebuilt while an instant popup unmounts can briefly
            # omit the trigger; keep polling until it settles.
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


def wait_focused(probe, name, role='Button'):
    def current():
        return any(
            node['name'] == name
            and (role is None or node['role'] == 'ControlType.' + role)
            and node.get('focused')
            for node in tree(probe)
        )

    eventually(
        current,
        f'{name!r} never received focus',
        timeout=8,
        interval=0.05,
    )


def wait_content(probe):
    eventually(
        lambda: any(
            node['name'] == PROMPT and node['role'] == 'ControlType.Text' for node in tree(probe)
        ),
        'flyout content never appeared',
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


def check_initial(probe, *, motion='PopupThemeTransition'):
    assert expanded(probe) == 'Collapsed'
    assert popup(probe) is None
    wait_state(probe, '3 items', 0, 0)
    assert readout(probe, 'Motion: ') == motion


def check_content_and_focus(probe):
    wait_expanded(probe, 'Expanded', popup_expected=True)
    wait_content(probe)
    assert one(probe, PROMPT, 'Text')['name'] == PROMPT
    wait_focused(probe, CONFIRM)
    assert expanded(probe) == 'Expanded'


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
    raise AssertionError('Flyout did not settle open')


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
    assert box is not None, 'empty popup image'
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
        hidden = {
            'ms': round(elapsed, 1),
            'top': None,
            'left': None,
            'right': None,
            'bottom': None,
            'sample': None,
        }
        if image is None:
            records.append(hidden)
            continue
        box = image.getbbox()
        if box is None:
            records.append(hidden)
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


AXIS = {'top': 'top', 'bottom': 'bottom', 'left': 'left', 'right': 'right'}
SIGN = {'down': 1, 'right': 1, 'up': -1, 'left': -1}


def check_show(records, full, direction, axis, *, label):
    """Verify PopupThemeTransition's slide, delayed fade-in and curve timing."""
    sign = SIGN[direction]
    visible = [(i, record) for i, record in enumerate(records) if record[AXIS[axis]] is not None]
    assert visible, f'{label}: popup never painted'
    first_index, first = visible[0]
    last = visible[-1][1]
    assert any(record[AXIS[axis]] is None for record in records[:first_index]), (
        f'{label}: expected invisible popup frames before the 83 ms opacity delay'
    )
    popup_first_ms = records[0]['ms']
    delay = first['ms'] - popup_first_ms
    assert delay >= 40.0, f'{label}: first paint came only {delay:.1f} ms after the popup'
    final_value = last[AXIS[axis]]
    if sign > 0:
        assert first[AXIS[axis]] <= final_value - 3, (
            f'{label}: expected a smaller starting {axis}, got {first[AXIS[axis]]} -> {final_value}'
        )
    else:
        assert first[AXIS[axis]] >= final_value + 3, (
            f'{label}: expected a larger starting {axis}, got {first[AXIS[axis]]} -> {final_value}'
        )
    values = [record[AXIS[axis]] for _, record in visible]
    if sign > 0:
        assert all(b >= a for a, b in zip(values, values[1:])), (
            f'{label}: {axis} moved backward: {values}'
        )
    else:
        assert all(b <= a for a, b in zip(values, values[1:])), (
            f'{label}: {axis} moved backward: {values}'
        )
    assert len(set(values)) >= 3, f'{label}: too few intermediate positions: {values}'
    changes = [
        record['ms'] for (_, previous), (_, record) in zip(visible, visible[1:])
        if record[AXIS[axis]] != previous[AXIS[axis]]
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
        f'first_{axis}': first[AXIS[axis]],
        f'final_{axis}': final_value,
        'visible_travel_px': abs(first[AXIS[axis]] - final_value),
        'fade_start_ms': fade_start_ms,
        'fade_full_ms': fade_end_ms,
        'fade_ms': round(fade_ms, 1),
        'last_position_change_ms': changes[-1],
        'last_visible_ms': last['ms'],
        'first_frame': visible[0][0],
        'last_frame': len(records) - 1,
        'full_frame': visible[full_position][0],
    }


def check_hide(records, full, axis, *, label):
    """Verify the close fade holds translation at zero and stays mounted."""
    visible = [(i, record) for i, record in enumerate(records) if record[AXIS[axis]] is not None]
    assert visible, f'{label}: popup never painted before closing'
    first_index = visible[0][0]
    last_index, last = visible[-1]
    assert all(records[i][AXIS[axis]] is not None for i in range(first_index, last_index + 1)), (
        f'{label}: popup window vanished while closing'
    )
    assert last_index + 1 < len(records) and records[last_index + 1][AXIS[axis]] is None, (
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
    fade_positions = [record[AXIS[axis]] for _, record in fade_visible]
    assert max(fade_positions) - min(fade_positions) <= 1, (
        f'{label}: hide moved the popup during the fade: {fade_positions}'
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
        axis: fade_start[AXIS[axis]],
        'samples': samples,
        'first_frame': visible[0][0],
        'mid_frame': visible[mid_index][0],
        'last_frame': last_index,
        'gone_frame': last_index + 1,
    }


def save_trace(path, records, summary=None):
    document = {'summary': summary or {}, 'frames': records}
    path.write_text(json.dumps(document, indent=2) + '\n', encoding='utf-8')


def check_geometry(probe, image, placement, *, centered=True, within_client=True):
    scale = probe.scale
    popup_hwnd = popup(probe)
    assert popup_hwnd is not None, 'popup is not open'
    surface = window_box_on_screen(popup_hwnd, image)
    bounds = trigger(probe)['bounds']
    trigger_box = (bounds[0], bounds[1], bounds[0] + bounds[2], bounds[1] + bounds[3])
    width = surface[2] - surface[0]
    height = surface[3] - surface[1]
    assert PRESENTER_MIN_WIDTH * scale - 3 <= width <= PRESENTER_MAX_WIDTH * scale + 3, (
        f'flyout width {width}px is outside the presenter bounds'
    )
    assert PRESENTER_MIN_HEIGHT * scale - 3 <= height <= PRESENTER_MAX_HEIGHT * scale + 3, (
        f'flyout height {height}px is outside the presenter bounds'
    )
    if placement == 'top':
        gap = trigger_box[1] - surface[3]
    elif placement == 'bottom':
        gap = surface[1] - trigger_box[3]
    elif placement == 'left':
        gap = trigger_box[0] - surface[2]
    elif placement == 'right':
        gap = surface[0] - trigger_box[2]
    elif placement == 'top-left':
        gap = trigger_box[1] - surface[3]
        assert abs(surface[0] - trigger_box[0]) <= 3, (
            f'flyout left {surface[0]} is not flush with trigger left {trigger_box[0]}'
        )
    else:
        raise AssertionError(f'unknown placement {placement!r}')
    assert abs(gap - FLYOUT_GAP * scale) <= 3, (
        f'flyout gap {gap}px is not {FLYOUT_GAP} DIP'
    )
    if centered:
        if placement in ('top', 'bottom'):
            offset = (surface[0] + surface[2]) / 2 - (trigger_box[0] + trigger_box[2]) / 2
        else:
            offset = (surface[1] + surface[3]) / 2 - (trigger_box[1] + trigger_box[3]) / 2
        assert abs(offset) <= 3, f'flyout is off-centre by {offset}px'
    if within_client:
        origin = helpers.client_origin(probe.hwnd)
        client_width, client_height = helpers.client_size(probe.hwnd)
        client = (origin[0], origin[1], origin[0] + client_width, origin[1] + client_height)
        assert client[0] <= surface[0] and surface[2] <= client[2], (
            f'flyout horizontally crosses the window: {surface} vs {client}'
        )
        assert client[1] <= surface[1] and surface[3] <= client[3], (
            f'flyout vertically crosses the window: {surface} vs {client}'
        )
    else:
        area = w.RECT()
        assert u.SystemParametersInfoW(0x30, 0, c.byref(area), 0)
        work = (area.left, area.top, area.right, area.bottom)
        assert work[0] <= surface[0] and surface[2] <= work[2], (
            f'flyout horizontally crosses the work area: {surface} vs {work}'
        )
        assert work[1] <= surface[1] and surface[3] <= work[3], (
            f'flyout vertically crosses the work area: {surface} vs {work}'
        )
    return {'surface': surface, 'trigger': trigger_box, 'gap_px': gap}


def surface_color_run(image, y, target):
    """Contiguous run of `target` pixels containing the horizontal centre."""
    width = image.size[0]
    center = width // 2
    assert image.getpixel((center, y)) == target, (
        f'centre pixel at y={y} is {image.getpixel((center, y))}, not {target}'
    )
    left = center
    while left > 0 and image.getpixel((left - 1, y)) == target:
        left -= 1
    right = center
    while right + 1 < width and image.getpixel((right + 1, y)) == target:
        right += 1
    return left, right


def surface_color_column(image, x, target):
    height = image.size[1]
    center = height // 2
    assert image.getpixel((x, center)) == target, (
        f'pixel at x={x} centre is {image.getpixel((x, center))}, not {target}'
    )
    top = center
    while top > 0 and image.getpixel((x, top - 1)) == target:
        top -= 1
    bottom = center
    while bottom + 1 < height and image.getpixel((x, bottom + 1)) == target:
        bottom += 1
    return top, bottom


def check_full_geometry(probe, image):
    scale = probe.scale
    client_width, client_height = helpers.client_size(probe.hwnd)
    surface_color = SURFACE['light']
    # Top padding is clear of content; the row crosses the full inner width.
    top_padding_y = max(round((FLYOUT_MARGIN + FLYOUT_BORDER) * scale) + 4, 12)
    left, right = surface_color_run(image, top_padding_y, surface_color)
    # A column inside the left padding is clear from top to bottom.
    padding_x = left + max(4, round(6 * scale))
    top, bottom = surface_color_column(image, padding_x, surface_color)
    inner_width = right - left + 1
    inner_height = bottom - top + 1
    expected_width = min(PRESENTER_MAX_WIDTH, client_width / scale - 2 * FLYOUT_MARGIN)
    expected_height = min(PRESENTER_MAX_HEIGHT, client_height / scale - 2 * FLYOUT_MARGIN)
    assert abs(inner_width - (expected_width - 2 * FLYOUT_BORDER) * scale) <= 5, (
        f'full presenter inner width {inner_width}px is not {expected_width} DIP'
    )
    assert abs(inner_height - (expected_height - 2 * FLYOUT_BORDER) * scale) <= 5, (
        f'full presenter inner height {inner_height}px is not {expected_height} DIP'
    )
    center_offset = (left + right) / 2 - (client_width - 1) / 2
    assert abs(center_offset) <= 3, f'full presenter is off-centre by {center_offset}px'
    top_margin = top - (FLYOUT_MARGIN + FLYOUT_BORDER) * scale
    assert abs(top_margin) <= 4, f'full presenter top margin is off by {top_margin}px'
    confirm = one(probe, CONFIRM, 'Button')['bounds']
    origin = helpers.client_origin(probe.hwnd)
    confirm_left = confirm[0] - origin[0]
    presenter_left = confirm_left - (16 + FLYOUT_BORDER) * scale
    assert abs(presenter_left - (left - FLYOUT_BORDER * scale)) <= 3, (
        f'full presenter left {left} does not match content padding ({presenter_left})'
    )
    return {
        'inner': [left, top, right, bottom],
        'expected_dip': [expected_width, expected_height],
        'client_px': [client_width, client_height],
    }


def move_specimen_near_work_area_top(probe):
    """Move this specimen's own window without activating it or changing z-order."""
    area, frame = w.RECT(), w.RECT()
    assert u.SystemParametersInfoW(0x30, 0, c.byref(area), 0)
    assert u.GetWindowRect(probe.hwnd, c.byref(frame))
    top = trigger(probe)['bounds'][1]
    target = area.top + round(24 * probe.scale)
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
        'specimen did not move the trigger near the work-area top',
        timeout=8,
        interval=0.05,
    )
    return target


def save_show_evidence(probe, frames, records, summary, prefix):
    for name, index in (
        (f'{prefix}-first.png', summary['first_frame']),
        (f'{prefix}-mid.png', summary['full_frame']),
        (f'{prefix}-final.png', summary['last_frame']),
    ):
        frames[index][1].save(probe.out / name)
    axis = 'left' if 'final_left' in summary else 'top'
    first_key, final_key = f'first_{axis}', f'final_{axis}'
    candidates = [
        i for i, record in enumerate(records)
        if record[axis] is not None
        and record[axis] not in (summary[first_key], summary[final_key])
    ]
    if not candidates:
        candidates = [
            i for i, record in enumerate(records)
            if record[axis] is not None
            and LIGHT_FULL * 0.3 < record['sample'][0] < LIGHT_FULL * 0.8
        ]
    assert candidates, f'{prefix}: no intermediate frame for the mid-evidence shot'
    mid_index = min(
        candidates,
        key=lambda i: abs((records[i]['sample'][0] or 0) - LIGHT_FULL * 0.55),
    )
    frames[mid_index][1].save(probe.out / f'{prefix}-mid.png')


def light_case(probe):
    scale = probe.scale
    check_initial(probe)
    capture(probe.hwnd, output_size=None).save(probe.out / 'before.png')

    frames = collect_open(probe)
    final_image = frames[-1][1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    summary = check_show(records, LIGHT_FULL, 'up', 'top', label='show')
    save_trace(probe.out / 'show-trace.json', records, summary)
    save_show_evidence(probe, frames, records, summary, 'show')
    check_content_and_focus(probe)
    geometry = check_geometry(probe, final_image, 'top')
    (probe.out / 'geometry.json').write_text(json.dumps(geometry, indent=2) + '\n', encoding='utf-8')
    final_image.save(probe.out / 'hide-before.png')

    # Clicking the trigger closes with the 83 ms fade and no movement.
    close_frames = collect_close(probe)
    close_records = record_frames(close_frames, sample)
    close_summary = check_hide(close_records, LIGHT_FULL, 'top', label='hide')
    save_trace(probe.out / 'hide-trace.json', close_records, close_summary)
    for name, index in (
        ('hide-mid.png', close_summary['mid_frame']),
        ('hide-last.png', close_summary['last_frame']),
    ):
        close_frames[index][1].save(probe.out / name)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 2)
    wait_focused(probe, TRIGGER)

    # A press on the background button is swallowed by the light-dismiss
    # shield: it closes the flyout without activating the button underneath.
    press_trigger(probe)
    check_content_and_focus(probe)
    wait_state(probe, '3 items', 0, 3)
    click_node_on_main(probe, BACKGROUND, 'Button')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 4)
    wait_focused(probe, TRIGGER)

    # A press outside on blank background closes without changing state.
    press_trigger(probe)
    check_content_and_focus(probe)
    width, height = helpers.client_size(probe.hwnd)
    click(probe.hwnd, width - 40, height - 40)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 6)
    wait_focused(probe, TRIGGER)

    # Space and Enter on the returned focus open; Escape closes.
    for code in (0x20, 0x0D):
        before = requests(probe)
        key(probe.hwnd, code)
        check_content_and_focus(probe)
        wait_state(probe, '3 items', 0, before + 1)
        key(probe.hwnd, 0x1B)
        wait_expanded(probe, 'Collapsed', popup_expected=False)
        wait_state(probe, '3 items', 0, before + 2)
        wait_focused(probe, TRIGGER)

    # Confirming closes and empties the cart.
    before = requests(probe)
    press_trigger(probe)
    check_content_and_focus(probe)
    wait_state(probe, '3 items', 0, before + 1)
    click_node_on_popup(probe, CONFIRM)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '0 items', 0, before + 2)
    wait_focused(probe, TRIGGER)

    # The trigger remains a working toggle after the state change.
    press_trigger(probe)
    check_content_and_focus(probe)
    click_node_on_main(probe, TRIGGER, 'Button')
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '0 items', 0, before + 4)
    wait_focused(probe, TRIGGER)

    interrupt_show(probe, scale, 'up', 'top')
    interrupt_hide(probe, scale)


def interrupt_show(probe, scale, direction, axis):
    """Close while the opening slide/fade is still painting."""
    pid = pid_of(probe)
    frames = []
    point = trigger_point(probe)
    before = requests(probe)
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
    key_name = AXIS[axis]
    visible = [(i, record) for i, record in enumerate(records) if record[key_name] is not None]
    assert visible, 'interrupted show left no frames'
    first_index, last_index = visible[0][0], visible[-1][0]
    assert all(records[i][key_name] is not None for i in range(first_index, last_index + 1)), (
        'interrupted close vanished and remounted the popup'
    )
    visible = [record for _, record in visible]
    final_position = (
        max(record[key_name] for record in visible)
        if SIGN[direction] > 0
        else min(record[key_name] for record in visible)
    )
    assert any(
        record[key_name] == final_position and record['sample'][0] < 220 for record in visible
    ), 'close did not fade from the settled position'
    fade = [
        record for record in visible
        if record[key_name] == final_position and record['sample'] is not None
    ]
    assert fade[-1]['sample'][0] <= 60, 'interrupted close did not fade out'
    assert all(b['sample'][0] <= a['sample'][0] + 2 for a, b in zip(fade, fade[1:])), (
        'interrupted close brightened during fade'
    )
    assert records[-1][key_name] is None, 'popup stayed mounted'
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '0 items', 0, before + 2)
    wait_focused(probe, TRIGGER)
    until = time.perf_counter() + 0.45
    while time.perf_counter() < until:
        assert popup(probe) is None, 'stale show task remounted the popup'
        assert expanded(probe) == 'Collapsed'
        time.sleep(0.03)
    save_trace(probe.out / 'interrupt-show-trace.json', records)
    for index, record in enumerate(records):
        if record[key_name] == final_position and 30 < (record['sample'][0] or 0) < 200:
            frames[index][1].save(probe.out / 'interrupt-show-close.png')
            break


def interrupt_hide(probe, scale):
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
                elif interrupted and box is not None and image.getpixel(sample)[0] >= LIGHT_FULL - 2:
                    break
        else:
            frames.append((elapsed, None))
        time.sleep(0)
    records = record_frames(frames, sample)
    final = records[-1]
    assert final['top'] is not None and final['sample'][0] >= LIGHT_FULL - 2, (
        'reopen never reached full opacity'
    )
    fade_frames = [
        record for record in records
        if 25 <= (record['sample'][0] if record['sample'] else 0) <= 205
    ]
    assert fade_frames, 'reopen was not triggered during the closing fade'
    wait_expanded(probe, 'Expanded', popup_expected=True)
    wait_content(probe)
    wait_focused(probe, CONFIRM)
    until = time.perf_counter() + 0.30
    while time.perf_counter() < until:
        assert popup(probe) is not None, 'cancelled close unmounted the reopened flyout'
        assert expanded(probe) == 'Expanded'
        time.sleep(0.03)
    save_trace(probe.out / 'interrupt-hide-trace.json', records)
    for index, record in enumerate(records):
        if 25 <= (record['sample'][0] if record['sample'] else 0) <= 205:
            frames[index][1].save(probe.out / 'interrupt-hide-fade.png')
            break
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_focused(probe, TRIGGER)


def dark_case(probe):
    check_initial(probe)
    capture(probe.hwnd, output_size=None).save(probe.out / 'dark-before.png')
    press_trigger(probe)
    _, image = wait_open_settled(probe)
    check_content_and_focus(probe)
    image.save(probe.out / 'dark-open.png')
    colors = image.getcolors(maxcolors=1_000_000)
    surface = sum(count for count, color in colors if color == SURFACE['dark'])
    assert surface > 5000, f'dark flyout surface missing: {surface} pixels'
    box = image.getbbox()
    sample = image.getpixel((box[0] + 12, (box[1] + box[3]) // 2))
    assert sample == SURFACE['dark'], f'dark flyout surface is {sample}'
    check_geometry(probe, image, 'top')
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 2)
    wait_focused(probe, TRIGGER)


def contrast_case(probe):
    check_initial(probe)
    press_trigger(probe)
    _, image = wait_open_settled(probe)
    check_content_and_focus(probe)
    image.save(probe.out / 'contrast-open.png')
    colors = image.getcolors(maxcolors=1_000_000)
    surface = sum(count for count, color in colors if color == CONTRAST_SURFACE)
    assert surface > 5000, f'high-contrast flyout surface missing: {surface} pixels'
    box = image.getbbox()
    scale = probe.scale
    mid_y = (box[1] + box[3]) // 2
    run = 0
    for x in range(box[0], min(box[0] + round(6 * scale), box[2])):
        if image.getpixel((x, mid_y)) == (255, 255, 255):
            run += 1
        else:
            break
    assert abs(run - CONTRAST_BORDER * scale) <= 1.0, f'high-contrast border is {run}px thick'
    sample = image.getpixel((box[0] + max(4, round(8 * scale)), mid_y))
    assert sample == CONTRAST_SURFACE, f'high-contrast flyout surface is {sample}'
    check_geometry(probe, image, 'top')
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 2)


def instant_case(probe):
    """Reduced motion and --no-animations both open and close without motion."""
    scale = probe.scale
    check_initial(probe, motion='Instant')
    frames = collect_open(probe, max_ms=500)
    final_image = frames[-1][1]
    final_top = final_image.getbbox()[1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    visible = [record for record in records if record['top'] is not None]
    assert visible, 'instant open showed no popup'
    assert all(record['top'] == final_top for record in visible), (
        f'instant open translated the flyout: {[record["top"] for record in visible]}'
    )
    assert all(record['sample'][0] >= LIGHT_FULL - 2 for record in visible), (
        f'instant open faded instead of appearing: {[record["sample"] for record in visible]}'
    )
    frames[next(i for i, record in enumerate(records) if record['top'] is not None)][1].save(
        probe.out / 'instant-open.png'
    )
    save_trace(probe.out / 'instant-show-trace.json', records)
    check_content_and_focus(probe)
    check_geometry(probe, final_image, 'top')

    hide = collect_close(probe)
    hide_records = record_frames(hide, sample)
    visible_hide = [record for record in hide_records if record['top'] is not None]
    assert visible_hide, 'instant close never captured the pre-close frame'
    assert all(record['sample'][0] >= LIGHT_FULL - 2 for record in visible_hide), (
        f'instant close faded: {[record["sample"] for record in visible_hide]}'
    )
    gone = next((record['ms'] for record in hide_records if record['top'] is None), None)
    assert gone is not None and gone <= 250, f'instant close took {gone} ms'
    save_trace(probe.out / 'instant-hide-trace.json', hide_records)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 2)
    wait_focused(probe, TRIGGER)

    press_trigger(probe)
    check_content_and_focus(probe)
    click_node_on_popup(probe, CONFIRM)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '0 items', 0, 4)
    wait_focused(probe, TRIGGER)

    press_trigger(probe)
    check_content_and_focus(probe)
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_focused(probe, TRIGGER)


def placement_case(probe, placement, direction, axis, *, centered=True, within_client=True):
    scale = probe.scale
    check_initial(probe)
    frames = collect_open(probe)
    final_image = frames[-1][1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    summary = check_show(records, LIGHT_FULL, direction, axis, label=placement)
    save_trace(probe.out / f'{placement}-show-trace.json', records, summary)
    save_show_evidence(probe, frames, records, summary, placement)
    check_content_and_focus(probe)
    geometry = check_geometry(
        probe, final_image, placement, centered=centered, within_client=within_client
    )
    (probe.out / f'{placement}-geometry.json').write_text(
        json.dumps(geometry, indent=2) + '\n', encoding='utf-8'
    )
    final_image.save(probe.out / f'{placement}-open.png')
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 2)
    wait_focused(probe, TRIGGER)


def bottom_case(probe):
    placement_case(probe, 'bottom', 'down', 'top')


def right_case(probe):
    placement_case(probe, 'right', 'right', 'left')


def left_case(probe):
    placement_case(probe, 'left', 'left', 'left')


def aligned_case(probe):
    placement_case(probe, 'top-left', 'up', 'top', centered=False)


def near_top_case(probe):
    scale = probe.scale
    check_initial(probe)
    target = move_specimen_near_work_area_top(probe)
    frames = collect_open(probe)
    final_image = frames[-1][1]
    sample = surface_sample(final_image, SURFACE['light'], scale)
    records = record_frames(frames, sample)
    summary = check_show(records, LIGHT_FULL, 'down', 'top', label='near-top')
    save_trace(probe.out / 'near-top-show-trace.json', records, {
        **summary,
        'trigger_target_top': target,
    })
    save_show_evidence(probe, frames, records, summary, 'near-top')
    check_content_and_focus(probe)
    geometry = check_geometry(probe, final_image, 'bottom')
    assert geometry['trigger'][1] == target
    final_image.save(probe.out / 'near-top-open.png')
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed', popup_expected=False)
    wait_state(probe, '3 items', 0, 2)


def full_case(probe):
    check_initial(probe)
    press_trigger(probe)
    wait_expanded(probe, 'Expanded')
    wait_content(probe)
    wait_focused(probe, CONFIRM)
    # Full placement has no slide; wait past the delayed 83 ms fade.
    time.sleep(0.65)
    image = capture(probe.hwnd, output_size=None)
    image.save(probe.out / 'full-open.png')
    geometry = check_full_geometry(probe, image)
    (probe.out / 'full-geometry.json').write_text(
        json.dumps(geometry, indent=2) + '\n', encoding='utf-8'
    )
    assert popup(probe) is None, 'Full placement should fill the main window, not a popup HWND'
    assert one(probe, PROMPT, 'Text')['name'] == PROMPT
    # The backdrop swallows presses on the underlying button and closes.
    click_node_on_main(probe, BACKGROUND, 'Button')
    wait_expanded(probe, 'Collapsed')
    wait_state(probe, '3 items', 0, 2)
    wait_focused(probe, TRIGGER)

    press_trigger(probe)
    wait_expanded(probe, 'Expanded')
    wait_content(probe)
    wait_focused(probe, CONFIRM)
    key(probe.hwnd, 0x1B)
    wait_expanded(probe, 'Collapsed')
    wait_state(probe, '3 items', 0, 4)
    wait_focused(probe, TRIGGER)

    press_trigger(probe)
    wait_expanded(probe, 'Expanded')
    wait_content(probe)
    wait_focused(probe, CONFIRM)
    click_node_on_main(probe, CONFIRM, 'Button')
    wait_expanded(probe, 'Collapsed')
    wait_state(probe, '0 items', 0, 6)
    wait_focused(probe, TRIGGER)


CASES = {
    'light': light_case,
    'dark': dark_case,
    'high-contrast-preview': contrast_case,
    'reduced-motion': instant_case,
    'no-animations': instant_case,
    'bottom': bottom_case,
    'right': right_case,
    'left': left_case,
    'aligned': aligned_case,
    'near-top': near_top_case,
    'full': full_case,
}

# The case name itself is appended as `--<case>`; these are the extra specimen
# flags each case needs beyond that.
CASE_FLAGS = {
    'bottom': ['--placement=bottom'],
    'right': ['--placement=right'],
    'left': ['--placement=left', '--near-right'],
    'aligned': ['--placement=top-left'],
    'full': ['--placement=full'],
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    run('flyout', check, cases=tuple(CASES), extra_flags=CASE_FLAGS)
