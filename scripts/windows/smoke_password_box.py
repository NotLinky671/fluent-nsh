#!/usr/bin/env python3
"""Exercise the PasswordBox specimen through real Windows input and UIA.

The fixture never prints password text. Readouts contain only lengths and
callback counts; masked native editors expose only their protected state.
"""

from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

from smoke_windows import ROOT, click, eventually, helpers, named, post, specimen
from smoke_session import Automation


CASES = {
    'light': ['--probe', '--light'],
    'dark': ['--probe', '--dark'],
    'contrast': ['--probe', '--high-contrast-preview'],
    'reduced': ['--probe', '--light', '--reduced-motion'],
}
EDIT, BUTTON, TEXT = 'Edit', 'Button', 'Text'
REVEAL = ('Show password', 'Hide password')


def executable() -> Path:
    return ROOT / 'target' / 'debug' / ('password_box.exe' if sys.platform == 'win32' else 'password_box')


def tree(probe):
    last = None
    for _ in range(3):
        try:
            return probe.automation.request('tree', timeout=5)
        except TimeoutError:
            raise
        except (AssertionError, RuntimeError) as error:
            if isinstance(error, RuntimeError) and 'session closed' not in str(error):
                raise
            if 'session closed' in str(error):
                probe.automation = Automation(probe.hwnd, sys.stderr)
            last = error
            time.sleep(0.05)
    raise RuntimeError(f'UIA tree unavailable: {last}')


def node(probe, name, role=EDIT):
    found = named(tree(probe), name, role)
    assert len(found) == 1, f'{name!r} ({role}) appears {len(found)} times in {tree(probe)}'
    return found[0]


def has_text(probe, text):
    return any(item['name'] == text and item['role'] == 'ControlType.Text' for item in tree(probe))


def wait_text(probe, text):
    eventually(lambda: has_text(probe, text), f'missing readout {text!r}')


def reveal_buttons(probe):
    return [item for item in tree(probe) if item['role'] == 'ControlType.Button' and item['name'] in REVEAL]


def wait_reveal(probe, count, label=None):
    def ready():
        buttons = reveal_buttons(probe)
        return (len(buttons) == count and (label is None or buttons[0]['name'] == label))

    eventually(ready, f'expected {count} reveal button(s), label={label!r}; '
               f'observed {[(b["name"], b["bounds"]) for b in reveal_buttons(probe)]}')


def masked(item):
    return item['password'] and item['value'] is None and item.get('protected') is not None


def wait_masked(probe, name):
    def ready():
        item = node(probe, name)
        return item if masked(item) else None

    return eventually(ready, f'{name}: expected a protected native editor')


def wait_plain(probe, name, value):
    def ready():
        item = node(probe, name)
        return item if not item['password'] and item['value'] == value else None

    return eventually(ready, f'{name}: expected visible value of {len(value)} characters')


def wait_focus(probe, name):
    eventually(lambda: node(probe, name)['focused'], f'{name}: edit did not take focus')


def click_node(probe, name, role=EDIT, dx=None, dy=None):
    item = node(probe, name, role)
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, width, height = item['bounds']
    click(probe.hwnd, round(x - ox + (width / 2 if dx is None else dx * probe.scale)),
          round(y - oy + (height / 2 if dy is None else dy * probe.scale)))


def type_text(probe, text):
    probe.type_text(text)


def pointer_point(probe, button):
    x, y, width, height = button['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(x - ox + width / 2), round(y - oy + height / 2)


def pointer_down(probe, button):
    # Post the native button message so another foreground window cannot
    # swallow the press. NSH handles WM_LBUTTONDOWN through the same pointer
    # path as a system click; holding it across multiple UIA reads exercises
    # the persisted pressed state, not a synthesized wrapper click.
    x, y = pointer_point(probe, button)
    post(probe.hwnd, 0x0201, 0x0001, x | (y << 16))


def pointer_up(probe, button):
    x, y = pointer_point(probe, button)
    post(probe.hwnd, 0x0202, 0x0000, x | (y << 16))


def check_initial(probe, case):
    initial_plain = {'Visible': 'Visible seed'}
    for name in ('Default', 'Hidden', 'Visible', 'Type up to 8', 'Disabled', 'Rejected', 'Reactive'):
        item = node(probe, name)
        if name in initial_plain:
            assert not item['password'] and item['value'] == initial_plain[name], (case, name, item)
        else:
            assert masked(item), (case, name, item)
    assert node(probe, 'Disabled')['enabled'] is False
    assert not reveal_buttons(probe), 'unfocused fixture should have no reveal button'
    for line in (
        'default calls = 0, length = 0',
        'hidden length = 11',
        'visible length = 12',
        'limited length = 0',
        'disabled length = 9',
        'rejected calls = 0, length = 7',
        'reactive calls = 0, length = 13, mode = Peek, disabled = false, max = 0, width = 280',
        'default length = 0',
        'limited length = 0',
    ):
        wait_text(probe, line)


def check_core(probe, case):
    """Masking, geometry, native pointer hold, UIA invoke, blur and modes."""
    # The empty field reveals nothing; three UTF-16 ASCII edits produce three
    # change callbacks and never leak through the protected UIA edit.
    click_node(probe, 'Default', dx=30)
    wait_focus(probe, 'Default')
    wait_reveal(probe, 0)
    type_text(probe, 'abc')
    wait_masked(probe, 'Default')
    wait_text(probe, 'default calls = 3, length = 3')
    probe.capture(f'{case}-focused-masked')
    probe.snapshot(f'{case}-focused-masked')
    wait_reveal(probe, 1, 'Show password')
    button = reveal_buttons(probe)[0]
    edit = node(probe, 'Default')
    x, y, width, height = button['bounds']
    ex, ey, ew, eh = edit['bounds']
    scale = probe.scale
    assert abs(width - 30 * scale) <= 2 and abs(height - 32 * scale) <= 2, (
        f'{case}: reveal button should be 30 x 32 DIP; got {width / scale:.2f} x {height / scale:.2f}')
    assert abs(ex + ew - (x + width)) <= 3 * scale and abs(y - ey) <= 2 * scale, (
        f'{case}: reveal button is not in the field right edge: button={button["bounds"]}, edit={edit["bounds"]}')
    # Hold the native window-message press across UIA reads; never release
    # while taking the held evidence.
    held = False
    for _ in range(5):
        pointer_down(probe, button)
        try:
            deadline = time.monotonic() + 2.0
            while time.monotonic() < deadline:
                item = node(probe, 'Default')
                buttons = reveal_buttons(probe)
                if (not item['password'] and item['value'] == 'abc' and item['focused']
                        and len(buttons) == 1 and buttons[0]['name'] == 'Hide password'):
                    probe.capture(f'{case}-held')
                    probe.snapshot(f'{case}-held')
                    held = True
                    break
                time.sleep(0.05)
        except TimeoutError:
            pass
        finally:
            pointer_up(probe, button)
        if held:
            break
        time.sleep(0.15)
    assert held, f'{case}: native pointer hold did not stay active'
    wait_masked(probe, 'Default')
    wait_reveal(probe, 1, 'Show password')
    wait_focus(probe, 'Default')
    probe.capture(f'{case}-released')

    # UIA Invoke is a persistent toggle (there is no pointer location).
    probe.automation.request('invoke Show password')
    wait_plain(probe, 'Default', 'abc')
    wait_reveal(probe, 1, 'Hide password')
    probe.capture(f'{case}-invoked')
    probe.snapshot(f'{case}-invoked')
    probe.automation.request('invoke Hide password')
    wait_masked(probe, 'Default')
    wait_reveal(probe, 1, 'Show password')

    # Leaving the field drops a persistent preview and the button.
    probe.automation.request('invoke Show password')
    wait_plain(probe, 'Default', 'abc')
    click_node(probe, 'Hidden', dx=30)
    wait_focus(probe, 'Hidden')
    wait_masked(probe, 'Default')
    wait_reveal(probe, 0)
    assert masked(node(probe, 'Hidden'))
    assert node(probe, 'Visible')['value'] == 'Visible seed', 'Visible mode must not mask'
    assert not node(probe, 'Visible')['password']
    click_node(probe, 'Visible', dx=30)
    wait_focus(probe, 'Visible')
    wait_reveal(probe, 0)
    probe.capture(f'{case}-end')
    probe.snapshot(f'{case}-end')


def check_extended(probe):
    """Change callbacks, UTF-16 limits, rejecting caller and reactive props."""
    # Zero MaxLength is unlimited.
    click_node(probe, 'Type up to 8', dx=30)
    wait_focus(probe, 'Type up to 8')
    type_text(probe, '1234567890')
    wait_text(probe, 'limited length = 8')
    wait_masked(probe, 'Type up to 8')
    wait_reveal(probe, 1, 'Show password')

    # A rejecting caller keeps the old password, restores the native editor,
    # and still observes each proposed edit.
    click_node(probe, 'Rejected', dx=30)
    wait_focus(probe, 'Rejected')
    type_text(probe, 'xyz')
    wait_masked(probe, 'Rejected')
    wait_text(probe, 'rejected calls = 3, length = 7')

    # Hidden and Visible omit the reveal button even when focused and filled.
    click_node(probe, 'Hidden', dx=30)
    wait_focus(probe, 'Hidden')
    wait_reveal(probe, 0)
    type_text(probe, '!')
    wait_text(probe, 'hidden length = 12')
    wait_masked(probe, 'Hidden')
    click_node(probe, 'Visible', dx=30)
    wait_focus(probe, 'Visible')
    probe.key(0x23)  # End: append to the programmatic plain-text seed.
    type_text(probe, '!')
    wait_plain(probe, 'Visible', 'Visible seed!')
    wait_reveal(probe, 0)

    # Disabled never accepts focus or a reveal, but renders its programmatic
    # value as masked protected text.
    assert not node(probe, 'Disabled')['enabled']
    assert not node(probe, 'Disabled')['focused']
    assert masked(node(probe, 'Disabled'))
    click_node(probe, 'Disabled', dx=30)
    time.sleep(0.15)
    assert not node(probe, 'Disabled')['focused'], 'disabled field must not take focus'
    wait_reveal(probe, 0)

    # Reactive width: WinUI requires strictly more than five 14-DIP ems.
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 1, 'Show password')
    click_node(probe, 'Narrow', BUTTON)
    eventually(lambda: node(probe, 'Reactive')['bounds'][2] < 70 * probe.scale,
               'Narrow did not resize Reactive')
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 0)
    click_node(probe, 'Width 70', BUTTON)
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 0)
    assert abs(node(probe, 'Reactive')['bounds'][2] - 70 * probe.scale) <= 3
    click_node(probe, 'Width 71', BUTTON)
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 1, 'Show password')
    click_node(probe, 'Widen', BUTTON)
    click_node(probe, 'Reactive', dx=30)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 1, 'Show password')
    assert abs(node(probe, 'Reactive')['bounds'][2] - 280 * probe.scale) <= 4

    for label, mode in [('Hidden mode', 'Hidden'), ('Visible mode', 'Visible'), ('Peek mode', 'Peek')]:
        click_node(probe, label, BUTTON)
        click_node(probe, 'Reactive', dx=30)
        wait_focus(probe, 'Reactive')
        eventual_text = re.compile(rf'reactive calls = \d+, length = 13, mode = {mode}, disabled = false, max = 0, width = 280')
        eventually(lambda: any(eventual_text.fullmatch(item['name']) for item in tree(probe)),
                   f'{label}: mode readout did not update')
        if mode == 'Hidden':
            wait_reveal(probe, 0)
            wait_masked(probe, 'Reactive')
        elif mode == 'Visible':
            wait_reveal(probe, 0)
            wait_plain(probe, 'Reactive', 'Reactive seed')
        else:
            wait_reveal(probe, 1, 'Show password')
            wait_masked(probe, 'Reactive')

    # Programmatic writes update the editor without calling change.
    calls = int(re.search(r'reactive calls = (\d+)', next(
        item['name'] for item in tree(probe) if item['name'].startswith('reactive calls = '))).group(1))
    click_node(probe, 'Set reactive value', BUTTON)
    wait_text(probe, f'reactive calls = {calls}, length = 12, mode = Peek, disabled = false, max = 0, width = 280')
    click_node(probe, 'Clear reactive', BUTTON)
    wait_text(probe, f'reactive calls = {calls}, length = 0, mode = Peek, disabled = false, max = 0, width = 280')
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 0)

    # Disabling the live setting removes editability and reveal.
    click_node(probe, 'Disable reactive', BUTTON)
    eventually(lambda: node(probe, 'Reactive')['enabled'] is False, 'reactive field did not disable')
    wait_reveal(probe, 0)
    click_node(probe, 'Enable reactive', BUTTON)
    eventually(lambda: node(probe, 'Reactive')['enabled'] is True, 'reactive field did not enable')
    click_node(probe, 'Set reactive value', BUTTON)
    click_node(probe, 'Max 4', BUTTON)
    wait_text(probe, f'reactive calls = {calls}, length = 12, mode = Peek, disabled = false, max = 4, width = 280')
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    assert masked(node(probe, 'Reactive'))
    # Clear programmatically (no change), then prove input stops contributing
    # change callbacks after the dynamically shortened limit is reached.
    click_node(probe, 'Clear reactive', BUTTON)
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    wait_reveal(probe, 0)
    type_text(probe, '123456')
    wait_text(probe, f'reactive calls = {calls + 4}, length = 4, mode = Peek, disabled = false, max = 4, width = 280')
    wait_masked(probe, 'Reactive')
    click_node(probe, 'Unlimited', BUTTON)
    click_node(probe, 'Reactive', dx=20)
    wait_focus(probe, 'Reactive')
    type_text(probe, '78')
    eventually(lambda: any(item['name'].startswith(f'reactive calls = ') and ', length = 6, mode = Peek, disabled = false, max = 0, width = 280' in item['name'] for item in tree(probe)),
               'Unlimited did not accept further input')
    probe.capture('extended-end')
    probe.snapshot('extended-end')


def one_case(case, out):
    errors = out / f'{case}.log'
    with errors.open('w', encoding='utf-8') as log:
        with specimen(executable(), CASES[case], out, log) as probe:
            probe.capture(f'{case}-initial')
            probe.snapshot(f'{case}-initial')
            check_initial(probe, case)
            check_core(probe, case)
            if case == 'light':
                check_extended(probe)
    text = errors.read_text(encoding='utf-8', errors='replace')
    assert 'panicked at' not in text, text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'password-box')
    parser.add_argument('--case', action='append', choices=tuple(CASES),
                        help='run only this appearance (repeatable; default: all)')
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for case in args.case or tuple(CASES):
        print(f'--- {case}', flush=True)
        one_case(case, args.out)
    print('password_box specimen: ok', flush=True)


if __name__ == '__main__':
    main()
