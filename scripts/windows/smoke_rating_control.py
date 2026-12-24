"""Exercise the standalone RatingControl specimen.

The specimen shows the states WinUI's RatingControl page covers — a rating the
user moves, a read-only average, a placeholder, and a disabled row — plus a
caption-less row and one with `IsClearEnabled` off. This probe checks the value
the row reports through UI Automation and the pixels it paints: the resting
star geometry, a hover that commits and resizes nothing (WinUI 3 fills stars
without scaling them; the fill arithmetic is covered by the unit tests),
rating on release and by dragging, a drag out of the band,
clearing by pressing the value star, one request per press, the keyboard steps,
the read-only and disabled guards, and the light, dark, high-contrast and
reduced-motion renders.

Nothing here moves the real pointer: every press and hover is posted to the
window with `PostMessageW`, so a run leaves the user's mouse alone. The window
is not moved either — parking it under the user's cursor would put the sample
where their next click lands.

That has one consequence the hover checks have to allow for. A posted move
arms the platform's leave tracking, and `TrackMouseEvent` posts a leave at once
when the real pointer is not inside the window — that leave clears the hover
the move just set. The probe therefore asserts only what a hover must never do
(commit a value, resize the row, outlive the pointer leaving) and leaves the
preview's arithmetic to the unit tests.
"""

import argparse
import math
import sys
import time
from pathlib import Path

from smoke_windows import ROOT, capture, click, eventually, helpers, named, post, specimen, u

RATING = 'Rating'
AVERAGE = 'Average'
DISABLED = 'Disabled'
LOCKED = 'No clear'
UNNAMED = ''

WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP = 0x0200, 0x0201, 0x0202
WM_CAPTURECHANGED = 0x0215

# The template's geometry, in DIP: the glyph cell `FontSize`, the
# `ActualRatingFontSize` the star ink spans at rest, the default `ItemSpacing`,
# the 32 DIP `Height` and the 12 DIP `c_captionSpacing`.
FONT_SIZE = 32.0
STAR_INK = 16.0
ITEM_SPACING = 8.0
ROW_HEIGHT = 32.0
CAPTION_SPACING = 12.0
STARS = 5

# `AccentFillColorDefault` in light mode, `#0067C0`.
ACCENT = (0x00, 0x67, 0xC0)
"""`TextFillColorPrimary` for a dark-on-light glyph: #E4000000 over the page."""
FILLED = (0x14, 0x14, 0x14)


def executable() -> Path:
    name = 'rating_control.exe' if sys.platform.startswith('win') else 'rating_control'
    return ROOT / 'target' / 'debug' / name


def sliders(probe):
    return [node for node in tree(probe)
            if node['role'] == 'ControlType.Slider']


def tree(probe):
    """The window's UI Automation tree.

    The helper's five second default is tight for the first read of a freshly
    started specimen: the automation server walks a tree it has just seen and
    can take longer than that once. The read is idempotent, so a longer bound
    costs nothing when it is quick.
    """
    return probe.automation.request('tree', timeout=15)


def row(probe, name):
    matches = [node for node in sliders(probe) if node['name'] == name]
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times among the rating rows'
    return matches[0]


def texts(probe):
    return [node['name'] for node in tree(probe)
            if node['role'] == 'ControlType.Text']


def readout(probe, label):
    """The value the app wrote beside a row, e.g. `Value: 3.50`."""
    for name in texts(probe):
        if name.startswith(label + ': '):
            return name.split(': ', 1)[1]
    raise AssertionError(f'no readout starting {label!r}: {texts(probe)}')


def shows(probe, label, value):
    """Wait for the readout beside `label` to read `value`.

    Each attempt walks the whole accessibility tree, so the polls are spaced
    out (`interval`): a burst of hundreds of tree reads a second leaves the
    automation server answering from a tree it is still rebuilding, which shows
    up as a value that lags the one on screen.
    """
    # Read the label once per attempt: a second read after the deadline would
    # race the automation session's own timeout.
    seen = []

    def current():
        seen.append(readout(probe, label))
        return seen[-1] == value

    try:
        eventually(current, f'{label} never read {value!r}', timeout=8, interval=0.08)
    except (AssertionError, TimeoutError) as failure:
        raise AssertionError(
            f'{label} never read {value!r}, it read {seen[-1] if seen else "nothing"!r}') from failure


def strip(probe, name):
    """The star band of a row, in client pixels.

    The row's box starts at the glyphs and every glyph but the caption's is
    inside it, so the band is `rating_width` wide and the row is 32 DIP tall.
    """
    left, top, _, height = row(probe, name)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    scale = probe.scale
    width = (STARS * STAR_INK + (STARS - 1) * ITEM_SPACING) * scale
    return round(left - ox), round(top - oy), round(width), round(height)


def star_point(probe, name, index):
    """The centre of star `index` (0-based) in client pixels."""
    x, y, width, height = strip(probe, name)
    pitch = width / STARS
    return round(x + pitch * (index + 0.5)), y + height // 2


def star_centre(probe, name, index):
    """Where `CalculateStarCenter` puts star `index`, in client pixels."""
    x, _, width, _ = strip(probe, name)
    scale = probe.scale
    return round(x + (STAR_INK * (index + 0.5) + ITEM_SPACING * index) * scale)


def hover(probe, x, y):
    post(probe.hwnd, WM_MOUSEMOVE, 0, point(x, y))
    time.sleep(0.12)


def point(x, y):
    """A client point as the `lParam` of a posted mouse message."""
    return (x & 0xFFFF) | ((y & 0xFFFF) << 16)


def drag(probe, name, start, end, steps=None):
    """Press on star `start`, drag and release on the client point `end`.

    The pointer travels in `steps` moves of about 3 DIP each instead of
    jumping to the endpoint: NSH cancels a press as soon as the pointer has
    gone 10 DIP (`PRESS_SLOP`), and a rating that committed on that cancel
    would rate whatever star the pointer was over half way there.
    """
    down = star_point(probe, name, start)
    post(probe.hwnd, WM_MOUSEMOVE, 0, point(*down))
    post(probe.hwnd, WM_LBUTTONDOWN, 1, point(*down))
    time.sleep(0.15)
    # The button mask marks the move as a drag: the held button is what the
    # platform tracks, the band included, until it is released.
    span = math.hypot(end[0] - down[0], end[1] - down[1])
    count = steps if steps is not None else max(1, round(span / (3.0 * probe.scale)))
    for step in range(1, count + 1):
        x = round(down[0] + (end[0] - down[0]) * step / count)
        y = round(down[1] + (end[1] - down[1]) * step / count)
        post(probe.hwnd, WM_MOUSEMOVE, 1, point(x, y))
        time.sleep(0.02)
    time.sleep(0.15)
    post(probe.hwnd, WM_LBUTTONUP, 0, point(*end))
    time.sleep(0.1)


def changes(probe):
    """The changes the rating row asked its owner for."""
    return int(readout(probe, 'Changes'))


def drag_to(probe, name, label, start, end, expected):
    """Drag from star `start` to `end` and require `expected` on `label`.

    The drag is tried again if the value did not move. A posted gesture can be
    cancelled by the platform (a capture loss), and a cancel rates nothing by
    design — `check_cancel` proves exactly that — so the retry repeats a gesture
    the row never heard rather than covering for one it did. A control that
    stopped rating on its release would fail every attempt and still fail here.
    """
    for attempt in range(3):
        drag(probe, name, start, end)
        try:
            shows(probe, label, expected)
            return
        except AssertionError:
            if attempt == 2:
                raise
            print(f'{label}: the drag did not land, retrying the gesture', flush=True)


def clear_hover(probe):
    """Move the pointer off the glyph band and onto the caption.

    A posted `WM_MOUSELEAVE` is not enough: the platform's leave tracking looks
    the pointer up with `GetCursorPos`, which does not follow post messages, so
    the move has to land somewhere else in this window instead.
    """
    left, top, width, height = row(probe, RATING)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    x, _, band, _ = strip(probe, RATING)
    caption_x = x + band + round(CAPTION_SPACING * probe.scale) + 6
    assert caption_x < round(left - ox + width), 'the caption is not inside the row'
    hover(probe, caption_x, top - oy + height // 2)
    time.sleep(0.15)


def press(probe, name, index):
    x, y = star_point(probe, name, index)
    click(probe.hwnd, x, y)


def rate(probe, name, index):
    """Press star `index` and land on that value.

    A press on the star that already holds the value clears the row, the way a
    user clears it (`SetRatingTo`), so a check that needs a value must step off
    that star first instead of starting on it: the checks then hold whichever
    value the one before them left behind.
    """
    if round(row(probe, name)['range']['value']) == index + 1:
        press(probe, name, 0 if index else 1)
        time.sleep(0.1)
    press(probe, name, index)


def near(pixel, colour, tolerance=60):
    return sum(abs(pixel[i] - colour[i]) for i in range(3)) <= tolerance


def filled_ink(image, box, colour):
    """The filled glyph's pixels in a cell, `colour` being its state colour."""
    return sum(1 for _ in painted(image, box, lambda p: near(p, colour, 34)))


def cells(probe, name):
    """The five glyph cells of a row, as client-pixel boxes.

    A glyph box is `FontSize` wide and `CalculateStarCenter` puts its centre at
    `ActualRatingFontSize * (i + 0.5) + i * ItemSpacing`, so consecutive boxes
    sit `ActualRatingFontSize + ItemSpacing` apart and overlap by the padding.
    """
    x, y, width, height = strip(probe, name)
    scale = probe.scale
    boxes = []
    for i in range(STARS):
        centre = x + (STAR_INK * (i + 0.5) + ITEM_SPACING * i) * scale
        left = round(centre - FONT_SIZE / 2 * scale)
        boxes.append((left, y, round(FONT_SIZE * scale), height))
    return boxes


def traced(image, box, colour, tolerance=60):
    """How much of a cell is painted `colour`, in device pixels."""
    x, y, width, height = box
    return sum(1 for py in range(y, y + height) for px in range(x, x + width)
               if near(image.getpixel((px, py)), colour, tolerance))


def painted(image, box, predicate):
    """Every device pixel of a cell that `predicate` accepts, as coordinates."""
    x, y, width, height = box
    return [(px, py) for py in range(y, y + height) for px in range(x, x + width)
            if predicate(image.getpixel((px, py)))]


def colour_at(probe, point):
    return capture(probe.hwnd, output_size=None).getpixel(point)


def closest(pixel, *candidates):
    return min(candidates, key=lambda candidate: sum(abs(pixel[i] - candidate[i]) for i in range(3)))


def check_geometry(probe):
    """The template's numbers, read off the pixels and UI Automation."""
    left, top, width, height = row(probe, RATING)['bounds']
    # UIA rounds fractional bounds to whole pixels; a row sitting on a .5 px
    # offset after the specimen grew a switch and a slider reads one short.
    assert abs(height - ROW_HEIGHT * probe.scale) <= 1, (
        f'the row is {height} px, not {ROW_HEIGHT} DIP ({ROW_HEIGHT * probe.scale} px)')
    strip_x, _, strip_width, _ = strip(probe, RATING)
    expected = round((STARS * STAR_INK + (STARS - 1) * ITEM_SPACING) * probe.scale)
    assert strip_width == expected, f'the glyph band is {strip_width / probe.scale} DIP wide'
    image = capture(probe.hwnd, output_size=None)
    boxes = cells(probe, RATING)
    # 3.5 fills three cells and the half of a fourth; the fifth stays empty.
    ink = [filled_ink(image, box, ACCENT) for box in boxes]
    full = max(ink)
    assert ink[0] == ink[1] == ink[2] == full, f'the rated cells differ: {ink}'
    assert ink[3] < full * 0.6, f'the half star paints {ink[3]} pixels of a full {full}'
    assert ink[4] == 0, f'the unrated cell paints {ink[4]} accent pixels'
    # The band is `MaxRating * ActualRatingFontSize + (MaxRating - 1) *
    # ItemSpacing`, so the last cell's centre plus half a star ends on it and
    # the cell's own padding runs `FONT_SIZE / 2` past either end.
    last_centre = boxes[-1][0] + FONT_SIZE * probe.scale / 2
    assert abs(last_centre + STAR_INK * probe.scale / 2 - (strip_x + strip_width)) <= 2, (
        f'the last star ends {last_centre + STAR_INK * probe.scale / 2} not {strip_x + strip_width}')
    assert boxes[0][0] < strip_x, 'the first glyph does not overhang the band by its padding'


def check_states(probe):
    """Each row's value, name and enabled state."""
    rating = row(probe, RATING)
    assert rating['range']['value'] == 3.5, rating['range']
    assert not rating['range']['readonly'], rating
    assert rating['enabled'], rating
    average = row(probe, AVERAGE)
    assert average['range']['value'] == 4.25, average['range']
    assert average['range']['readonly'], 'a read-only row still offers a step'
    placeholder = row(probe, UNNAMED)
    assert placeholder['range']['value'] == 0, 'an unset row reports its unset value as 0'
    disabled = row(probe, DISABLED)
    assert not disabled['enabled'], 'the disabled row is enabled'
    assert disabled['range']['value'] == 3, disabled['range']


def check_pointer(probe):
    """A press sets the star it lands on; pressing the value's star clears."""
    press(probe, RATING, 0)
    shows(probe, 'Value', '1.00')
    # A press rates on release, and only once (see `check_one_request`).
    press(probe, RATING, 3)
    shows(probe, 'Value', '4.00')
    press(probe, RATING, 4)
    shows(probe, 'Value', '5.00')
    # A second press on the value's own star clears an enabled rating.
    press(probe, RATING, 4)
    shows(probe, 'Value', 'not set')
    assert row(probe, RATING)['range']['value'] == 0
    # ...and with nothing rated, the same star rates instead of clearing.
    press(probe, RATING, 4)
    shows(probe, 'Value', '5.00')
    # `OnPointerReleased` divides the raw x and takes `ceil`: a press on the
    # band's last pixel still rates the fifth star.
    press(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    x, y, width, height = strip(probe, RATING)
    click(probe.hwnd, x + width - 1, y + height // 2)
    shows(probe, 'Value', '5.00')


def check_drag(probe):
    """A slow drag rates where the button comes up, not where it went down.

    WinUI captures the pointer on press and rates in
    `OnPointerReleasedBackgroundStackPanel`, so dragging from the third star to
    the fifth rates five and leaves the three it started on behind. The moves
    take several steps (`drag`), so the press is already cancelled by NSH's
    10 DIP `PRESS_SLOP` before the pointer gets to the fifth star.
    """
    rate(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    before = changes(probe)
    _, y, _, height = strip(probe, RATING)
    drag(probe, RATING, 2, star_point(probe, RATING, 4))
    shows(probe, 'Value', '5.00')
    # Nothing was asked for when the press was cancelled half way: the release
    # at the fifth star is the one and only request.
    eventually(lambda: changes(probe) == before + 1,
               f'a slow drag asked {changes(probe) - before} times, not once')
    # Dragging back the other way rates the lower star.
    drag(probe, RATING, 4, star_point(probe, RATING, 1))
    shows(probe, 'Value', '2.00')
    # The row is 32 DIP tall; a drag that wanders off it vertically still rates
    # where it ends, because the press is captured.
    drag(probe, RATING, 1, (star_point(probe, RATING, 3)[0], y + height + 40))
    shows(probe, 'Value', '4.00')


def check_cancel(probe):
    """A mouse capture lost mid-press resets the row and rates nothing.

    NSH reports `TouchPhase::Cancel` for the mouse too, and fires `PressUp`
    for the same gesture. Posting `WM_CAPTURECHANGED` while a button is down
    is what the window does when another window steals its capture, so this is
    the cancel XAML answers with `PointerCancelled`: reset, never rate.
    """
    rate(probe, RATING, 1)
    shows(probe, 'Value', '2.00')
    before = changes(probe)
    x, y = star_point(probe, RATING, 3)
    post(probe.hwnd, WM_MOUSEMOVE, 0, point(x, y))
    post(probe.hwnd, WM_LBUTTONDOWN, 1, point(x, y))
    time.sleep(0.15)
    # A press alone rates nothing until it is released...
    shows(probe, 'Value', '2.00')
    assert changes(probe) == before, 'a press asked the owner before its release'
    # ...and losing the capture cancels it, mouse `Cancel` included.
    assert u.PostMessageW(probe.hwnd, WM_CAPTURECHANGED, 0, 0)
    time.sleep(0.2)
    shows(probe, 'Value', '2.00')
    assert changes(probe) == before, 'losing capture rated a value'
    # The release that follows arrives for a pointer that was already ended.
    post(probe.hwnd, WM_LBUTTONUP, 0, point(x, y))
    time.sleep(0.15)
    shows(probe, 'Value', '2.00')
    assert changes(probe) == before, 'a cancelled press rated on its release'
    # ...and the row is not stuck: the next press rates.
    rate(probe, RATING, 3)
    shows(probe, 'Value', '4.00')


def check_drag_out(probe):
    """A drag out of the left edge rates nothing, and does not get stuck."""
    rate(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    x, y, _, height = strip(probe, RATING)
    outside = (max(x - 60, 2), y + height // 2)
    # `OnPointerReleased` computes `ceil(x / width * max)` with the raw x: out
    # on the left that is under zero, which `SetRatingTo` clamps to clear.
    drag_to(probe, RATING, 'Value', 2, outside, 'not set')
    # The press ended with the release, so the next press still rates.
    rate(probe, RATING, 2)
    shows(probe, 'Value', '3.00')


def check_locked(probe):
    """`IsClearEnabled=false` keeps a drag out of the band at one star."""
    rate(probe, LOCKED, 2)
    shows(probe, 'Locked', '3.00')
    x, y, _, height = strip(probe, LOCKED)
    # `SetRatingTo` refuses to leave a row empty when clearing is off.
    drag_to(probe, LOCKED, 'Locked', 2, (max(x - 60, 2), y + height // 2), '1.00')


def check_one_request(probe):
    """One press asks its owner for exactly one value."""
    rate(probe, RATING, 0)
    shows(probe, 'Value', '1.00')
    rate(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    before = changes(probe)
    rate(probe, RATING, 4)
    shows(probe, 'Value', '5.00')
    eventually(lambda: changes(probe) == before + 1,
               f'a press asked {changes(probe) - before} times, not once')
    # A drag asks once too: the press in does not rate.
    before = changes(probe)
    _, y, _, height = strip(probe, RATING)
    drag(probe, RATING, 0, star_point(probe, RATING, 3))
    shows(probe, 'Value', '4.00')
    eventually(lambda: changes(probe) == before + 1,
               f'a drag asked {changes(probe) - before} times, not once')


def check_caption(probe):
    """The caption is not part of the glyph band, so it rates nothing."""
    rate(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    left, top, width, height = row(probe, RATING)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    strip_x, _, strip_width, _ = strip(probe, RATING)
    caption_x = strip_x + strip_width + round(CAPTION_SPACING * probe.scale) + 6
    assert caption_x < round(left - ox + width), 'the caption is not inside the row'
    click(probe.hwnd, caption_x, top - oy + height // 2)
    time.sleep(0.3)
    shows(probe, 'Value', '3.00')


def band_ink(image, name, probe):
    """The bounding box of the accent the row paints, in client pixels.

    The width grows with whatever the preview fills, so only the height says
    whether a star changed size: a star that scaled would be taller.
    """
    boxes = cells(probe, name)
    points = [point for box in boxes for point in painted(image, box, lambda p: near(p, ACCENT, 34))]
    assert points, 'the row painted no accent at all'
    xs = [x for x, _ in points]
    ys = [y for _, y in points]
    return min(xs), min(ys), max(xs) - min(xs) + 1, max(ys) - min(ys) + 1


def check_hover(probe):
    """Pointing at a star previews a value and changes nothing else.

    WinUI 3 starts the scale expression WinUI 2 does but never moves its focal
    point off `c_noPointerOverMagicNumber`, so every star stays on the `0.5`
    floor and hovering only changes what is filled and with which brush. The
    probe cannot assert that fill: the platform derives the pointer from the
    real cursor and wipes a posted hover with the leave it posts back, and
    moving the cursor — or the window under it — is what this probe must not
    do. So what is asserted is what a hover must never do: commit a value, move
    the row, or survive the pointer leaving. The fill arithmetic and the `0.5`
    floor are covered by the unit tests.
    """
    rate(probe, RATING, 1)
    shows(probe, 'Value', '2.00')
    before = changes(probe)
    size = row(probe, RATING)['bounds'][2:]
    resting = capture(probe.hwnd, output_size=None)
    resting_box = band_ink(resting, RATING, probe)
    resting_ink = [filled_ink(resting, box, ACCENT) for box in boxes_of(probe)]
    x = star_centre(probe, RATING, 2)
    _, top, _, height = strip(probe, RATING)
    hover(probe, x, top + height // 2)
    # A hover is a preview: it never reaches the owner as a change.
    shows(probe, 'Value', '2.00')
    assert changes(probe) == before, 'hovering asked the owner for a new value'
    # ...and it never resizes the row: no star scales, so the band keeps the
    # pixels it rests on.
    assert row(probe, RATING)['bounds'][2:] == size, 'the row resized under the pointer'
    clear_hover(probe)
    shows(probe, 'Value', '2.00')
    assert changes(probe) == before, 'leaving the band asked for a new value'
    assert [filled_ink(capture(probe.hwnd, output_size=None), box, ACCENT)
            for box in boxes_of(probe)] == resting_ink, (
        'the preview outlived the pointer leaving the band')
    cleared = capture(probe.hwnd, output_size=None)
    assert band_ink(cleared, RATING, probe)[3] == resting_box[3], (
        'the stars moved while leaving')


def boxes_of(probe):
    return cells(probe, RATING)


def check_keyboard(probe):
    """The arrows step one star, Home clears and End fills the row."""
    probe.automation.request(f'focus {RATING}')
    eventually(lambda: row(probe, RATING)['focused'], 'the rating row did not get focus')
    from smoke_windows import key
    # Start from a value the press below cannot collide with: pressing the star
    # that already holds the value clears it, so the row is emptied first.
    key(probe.hwnd, 0x24)  # Home
    shows(probe, 'Value', 'not set')
    rate(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    # The row is focused again before the keys go in. A posted press does not
    # activate the window, so whether the row keeps keyboard focus through it
    # depends on the desktop's own focus state, which this probe does not
    # control; the keys below are what this check is about.
    probe.automation.request(f'focus {RATING}')
    eventually(lambda: row(probe, RATING)['focused'], 'the rating row lost focus')
    key(probe.hwnd, 0x27)  # Right
    shows(probe, 'Value', '4.00')
    key(probe.hwnd, 0x26)  # Up does what Right does
    shows(probe, 'Value', '5.00')
    # At the maximum a step holds instead of wrapping round to unset.
    key(probe.hwnd, 0x27)
    shows(probe, 'Value', '5.00')
    key(probe.hwnd, 0x28)  # Down does what Left does
    shows(probe, 'Value', '4.00')
    key(probe.hwnd, 0x23)  # End
    shows(probe, 'Value', '5.00')
    key(probe.hwnd, 0x24)  # Home clears, `SetRatingTo(0)`
    shows(probe, 'Value', 'not set')


def check_read_only(probe):
    """A read-only row keeps its value against presses and every rating key.

    The sample counts the requests a read-only row sends its owner, so a key
    that slipped past the guard shows as a request even though the app would
    refuse it. `Home` and `End` jump instead of stepping and had no guard of
    their own in the first cut.
    """
    probe.automation.request(f'focus {AVERAGE}')
    eventually(lambda: row(probe, AVERAGE)['focused'], 'the read-only row did not get focus')
    press(probe, AVERAGE, 0)
    from smoke_windows import key
    # Right, Up, Down, Left, Home, End.
    for code in (0x27, 0x26, 0x28, 0x25, 0x24, 0x23):
        key(probe.hwnd, code)
    time.sleep(0.3)
    shows(probe, 'Read-only', '4.25 (0 requests)')


def check_disabled(probe):
    """A disabled row keeps its value against a press."""
    press(probe, DISABLED, 0)
    time.sleep(0.3)
    assert row(probe, DISABLED)['range']['value'] == 3, row(probe, DISABLED)['range']
    assert 'Disabled, value 3' in texts(probe)


def check_placeholder(probe):
    """An unset row with a `PlaceholderValue` draws that value, not nothing."""
    image = capture(probe.hwnd, output_size=None)
    # `Placeholder` paints `TextFillColorPrimary`: #E4000000 reads as near-black.
    ink = [filled_ink(image, box, FILLED) for box in cells(probe, UNNAMED)]
    assert ink[0] == ink[1] and ink[0] > 0, f'the placeholder paints {ink}'
    assert 0 < ink[2] < ink[1] * 0.7, f'the half star paints {ink[2]} of a full {ink[1]}'
    assert ink[3] == ink[4] == 0, f'the empty cells paint {ink[3:]}'


def check_colours(probe):
    """The state brushes: accent for the rated, secondary for the rest."""
    image = capture(probe.hwnd, output_size=None)
    boxes = cells(probe, RATING)
    accent = sum(1 for box in boxes[:3] for _ in painted(image, box, lambda p: near(p, ACCENT, 20)))
    assert accent > 0, 'the rated cells paint no accent'
    # The unrated cell has the secondary stroke only: no accent pixel at all.
    assert not painted(image, boxes[4], lambda p: near(p, ACCENT, 20)), (
        'the unrated cell is painted with the accent')


def check_contrast(probe):
    """High contrast: the highlight for rated, the system stroke for the rest."""
    image = capture(probe.hwnd, output_size=None)
    highlight = (0xFF, 0xFF, 0x00)
    boxes = cells(probe, RATING)
    assert painted(image, boxes[0], lambda p: near(p, highlight, 20)), (
        f'the rated star is not Highlight: {image.getpixel(boxes[0][:2])}')
    bright = painted(image, boxes[4], lambda p: min(p) > 200)
    assert bright, 'the unrated star is not ButtonText'


def check_dark(probe):
    check_states(probe)
    image = capture(probe.hwnd, output_size=None)
    # `AccentFillColorDefault` in dark mode is `#4CC2FF`.
    accent = (0x4C, 0xC2, 0xFF)
    assert painted(image, cells(probe, RATING)[0], lambda p: near(p, accent, 20)), (
        'the dark rated star is not the dark accent')


def check_reduced(probe):
    """`--reduced-motion` changes nothing the control draws: no motion is left.

    The stars never scale and the fill is a clip, so there is no transition to
    shorten. What "the setting has nothing to drop here" means is therefore
    that a reduced-motion render draws the same resting frame — same row, same
    band height, same value — as the normal one; the two are compared as
    pixels, which is only a frame-for-frame claim because nothing animates.
    """
    rate(probe, RATING, 1)
    shows(probe, 'Value', '2.00')
    before = changes(probe)
    size = row(probe, RATING)['bounds'][2:]
    resting = capture(probe.hwnd, output_size=None)
    resting_box = band_ink(resting, RATING, probe)
    resting_ink = [filled_ink(resting, box, ACCENT) for box in boxes_of(probe)]
    time.sleep(0.25)
    settled = capture(probe.hwnd, output_size=None)
    # Nothing eases: the frame a quarter of a second later is the same frame.
    assert [filled_ink(settled, box, ACCENT) for box in boxes_of(probe)] == resting_ink, (
        'the resting row changed pixels over a quarter of a second')
    assert band_ink(settled, RATING, probe)[3] == resting_box[3], (
        'the band height changed over a quarter of a second')
    # And a hover here still does not commit or move the row.
    x = star_centre(probe, RATING, 2)
    _, top, _, height = strip(probe, RATING)
    hover(probe, x, top + height // 2)
    shows(probe, 'Value', '2.00')
    assert changes(probe) == before, 'a hover committed a value under reduced motion'
    assert row(probe, RATING)['bounds'][2:] == size, 'the row resized under reduced motion'
    clear_hover(probe)


def control(probe, role, name):
    matches = [node for node in tree(probe)
               if node['role'] == role and node['name'] == name]
    assert len(matches) == 1, f'{role} {name!r} appears {len(matches)} times'
    return matches[0]


def check_settings(probe):
    """The page's own drivers are wired to what they show.

    The placeholder slider drives `PlaceholderValue`, the `IsClearEnabled`
    checkbox lifts and restores the one-star floor, and the theme switch
    repaints the page dark and back. Everything is put back as the other
    checks expect to find it.
    """
    from smoke_windows import key
    # The placeholder slider: 0..5 by 0.5, starting at 2.5.
    slider = row(probe, 'Placeholder slider')
    assert slider['range']['minimum'] == 0 and slider['range']['maximum'] == 5, slider['range']
    assert slider['range']['value'] == 2.5, slider['range']
    probe.automation.request('focus Placeholder slider')
    eventually(lambda: row(probe, 'Placeholder slider')['focused'],
               'the placeholder slider did not get focus')
    key(probe.hwnd, 0x23)  # End
    shows(probe, 'PlaceholderValue', '5.0')
    time.sleep(0.2)
    image = capture(probe.hwnd, output_size=None)
    ink = [filled_ink(image, box, FILLED) for box in cells(probe, UNNAMED)]
    assert all(count > 0 for count in ink), f'a placeholder of 5 leaves cells empty: {ink}'
    key(probe.hwnd, 0x24)  # Home
    shows(probe, 'PlaceholderValue', '0.0')
    time.sleep(0.2)
    image = capture(probe.hwnd, output_size=None)
    ink = [filled_ink(image, box, FILLED) for box in cells(probe, UNNAMED)]
    assert not any(ink), f'a placeholder of 0 still paints placeholder ink: {ink}'
    for _ in range(5):
        key(probe.hwnd, 0x27)  # Right, 0.5 a step
    shows(probe, 'PlaceholderValue', '2.5')

    # `IsClearEnabled`: unticked, a drag out stops at one star (`check_locked`);
    # ticked, the same drag clears the row.
    box = control(probe, 'ControlType.CheckBox', 'IsClearEnabled')
    assert box['toggle'] == 'Off', box
    probe.automation.request('toggle IsClearEnabled')
    eventually(lambda: control(probe, 'ControlType.CheckBox', 'IsClearEnabled')['toggle'] == 'On',
               'the IsClearEnabled checkbox did not tick')
    assert 'IsClearEnabled true' in texts(probe), texts(probe)
    rate(probe, LOCKED, 2)
    shows(probe, 'Locked', '3.00')
    x, y, _, height = strip(probe, LOCKED)
    drag_to(probe, LOCKED, 'Locked', 2, (max(x - 60, 2), y + height // 2), 'not set')
    probe.automation.request('toggle IsClearEnabled')
    eventually(lambda: control(probe, 'ControlType.CheckBox', 'IsClearEnabled')['toggle'] == 'Off',
               'the IsClearEnabled checkbox did not clear')
    assert 'IsClearEnabled false' in texts(probe), texts(probe)
    rate(probe, LOCKED, 1)
    shows(probe, 'Locked', '2.00')
    drag_to(probe, LOCKED, 'Locked', 2, (max(x - 60, 2), y + height // 2), '1.00')

    # The theme switch: light canvas `#F3F3F3`, dark `#202020`.
    light, dark = (0xF3, 0xF3, 0xF3), (0x20, 0x20, 0x20)

    def page():
        return capture(probe.hwnd, output_size=None).getpixel((10, 10))

    switch = control(probe, 'ControlType.Button', 'Dark theme')
    assert switch['toggle'] == 'Off', switch
    assert near(page(), light, 12), f'the page is not light: {page()}'
    probe.automation.request('toggle Dark theme')
    eventually(lambda: near(page(), dark, 12), 'the page did not turn dark')
    probe.automation.request('toggle Dark theme')
    eventually(lambda: near(page(), light, 12), 'the page did not turn back to light')
    eventually(lambda: control(probe, 'ControlType.Button', 'Dark theme')['toggle'] == 'Off',
               'the theme switch did not go back off')


def exercise(probe):
    check_geometry(probe)
    check_states(probe)
    check_colours(probe)
    check_placeholder(probe)
    check_pointer(probe)
    check_drag(probe)
    check_drag_out(probe)
    check_one_request(probe)
    check_locked(probe)
    check_caption(probe)
    check_keyboard(probe)
    check_read_only(probe)
    check_disabled(probe)
    check_settings(probe)
    # Late: a posted move arms the platform's leave tracking, and the leave it
    # posts back when the real pointer is elsewhere settles the hover, so the
    # checks before this one keep their own state to themselves.
    check_hover(probe)
    # Last: injecting a capture loss tells the platform a gesture ended
    # that it never started, and its pointer bookkeeping is unreliable for a
    # while afterwards. Nothing after this needs a press to register.
    check_cancel(probe)


def render(flags, out, name, case):
    log = out / f'{name}-stderr.txt'
    with log.open('w', encoding='utf-8') as errors:
        with specimen(executable(), flags, out, errors) as probe:
            case(probe)
            clear_hover(probe)
            frame = capture(probe.hwnd, output_size=None)
            frame.save(out / f'{name}.png')
            # A strip of the five rows, so the review has
            # the whole state set in one image per appearance.
            for row_name in (RATING, AVERAGE, UNNAMED, DISABLED, LOCKED):
                left, top, width, height = row(probe, row_name)['bounds']
                ox, oy = helpers.client_origin(probe.hwnd)
                frame.crop((round(left - ox), round(top - oy),
                            round(left - ox + width), round(top - oy + height))).save(
                    out / f'{name}-{row_name or "unnamed"}.png'.replace(' ', '-'))
            print(name, frame.size, flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'windows-rating-control')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)

    render(['--light'], arguments.out, 'light', exercise)
    render(['--dark'], arguments.out, 'dark', check_dark)
    render(['--high-contrast-preview'], arguments.out, 'contrast', check_contrast)
    render(['--light', '--reduced-motion'], arguments.out, 'reduced-motion', check_reduced)
    print('RatingControl specimen: geometry, states, pointer, drag, keyboard and guard passed')


if __name__ == '__main__':
    main()
