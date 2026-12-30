"""Exercise the standalone Popup specimen without taking the desktop.

Every press and key goes through PostMessageW, and frames come from PrintWindow on
the specimen window; the popup is hosted by an overlay in that window, so its
frames are the specimen's frames. Nothing moves the real cursor, activates or
moves the window, or grabs the screen. UIA is used only for labels, bounds and
states between interactions; animation frames are captured without UIA in the
loop.

Cases: light (interaction, focus, geometry, fade show/hide trajectories),
dark, high-contrast preview, reduced motion, no-transition, slide (placement
target, downward slide), overlay-on (light-dismiss smoke overlay), no-light-
dismiss (presses reach the content, no Escape), and near-bottom (flipped
placement and upward slide).
"""
import json
import time
from smoke_windows import capture, click, eventually, helpers, key
from specimen_cli import run

SHOW = 'Show Popup (using Offset)'
TOGGLE = 'IsLightDismissEnabled'
CLOSE = 'Close'
HEADING = 'Simple Popup'
CARD_WIDTH = 240.0
CARD_HEIGHT = 95.0
PADDING = 16.0
SMOKE_BG_LIGHT = 170
CANVAS_LIGHT = 243
SURFACE_LIGHT = 255
CANVAS_DARK = 32
SURFACE_DARK = 41
# SurfaceStrokeColorDefault (#66757575) over the card surface.
SURFACE_STROKE_LIGHT = 200
SURFACE_STROKE_DARK = 72
SURFACE_STROKE_CONTRAST = 255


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


def readout(probe, prefix):
    names = [
        node['name'] for node in tree(probe)
        if node['role'] == 'ControlType.Text' and node['name'].startswith(prefix)
    ]
    assert len(names) == 1, f'expected one {prefix!r} readout, got {names}'
    return names[0][len(prefix):]


def state(probe):
    return {
        'open': readout(probe, 'IsOpen: ') == 'true',
        'opened': int(readout(probe, 'Opened: ')),
        'closed': int(readout(probe, 'Closed: ')),
        'placement': readout(probe, 'ActualPlacement: '),
        'horizontal': int(readout(probe, 'HorizontalOffset: ')),
        'vertical': int(readout(probe, 'VerticalOffset: ')),
    }


def focused_names(probe):
    return [node['name'] for node in tree(probe) if node.get('focused')]


def wait_state(probe, *, open=None, opened=None, closed=None, placement=None, timeout=6):
    def current():
        current = state(probe)
        if open is not None and current['open'] != open:
            return False
        if opened is not None and current['opened'] != opened:
            return False
        if closed is not None and current['closed'] != closed:
            return False
        if placement is not None and current['placement'] != placement:
            return False
        return True

    eventually(current, f'state never became open={open} opened={opened} '
                         f'closed={closed} placement={placement}: {state(probe)}',
               timeout=timeout, interval=0.05)


def wait_focus(probe, name, timeout=4):
    eventually(lambda: focused_names(probe) == [name],
               f'focus never returned to {name!r}: {focused_names(probe)}',
               timeout=timeout, interval=0.05)


def point_of(probe, name, role='Button'):
    bounds = one(probe, name, role)['bounds']
    origin = helpers.client_origin(probe.hwnd)
    return (
        round(bounds[0] + bounds[2] / 2 - origin[0]),
        round(bounds[1] + bounds[3] / 2 - origin[1]),
    )


def click_node(probe, name, role='Button'):
    click(probe.hwnd, *point_of(probe, name, role))


def card_box(probe):
    """The popup card in screen coordinates, from its Close button and heading."""
    scale = probe.scale
    close = one(probe, CLOSE, 'Button')['bounds']
    heading = one(probe, HEADING, 'Text')['bounds']
    pad = PADDING * scale
    return (
        close[0] - pad,
        heading[1] - pad,
        close[0] + close[2] + pad,
        close[1] + close[3] + pad,
    )


def check_geometry(probe, placement):
    scale = probe.scale
    show = one(probe, SHOW, 'Button')['bounds']
    show_box = (show[0], show[1], show[0] + show[2], show[1] + show[3])
    card = card_box(probe)
    width = card[2] - card[0]
    height = card[3] - card[1]
    assert abs(width - CARD_WIDTH * scale) <= 4, (
        f'card width {width}px is not {CARD_WIDTH} DIP at {scale}x'
    )
    assert abs(height - CARD_HEIGHT * scale) <= 4, (
        f'card height {height}px is not {CARD_HEIGHT} DIP at {scale}x'
    )
    if placement == 'auto-offset':
        assert abs(card[0] - (show_box[0] + 200 * scale)) <= 4, (
            f'HorizontalOffset=200 puts the card at {card[0]}, not {show_box[0] + 200 * scale}'
        )
        assert abs(card[1] - show_box[1]) <= 4, (
            f'Auto places the card at {card[1]}, not the declaration top {show_box[1]}'
        )
    elif placement == 'bottom-left':
        assert abs(card[0] - show_box[0]) <= 4, (
            f'BottomEdgeAlignedLeft card left {card[0]} != target left {show_box[0]}'
        )
        assert abs(card[1] - show_box[3]) <= 4, (
            f'BottomEdgeAlignedLeft card top {card[1]} != target bottom {show_box[3]}'
        )
    elif placement == 'top-left':
        assert abs(card[0] - show_box[0]) <= 4, (
            f'flipped TopEdgeAlignedLeft card left {card[0]} != target left {show_box[0]}'
        )
        assert abs(card[3] - show_box[1]) <= 4, (
            f'flipped TopEdgeAlignedLeft card bottom {card[3]} != target top {show_box[1]}'
        )
    else:
        raise AssertionError(f'unknown placement {placement}')
    origin = helpers.client_origin(probe.hwnd)
    client_width, client_height = helpers.client_size(probe.hwnd)
    client = (origin[0], origin[1], origin[0] + client_width, origin[1] + client_height)
    assert client[0] <= card[0] and card[2] <= client[2], (
        f'card crosses the window horizontally: {card} vs {client}'
    )
    assert client[1] <= card[1] and card[3] <= client[3], (
        f'card crosses the window vertically: {card} vs {client}'
    )
    return {'card': card, 'show': show_box}


def check_border(image, card_local, expected, *, label='border'):
    """SurfaceStrokeColorDefault on the four straight edges, clear of the corners."""
    left, top, right, bottom = [round(value) for value in card_local]
    mid_x = (left + right) // 2
    mid_y = (top + bottom) // 2
    bands = {
        'top': [(mid_x, y) for y in range(top - 3, top + 4)],
        'bottom': [(mid_x, y) for y in range(bottom - 4, bottom + 3)],
        'left': [(x, mid_y) for x in range(left - 3, left + 4)],
        'right': [(x, mid_y) for x in range(right - 4, right + 3)],
    }
    found = {}
    for edge, points in bands.items():
        samples = [image.getpixel(point)[0] for point in points]
        matches = [value for value in samples if abs(value - expected) <= 2]
        assert matches, (
            f'{label}: {edge} edge has no {expected} SurfaceStrokeColorDefault pixel: {samples}'
        )
        found[edge] = matches[0]
    return found


def sample_geometry(probe, placement):
    """A blank point inside the card, its top scan, and its left-edge scan."""
    scale = probe.scale
    origin = helpers.client_origin(probe.hwnd)
    show = one(probe, SHOW, 'Button')['bounds']
    left = show[0] - origin[0]
    top = show[1] - origin[1]
    bottom = top + show[3]
    if placement == 'auto-offset':
        card_left = left + 200 * scale
        col = round(card_left + 14 * scale)
        point = (col, round(top + 40 * scale))
        scan = (round(top - 30 * scale), round(top + 60 * scale))
        row = round(top + 40 * scale)
        scan_x = (round(card_left - 60 * scale), round(card_left + 30 * scale))
    elif placement == 'bottom-left':
        col = round(left + 14 * scale)
        point = (col, round(bottom + 40 * scale))
        scan = (round(bottom - 70 * scale), round(bottom + 60 * scale))
        row = round(bottom + 40 * scale)
        scan_x = (round(left - 30 * scale), round(left + 30 * scale))
    elif placement == 'top-left':
        col = round(left + 14 * scale)
        point = (col, round(top - 40 * scale))
        scan = (round(top - 130 * scale), round(top - 20 * scale))
        row = round(top - 20 * scale)
        scan_x = (round(left - 30 * scale), round(left + 30 * scale))
    else:
        raise AssertionError(f'unknown placement {placement}')
    return point, col, scan, row, scan_x


def frame(image, baseline, sample_point, scan_col, scan_range, *,
          scan_row=None, scan_x=None, bg_point=None):
    record = {'ms': 0.0, 'top': None, 'left': None, 'sample': image.getpixel(sample_point)[0]}
    if scan_range is not None:
        for y in range(*scan_range):
            pixel = image.getpixel((scan_col, y))
            base = baseline.getpixel((scan_col, y))
            if max(abs(pixel[i] - base[i]) for i in range(3)) >= 1:
                record['top'] = y
                break
    if scan_row is not None and scan_x is not None:
        for x in range(*scan_x):
            pixel = image.getpixel((x, scan_row))
            base = baseline.getpixel((x, scan_row))
            if max(abs(pixel[i] - base[i]) for i in range(3)) >= 1:
                record['left'] = x
                break
    if bg_point is not None:
        record['bg'] = image.getpixel(bg_point)[0]
    return record


def record_frames(probe, action, *, baseline, sample_point, scan_col=None,
                  scan_range=None, scan_row=None, scan_x=None, max_ms=800,
                  bg_point=None, preclick=False):
    records = []
    if preclick:
        image = capture(probe.hwnd, output_size=None)
        record = frame(image, baseline, sample_point, scan_col, scan_range,
                       scan_row=scan_row, scan_x=scan_x, bg_point=bg_point)
        records.append(record)
    started = time.perf_counter()
    action()
    while True:
        elapsed = (time.perf_counter() - started) * 1000.0
        if elapsed > max_ms:
            break
        image = capture(probe.hwnd, output_size=None)
        record = frame(image, baseline, sample_point, scan_col, scan_range,
                       scan_row=scan_row, scan_x=scan_x, bg_point=bg_point)
        record['ms'] = round(elapsed, 1)
        records.append(record)
        time.sleep(0)
    assert records, 'no frames were captured'
    return records


def save_trace(path, records, summary=None):
    path.write_text(json.dumps({'summary': summary or {}, 'frames': records}, indent=2) + '\n',
                    encoding='utf-8')


def visible_frames(records, baseline, full):
    return [
        (index, record) for index, record in enumerate(records)
        if record['top'] is not None and abs(record['sample'] - baseline) >= 1
    ]


def opacity(record, baseline, full):
    span = full - baseline
    return (record['sample'] - baseline) / span if span else 0.0


def check_show(records, baseline, full, *, direction=None, label='show'):
    visible = visible_frames(records, baseline, full)
    assert visible, f'{label}: popup never painted'
    first_index, first = visible[0]
    last = visible[-1][1]
    assert all(abs(record['sample'] - baseline) < 1 for record in records[:first_index]), (
        f'{label}: expected invisible frames before the opacity delay'
    )
    assert first['ms'] >= 40.0, (
        f'{label}: first paint came only {first["ms"]:.1f} ms after the click'
    )
    assert first['ms'] <= 600.0, f'{label}: first paint took {first["ms"]:.1f} ms'
    tops = [record['top'] for _, record in visible]
    lefts = [record['left'] for _, record in visible]
    assert all(left is not None for left in lefts), f'{label}: missing left edge in frames'
    final_top = last['top']
    final_left = last['left']
    changes = []
    if direction is None:
        assert max(tops) - min(tops) <= 1 and max(lefts) - min(lefts) <= 1, (
            f'{label}: fade moved the popup: tops {tops}, lefts {lefts}'
        )
    elif direction in ('down', 'up'):
        assert max(lefts) - min(lefts) <= 1, (
            f'{label}: {direction} slide moved horizontally: {lefts}'
        )
        if direction == 'down':
            assert first['top'] <= final_top - 3, (
                f'{label}: expected an upper starting position, got {first["top"]} -> {final_top}'
            )
            assert all(b >= a for a, b in zip(tops, tops[1:])), (
                f'{label}: top moved backward: {tops}'
            )
        else:
            assert first['top'] >= final_top + 3, (
                f'{label}: expected a lower starting position, got {first["top"]} -> {final_top}'
            )
            assert all(b <= a for a, b in zip(tops, tops[1:])), (
                f'{label}: top moved backward: {tops}'
            )
        positions = tops
        axis = 'top'
    elif direction in ('right', 'left'):
        assert max(tops) - min(tops) <= 1, (
            f'{label}: {direction} slide moved vertically: {tops}'
        )
        if direction == 'right':
            assert first['left'] <= final_left - 3, (
                f'{label}: expected a left-side starting position, '
                f'got {first["left"]} -> {final_left}'
            )
            assert all(b >= a for a, b in zip(lefts, lefts[1:])), (
                f'{label}: left moved backward: {lefts}'
            )
        else:
            assert first['left'] >= final_left + 3, (
                f'{label}: expected a right-side starting position, '
                f'got {first["left"]} -> {final_left}'
            )
            assert all(b <= a for a, b in zip(lefts, lefts[1:])), (
                f'{label}: left moved backward: {lefts}'
            )
        positions = lefts
        axis = 'left'
    else:
        raise AssertionError(f'unknown direction {direction}')
    if direction is not None:
        assert len(set(positions)) >= 3, (
            f'{label}: too few intermediate positions: {positions}'
        )
        changes = [
            record['ms'] for (_, previous), (_, record) in zip(visible, visible[1:])
            if record[axis] != previous[axis]
        ]
        assert changes, f'{label}: position never changed'
        assert changes[-1] - first['ms'] >= 80.0, (
            f'{label}: translation was only observable for {changes[-1] - first["ms"]:.1f} ms'
        )

    full_frame = next(
        ((position, record) for position, (_, record) in enumerate(visible)
         if record['sample'] >= full - 1),
        None,
    )
    assert full_frame is not None, f'{label}: opacity never reached the full color'
    full_position, full_record = full_frame
    fade_ms = full_record['ms'] - first['ms']
    assert 40.0 <= fade_ms <= 220.0, f'{label}: opacity fade took {fade_ms:.1f} ms'
    mid_samples = {
        record['sample'] for _, record in visible
        if 0.12 < opacity(record, baseline, full) < 0.88
    }
    assert len(mid_samples) >= 2, f'{label}: too few intermediate opacity samples: {mid_samples}'
    assert last['sample'] >= full - 1, f'{label}: final sample {last["sample"]}'
    assert last['ms'] > full_record['ms'] + 20.0, (
        f'{label}: popup vanished before the transition ended'
    )
    summary = {
        'first_visible_ms': first['ms'],
        'delay_ms': round(first['ms'] - records[0]['ms'], 1),
        'first_top': first['top'],
        'final_top': final_top,
        'first_left': first['left'],
        'final_left': final_left,
        'fade_start_ms': first['ms'],
        'fade_full_ms': full_record['ms'],
        'fade_ms': round(fade_ms, 1),
        'last_visible_ms': last['ms'],
        'first_frame': visible[0][0],
        'last_frame': visible[-1][0],
        'full_frame': visible[full_position][0],
    }
    if direction is not None:
        assert changes[-1] >= full_record['ms'] + 20.0, (
            f'{label}: translation stopped before the fade finished'
        )
        summary.update({
            'visible_travel_px': abs(first[axis] - last[axis]),
            'last_move_ms': changes[-1],
        })
    return summary


def check_hide(records, baseline, full, *, label='hide'):
    visible = visible_frames(records, baseline, full)
    assert visible, f'{label}: popup never painted before closing'
    first_index, first = visible[0]
    last_index, last = visible[-1]
    assert all(abs(record['sample'] - baseline) < 1 for record in records[:first_index]), (
        f'{label}: popup was not painted before closing'
    )
    assert last_index - first_index + 1 == len(visible), (
        f'{label}: popup blinked while closing'
    )
    assert all(abs(record['sample'] - baseline) < 1 for record in records[last_index + 1:]), (
        f'{label}: popup reappeared after fading'
    )
    assert first['sample'] >= full - 1, (
        f'{label}: close had no full frame before it began fading: {first["sample"]}'
    )
    samples = [record['sample'] for _, record in visible]
    assert all(b <= a + 1 for a, b in zip(samples, samples[1:])), (
        f'{label}: opacity rose during hide: {samples}'
    )
    first_change = next(
        (position for position, (_, record) in enumerate(visible)
         if record['sample'] < full - 1),
        None,
    )
    assert first_change is not None and first_change > 0, (
        f'{label}: close had no full frame before it began fading: {samples}'
    )
    _, fade_start = visible[first_change - 1]
    fade_visible = visible[first_change - 1:]
    fade_tops = [record['top'] for _, record in fade_visible]
    fade_lefts = [record['left'] for _, record in fade_visible]
    assert all(left is not None for left in fade_lefts), f'{label}: missing left edge in frames'
    assert max(fade_tops) - min(fade_tops) <= 2 and max(fade_lefts) - min(fade_lefts) <= 2, (
        f'{label}: hide moved the popup during the fade: '
        f'tops {fade_tops}, lefts {fade_lefts}'
    )
    middle = [
        record['sample'] for _, record in visible[first_change:]
        if 0.12 < opacity(record, baseline, full) < 0.88
    ]
    assert len(middle) >= 1, f'{label}: no intermediate opacity frame during hide: {samples}'
    fade_ms = last['ms'] - fade_start['ms']
    assert 30.0 <= fade_ms <= 260.0, f'{label}: opacity fade took {fade_ms:.1f} ms'
    assert last_index + 1 < len(records), f'{label}: popup did not unmount after fading'
    gone_ms = records[last_index + 1]['ms']
    assert gone_ms - fade_start['ms'] <= 350.0, (
        f'{label}: popup stayed mounted {gone_ms - fade_start["ms"]:.1f} ms after fading began'
    )
    return {
        'first_visible_ms': first['ms'],
        'full_until_ms': fade_start['ms'],
        'last_visible_ms': last['ms'],
        'gone_ms': gone_ms,
        'fade_ms': round(fade_ms, 1),
        'top': fade_start['top'],
        'samples': samples,
        'first_frame': first_index,
        'last_frame': last_index,
        'gone_frame': last_index + 1,
    }


def check_instant_show(records, baseline, full, *, label='instant-show'):
    visible = visible_frames(records, baseline, full)
    assert visible, f'{label}: popup never painted'
    first_index, first = visible[0]
    assert all(abs(record['sample'] - baseline) < 1 for record in records[:first_index]), (
        f'{label}: expected invisible frames before opening'
    )
    assert first['sample'] >= full - 1, (
        f'{label}: opening faded instead of appearing: {first["sample"]}'
    )
    assert all(record['sample'] >= full - 1 for _, record in visible), (
        f'{label}: opening had intermediate opacity frames'
    )
    assert first['ms'] <= 400.0, f'{label}: first paint took {first["ms"]:.1f} ms'
    return {'first_visible_ms': first['ms'], 'first_top': first['top']}


def check_instant_hide(records, baseline, full, *, label='instant-hide'):
    visible = visible_frames(records, baseline, full)
    assert visible, f'{label}: popup never painted before closing'
    assert all(record['sample'] >= full - 1 for _, record in visible), (
        f'{label}: closing faded the popup'
    )
    last_index, last = visible[-1]
    assert last_index + 1 < len(records), f'{label}: popup stayed mounted after closing'
    assert all(abs(record['sample'] - baseline) < 1 for record in records[last_index + 1:]), (
        f'{label}: popup reappeared after closing'
    )
    gone_ms = records[last_index + 1]['ms']
    assert gone_ms - last['ms'] <= 120.0, (
        f'{label}: popup stayed mounted {gone_ms - last["ms"]:.1f} ms after closing'
    )
    return {'last_visible_ms': last['ms'], 'gone_ms': gone_ms}


def check_overlay_show(records, baseline_bg, dimmed_bg, baseline_card, full_card, *,
                       label='overlay-show'):
    def bg_changed(record):
        return record['bg'] <= baseline_bg - 1

    def card_changed(record):
        return abs(record['sample'] - baseline_card) >= 1

    first_index = next(
        (index for index, record in enumerate(records)
         if bg_changed(record) or card_changed(record)),
        None,
    )
    assert first_index is not None, f'{label}: the overlay never appeared'
    assert first_index > 0, f'{label}: expected invisible frames before the opacity delay'
    first = records[first_index]
    assert first['ms'] >= 40.0, (
        f'{label}: first paint came only {first["ms"]:.1f} ms after the click'
    )
    bg_first = next(record for record in records if bg_changed(record))
    card_first = next(record for record in records if card_changed(record))
    assert abs(bg_first['ms'] - card_first['ms']) <= 40.0, (
        f'{label}: overlay and child started at different times: '
        f'{bg_first["ms"]} vs {card_first["ms"]}'
    )
    bg_full = next(
        (record for record in records if record['bg'] <= dimmed_bg + 1),
        None,
    )
    assert bg_full is not None, f'{label}: the overlay never reached the smoke color'
    fade_ms = bg_full['ms'] - bg_first['ms']
    assert 40.0 <= fade_ms <= 220.0, f'{label}: overlay fade took {fade_ms:.1f} ms'
    mids = {
        record['bg'] for record in records
        if dimmed_bg + 1 < record['bg'] < baseline_bg - 1
    }
    assert len(mids) >= 2, f'{label}: too few intermediate overlay samples: {mids}'
    card_full = next(
        (record for record in records if record['sample'] >= full_card - 1),
        None,
    )
    assert card_full is not None, f'{label}: child never reached the surface color'
    assert abs(card_full['ms'] - bg_full['ms']) <= 40.0, (
        f'{label}: overlay and child finished at different times: '
        f'{bg_full["ms"]} vs {card_full["ms"]}'
    )
    last = records[-1]
    assert abs(last['bg'] - dimmed_bg) <= 1, f'{label}: final overlay {last["bg"]}'
    assert last['sample'] >= full_card - 1, f'{label}: final child sample {last["sample"]}'
    return {
        'first_visible_ms': first['ms'],
        'bg_first_ms': bg_first['ms'],
        'card_first_ms': card_first['ms'],
        'bg_full_ms': bg_full['ms'],
        'card_full_ms': card_full['ms'],
        'fade_ms': round(fade_ms, 1),
    }


def check_overlay_hide(records, baseline_bg, dimmed_bg, baseline_card, full_card, *,
                       label='overlay-hide'):
    first = records[0]
    assert abs(first['bg'] - dimmed_bg) <= 1 and first['sample'] >= full_card - 1, (
        f'{label}: popup did not start settled open: {first}'
    )
    bg_restore = next(
        (record for record in records if abs(record['bg'] - baseline_bg) <= 1),
        None,
    )
    assert bg_restore is not None, f'{label}: the overlay never went away'
    first_change = next(
        (index for index, record in enumerate(records)
         if record['sample'] < full_card - 1),
        None,
    )
    assert first_change is not None and first_change > 0, (
        f'{label}: close had no full frame before it began fading'
    )
    assert bg_restore['ms'] <= records[first_change]['ms'] + 15.0, (
        f'{label}: overlay was still up when the child began fading '
        f'({bg_restore["ms"]} vs {records[first_change]["ms"]})'
    )
    for record in records[first_change:]:
        if record['sample'] > baseline_card + 1:
            assert abs(record['bg'] - baseline_bg) <= 1, (
                f'{label}: overlay faded with the child: {record}'
            )
    visible = [
        record for record in records
        if record['sample'] >= baseline_card + 1
    ]
    last_index = max(index for index, record in enumerate(records)
                     if record['sample'] >= baseline_card + 1)
    assert last_index + 1 < len(records), f'{label}: popup did not unmount after fading'
    assert all(record['sample'] <= baseline_card + 1 for record in records[last_index + 1:]), (
        f'{label}: popup reappeared after fading'
    )
    samples = [record['sample'] for record in visible]
    assert all(b <= a + 1 for a, b in zip(samples, samples[1:])), (
        f'{label}: opacity rose during hide: {samples}'
    )
    middle = [
        sample for sample in samples[first_change:]
        if baseline_card + 1 < sample < full_card - 1
    ]
    assert middle, f'{label}: no intermediate opacity frame during hide: {samples}'
    fade_start = records[first_change - 1]
    last = records[last_index]
    fade_ms = last['ms'] - fade_start['ms']
    assert 30.0 <= fade_ms <= 260.0, f'{label}: opacity fade took {fade_ms:.1f} ms'
    gone_ms = records[last_index + 1]['ms']
    assert gone_ms - fade_start['ms'] <= 350.0, (
        f'{label}: popup stayed mounted {gone_ms - fade_start["ms"]:.1f} ms after fading began'
    )
    return {
        'bg_restore_ms': bg_restore['ms'],
        'fade_start_ms': fade_start['ms'],
        'last_visible_ms': last['ms'],
        'gone_ms': gone_ms,
        'fade_ms': round(fade_ms, 1),
        'samples': samples,
    }


def baseline_of(probe):
    return capture(probe.hwnd, output_size=None)


def open_and_settle(probe, *, opened, closed, placement='Auto', settle=0.6):
    click_node(probe, SHOW)
    wait_state(probe, open=True, opened=opened, closed=closed, placement=placement)
    time.sleep(settle)


def check_focus_return(probe):
    wait_focus(probe, SHOW)


def card_local_box(probe, geometry):
    origin = helpers.client_origin(probe.hwnd)
    card = geometry['card']
    return (card[0] - origin[0], card[1] - origin[1],
            card[2] - origin[0], card[3] - origin[1])


def light_case(probe):
    initial = state(probe)
    assert initial == {
        'open': False, 'opened': 0, 'closed': 0,
        'placement': 'Auto', 'horizontal': 200, 'vertical': 0,
    }, f'initial readouts: {initial}'
    toggle = one(probe, TOGGLE, 'Button')
    assert toggle['enabled'] and toggle['toggle'] == 'On', f'initial toggle: {toggle}'

    (show_records, show_summary, baseline, point, col, scan, row, scan_x,
     opened, closed) = record_slide_show(probe, 'auto-offset', 'right', 'light-show')
    save_trace(probe.out / 'show-trace.json', show_records, show_summary)

    wait_state(probe, open=True, opened=opened, closed=closed, placement='Auto')
    geometry = check_geometry(probe, 'auto-offset')
    assert focused_names(probe) == [], f'light-dismiss popup did not take focus: {focused_names(probe)}'
    assert not one(probe, TOGGLE, 'Button')['enabled'], 'toggle must be disabled while open'
    image = capture(probe.hwnd, output_size=None)
    assert image.getpixel((20, 20)) == (CANVAS_LIGHT,) * 3, 'Auto overlay must not dim the window'
    assert image.getpixel(point) == (SURFACE_LIGHT,) * 3, f'card sample {image.getpixel(point)}'
    border = check_border(image, card_local_box(probe, geometry), SURFACE_STROKE_LIGHT,
                          label='light')
    image.save(probe.out / 'light-open.png')

    close_point = point_of(probe, CLOSE)
    hide_records = record_frames(
        probe, lambda: click(probe.hwnd, *close_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=400, preclick=True,
    )
    hide_summary = check_hide(hide_records, CANVAS_LIGHT, SURFACE_LIGHT, label='light-hide')
    save_trace(probe.out / 'hide-trace.json', hide_records, hide_summary)
    closed += 1
    wait_state(probe, open=False, opened=opened, closed=closed, placement='Auto')
    check_focus_return(probe)
    assert one(probe, TOGGLE, 'Button')['enabled'], 'toggle must re-enable after closing'

    # An outside press is consumed: clicking Show while open closes the popup
    # without opening it again (Opened stays the same).
    opened += 1
    open_and_settle(probe, opened=opened, closed=closed)
    click_node(probe, SHOW)
    closed += 1
    wait_state(probe, open=False, opened=opened, closed=closed)
    check_focus_return(probe)

    # A press on blank window content closes the popup.
    opened += 1
    open_and_settle(probe, opened=opened, closed=closed)
    click(probe.hwnd, 20, 20)
    closed += 1
    wait_state(probe, open=False, opened=opened, closed=closed)
    check_focus_return(probe)

    # A press on the popup content itself does not dismiss it.
    opened += 1
    open_and_settle(probe, opened=opened, closed=closed)
    click_node(probe, HEADING, 'Text')
    time.sleep(0.3)
    assert state(probe)['open'], 'a press inside the popup content dismissed it'

    # The press on the slider outside the card is consumed by the light-dismiss
    # layer: it closes the popup and does not move the slider.
    slider = one(probe, 'HorizontalOffset', 'Slider')['bounds']
    origin = helpers.client_origin(probe.hwnd)
    click(probe.hwnd,
          round(slider[0] + slider[2] * 0.9 - origin[0]),
          round(slider[1] + slider[3] / 2 - origin[1]))
    closed += 1
    wait_state(probe, open=False, opened=opened, closed=closed)
    assert state(probe)['horizontal'] == 200, 'press went through to the slider'
    check_focus_return(probe)

    # Escape closes the light-dismiss popup.
    opened += 1
    open_and_settle(probe, opened=opened, closed=closed)
    key(probe.hwnd, 0x1B)
    closed += 1
    wait_state(probe, open=False, opened=opened, closed=closed)
    check_focus_return(probe)
    return {'geometry': geometry, 'show': show_summary, 'hide': hide_summary,
            'border': border}


def dark_case(probe):
    initial = state(probe)
    assert not initial['open'] and initial['opened'] == 0, f'initial: {initial}'
    (show_records, show_summary, baseline, point, col, scan, row, scan_x,
     opened, closed) = record_slide_show(
        probe, 'auto-offset', 'right', 'dark-show',
        baseline_color=CANVAS_DARK, full_color=SURFACE_DARK,
    )
    save_trace(probe.out / 'show-trace.json', show_records, show_summary)
    wait_state(probe, open=True, opened=opened, closed=closed, placement='Auto')
    geometry = check_geometry(probe, 'auto-offset')
    image = capture(probe.hwnd, output_size=None)
    assert image.getpixel((20, 20)) == (CANVAS_DARK,) * 3, f'dark background {image.getpixel((20, 20))}'
    assert image.getpixel(point) == (SURFACE_DARK,) * 3, f'dark card sample {image.getpixel(point)}'
    border = check_border(image, card_local_box(probe, geometry), SURFACE_STROKE_DARK,
                          label='dark')
    image.save(probe.out / 'dark-open.png')

    close_point = point_of(probe, CLOSE)
    hide_records = record_frames(
        probe, lambda: click(probe.hwnd, *close_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=400, preclick=True,
    )
    hide_summary = check_hide(hide_records, CANVAS_DARK, SURFACE_DARK, label='dark-hide')
    save_trace(probe.out / 'hide-trace.json', hide_records, hide_summary)
    wait_state(probe, open=False, opened=opened, closed=closed + 1, placement='Auto')
    check_focus_return(probe)
    return {'geometry': geometry, 'show': show_summary, 'hide': hide_summary,
            'border': border}


def contrast_case(probe):
    click_node(probe, SHOW)
    wait_state(probe, open=True, opened=1, closed=0, placement='Auto')
    time.sleep(0.6)
    geometry = check_geometry(probe, 'auto-offset')
    image = capture(probe.hwnd, output_size=None)
    card_local = card_local_box(probe, geometry)
    assert image.getpixel((20, 20)) == (0, 0, 0), 'high contrast canvas must be black'
    border = check_border(image, card_local, SURFACE_STROKE_CONTRAST, label='high-contrast')
    center_y = round((card_local[1] + card_local[3]) / 2)
    interior = image.getpixel((round(card_local[0] + 8 * probe.scale), center_y))
    assert interior == (0, 0, 0), f'high contrast card interior {interior}'
    image.save(probe.out / 'high-contrast-open.png')
    key(probe.hwnd, 0x1B)
    wait_state(probe, open=False, opened=1, closed=1, placement='Auto')
    check_focus_return(probe)
    return {'geometry': geometry, 'border': border}


def instant_case(probe, label):
    baseline = baseline_of(probe)
    point, col, scan, row, scan_x = sample_geometry(probe, 'auto-offset')
    show_point = point_of(probe, SHOW)
    show_records = record_frames(
        probe, lambda: click(probe.hwnd, *show_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=500,
    )
    show_summary = check_instant_show(show_records, CANVAS_LIGHT, SURFACE_LIGHT,
                                      label=f'{label}-show')
    save_trace(probe.out / f'{label}-show-trace.json', show_records, show_summary)
    wait_state(probe, open=True, opened=1, closed=0, placement='Auto')
    geometry = check_geometry(probe, 'auto-offset')
    close_point = point_of(probe, CLOSE)
    hide_records = record_frames(
        probe, lambda: click(probe.hwnd, *close_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=300, preclick=True,
    )
    hide_summary = check_instant_hide(hide_records, CANVAS_LIGHT, SURFACE_LIGHT,
                                      label=f'{label}-hide')
    save_trace(probe.out / f'{label}-hide-trace.json', hide_records, hide_summary)
    wait_state(probe, open=False, opened=1, closed=1, placement='Auto')
    check_focus_return(probe)
    return {'geometry': geometry, 'show': show_summary, 'hide': hide_summary}


def reduced_case(probe):
    return instant_case(probe, 'reduced')


def no_transition_case(probe):
    return instant_case(probe, 'no-transition')


def record_slide_show(probe, placement, direction, label, *,
                      baseline_color=CANVAS_LIGHT, full_color=SURFACE_LIGHT):
    """Record the opening slide, retrying once if capture missed its start."""
    opened = 0
    closed = 0
    for attempt in range(2):
        baseline = baseline_of(probe)
        point, col, scan, row, scan_x = sample_geometry(probe, placement)
        show_point = point_of(probe, SHOW)
        records = record_frames(
            probe, lambda: click(probe.hwnd, *show_point),
            baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
            scan_row=row, scan_x=scan_x, max_ms=800,
        )
        opened += 1
        try:
            summary = check_show(records, baseline_color, full_color,
                                 direction=direction, label=label)
        except AssertionError:
            if attempt == 1:
                raise
            key(probe.hwnd, 0x1B)
            wait_state(probe, open=False, opened=opened, closed=closed + 1)
            closed += 1
            check_focus_return(probe)
            continue
        return (records, summary, baseline, point, col, scan, row, scan_x,
                opened, closed)
    raise AssertionError(f'{label}: no usable trace')


def slide_case(probe):
    (show_records, show_summary, baseline, point, col, scan, row, scan_x,
     opened, closed) = record_slide_show(probe, 'bottom-left', 'down', 'slide-show')
    save_trace(probe.out / 'show-trace.json', show_records, show_summary)
    wait_state(probe, open=True, opened=opened, closed=closed,
               placement='BottomEdgeAlignedLeft')
    geometry = check_geometry(probe, 'bottom-left')
    image = capture(probe.hwnd, output_size=None)
    assert image.getpixel(point) == (SURFACE_LIGHT,) * 3, f'card sample {image.getpixel(point)}'
    image.save(probe.out / 'slide-open.png')

    close_point = point_of(probe, CLOSE)
    hide_records = record_frames(
        probe, lambda: click(probe.hwnd, *close_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=400, preclick=True,
    )
    hide_summary = check_hide(hide_records, CANVAS_LIGHT, SURFACE_LIGHT, label='slide-hide')
    save_trace(probe.out / 'hide-trace.json', hide_records, hide_summary)
    wait_state(probe, open=False, opened=opened, closed=closed + 1,
               placement='BottomEdgeAlignedLeft')
    check_focus_return(probe)
    return {'geometry': geometry, 'show': show_summary, 'hide': hide_summary}


def overlay_case(probe):
    baseline = baseline_of(probe)
    point, col, scan, row, scan_x = sample_geometry(probe, 'auto-offset')
    bg_point = (20, 20)
    show_point = point_of(probe, SHOW)
    show_records = record_frames(
        probe, lambda: click(probe.hwnd, *show_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=800, bg_point=bg_point,
    )
    show_summary = check_overlay_show(
        show_records, CANVAS_LIGHT, SMOKE_BG_LIGHT, CANVAS_LIGHT, SURFACE_LIGHT,
        label='overlay-show',
    )
    save_trace(probe.out / 'show-trace.json', show_records, show_summary)
    wait_state(probe, open=True, opened=1, closed=0, placement='Auto')
    geometry = check_geometry(probe, 'auto-offset')
    image = capture(probe.hwnd, output_size=None)
    assert abs(image.getpixel(bg_point)[0] - SMOKE_BG_LIGHT) <= 1, (
        f'overlay did not dim the window: {image.getpixel(bg_point)}'
    )
    assert image.getpixel(point) == (SURFACE_LIGHT,) * 3, f'card sample {image.getpixel(point)}'
    image.save(probe.out / 'overlay-on-open.png')

    close_point = point_of(probe, CLOSE)
    hide_records = record_frames(
        probe, lambda: click(probe.hwnd, *close_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=400, preclick=True, bg_point=bg_point,
    )
    hide_summary = check_overlay_hide(
        hide_records, CANVAS_LIGHT, SMOKE_BG_LIGHT, CANVAS_LIGHT, SURFACE_LIGHT,
        label='overlay-hide',
    )
    save_trace(probe.out / 'hide-trace.json', hide_records, hide_summary)
    wait_state(probe, open=False, opened=1, closed=1, placement='Auto')
    assert abs(capture(probe.hwnd, output_size=None).getpixel(bg_point)[0] - CANVAS_LIGHT) <= 1
    check_focus_return(probe)
    return {'geometry': geometry, 'show': show_summary, 'hide': hide_summary}


def no_light_dismiss_case(probe):
    initial = state(probe)
    assert initial['open'] is False and initial['horizontal'] == 200, f'initial: {initial}'
    click_node(probe, SHOW)
    wait_state(probe, open=True, opened=1, closed=0, placement='Auto')
    time.sleep(0.2)
    before = card_box(probe)
    assert before[0] > 0
    slider = one(probe, 'HorizontalOffset', 'Slider')['bounds']
    origin = helpers.client_origin(probe.hwnd)
    click(probe.hwnd,
          round(slider[0] + slider[2] * 0.3 - origin[0]),
          round(slider[1] + slider[3] / 2 - origin[1]))
    eventually(lambda: state(probe)['horizontal'] != 200,
               'slider did not move behind a non-light-dismiss popup', timeout=4, interval=0.05)
    current = state(probe)
    assert current['open'] and current['opened'] == 1 and current['closed'] == 0, (
        f'a press outside closed or reopened the popup: {current}'
    )
    moved = current['horizontal']
    expected = before[0] + (moved - 200) * probe.scale
    eventually(lambda: abs(card_box(probe)[0] - expected) <= 5,
               f'popup did not follow HorizontalOffset={moved}: {card_box(probe)} vs {expected}',
               timeout=3, interval=0.05)

    key(probe.hwnd, 0x1B)
    time.sleep(0.3)
    assert state(probe)['open'], 'Escape closed a popup without light dismiss'
    click(probe.hwnd, 20, 20)
    time.sleep(0.3)
    assert state(probe)['open'], 'a blank press closed a popup without light dismiss'
    click_node(probe, CLOSE)
    wait_state(probe, open=False, opened=1, closed=1, placement='Auto')
    assert SHOW not in focused_names(probe), (
        f'focus returned to the trigger without light dismiss: {focused_names(probe)}'
    )

    click_node(probe, SHOW)
    wait_state(probe, open=True, opened=2, closed=1, placement='Auto')
    time.sleep(0.2)
    click_node(probe, CLOSE)
    wait_state(probe, open=False, opened=2, closed=2, placement='Auto')
    return {'offset': moved}


def near_bottom_case(probe):
    (show_records, show_summary, baseline, point, col, scan, row, scan_x,
     opened, closed) = record_slide_show(probe, 'top-left', 'up', 'near-bottom-show')
    save_trace(probe.out / 'show-trace.json', show_records, show_summary)
    wait_state(probe, open=True, opened=opened, closed=closed,
               placement='TopEdgeAlignedLeft')
    geometry = check_geometry(probe, 'top-left')
    image = capture(probe.hwnd, output_size=None)
    assert image.getpixel(point) == (SURFACE_LIGHT,) * 3, f'card sample {image.getpixel(point)}'
    image.save(probe.out / 'near-bottom-open.png')

    close_point = point_of(probe, CLOSE)
    hide_records = record_frames(
        probe, lambda: click(probe.hwnd, *close_point),
        baseline=baseline, sample_point=point, scan_col=col, scan_range=scan,
        scan_row=row, scan_x=scan_x, max_ms=400, preclick=True,
    )
    hide_summary = check_hide(hide_records, CANVAS_LIGHT, SURFACE_LIGHT, label='near-bottom-hide')
    save_trace(probe.out / 'hide-trace.json', hide_records, hide_summary)
    wait_state(probe, open=False, opened=opened, closed=closed + 1,
               placement='TopEdgeAlignedLeft')
    check_focus_return(probe)

    open_and_settle(probe, opened=opened + 1, closed=closed + 1,
                    placement='TopEdgeAlignedLeft')
    check_geometry(probe, 'top-left')
    key(probe.hwnd, 0x1B)
    wait_state(probe, open=False, opened=opened + 1, closed=closed + 2,
               placement='TopEdgeAlignedLeft')
    check_focus_return(probe)
    return {'geometry': geometry, 'show': show_summary, 'hide': hide_summary}


CASES = {
    'light': light_case,
    'dark': dark_case,
    'high-contrast-preview': contrast_case,
    'reduced-motion': reduced_case,
    'no-transition': no_transition_case,
    'slide': slide_case,
    'overlay-on': overlay_case,
    'no-light-dismiss': no_light_dismiss_case,
    'near-bottom': near_bottom_case,
}

EXTRA_FLAGS = {
    'no-light-dismiss': ['--no-transition'],
    'near-bottom': ['--slide'],
}


def check(probe, case, _args):
    CASES[case](probe)


if __name__ == '__main__':
    run('popup', check, cases=tuple(CASES), extra_flags=EXTRA_FLAGS)
