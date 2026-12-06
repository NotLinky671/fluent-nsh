"""Exercise the standalone RadioButton specimen.

The specimen is WinUI Gallery's RadioButton page: an `Options:` group that
reports the selection as text, and the Background and Border colour groups that
repaint a preview. This probe checks the page's interaction contract — click
selection, roving arrow-key selection, the disabled option, the colour groups —
plus the 20 DIP ring's fills, the 10 → 12 → 8 DIP visible glyph, the reduced-motion
shortcut, and the light, dark and high-contrast renders.
"""

import argparse
import ctypes as c
import subprocess
import sys
import time
from pathlib import Path

from smoke_windows import (
    Automation,
    Probe,
    ROOT,
    capture,
    click,
    close_app,
    eventually,
    helpers,
    key,
    named,
    u,
)

OPTIONS = ('Option 1', 'Option 2', 'Option 3')
BACKGROUND = ('Green', 'Yellow', 'White')
BORDER = ('Yellow', 'Green', 'White')
DISABLED = 'Disabled option'
DISABLED_ON = 'Disabled selected option'
WRAPPED = ('This is a longer radio label that wraps onto a second line while the '
           'ring stays at the top of the row')
MARK = 20  # `RadioButtonOuterEllipse` size, in DIP
MARK_OFFSET = 6  # `RadioButtonPadding`'s top: the ring's top inside the 32 DIP row
GLYPH = 10  # `RadioButtonCheckGlyphSize` less its 1 DIP stroked inset
GLYPH_HOVER = 12  # `RadioButtonCheckGlyphPointerOverSize` less the inset
GLYPH_PRESSED = 8  # `RadioButtonCheckGlyphPressedOverSize` less the inset
PRESSED_GLYPH = 8  # `PressedCheckGlyph`'s 10 DIP press dot less the inset
ACCENT = (0, 103, 192)  # `AccentFillColorDefault` over the light page


def executable() -> Path:
    name = 'radio_button.exe' if sys.platform.startswith('win') else 'radio_button'
    return ROOT / 'target' / 'debug' / name


def launch(flags, log):
    app = subprocess.Popen([str(executable()), *flags], stdout=subprocess.DEVNULL, stderr=log)
    hwnd = None
    for _ in range(200):
        if app.poll() is not None:
            raise AssertionError(f'the specimen exited with {app.returncode}: {log}')
        try:
            hwnd = helpers.find_window(app.pid)
            break
        except RuntimeError:
            time.sleep(0.05)
    if hwnd is None:
        app.kill()
        raise AssertionError('the specimen never showed a window')
    time.sleep(0.6)
    return app, hwnd


def matches(probe, name, role=None):
    return named(probe.automation.request('tree'), name, role)


def exactly(probe, name, role=None):
    found = matches(probe, name, role)
    assert len(found) == 1, f'{name!r} appears {len(found)} times in UI Automation'
    return found[0]


def by_position(probe, name, role, index):
    """The page repeats `Green`, `Yellow` and `White` in both colour groups;
    the tree's document order puts the Background group first."""
    found = sorted(matches(probe, name, role), key=lambda n: (n['bounds'][1], n['bounds'][0]))
    assert len(found) > index, f'{name!r} appears only {len(found)} times'
    return found[index]


def node(probe, name):
    return exactly(probe, name, 'RadioButton')


def chosen(probe, name):
    state = node(probe, name)
    return state['selected'] is True or state['toggle'] == 'On'


def client_point(probe, name):
    left, top, width, height = exactly(probe, name)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left + width / 2 - ox), round(top + height / 2 - oy)


def press(probe, name):
    x, y = client_point(probe, name)
    click(probe.hwnd, x, y)


def click_at(probe, name, index=0):
    left, top, width, height = by_position(probe, name, 'RadioButton', index)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    click(probe.hwnd, round(left + width / 4 - ox), round(top + height / 2 - oy))


def shows(probe, text):
    eventually(
        lambda: any(item['name'] == text for item in probe.automation.request('tree')),
        f'{text!r} never appeared',
    )


def ring(probe, name):
    """The 20 DIP ring, in client pixels: the row's left edge, 6 DIP down."""
    left, top, _, _ = node(probe, name)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    size = round(MARK * probe.scale)
    return round(left - ox), round(top - oy + MARK_OFFSET * probe.scale), size


def fill(probe, name):
    """The ring's inner fill, sampled between the glyph and the 1 DIP stroke."""
    image = capture(probe.hwnd, output_size=None)
    x, y, size = ring(probe, name)
    return image.getpixel((x + size // 2, y + size - round(2 * probe.scale)))


def span(probe, name):
    """The glyph's width on the ring's horizontal diameter: its diameter."""
    image = capture(probe.hwnd, output_size=None)
    x, y, size = ring(probe, name)
    middle = y + size // 2
    pixels = [image.getpixel((x + i, middle)) for i in range(size)]
    return sum(1 for pixel in pixels if min(pixel) >= 240)


def distance(a, b):
    return max(abs(a[0] - b[0]), abs(a[1] - b[1]), abs(a[2] - b[2]))


def canvas(probe):
    image = capture(probe.hwnd, output_size=None)
    return image.getpixel((image.width - 8, 8))


def topmost(hwnd, on):
    set_window_pos = c.windll.user32.SetWindowPos
    set_window_pos.argtypes = [
        c.c_void_p, c.c_void_p, c.c_int, c.c_int, c.c_int, c.c_int, c.c_uint,
    ]
    set_window_pos(hwnd, -1 if on else -2, 0, 0, 0, 0, 0x0001 | 0x0002)


def clear_hover(hwnd):
    u.SetCursorPos(2, 2)
    u.PostMessageW(hwnd, 0x0200, 0, 0xFFFF | (0xFFFF << 16))
    time.sleep(0.4)


def hover(probe, name):
    left, top, width, height = node(probe, name)['bounds']
    u.SetCursorPos(left + width // 4, top + height // 2)


def check_structure(probe):
    exactly(probe, 'Options:', 'Text')
    exactly(probe, 'Options:', 'Group')
    for option in OPTIONS:
        assert node(probe, option)['role'] == 'ControlType.RadioButton'
    assert chosen(probe, 'Option 1'), 'the page opens on Option 1'
    assert not chosen(probe, 'Option 2')
    assert not chosen(probe, 'Option 3')
    shows(probe, 'You selected Option 1')


def check_checked_ring(probe):
    """`AccentFillColorDefault`, then Secondary and Tertiary under the pointer."""
    topmost(probe.hwnd, True)
    mouse_down = False
    try:
        clear_hover(probe.hwnd)
        resting = fill(probe, 'Option 1')
        assert distance(resting, ACCENT) <= 8, f'the selected ring is {resting}, not the accent'
        resting_span = span(probe, 'Option 1')
        assert abs(resting_span - round(GLYPH * probe.scale)) <= 2, (
            f'the resting glyph is {resting_span / probe.scale} DIP wide, not {GLYPH}')

        hover(probe, 'Option 1')
        time.sleep(0.4)
        hovered = fill(probe, 'Option 1')
        hovered_span = span(probe, 'Option 1')
        assert all(hovered[i] > resting[i] for i in range(2)), (
            f'the hover fill {hovered} is not lighter than the rest fill {resting}')
        assert abs(hovered_span - round(GLYPH_HOVER * probe.scale)) <= 2, (
            f'the hover glyph is {hovered_span / probe.scale} DIP wide, not {GLYPH_HOVER}')

        u.mouse_event(0x0002, 0, 0, 0, None)
        mouse_down = True
        time.sleep(0.45)
        pressed = capture(probe.hwnd, output_size=None)
        pressed_span = span(probe, 'Option 1')
        x, y, size = ring(probe, 'Option 1')
        pressed_fill = pressed.getpixel((x + size // 2, y + size - round(2 * probe.scale)))
        u.mouse_event(0x0004, 0, 0, 0, None)
        mouse_down = False
        time.sleep(0.3)
        # `AccentFillColorTertiary` is the 80 % accent: lighter still.
        assert all(pressed_fill[i] >= hovered[i] for i in range(2)), (
            f'the press fill {pressed_fill} is not lighter than hover {hovered}')
        assert abs(pressed_span - round(GLYPH_PRESSED * probe.scale)) <= 2, (
            f'the pressed glyph is {pressed_span / probe.scale} DIP wide, not {GLYPH_PRESSED}')
        assert chosen(probe, 'Option 1'), 'a press keeps the selected option selected'
    finally:
        if mouse_down:
            u.mouse_event(0x0004, 0, 0, 0, None)
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)
        time.sleep(0.2)


def check_unchecked_ring(probe):
    """`ControlAltFillColorSecondary`, then Tertiary under the pointer."""
    page = canvas(probe)
    topmost(probe.hwnd, True)
    try:
        clear_hover(probe.hwnd)
        resting = fill(probe, 'Option 2')
        expected = tuple(round(channel * (1 - 6 / 255)) for channel in page)
        assert distance(resting, expected) <= 6, (
            f'the unchecked ring rests on {resting}, not the 2.4 % wash {expected}')

        hover(probe, 'Option 2')
        time.sleep(0.4)
        hovered = fill(probe, 'Option 2')
        expected = tuple(round(channel * (1 - 15 / 255)) for channel in page)
        assert distance(hovered, expected) <= 6, (
            f'the hovered ring fills {hovered}, not the 6 % wash {expected}')
        assert all(hovered[i] < resting[i] for i in range(3))
        assert not chosen(probe, 'Option 2'), 'hover does not select'
    finally:
        clear_hover(probe.hwnd)
        topmost(probe.hwnd, False)


def check_click(probe):
    """A press deepens the unchecked ring and selects on release."""
    topmost(probe.hwnd, True)
    try:
        left, top, _, _ = node(probe, 'Option 3')['bounds']
        u.SetCursorPos(left + round(10 * probe.scale), top + round(16 * probe.scale))
        time.sleep(0.3)
        u.mouse_event(0x0002, 0, 0, 0, None)
        time.sleep(0.45)
        pressed = fill(probe, 'Option 3')
        pressed_span = span(probe, 'Option 3')
        assert abs(pressed_span - round(PRESSED_GLYPH * probe.scale)) <= 2, (
            f'the pressed ring shows a {pressed_span / probe.scale} DIP dot, '
            f'not {PRESSED_GLYPH}')
        u.mouse_event(0x0004, 0, 0, 0, None)
        page = canvas(probe)
        expected = tuple(round(channel * (1 - 24 / 255)) for channel in page)
        assert distance(pressed, expected) <= 7, (
            f'the pressed ring fills {pressed}, not the 9.4 % wash {expected}')
        eventually(lambda: chosen(probe, 'Option 3'), 'the click did not select Option 3')
        assert not chosen(probe, 'Option 1'), 'the group holds one selection'
        shows(probe, 'You selected Option 3')
    finally:
        u.SetCursorPos(2, 2)
        topmost(probe.hwnd, False)
        time.sleep(0.2)


def check_keyboard(probe):
    """Tab reaches the group once, then the arrow keys rove and select."""
    topmost(probe.hwnd, True)
    try:
        for _ in range(10):
            if any(node(probe, name)['focused'] for name in OPTIONS):
                break
            key(probe.hwnd, 0x09)  # Tab
            time.sleep(0.2)
        eventually(
            lambda: any(node(probe, name)['focused'] for name in OPTIONS),
            'Tab never reached the radio group')
        focused = [name for name in OPTIONS if node(probe, name)['focused']]
        assert len(focused) == 1, f'the group should hold one tab stop, not {focused}'
        assert chosen(probe, focused[0]), 'the group tab stop is the checked option'

        index = OPTIONS.index(focused[0])
        key(probe.hwnd, 0x28)  # Down
        after = OPTIONS[(index + 1) % len(OPTIONS)]
        eventually(lambda: chosen(probe, after), f'Down did not select {after}')
        eventually(lambda: node(probe, after)['focused'], 'Down did not move the focus')
        shows(probe, f'You selected {after}')
        key(probe.hwnd, 0x26)  # Up
        eventually(lambda: chosen(probe, focused[0]), f'Up did not return to {focused[0]}')
        shows(probe, f'You selected {focused[0]}')
    finally:
        topmost(probe.hwnd, False)
        time.sleep(0.2)

def check_disabled(probe):
    for name in (DISABLED, DISABLED_ON):
        state = node(probe, name)
        assert not state['enabled'], name
        before = chosen(probe, name)
        press(probe, name)
        time.sleep(0.2)
        assert chosen(probe, name) == before, f'{name} changed'
    assert chosen(probe, DISABLED_ON), 'the disabled selected option paints as selected'
    assert chosen(probe, 'Option 3'), 'the disabled options do not steal the selection'


def check_wrapped(probe):
    _, _, width, height = exactly(probe, WRAPPED, 'RadioButton')['bounds']
    assert round(width / probe.scale) == 260, f'the wrapped row is {width / probe.scale} DIP wide'
    assert round(height / probe.scale) > 32, 'the label did not wrap'


def colour_pixels(probe, rgb, below, depth=110):
    """Count pixels close to rgb in the band that starts `below` (screen y)."""
    image = capture(probe.hwnd, output_size=None)
    ox, oy = helpers.client_origin(probe.hwnd)
    top = round(below - oy)
    count = 0
    for y in range(top, min(top + depth, image.height)):
        for x in range(round(60 * probe.scale), image.width - round(60 * probe.scale)):
            pixel = image.getpixel((x, y))
            if all(abs(pixel[i] - rgb[i]) <= 8 for i in range(3)):
                count += 1
    return count


def check_colours(probe):
    """Clicking a colour option repaints the preview and the status line."""
    exactly(probe, 'Background', 'Text')
    exactly(probe, 'Border', 'Text')
    background = exactly(probe, 'Background', 'Group')['bounds']
    border = exactly(probe, 'Border', 'Group')['bounds']
    below_background = background[1] + background[3] + 4
    below_border = border[1] + border[3] + 4
    click_at(probe, 'Yellow', 0)  # the Background group's Yellow
    eventually(lambda: colour_pixels(probe, (255, 255, 0), below_background) > 500,
               'the Background preview never turned yellow')
    shows(probe, 'Background: Yellow, Border: Yellow')
    click_at(probe, 'Green', 1)  # the Border group's Green
    shows(probe, 'Background: Yellow, Border: Green')
    eventually(lambda: colour_pixels(probe, (0, 128, 0), below_border) > 200,
               'the Border preview never turned green')
    assert chosen(probe, 'Option 3'), 'the colour groups do not share the Options selection'


def exercise(probe):
    check_structure(probe)
    check_wrapped(probe)
    check_checked_ring(probe)
    check_unchecked_ring(probe)
    check_keyboard(probe)
    check_click(probe)
    check_disabled(probe)
    check_colours(probe)


def check_dark(probe):
    check_structure(probe)
    assert distance(fill(probe, 'Option 1'), (76, 194, 255)) <= 10, (
        f'dark accent fill is {fill(probe, "Option 1")}, not #4CC2FF')
    page = canvas(probe)
    expected = tuple(round(channel * (1 - 25 / 255)) for channel in page)
    assert distance(fill(probe, 'Option 2'), expected) <= 6, (
        f'dark unchecked fill is {fill(probe, "Option 2")}, not the #19000000 overlay')


def check_reduced(probe):
    """`--reduced-motion` lands the 14 DIP hover pose without the 250 ms scale."""
    topmost(probe.hwnd, True)
    try:
        clear_hover(probe.hwnd)
        resting = span(probe, 'Option 1')
        hover(probe, 'Option 1')
        time.sleep(0.05)  # one frame to pick the pointer up
        immediate = [span(probe, 'Option 1') for _ in range(3)]
        time.sleep(0.3)
        assert abs(resting - round(GLYPH * probe.scale)) <= 2, resting
        assert all(count >= round(GLYPH_HOVER * probe.scale) - 2 for count in immediate), (
            f'reduced motion still scaled the glyph in: {immediate}')
    finally:
        clear_hover(probe.hwnd)
        topmost(probe.hwnd, False)


def check_contrast(probe):
    """Black page, `Highlight` ring and dot, `HighlightText` selected fill."""
    image = capture(probe.hwnd, output_size=None)
    x, y, size = ring(probe, 'Option 1')
    page = image.getpixel((x + size // 2, y - round(3 * probe.scale)))
    assert distance(page, (0, 0, 0)) <= 8, f'the high contrast page is {page}'
    dot = image.getpixel((x + size // 2, y + size // 2))
    assert distance(dot, (255, 255, 0)) <= 24, f'the selected dot is {dot}, not Highlight'
    inner = image.getpixel((x + round(3 * probe.scale), y + size // 2))
    assert distance(inner, (0, 0, 0)) <= 12, f'the selected fill is {inner}, not HighlightText'
    stroke = max((image.getpixel((x + size // 2, y + i)) for i in range(4)),
                 key=sum)
    assert distance(stroke, (255, 255, 0)) <= 60, f'the selected stroke is {stroke}, not Highlight'
    dx, dy, _ = ring(probe, 'Option 2')
    edge = max(image.getpixel((dx + i, dy + size // 2)) for i in range(4))
    assert min(edge) > 200, f'the unchecked ring stroke is {edge}, not ButtonText'

def render(flags, out, name, exercise_case):
    log = out / f'{name}-stderr.txt'
    with log.open('w', encoding='utf-8') as errors:
        app, hwnd = launch(flags, errors)
        automation = Automation(hwnd, errors)
        probe = Probe(hwnd, out, automation)
        try:
            exercise_case(probe)
            clear_hover(hwnd)
            capture(hwnd, output_size=None).save(out / f'{name}.png')
        finally:
            try:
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
    print('RadioButton specimen: page, fills, glyph, keyboard, disabled and colours passed')


if __name__ == '__main__':
    main()
