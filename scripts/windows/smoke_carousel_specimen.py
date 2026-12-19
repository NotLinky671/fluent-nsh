"""Check Carousel's UIA name, counter and moving track, not Narrator speech.

The public carousel has no selection callback or live region. The specimen
reports the effective motion preference, never a second copy of the page index.
"""

import time

from smoke_session import eventually
from smoke_windows import capture, click, helpers, named
from specimen_cli import read_tree, run, save_frame

LEFT, RIGHT = 0x25, 0x27
SLIDES = (
    ('Design', 'Build a clear visual hierarchy.'),
    ('Develop', 'Compose native controls and layouts.'),
    ('Validate', 'Check interaction and accessibility.'),
)


def label(page, count):
    if not count:
        return 'Empty carousel'
    title, description = SLIDES[page - 1]
    return f'Carousel, slide {page} of {count}. {title}. {description}'


def wait_page(probe, page, count, *, focused=True):
    def matches():
        tree = read_tree(probe) or []
        groups = named(tree, label(page, count), 'Group')
        if len(groups) != 1 or (focused and not groups[0]['focused']):
            return False
        counters = [n['name'] for n in tree if ' / ' in n['name']]
        if counters != ([f'{page} / {count}'] if count > 1 else []):
            return False
        for button in ('Previous', 'Next'):
            nodes = named(tree, button, 'Button')
            if len(nodes) != int(count > 1) or any(not n['enabled'] for n in nodes):
                return False
        # NSH reports Group.IsKeyboardFocusable=false even for the active group.
        # Check actual focus and key delivery rather than inferring from that flag.
        for title, description in SLIDES:
            assert not named(tree, title) and not named(tree, description), (
                f'Passive preview leaked into UIA: {title}')
        return tree

    return eventually(matches, f'Expected {label(page, count)}, matching controls, focus={focused}')


def client_point(probe, node):
    x, y, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(x - ox + width / 2), round(y - oy + height / 2)


def check(probe, case, args):
    """Check wrap, track motion, UIA and native button activation."""
    count = int(case.split('=')[1])
    request = probe.automation.request
    initial_tree = wait_page(probe, 1, count, focused=False)
    probe.snapshot('initial')
    if count < 2:
        probe.key(RIGHT)
        wait_page(probe, 1, count, focused=False)
        save_frame(probe, 'static')
        return
    cx, cy = client_point(probe, named(initial_tree, label(1, count), 'Group')[0])
    click(probe.hwnd, cx, cy)
    tree = wait_page(probe, 1, count)
    reduced = bool(named(tree, 'Reduced motion', 'Text'))
    assert reduced != bool(named(tree, 'Full motion', 'Text')), 'Unknown motion preference'
    assert not args.reduced_motion or reduced
    centered = None
    if not args.high_contrast_preview and not args.dark:
        centered = check_track(probe, count, cx, cy, reduced)
    else:
        probe.key(LEFT)
        wait_page(probe, count, count)
        probe.key(RIGHT)
        wait_page(probe, 1, count)

    for button, page, key in [('Next', 2, 0x0D), ('Previous', count, 0x20)]:
        opposite = 'Previous' if button == 'Next' else 'Next'
        request('invoke ' + button)
        tree = wait_page(probe, page, count, focused=False)
        if centered:
            centered(page)
        click(probe.hwnd, *client_point(probe, named(tree, opposite, 'Button')[0]))
        wait_page(probe, 1, count, focused=False)
        request('focus ' + button)
        eventually(lambda: any(n['focused'] for n in named(read_tree(probe) or [], button, 'Button')),
                   f'{button} did not receive focus')
        probe.key(key)
        tree = wait_page(probe, page, count, focused=False)
        assert named(tree, button, 'Button')[0]['focused']
        if centered:
            centered(page)
        save_frame(probe, button)
        request('invoke ' + opposite)
        wait_page(probe, 1, count, focused=False)
        if centered:
            centered(1)
    probe.snapshot('returned')


def check_track(probe, count, cx, cy, reduced):
    # A horizontal slice above the lettering. The 292 DIP cards have a 12 DIP gap.
    y = cy - round(55 * probe.scale)

    def pixels(frame, offsets):
        return tuple(frame.getpixel((cx + round(dx * probe.scale), y)) for dx in offsets)

    def initial():
        frame = capture(probe.hwnd, output_size=None)
        purple, blue, green = pixels(frame, (-220, 0, 220))
        left_ok = purple == green if count == 2 else purple[2] > purple[0] > purple[1]
        if left_ok and blue[2] > blue[1] > blue[0] and green[1] > green[2] > green[0]:
            return blue, green, purple
        return None

    colours = eventually(initial, 'Expected distinct Design, Develop and Validate card fills')

    def sample(frame, offsets):
        def identify(pixel):
            for index, colour in enumerate(colours, 1):
                if max(abs(a - b) for a, b in zip(pixel, colour)) <= 2:
                    return index
            return None
        return tuple(identify(pixel) for pixel in pixels(frame, offsets))

    def centered(page):
        expected = ((page - 2) % count + 1, None, page, None, page % count + 1)
        eventually(lambda: sample(capture(probe.hwnd, output_size=None), (-220, -152, 0, 152, 220)) == expected,
                   f'Track did not center page {page} between its two previews')

    def moving(left, right, name):
        # A jump straight to the destination can never put two fills inside
        # the central card. Sample before any slower UIA round trip.
        # Poll at PrintWindow's cadence. An extra polling delay can skip the
        # brief interval in which both slides are inside the central card.
        deadline = time.monotonic() + 2
        while time.monotonic() < deadline:
            frame = capture(probe.hwnd, output_size=None)
            if sample(frame, (-120, 120)) == (left, right):
                frame.save(probe.out / (name + '.png'))
                return
        probe.snapshot(name + '-missed')
        raise AssertionError(f'No intermediate frame for {name}')

    centered(1)
    save_frame(probe, 'initial')
    probe.key(LEFT)
    if reduced:
        def jumped():
            # Ignore queued images of the old page, not in-between positions.
            fills = sample(capture(probe.hwnd, output_size=None), (-120, 0, 120))
            assert fills in ((1, 1, 1), (count,) * 3), f'Unexpected reduced-motion frame: {fills}'
            return fills == (count,) * 3
        eventually(jumped, 'Reduced motion did not jump to the last page')
    else:
        moving(count, 1, 'wrap-left')
    wait_page(probe, count, count)
    centered(count)
    probe.snapshot('last')
    probe.key(RIGHT)
    wait_page(probe, 1, count)
    centered(1)

    if not reduced:
        probe.key(RIGHT)
        moving(1, 2, 'before-reversal')
        probe.key(LEFT)
        centered(1)
        wait_page(probe, 1, count)
    else:
        print('Reduced motion: intermediate frames and reversal not exercised', flush=True)

    return centered


if __name__ == '__main__':
    run('carousel', check, cases=('slides=3', 'slides=2', 'slides=1', 'slides=0'))
