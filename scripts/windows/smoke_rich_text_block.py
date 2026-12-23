"""Exercise the standalone RichTextBlock specimen without system input.

Uses only posted window messages plus PrintWindow/PW_RENDERFULLCONTENT and UIA.
The desktop cursor and foreground keyboard are never touched.

Checks the light, dark, high-contrast-preview and reduced-motion appearances,
then in the light window verifies that the reactive size/foreground/max-lines
controls and the top-level action link actually update the specimen state.
Inline-link pixels and text are checked visually; activation of nested NSH
inline spans through posted mouse messages is an upstream NSH 0.9.0 limitation
on this host and is not asserted here.
"""

from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'windows'))

from smoke_windows import capture, click, eventually, helpers, named, specimen


def tree(probe):
    # UIA can briefly time out while a state update is being painted.
    for attempt in range(30):
        try:
            return probe.automation.request('tree')
        except (AssertionError, TimeoutError, OSError):
            if attempt == 29:
                raise
            time.sleep(0.08)


def one(probe, name, role=None):
    for _ in range(15):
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


def read_state(probe):
    rows = [n for n in tree(probe) if (n.get('name') or '').startswith('state:')]
    assert len(rows) == 1, f'expected one state line, got {len(rows)}'
    text = rows[0]['name']
    match = re.fullmatch(
        r'state: size=(\d+), accent=(true|false), limited=(true|false), link activations=(\d+)', text
    )
    assert match, f'unexpected state line: {text!r}'
    return {
        'size': int(match.group(1)),
        'accent': match.group(2) == 'true',
        'limited': match.group(3) == 'true',
        'links': int(match.group(4)),
    }


def wait_state(probe, **expected):
    eventually(lambda: all(read_state(probe)[k] == v for k, v in expected.items()), f'state never matched {expected}')


def blue_pixels(image, colours=None):
    colours = colours if colours is not None else image.getcolors(maxcolors=1 << 24)
    return sum(count for count, (r, g, b) in colours if b > r + 50 and b > 100 and b > g + 15)


def check_appearance(flags, label, exe, out, log):
    with specimen(exe, flags, out, log) as probe:
        image = capture(probe.hwnd, output_size=None)
        path = out / f'{label}.png'
        image.save(path)
        # The specimen text must be painted: check several foreground colours,
        # not just a blank window, and the hyperlink runs must be distinct blue.
        colours = image.getcolors(maxcolors=1 << 24) or []
        distinct = len(colours)
        blue = blue_pixels(image, colours)
        background = image.getpixel((4, 4))
        dark = sum(background) < 350
        assert distinct > 80, f'{label}: only {distinct} colours, text did not paint'
        assert blue > 200, f'{label}: inline hyperlinks are not visible ({blue} blue pixels)'
        if label in ('dark', 'contrast'):
            assert dark, f'{label}: unexpected background {background}'
        else:
            assert not dark, f'{label}: unexpected background {background}'
        print(f'{label}: {image.size}, {distinct} colours, {blue} blue pixels, background {background}', flush=True)
        if label == 'light':
            # Controls are real UIA nodes; the state line starts unmodified.
            one(probe, 'Dark theme', 'Button')
            for name in ('Large type', 'Accent text', 'Limit to 3 lines'):
                one(probe, name, 'CheckBox')
            one(probe, 'Count link', 'Button')
            assert read_state(probe) == {'size': 16, 'accent': False, 'limited': False, 'links': 0}

            # The top-level action text is pressable through posted messages.
            state_node = next(n for n in tree(probe) if (n.get('name') or '').startswith('state:'))
            x, y = centre(probe, state_node)
            click(probe.hwnd, x, y)
            wait_state(probe, links=1)

            # Reactive controls update their rendered typography and palette.
            base = capture(probe.hwnd, output_size=None)
            base_blue = blue_pixels(base)
            press(probe, 'Accent text', 'CheckBox')
            wait_state(probe, accent=True)
            accented = capture(probe.hwnd, output_size=None)
            assert blue_pixels(accented) > base_blue + 500, 'Accent text did not add accent-blue ink'
            accented.save(out / 'light-accent.png')

            press(probe, 'Large type', 'CheckBox')
            wait_state(probe, size=24)
            large = capture(probe.hwnd, output_size=None)
            assert large.tobytes() != accented.tobytes(), 'Large type did not repaint'
            large.save(out / 'light-large.png')

            press(probe, 'Limit to 3 lines', 'CheckBox')
            wait_state(probe, limited=True)
            limited = capture(probe.hwnd, output_size=None)
            assert limited.tobytes() != large.tobytes(), 'Limiting to three lines did not repaint'
            limited.save(out / 'light-limited.png')

            # Return to the initial appearance; each control is reversible.
            press(probe, 'Limit to 3 lines', 'CheckBox')
            wait_state(probe, limited=False)
            press(probe, 'Large type', 'CheckBox')
            wait_state(probe, size=16)
            press(probe, 'Accent text', 'CheckBox')
            wait_state(probe, accent=False)
            print('reactive controls: size 16↔24, accent false↔true, limited false↔true', flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--exe', default=str(ROOT / 'target' / 'debug' / 'rich_text_block.exe'))
    parser.add_argument('--out', default=str(ROOT / 'target' / 'rich-text-block-probe'))
    args = parser.parse_args()
    exe = Path(args.exe).resolve()
    assert exe.is_file(), f'missing executable: {exe}'
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    log = (out / 'app.log').open('w', encoding='utf-8')
    with log:
        for flags, label in [
            (['--light'], 'light'),
            (['--dark'], 'dark'),
            (['--high-contrast-preview'], 'contrast'),
            (['--light', '--reduced-motion'], 'reduced-motion'),
        ]:
            check_appearance(flags, label, exe, out, log)
    print('RichTextBlock specimen: appearances, reactive state and action link passed', flush=True)


if __name__ == '__main__':
    main()
