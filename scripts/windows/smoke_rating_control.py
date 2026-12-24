"""Exercise the standalone RatingControl specimen.

The specimen shows the four states WinUI's RatingControl page covers — a
rating the user moves, a read-only average, a placeholder, and a disabled row —
plus a caption-less row. This probe checks the value the row reports through UI
Automation and the pixels it paints: the resting star geometry, the pointer
preview and its scale-up, clearing by pressing the value star, the keyboard
steps, the read-only and disabled guards, and the light, dark, high-contrast
and reduced-motion renders.

Nothing here moves the real pointer: every press and hover is posted to the
window with `PostMessageW`, so a run leaves the user's mouse alone.

That has one consequence the hover checks have to allow for. A posted move
arms the platform's leave tracking, and `TrackMouseEvent` posts a leave at once
when the real pointer is not inside the window — that leave clears the hover
the move just set. So the two preview assertions only run while the pointer
happens to be inside the specimen; otherwise they print why they were skipped
instead of failing, and the preview's arithmetic stays covered by the unit
tests. The probe itself never moves the pointer.
"""

import argparse
import ctypes as c
import sys
import time
from ctypes import wintypes
from pathlib import Path

from smoke_windows import ROOT, capture, click, eventually, helpers, named, post, specimen, u

RATING = 'Rating'
AVERAGE = 'Average'
DISABLED = 'Disabled'
UNNAMED = ''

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
    return [node for node in probe.automation.request('tree')
            if node['role'] == 'ControlType.Slider']


def row(probe, name):
    matches = [node for node in sliders(probe) if node['name'] == name]
    assert len(matches) == 1, f'{name!r} appears {len(matches)} times among the rating rows'
    return matches[0]


def texts(probe):
    return [node['name'] for node in probe.automation.request('tree')
            if node['role'] == 'ControlType.Text']


def readout(probe, label):
    """The value the app wrote beside a row, e.g. `Value: 3.50`."""
    for name in texts(probe):
        if name.startswith(label + ': '):
            return name.split(': ', 1)[1]
    raise AssertionError(f'no readout starting {label!r}: {texts(probe)}')


def shows(probe, label, value):
    # Read the label once per attempt: a second read after the deadline would
    # race the automation session's own timeout.
    seen = []

    def current():
        seen.append(readout(probe, label))
        return seen[-1] == value

    try:
        eventually(current, f'{label} never read {value!r}')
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
    post(probe.hwnd, 0x0200, 0, (x & 0xFFFF) | ((y & 0xFFFF) << 16))
    time.sleep(0.12)


def pointer_inside(probe):
    """Whether the real pointer is over the specimen, which is what makes a
    posted move's hover survive.

    `WindowFromPoint` rather than the client rectangle: another window on top
    of the specimen keeps the system from having the pointer in it, and the
    immediate leave comes anyway.
    """
    point = wintypes.POINT()
    if not u.GetCursorPos(c.byref(point)):
        return False
    return u.WindowFromPoint(point) == probe.hwnd


def skip_preview(probe, what):
    print(
        f'{what}: not asserted — the real pointer is not over the window, so the platform '
        'leaves right after a posted move; preview arithmetic is unit-tested',
        flush=True,
    )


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
    assert round(height / probe.scale) == ROW_HEIGHT, f'the row is {height / probe.scale} DIP tall'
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


def check_caption(probe):
    """The caption is not part of the glyph band, so it rates nothing."""
    press(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
    left, top, width, height = row(probe, RATING)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    strip_x, _, strip_width, _ = strip(probe, RATING)
    caption_x = strip_x + strip_width + round(CAPTION_SPACING * probe.scale) + 6
    assert caption_x < round(left - ox + width), 'the caption is not inside the row'
    click(probe.hwnd, caption_x, top - oy + height // 2)
    time.sleep(0.3)
    shows(probe, 'Value', '3.00')


def check_hover(probe):
    """Hovering previews the value and scales the star under the pointer up."""
    press(probe, RATING, 1)
    shows(probe, 'Value', '2.00')
    resting = capture(probe.hwnd, output_size=None)
    boxes = cells(probe, RATING)
    resting_ink = [filled_ink(resting, box, ACCENT) for box in boxes]
    assert resting_ink[2] == 0, f'the unrated third cell already paints {resting_ink[2]}'
    if not pointer_inside(probe):
        skip_preview(probe, 'pointer preview')
        clear_hover(probe)
        shows(probe, 'Value', '2.00')
        return
    x = star_centre(probe, RATING, 2)
    y = strip(probe, RATING)[1] + strip(probe, RATING)[3] // 2
    hover(probe, x, y)
    image = capture(probe.hwnd, output_size=None)
    hovered_ink = [filled_ink(image, box, ACCENT) for box in boxes]
    # `PointerOverSet` previews `ceil(fraction * MaxRating)`: the third star is
    # full while the value still reads 2.
    assert hovered_ink[2] > resting_ink[2], (
        f'the previewed cell did not fill in: {resting_ink} → {hovered_ink}')
    # The star under the pointer is `0.8` of its cell and the rest fall back to
    # `0.5`, so it is the widest ink of the row.
    assert hovered_ink[2] == max(hovered_ink), f'the pointed-at star is not the widest: {hovered_ink}'
    clear_hover(probe)
    # The scale falls back over its 167 ms transition, so poll rather than
    # sample once.
    eventually(
        lambda: [filled_ink(capture(probe.hwnd, output_size=None), box, ACCENT)
                 for box in boxes] == resting_ink,
        f'the stars did not settle back to {resting_ink}')
    shows(probe, 'Value', '2.00')


def check_keyboard(probe):
    """The arrows step one star, Home clears and End fills the row."""
    probe.automation.request(f'focus {RATING}')
    eventually(lambda: row(probe, RATING)['focused'], 'the rating row did not get focus')
    from smoke_windows import key
    press(probe, RATING, 2)
    shows(probe, 'Value', '3.00')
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
    """`--reduced-motion` keeps the pointer preview but drops the scale slide."""
    press(probe, RATING, 1)
    shows(probe, 'Value', '2.00')
    boxes = cells(probe, RATING)
    resting = capture(probe.hwnd, output_size=None)
    resting_ink = [filled_ink(resting, box, ACCENT) for box in boxes]
    if not pointer_inside(probe):
        skip_preview(probe, 'reduced-motion preview')
        return
    x = star_centre(probe, RATING, 2)
    _, y, _, height = strip(probe, RATING)
    # One frame after the move the star already sits at its new scale: with no
    # 167 ms slide, two samples 250 ms apart agree.
    hover(probe, x, y + height // 2)
    first = capture(probe.hwnd, output_size=None)
    time.sleep(0.25)
    settled = capture(probe.hwnd, output_size=None)
    first_ink = [filled_ink(first, box, ACCENT) for box in boxes]
    settled_ink = [filled_ink(settled, box, ACCENT) for box in boxes]
    assert first_ink == settled_ink, (
        f'reduced motion still eased the scale: {first_ink} → {settled_ink}')
    assert settled_ink != resting_ink, 'the preview did not scale at all'


def exercise(probe):
    check_geometry(probe)
    check_states(probe)
    check_colours(probe)
    check_placeholder(probe)
    check_pointer(probe)
    check_caption(probe)
    check_hover(probe)
    check_keyboard(probe)
    check_read_only(probe)
    check_disabled(probe)


def render(flags, out, name, case):
    log = out / f'{name}-stderr.txt'
    with log.open('w', encoding='utf-8') as errors:
        with specimen(executable(), flags, out, errors) as probe:
            case(probe)
            clear_hover(probe)
            frame = capture(probe.hwnd, output_size=None)
            frame.save(out / f'{name}.png')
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
    print('RatingControl specimen: geometry, states, pointer, keyboard, guard and motion passed')


if __name__ == '__main__':
    main()
