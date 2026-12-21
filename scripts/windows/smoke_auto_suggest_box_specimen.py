"""Exercise the standalone AutoSuggestBox specimen.

The specimen reproduces the two examples of the WinUI Gallery AutoSuggestBox
page: the basic cats field and the search field with its details pane. The
probe checks filtering, keyboard navigation, Escape, mouse and keyboard
submission, focus changes, live suggestion updates and reactive disabling.
"""

import argparse
import ctypes as c
from ctypes import wintypes as w
import sys
import time
from pathlib import Path

from smoke_windows import (
    ROOT,
    capture,
    click,
    eventually,
    helpers,
    named,
    specimen,
    u,
)

from text_field_pixels import assert_outline

BASIC = 'Type a cat breed'
SEARCH = 'Type a control name'
SUBMIT = 'Submit query'
DETAIL = 'A control that responds to user input.'


def executable() -> Path:
    name = 'auto_suggest_box.exe' if sys.platform.startswith('win') else 'auto_suggest_box'
    return ROOT / 'target' / 'debug' / name


def session(out: Path, name: str, body, *args):
    with (out / f'{name}-stderr.txt').open('w', encoding='utf-8') as errors:
        with specimen(executable(), args, out, errors) as probe:
            body(probe, probe.hwnd)
    if (out / f'{name}-stderr.txt').stat().st_size:
        raise AssertionError(f'the specimen wrote to stderr: {out / name}-stderr.txt')


def tree(probe):
    """The tree, retried while opening or closing the flyout churns the UIA elements."""
    last = None
    for _ in range(10):
        try:
            return probe.automation.request('tree')
        except AssertionError as error:
            last = error
            time.sleep(0.1)
    raise last


def has(probe, name, role=None):
    return any(node['name'] == name and (role is None or node['role'] == 'ControlType.' + role)
               for node in tree(probe))


def rows(probe):
    return [node['name'] for node in tree(probe) if node['role'] == 'ControlType.MenuItem']


def focus(probe, name):
    probe.automation.request(f'focus {name}')
    time.sleep(0.25)


def basic_and_search(probe, hwnd):
    assert has(probe, BASIC, 'Edit'), 'the basic field is missing'
    assert has(probe, SEARCH, 'Edit'), 'the search field is missing'
    assert has(probe, SUBMIT, 'Button'), 'the query button is missing'
    def check_field(name, focused, joined=False):
        x, y, width, height = node(probe, BASIC, 'Edit')['bounds']
        scale = height / 30
        inset = int(scale)
        box = (x - inset, y - inset, width + round(2 * scale), round(32 * scale))
        frame = capture(hwnd, output_size=None)
        frame.save(probe.out / f'{name}.png')
        assert_outline(frame, box, helpers.client_origin(hwnd), scale, focused=focused,
                       elevation=not focused, where=name, joined=joined)

    check_field('light', False)
    focus(probe, BASIC)
    check_field('focused', True)
    probe.type_text('bri')
    eventually(lambda: {'British Longhair', 'British Shorthair'} <= set(rows(probe)),
               'typing did not filter the cat suggestions')
    check_field('basic-open', True, joined=True)
    time.sleep(0.5)

    probe.key(0x28)  # ArrowDown writes the first suggestion into the field
    eventually(lambda: has(probe, 'British Longhair', 'Text'),
               'ArrowDown did not choose and show the first suggestion')
    capture(hwnd).save(probe.out / 'basic-active.png')
    time.sleep(0.3)

    probe.key(0x0D)  # Enter keeps the chosen title and closes the flyout
    eventually(lambda: not rows(probe), 'Enter did not close the suggestion flyout')
    assert has(probe, 'British Longhair', 'Text'), 'the chosen cat left the output'
    capture(hwnd).save(probe.out / 'basic-chosen.png')

    focus(probe, SEARCH)
    probe.type_text('butt')
    eventually(lambda: rows(probe) == ['Button'],
               'typing did not filter the control suggestions')
    probe.key(0x1B)  # Escape closes the flyout but keeps the text
    eventually(lambda: not rows(probe), 'Escape did not close the suggestion flyout')
    probe.key(0x0D)  # Enter with no chosen row submits the query
    eventually(lambda: has(probe, DETAIL, 'Text'),
               'Enter did not submit the query and show the details')
    assert not rows(probe), 'the suggestion flyout stayed open after submit'
    capture(hwnd).save(probe.out / 'search-details.png')


def query_button(probe, hwnd):
    focus(probe, SEARCH)
    probe.type_text('chec')
    eventually(lambda: rows(probe) == ['CheckBox'],
               'typing did not filter the control suggestions')
    time.sleep(0.3)
    probe.automation.request(f'invoke {SUBMIT}')
    eventually(lambda: has(probe, 'CheckBox', 'Text'),
               'the query button did not submit the query')
    assert not rows(probe), 'the query button kept the suggestion flyout open'
    capture(hwnd).save(probe.out / 'query-button.png')


def node(probe, name, role):
    return next(iter(named(tree(probe), name, role)), None)


def center(hwnd, element):
    left, top, width, height = element['bounds']
    ox, oy = helpers.client_origin(hwnd)
    return round(left + width / 2 - ox), round(top + height / 2 - oy)


def helper_button_hover(probe, hwnd):
    original = w.POINT()
    assert u.GetCursorPos(c.byref(original)), 'could not read cursor position'
    try:
        check_hover_faces(probe, hwnd)
    finally:
        u.SetCursorPos(original.x, original.y)


def check_hover_faces(probe, hwnd):
    # Posting WM_MOUSEMOVE alone leaves the system pointer outside the button.
    def move(x, y):
        ox, oy = helpers.client_origin(hwnd)
        assert u.SetCursorPos(ox + x, oy + y), 'could not move cursor'

    for field in (BASIC, SEARCH):
        focus(probe, field)
        probe.type_text('bri' if field == BASIC else 'butt')
        eventually(lambda: rows(probe), 'typing did not open the suggestions')
        probe.key(0x1B)
        eventually(lambda: not rows(probe), 'Escape did not close the suggestions')
        edit = node(probe, field, 'Edit')
        edit_center = center(hwnd, edit)
        # The native edit stays inset 1 DIP from the 32 DIP field even when the
        # focused bottom border thickens to 2 DIP on the underlay chrome.
        scale = edit['bounds'][3] / 30
        buttons = [('Clear text', 'clear-hover' if field == BASIC else 'search-clear-hover', 32, 24)]
        if field == SEARCH:
            buttons.append((SUBMIT, 'query-hover', 30, 22))
        for label, filename, face_width, face_height in buttons:
            x, y = center(hwnd, node(probe, label, 'Button'))
            face_sample = (x - round(10 * scale), y)
            neutral_sample = (edit_center[0], y)
            frame = None

            def capture_frame():
                nonlocal frame
                frame = capture(hwnd, output_size=None)
                return frame.getpixel(face_sample)

            move(*edit_center)
            eventually(lambda: capture_frame() == frame.getpixel(neutral_sample),
                       f'{label} did not return to its resting color')
            baseline = frame
            move(x + 1, y)

            def hover_painted():
                return capture_frame() != baseline.getpixel(face_sample)

            eventually(hover_painted, f'{label} did not paint a hover fill')
            frame.save(probe.out / f'{filename}.png')
            edges = [
                (x, y - round((face_height / 2 + 2) * scale)),
                (x, y + round((face_height / 2 + 2) * scale)),
                (x - round((face_width / 2 + 2) * scale), y),
                (x + round((face_width / 2 + 2) * scale), y),
            ]
            changed_edges = [point for point in edges
                             if frame.getpixel(point) != baseline.getpixel(point)]
            assert not changed_edges, f'{label} painted outside its inset hover face at {changed_edges}'
        click(hwnd, *center(hwnd, node(probe, 'Clear text', 'Button')))
        eventually(lambda: node(probe, field, 'Edit')['value'] == '', 'Clear text did not clear the edit')


def focus_and_pointer(probe, hwnd):
    focus(probe, BASIC)
    probe.type_text('bri')
    eventually(lambda: 'British Longhair' in rows(probe), 'cat suggestions are missing')
    focus(probe, SEARCH)
    eventually(lambda: node(probe, SEARCH, 'Edit')['focused'] and not rows(probe),
               'moving focus left the first suggestion list open')
    probe.key(0x28)
    assert node(probe, BASIC, 'Edit')['value'] == 'bri', 'Down changed the unfocused edit'

    probe.type_text('butt')
    eventually(lambda: rows(probe) == ['Button'], 'search suggestion is missing')
    click(hwnd, *center(hwnd, node(probe, 'Button', 'MenuItem')))
    eventually(lambda: has(probe, DETAIL, 'Text') and not rows(probe),
               'clicking the suggestion did not submit the query and close the list')
    assert node(probe, SEARCH, 'Edit')['value'] == 'Button'
    capture(hwnd).save(probe.out / 'search-click.png')


def suggestion_updates(probe, hwnd):
    field = 'Suggestion updates'
    focus(probe, field)
    probe.type_text('x')
    eventually(lambda: rows(probe) == ['Alpha', 'Beta'], 'initial suggestions are missing')
    assert not node(probe, 'Beta', 'MenuItem')['enabled']
    probe.key(0x28)  # Down highlights Alpha
    eventually(lambda: node(probe, field, 'Edit')['value'] == 'Alpha', 'Alpha was not highlighted')

    probe.key(0x71)  # F2 moves Alpha to a different index
    eventually(lambda: rows(probe) == ['Beta', 'Alpha'], 'suggestions did not reorder')
    probe.key(0x0D)
    eventually(lambda: has(probe, 'Chosen Alpha', 'Text') and not rows(probe),
               'Enter did not commit the highlighted suggestion after reordering')

    focus(probe, field)
    probe.key(0x26)
    eventually(lambda: rows(probe) == ['Beta', 'Alpha'], 'Up did not reopen the list')
    probe.key(0x72)  # F3 removes the highlighted Alpha
    eventually(lambda: rows(probe) == ['Beta'], 'the highlighted suggestion was not removed')
    probe.key(0x0D)
    eventually(lambda: has(probe, 'Query Alpha', 'Text') and not rows(probe),
               'Enter did not submit the raw text after the highlighted suggestion was removed')

    focus(probe, field)
    probe.key(0x28)
    eventually(lambda: rows(probe) == ['Beta'], 'the disabled row was not displayed')
    probe.key(0x73)  # F4 enables Beta and gives it a description and icon
    updated = 'Beta Updated details'
    eventually(lambda: (node(probe, updated, 'MenuItem') or {}).get('enabled'),
               'the existing row did not expose its new description and enabled state')
    capture(hwnd).save(probe.out / 'suggestion-updated.png')
    click(hwnd, *center(hwnd, node(probe, updated, 'MenuItem')))
    eventually(lambda: has(probe, 'Chosen Beta', 'Text') and not rows(probe),
               'the newly enabled row could not be clicked')

    focus(probe, field)
    probe.key(0x28)
    eventually(lambda: rows(probe) == [updated], 'the list did not reopen before disabling')
    point = center(hwnd, node(probe, updated, 'MenuItem'))
    probe.key(0x74)  # F5 disables the control while the list is open
    eventually(lambda: not node(probe, field, 'Edit')['enabled'] and not rows(probe),
               'disabling the field kept the suggestion list open')
    assert not node(probe, SUBMIT, 'Button')['enabled']
    click(hwnd, *point)
    probe.key(0x28)
    assert not rows(probe), 'a disabled field reopened the list'
    assert has(probe, 'Chosen Beta', 'Text'), 'disabled interaction changed the submission'


def run(out: Path):
    out.mkdir(parents=True, exist_ok=True)
    session(out, 'run', basic_and_search)
    session(out, 'query', query_button)
    session(out, 'helper-button-hover', helper_button_hover)
    session(out, 'focus-and-pointer', focus_and_pointer)
    session(out, 'suggestion-updates', suggestion_updates, '--verify-suggestion-updates')
    print('auto_suggest_box specimen: ok')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'auto-suggest')
    arguments = parser.parse_args()
    run(arguments.out)


if __name__ == '__main__':
    main()
