"""Exercise the RichEditBox specimen without system input.

Uses posted window messages, PrintWindow and UI Automation only. Never moves
the desktop cursor or sends foreground input. Checks light/dark/high-contrast
and reduced-motion appearances, shared-session formatting, programmatic text
replacement, disabled/read-only states, reactive font size and gallery layout.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'windows'))

from smoke_windows import capture, click, eventually, helpers, named, post, specimen


# Rust Debug output in the specimen status: backslash-n is two literal characters.
INITIAL = r'probe calls = 0; text = "Rich editor probe\nSecond paragraph"; bold = false'
AFTER_BOLD = r'probe calls = 1; text = "Rich editor probe\nSecond paragraph"; bold = true'
APPLIED = r'probe calls = 2; text = "Programmatic text\nSecond line"; bold = false'
CLEARED = r'probe calls = 3; text = ""; bold = false'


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


def double_click(probe, node, dx, dy):
    x, y = point(probe, node, dx, dy)
    packed = x | (y << 16)
    post(probe.hwnd, 0x0200, 0, packed)
    post(probe.hwnd, 0x0201, 1, packed)
    post(probe.hwnd, 0x0202, 0, packed)
    post(probe.hwnd, 0x0203, 1, packed)
    post(probe.hwnd, 0x0202, 0, packed)


def status(probe):
    rows = [n['name'] for n in tree(probe) if (n.get('name') or '').startswith('probe calls = ')]
    assert len(rows) == 1, f'expected one probe status, got {rows!r}'
    return rows[0]


def wait_status(probe, expected):
    eventually(lambda: status(probe) == expected, f'status never became {expected!r}: {status(probe)!r}')


def edits(probe):
    nodes = [n for n in tree(probe) if n.get('role') == 'ControlType.Edit']
    assert len(nodes) == 4, f'expected four rich editor fields, got {len(nodes)}'
    result = {n['name']: n for n in nodes}
    return result


def readonly_flags(probe):
    return {name: node['readonly'] for name, node in edits(probe).items()}


def wait_readonly(probe, **expected):
    eventually(lambda: all(readonly_flags(probe)[name] is value for name, value in expected.items()),
               f'read-only flags never became {expected}: {readonly_flags(probe)}')


def top(probe, name):
    return edits(probe)[name]['bounds'][1]


def count_colour(colours, rgb):
    return sum(count for count, colour in colours if colour == rgb)


def ink_coverage(image, rgb, ink, wrong, name, *, top=0, bottom=300):
    """Measure glyph ink inside one highlight and how far the highlight extends past it."""
    pixels = image.load()
    boxes = [(x, y) for y in range(top, min(bottom, image.height))
             for x in range(image.width) if pixels[x, y] == rgb]
    assert boxes, f'selection colour {rgb} is not painted'
    x0 = min(x for x, _ in boxes)
    x1 = max(x for x, _ in boxes)
    y0 = min(y for _, y in boxes)
    y1 = max(y for _, y in boxes)
    inside = [(x, y) for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)]
    ink_pixels = [(x, y) for x, y in inside if ink(pixels[x, y])]
    assert len(ink_pixels) > 50, f'selection {rgb}: only {len(ink_pixels)} {name} glyph pixels'
    assert not any(wrong(pixels[x, y]) for x, y in inside), f'selection {rgb}: document ink survived the highlight'
    gap = x1 - max(x for x, _ in ink_pixels)
    assert gap >= 0, f'selection {rgb}: highlight stops short of the {name} glyphs (gap {gap})'
    return (x0, x1, y0, y1), len(ink_pixels), gap


def check_selection_ink(image, selection_rgb, label):
    white = lambda colour: min(colour) >= 220
    black = lambda colour: max(colour) <= 64
    dark_ink = lambda colour: max(colour) <= 60
    light_ink = lambda colour: min(colour) >= 200
    ink, other, name = ((white, dark_ink, 'white') if label in ('light', 'reduced-motion')
                        else (black, light_ink, 'black'))
    box, count, gap = ink_coverage(image, selection_rgb, ink, other, name)
    green = ink_coverage(image, (0, 128, 0), white, dark_ink, 'white', top=300, bottom=700)
    print(f'{label}: selected glyphs {name} on {selection_rgb}, box {box}, {count} px, {gap}px past ink; '
          f'green selection {green[1]} white px, {green[2]}px clear', flush=True)


def check_interactions(probe, baseline, out, log):
    assert status(probe) == INITIAL, status(probe)
    assert set(edits(probe)) == {'Probe input', 'Placeholder probe', '', 'Sized probe'}
    assert readonly_flags(probe) == {'Probe input': False, 'Placeholder probe': False, '': True, 'Sized probe': False}

    # Accessible names are the headers, or the placeholder when there is no header.
    fields = edits(probe)
    assert fields['Probe input']['help'] == 'Rich editor probeSecond paragraph'
    assert fields['Placeholder probe']['help'] == ''
    assert fields['']['help'] == 'Read-only document'
    assert fields['Sized probe']['help'] == 'Sized document'
    readonly_pane = one(probe, 'Read-only document', 'Button')
    assert fields['']['bounds'][0] > readonly_pane['bounds'][0] + 60, (fields['']['bounds'], readonly_pane['bounds'])
    for label in ['Probe input', 'Placeholder probe', 'Sized probe']:
        one(probe, label, 'Text')
    for name in ['Apply text', 'Clear text', 'Toggle bold', 'Disable', 'Enable', 'Font 24', 'Font 14']:
        one(probe, name, 'Button')
    print('accessibility: headers, placeholders, readonly flag and positioned selection passed', flush=True)

    # Formatting is applied to the shared native session; change fires exactly once.
    press(probe, 'Toggle bold', 'Button')
    wait_status(probe, AFTER_BOLD)
    bold = capture(probe.hwnd, output_size=None)
    assert bold.tobytes() != baseline.tobytes(), 'formatting the selected run did not repaint'
    bold.save(out / 'light-bold.png')

    # Programmatic replacement updates the printed document and the change callback.
    press(probe, 'Apply text', 'Button')
    wait_status(probe, APPLIED)
    eventually(lambda: edits(probe)['Probe input']['help'] == 'Programmatic textSecond line', 'new document text missing from UIA help')
    applied = capture(probe.hwnd, output_size=None)
    assert applied.tobytes() != bold.tobytes(), 'programmatic text did not repaint'
    applied.save(out / 'light-applied.png')

    press(probe, 'Clear text', 'Button')
    wait_status(probe, CLEARED)
    eventually(lambda: edits(probe)['Probe input']['help'] == '', 'cleared document still exposed in UIA help')
    cleared = capture(probe.hwnd, output_size=None)
    assert cleared.tobytes() != applied.tobytes(), 'clearing did not repaint the field'
    cleared.save(out / 'light-cleared.png')

    # Disabled gates editing on the input and sized editors without touching readonly fields.
    press(probe, 'Disable', 'Button')
    wait_readonly(probe, **{'Probe input': True, 'Sized probe': True})
    assert readonly_flags(probe) == {'Probe input': True, 'Placeholder probe': False, '': True, 'Sized probe': True}
    disabled = capture(probe.hwnd, output_size=None)
    assert disabled.tobytes() != cleared.tobytes(), 'disabled appearance did not repaint'
    disabled.save(out / 'light-disabled.png')
    small_input, small_sized = top(probe, 'Probe input'), top(probe, 'Sized probe')

    # Reactive typography reflows both editors, including while disabled.
    press(probe, 'Font 24', 'Button')
    eventually(lambda: status(probe) == CLEARED, f'font switch fired document change: {status(probe)!r}')
    eventually(lambda: top(probe, 'Probe input') > small_input and top(probe, 'Sized probe') > small_sized,
               'Font 24 did not move both editor layouts')
    press(probe, 'Enable', 'Button')
    wait_readonly(probe, **{'Probe input': False, 'Sized probe': False})
    assert readonly_flags(probe) == {'Probe input': False, 'Placeholder probe': False, '': True, 'Sized probe': False}
    enabled = capture(probe.hwnd, output_size=None)
    assert enabled.tobytes() != disabled.tobytes(), 're-enabling did not repaint'
    enabled.save(out / 'light-enabled-24.png')
    large_input, large_sized = top(probe, 'Probe input'), top(probe, 'Sized probe')
    assert large_input > small_input and large_sized > small_sized

    press(probe, 'Font 14', 'Button')
    eventually(lambda: top(probe, 'Probe input') < large_input and top(probe, 'Sized probe') < large_sized,
               'Font 14 did not restore the editor layouts')
    assert abs(top(probe, 'Probe input') - small_input) <= 1 and abs(top(probe, 'Sized probe') - small_sized) <= 1
    restored = capture(probe.hwnd, output_size=None)
    assert restored.tobytes() == cleared.tobytes(), 'switching font 24 -> 14 did not restore the initial render'
    restored.save(out / 'light-restored.png')
    print(f'posted input: bold->true, apply->2 lines, clear, disable/enable, font tops {small_input}/{large_input}->{small_sized}/{large_sized}', flush=True)


def check_gallery(exe, out, log, flags, label):
    with specimen(exe, flags, out, log) as probe:
        image = capture(probe.hwnd, output_size=None)
        image.save(out / f'gallery-{label}.png')
        colours = image.getcolors(maxcolors=1 << 24) or []
        bg = image.getpixel((4, 4))
        assert bg == ((243, 243, 243) if label == 'light' else (32, 32, 32)), (label, bg)
        assert len(colours) > 100, f'gallery {label}: only {len(colours)} colours'
        print(f'gallery-{label}: {image.size}, {len(colours)} colours, background {bg}', flush=True)
        one(probe, 'Dark theme', 'Button')
        buttons = {name: one(probe, name, 'Button') for name in
                   ['Bold', 'Italic', 'Underline', 'Strike', 'Code', 'Font 24', 'Font 14']}
        marks = [buttons[name] for name in ['Bold', 'Italic', 'Underline', 'Strike', 'Code']]
        assert len({node['bounds'][1] for node in marks}) == 1, 'formatting toolbar wrapped unexpectedly'
        header = one(probe, 'Document', 'Text')
        toolbar_bottom = max(node['bounds'][1] + node['bounds'][3] for node in marks)
        assert toolbar_bottom <= header['bounds'][1], (toolbar_bottom, header['bounds'])
        ox, oy = helpers.client_origin(probe.hwnd)
        _, client_height = helpers.client_size(probe.hwnd)
        for name in ['Code', 'Font 24', 'Font 14']:
            left, top, width, height = buttons[name]['bounds']
            assert width > 0 and top + height - oy <= client_height, (name, buttons[name]['bounds'], client_height)
        fields = edits(probe)
        assert set(fields) == {'Document', 'Enter your name:', '', 'Description'}
        assert fields['Document']['help'] == 'Write something rich.Select a word, then format it with the toolbar.'
        assert fields['']['readonly'] is True and fields['']['help'] == 'This document is read-only.You can still select and copy its text.'
        assert fields['Enter your name:']['help'] == '' and fields['Description']['help'] == ''
        header_left = header['bounds'][0]
        assert max(node['bounds'][1] for node in marks) >= header_left, 'toolbar is not in the document column'
        if label == 'light':
            # Double-clicking a word draws the same highlight over gallery text. Offsets are
            # measured from the Document header at 150% scaling; the word is on its second line.
            double_click(probe, header, 390, 93)
            eventually(lambda: count_colour(capture(probe.hwnd, output_size=None).getcolors(maxcolors=1 << 24) or [],
                                            (15, 108, 189)) > 900,
                       'double-clicking the gallery word did not select it')
            selected = capture(probe.hwnd, output_size=None)
            selected.save(out / 'gallery-selected-word.png')
            box, count, gap = ink_coverage(selected, (15, 108, 189), lambda c: min(c) >= 220,
                                           lambda c: max(c) <= 60, 'white', top=330, bottom=400)
            print(f'gallery selection: box {box}, {count} white glyph px, {gap}px past ink', flush=True)
            # The gallery's dark-theme switch itself is reactive.
            press(probe, 'Dark theme', 'Button')
            eventually(lambda: capture(probe.hwnd, output_size=None).getpixel((4, 4)) == (32, 32, 32),
                       'Dark theme switch did not apply the dark palette')
            toggled = capture(probe.hwnd, output_size=None)
            toggled.save(out / 'gallery-toggled-dark.png')
            assert len(toggled.getcolors(maxcolors=1 << 24) or []) > 100
            press(probe, 'Dark theme', 'Button')
            eventually(lambda: capture(probe.hwnd, output_size=None).getpixel((4, 4)) == (243, 243, 243),
                       'Dark theme switch did not return to the light palette')
            print('gallery: all toolbar and sizing buttons visible, four fields named, theme switch light->dark->light passed', flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--exe', default=str(ROOT / 'target' / 'debug' / 'rich_edit_box.exe'))
    parser.add_argument('--out', default=str(ROOT / 'target' / 'rich-edit-box-probe'))
    args = parser.parse_args()
    exe = Path(args.exe).resolve()
    assert exe.is_file(), f'missing executable: {exe}'
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    log = (out / 'app.log').open('w', encoding='utf-8')
    with log:
        light_image = None
        appearances = [
            (['--light', '--probe'], 'light', (243, 243, 243), (15, 108, 189)),
            (['--dark', '--probe'], 'dark', (32, 32, 32), (119, 183, 247)),
            (['--high-contrast-preview', '--probe'], 'contrast', (0, 0, 0), (255, 255, 0)),
            (['--light', '--reduced-motion', '--probe'], 'reduced-motion', (243, 243, 243), (15, 108, 189)),
        ]
        for flags, label, background, selection_rgb in appearances:
            with specimen(exe, flags, out, log) as probe:
                image = capture(probe.hwnd, output_size=None)
                path = out / f'{label}.png'
                image.save(path)
                colours = image.getcolors(maxcolors=1 << 24) or []
                assert len(colours) > 100, f'{label}: only {len(colours)} colours'
                assert image.getpixel((4, 4)) == background, (label, image.getpixel((4, 4)))
                selected = count_colour(colours, selection_rgb)
                custom_green = count_colour(colours, (0, 128, 0))
                custom_blue = count_colour(colours, (81, 120, 190))
                assert selected > 300, f'{label}: default selection highlight not painted ({selected})'
                assert custom_green > 2000, f'{label}: custom green selection not painted ({custom_green})'
                assert custom_blue > 500, f'{label}: custom blue foreground not painted ({custom_blue})'
                if label in ('light', 'reduced-motion', 'dark'):
                    surface = count_colour(colours, (251, 251, 251) if label != 'dark' else (45, 45, 45))
                    assert surface > 100000, f'{label}: field surfaces not painted ({surface})'
                else:
                    white = count_colour(colours, (255, 255, 255))
                    assert white > 5000, f'contrast: white outline/ink not painted ({white})'
                print(f'{label}: {image.size}, {len(colours)} colours, selection {selected}, custom green {custom_green}, custom blue {custom_blue}', flush=True)
                check_selection_ink(image, selection_rgb, label)
                if label == 'light':
                    light_image = image.copy()
                    check_interactions(probe, image, out, log)
                elif label == 'reduced-motion':
                    # The text caret blinks, so allow a few caret pixels to differ.
                    changed = [(x, y) for y in range(image.height) for x in range(image.width)
                               if image.getpixel((x, y)) != light_image.getpixel((x, y))]
                    assert len(changed) <= 8, f'reduced-motion probe differs from light at {len(changed)} pixels'
                    print(f'reduced-motion: same layout and colours as light (only {len(changed)} blinking caret px)', flush=True)
        check_gallery(exe, out, log, ['--light'], 'light')
        check_gallery(exe, out, log, ['--dark'], 'dark')
    print('RichEditBox specimen: appearances, shared session, reactive fields and gallery passed', flush=True)


if __name__ == '__main__':
    main()
