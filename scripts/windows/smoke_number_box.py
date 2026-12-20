"""Exercise the standalone NumberBox specimen with native input and UIA.

The specimen is the NumberBox component on its own: no navigation, no copy.
`--probe` swaps the Gallery page for a deterministic fixture with ten fields:
inline spin buttons, an expression field, a page-validated field, compact
spin buttons, wrapping, disabled, empty (NaN), a field whose caller refuses
every proposal, custom small/large steps, and a field without buttons.

The probe checks the shapes WinUI's NumberBox documents: the UIA range and
text, keyboard and wheel stepping, inline and flyout buttons, typing and
committing, expression evaluation, clamping, validation hand-off, wrapping,
disabled focus and Tab order, and that the three appearances paint.
"""

import argparse
import ctypes
import math
import re
import sys
import time
from contextlib import contextmanager
from pathlib import Path

from smoke_windows import (
    ROOT,
    specimen,
    capture,
    click,
    eventually,
    helpers,
    key as send_key,
    post,
    u,
)
from smoke_session import Automation

SPINNER = 'ControlType.Spinner'
EDIT = 'ControlType.Edit'
BUTTON = 'ControlType.Button'
TEXT = 'ControlType.Text'

# (characters expected in the edit box, range (min, max, value) or None,
#  enabled, inline buttons at rest: 'enabled' | 'disabled' | 'absent')
INITIAL = {
    'Inline': ('50', (0.0, 100.0, 50.0), True, 'enabled'),
    'Expression': ('12', (0.0, 100.0, 12.0), True, 'enabled'),
    'Validation': ('50', (0.0, 100.0, 50.0), True, 'enabled'),
    'Compact': ('50', (0.0, 100.0, 50.0), True, 'absent'),
    'Wrap': ('10', (0.0, 10.0, 10.0), True, 'enabled'),
    'Disabled': ('5', (0.0, 100.0, 5.0), False, 'disabled'),
    'Empty': ('', None, True, 'disabled'),
    'Rejected': ('20', (0.0, 100.0, 20.0), True, 'enabled'),
    'StepSizes': ('10.5', (0.0, 100.0, 10.5), True, 'enabled'),
    'Plain': ('7', (0.0, 100.0, 7.0), True, 'absent'),
}
ORDER = ['Inline', 'Expression', 'Validation', 'Compact', 'Wrap', 'Disabled',
         'Empty', 'Rejected', 'StepSizes', 'Plain']
TABBABLE = [name for name in ORDER if name != 'Disabled']

CASES = {
    'light': ['--probe', '--light'],
    'dark': ['--probe', '--dark'],
    'contrast': ['--probe', '--high-contrast-preview'],
    'reduced': ['--probe', '--light', '--reduced-motion'],
}

TOLERANCE = 2
READOUT = re.compile(r'^(?P<name>[A-Za-z]+)\.Value = (?P<value>NaN|-?\d+(?:\.\d+)?);'
                     r' change calls = (?P<calls>\d+)$')

# Keys posted as WM_KEYDOWN / WM_KEYUP.
UP, DOWN = 0x26, 0x28
LEFT, RIGHT = 0x25, 0x27
PAGE_UP, PAGE_DOWN = 0x21, 0x22
HOME, END, DELETE, ENTER, ESCAPE, TAB = 0x24, 0x23, 0x2E, 0x0D, 0x1B, 0x09


def executable() -> Path:
    name = 'number_box.exe' if sys.platform.startswith('win') else 'number_box'
    return ROOT / 'target' / 'debug' / name


def lift(hwnd):
    """Lift a specimen above the harness window that covers the desktop."""
    set_window_pos = ctypes.windll.user32.SetWindowPos
    set_window_pos.argtypes = [
        ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int,
        ctypes.c_int, ctypes.c_int, ctypes.c_uint,
    ]
    set_window_pos(hwnd, -1, 0, 0, 0, 0, 0x0001 | 0x0002)


# How often the desktop took the foreground away in the running case. A task
# switch blurs the field under test (and closes the compact flyout, as WinUI
# does); the case is then started again from a clean specimen.
INTERRUPTED = {"count": 0}


def regain(hwnd):
    """Give the specimen the foreground; a lone Alt tap lifts the lock.

    Windows delivers keyboard focus only to the active window. A task switch
    (Task View, Alt+Tab) in the middle of a case blurs the field under test,
    so the probe takes the foreground back and keeps its own precondition.
    """
    if u.GetForegroundWindow() == hwnd:
        return
    INTERRUPTED["count"] += 1
    lift(hwnd)
    if u.GetForegroundWindow() != hwnd:
        # Windows only lets a background process raise its window after a
        # real input event; a lone Alt tap is the usual unlock.
        u.keybd_event(0x12, 0, 0, 0)
        u.keybd_event(0x12, 0, 2, 0)
        ctypes.windll.user32.SetForegroundWindow(hwnd)
    ctypes.windll.user32.SetFocus(hwnd)


def key(hwnd, code):
    """Post a key press to the specimen, raising it first if it lost focus."""
    regain(hwnd)
    send_key(hwnd, code)


def type_text(probe, text):
    regain(probe.hwnd)
    probe.type_text(text)


@contextmanager
def running_case(out, name, flags):
    log = out / f'{name}.log'
    with log.open('w', encoding='utf-8') as errors:
        with specimen(executable(), flags, out, errors) as probe:
            # A click that activates an inactive window can lose the first press.
            regain(probe.hwnd)
            eventually(lambda: u.GetForegroundWindow() == probe.hwnd, 'NumberBox did not activate')
            INTERRUPTED["count"] = 0
            try:
                yield probe
            finally:
                u.SetCursorPos(2, 2)
    diagnostics = log.read_text(encoding='utf-8', errors='replace')
    assert 'a signal read or written after its owner was disposed' not in diagnostics, log
    assert 'panicked at' not in diagnostics, log


def tree(probe):
    """A fresh UIA tree, retried while focus changes churn the UIA elements.

    A request that takes too long aborts its PowerShell helper. The helper is
    replaced, and the error is passed on so that `poll` keeps trying; only a
    wait decides whether the page ever reached the wanted state.
    """
    last = None
    for _ in range(3):
        try:
            return probe.automation.request('tree', timeout=5)
        except AssertionError as error:
            last = error
            time.sleep(0.05)
        except TimeoutError:
            probe.automation = Automation(probe.hwnd, sys.stderr)
            raise
        except RuntimeError as error:
            if 'session closed' not in str(error):
                raise
            probe.automation = Automation(probe.hwnd, sys.stderr)
            raise
    raise last


def poll(probe, predicate, description, timeout=10.0):
    """Repeat a UIA query until it is true or the timeout passes.

    Unlike `eventually`, a query that stalls or hits a transient UIA error
    does not end the wait: the helper is reopened and the query runs again.
    If the desktop took the foreground (a task switch, Task View), the
    specimen is raised again before the query, at most twice a second.
    """
    deadline = time.monotonic() + timeout
    last = None
    next_regain = 0.0
    while time.monotonic() < deadline:
        if u.GetForegroundWindow() != probe.hwnd and time.monotonic() >= next_regain:
            regain(probe.hwnd)
            next_regain = time.monotonic() + 0.5
        try:
            result = predicate()
        except (AssertionError, TimeoutError, RuntimeError) as error:
            last = error
        else:
            if result:
                return result
        time.sleep(0.025)
    raise AssertionError(description + (f' (last error: {last})' if last else ''))


def matching(nodes, name, role):
    return [n for n in nodes if n['name'] == name and n['role'] == role]


def node_from(nodes, name, role):
    found = matching(nodes, name, role)
    assert len(found) == 1, f'{name!r} appears {len(found)} times as {role} in UIA'
    return found[0]


def node(probe, name, role):
    return node_from(tree(probe), name, role)


def readout_from(nodes, name):
    entry = None
    for candidate in nodes:
        match = READOUT.match(candidate['name'])
        if match and candidate['role'] == TEXT and match.group('name') == name:
            entry = (match.group('value'), int(match.group('calls')))
    return entry


def readout(probe, name):
    observed = readout_from(tree(probe), name)
    assert observed is not None, f'no readout for {name!r}'
    return observed


def wait_readout(probe, name, value, calls):
    observed = {}

    def check():
        entry = readout_from(tree(probe), name)
        observed.update(entry=entry)
        return entry == (value, calls)

    try:
        poll(probe, check, f'{name}: waiting for Value = {value}; change calls = {calls}')
    except AssertionError:
        # `eventually` bakes its description before the first poll, so report
        # what the last poll actually saw here, when there is something to say.
        try:
            focused = [n['name'] for n in tree(probe)
                       if n['role'] == EDIT and n['focused']]
        except Exception as error:  # diagnostics must not mask the real failure
            focused = [repr(error)]
        raise AssertionError(
            f'{name}: expected Value = {value}; change calls = {calls}; '
            f'observed {observed.get("entry")!r}; focused edits {focused}; '
            f'foreground {u.GetForegroundWindow() == probe.hwnd}') from None
    return value, calls


def wait_focus(probe, name):
    def check():
        focused = [n['name'] for n in tree(probe)
                   if n['role'] == EDIT and n['focused']]
        return focused == [name]

    poll(probe, check, f'{name} did not become the only focused edit box')


def wait_edit(probe, name, text):
    observed = [None]

    def check():
        edit = node(probe, name, EDIT)
        observed[0] = edit['value']
        return edit['value'] == text

    try:
        poll(probe, check, f'{name}: edit box expected {text!r}')
    except AssertionError:
        raise AssertionError(
            f'{name}: edit box expected {text!r}, observed {observed[0]!r}') from None


def buttons(nodes):
    return [n for n in nodes
            if n['role'] == BUTTON and n['name'] in ('Increase', 'Decrease')]


def center_inside(inner, outer):
    x, y, w, h = inner['bounds']
    ox, oy, ow, oh = outer['bounds']
    return ox <= x + w / 2 <= ox + ow and oy <= y + h / 2 <= oy + oh


def field_buttons(nodes, name):
    spinner = node_from(nodes, name, SPINNER)
    found = {}
    for button in buttons(nodes):
        if center_inside(button, spinner):
            assert button['name'] not in found, f'{name}: duplicate {button["name"]} button'
            found[button['name']] = button
    return found


def popup_buttons(nodes):
    spinners = [node_from(nodes, name, SPINNER) for name in ORDER]
    return [b for b in buttons(nodes)
            if not any(center_inside(b, spinner) for spinner in spinners)]


def wait_popup(probe, count, description):
    """Wait for the flyout's buttons to appear (2) or be gone (0)."""
    poll(probe, lambda: len(popup_buttons(tree(probe))) == count, description, timeout=15)


def click_button(probe, button):
    x, y, w, h = button['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    regain(probe.hwnd)
    click(probe.hwnd, round(x - ox + w / 2), round(y - oy + h / 2))


def click_field(probe, name, dip=60.0):
    x, y, w, h = node(probe, name, SPINNER)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    regain(probe.hwnd)
    click(probe.hwnd, round(x - ox + dip * probe.scale), round(y - oy + h / 2))


def click_plain_area(probe):
    """Click the empty canvas below the fixture, outside every field."""
    x, y, w, h = node(probe, 'Plain', SPINNER)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    regain(probe.hwnd)
    click(probe.hwnd, round(x - ox + 30), round(y - oy + h + 80))


def focus_field(probe, name):
    click_field(probe, name)
    wait_focus(probe, name)


def wheel(probe, name, notches):
    """Roll the wheel over a field's text area. Positive notches go up."""
    x, y, w, h = node(probe, name, SPINNER)['bounds']
    sx = round(x + 80 * probe.scale)
    sy = round(y + h / 2)
    regain(probe.hwnd)
    u.SetCursorPos(sx, sy)
    wparam = ((120 if notches > 0 else -120) & 0xFFFF) << 16
    post(probe.hwnd, 0x020A, wparam, (sy << 16) | (sx & 0xFFFF))


def replace_text(probe, name, text):
    """Replace the whole draft: Home, Delete across the old text, then type."""
    regain(probe.hwnd)
    old = node(probe, name, EDIT)['value']
    key(probe.hwnd, HOME)
    for _ in range(len(old) + 2):
        key(probe.hwnd, DELETE)
    poll(probe, lambda: node(probe, name, EDIT)['value'] == '',
         f'{name}: the edit box did not clear')
    if text:
        type_text(probe, text)
        wait_edit(probe, name, text)


def submit(probe, name, text, key_code=ENTER):
    replace_text(probe, name, text)
    regain(probe.hwnd)
    key(probe.hwnd, key_code)


def range_matches(spinner, expected):
    value = spinner.get('range')
    if expected is None:
        return value is None
    if value is None:
        return False
    return all(math.isclose(value[k], expected[i], abs_tol=1e-9)
               for i, k in enumerate(('minimum', 'maximum', 'value')))


def check_initial(probe):
    nodes = tree(probe)
    scale = probe.scale
    for name, (text, expected_range, enabled, inline) in INITIAL.items():
        spinner = node_from(nodes, name, SPINNER)
        edit = node_from(nodes, name, EDIT)
        expected_shown = {'Inline': '50', 'Expression': '12', 'Validation': '50',
                          'Compact': '50', 'Wrap': '10', 'Disabled': '5', 'Empty': 'NaN',
                          'Rejected': '20', 'StepSizes': '10.5', 'Plain': '7'}[name]
        assert readout_from(nodes, name) == (expected_shown, 0), \
            f'{name}: resting readout {readout_from(nodes, name)}'
        assert edit['value'] == text, f'{name}: resting edit text {edit["value"]!r}'
        assert spinner['enabled'] == enabled and edit['enabled'] == enabled, \
            f'{name}: enabled spinner={spinner["enabled"]} edit={edit["enabled"]}'
        assert range_matches(spinner, expected_range), \
            f'{name}: resting range {spinner.get("range")}'
        # Every field is 400 x 32 DIP, laid out in two equal columns.
        assert abs(spinner['bounds'][2] - 400 * scale) <= TOLERANCE, f'{name}: width {spinner["bounds"]}'
        assert abs(spinner['bounds'][3] - 32 * scale) <= TOLERANCE, f'{name}: height {spinner["bounds"]}'
        found = field_buttons(nodes, name)
        bx, by, bw, bh = spinner['bounds']
        if inline == 'absent':
            assert not found, f'{name}: unexpected inline buttons {list(found)}'
        else:
            assert set(found) == {'Increase', 'Decrease'}, f'{name}: inline buttons {list(found)}'
            wanted = inline == 'enabled'
            for label, button in found.items():
                assert button['enabled'] == wanted, f'{name}: {label} enabled={button["enabled"]}'
                x, y, w, h = button['bounds']
                assert abs(w - 32 * scale) <= TOLERANCE, f'{name}: {label} width {w}'
                assert abs(h - 24 * scale) <= TOLERANCE, f'{name}: {label} height {h}'
                # The buttons sit inside the field, 4 DIP from the right/bottom,
                # under the 1 DIP border: never spilling over the row below.
                assert y >= by, f'{name}: {label} spills above the field {button["bounds"]} vs {spinner["bounds"]}'
                assert y + h <= by + bh, f'{name}: {label} spills below the field {button["bounds"]} vs {spinner["bounds"]}'
                assert x >= bx and x + w <= bx + bw, f'{name}: {label} spills sideways {button["bounds"]}'
                assert abs((y - by) - 5 * scale) <= TOLERANCE, \
                    f'{name}: {label} top inset {y - by} px at scale {scale}'
            up, down = found['Increase']['bounds'], found['Decrease']['bounds']
            assert up[0] < down[0], f'{name}: Increase must be left of Decrease'
            assert abs(down[0] - (up[0] + up[2]) - 4 * scale) <= TOLERANCE, \
                f'{name}: gap between the inline buttons {down[0] - (up[0] + up[2])} px'
            assert abs((bx + bw) - (down[0] + down[2]) - 4 * scale) <= TOLERANCE, \
                f'{name}: Decrease right inset {bx + bw - (down[0] + down[2])} px at scale {scale}'


def assert_focus_order(probe):
    """Tab reaches fields in DOM order; the disabled field is skipped."""
    focus_field(probe, TABBABLE[0])
    for index, name in enumerate(TABBABLE[1:], start=1):
        key(probe.hwnd, TAB)
        if name == 'Compact':
            # Stepping onto the compact field opens its flyout.
            wait_popup(probe, 2, 'Compact: flyout buttons did not appear on focus')
        wait_focus(probe, name)

    # Wrap -> the disabled field is skipped -> Empty.
    focus_field(probe, 'Wrap')
    key(probe.hwnd, TAB)
    wait_focus(probe, 'Empty')
    # Stepping onto Compact opens the flyout, leaving closes it.
    focus_field(probe, 'Compact')
    wait_popup(probe, 2, 'Compact: flyout buttons did not appear on focus')
    key(probe.hwnd, TAB)
    wait_focus(probe, 'Wrap')
    wait_popup(probe, 0, 'Compact: flyout buttons outlived the focus')


def assert_inline_and_wheel(probe):
    name = 'Inline'
    value, calls = 50, 0
    wait_readout(probe, name, str(value), calls)

    # The wheel does nothing until the field has focus.
    wheel(probe, name, 1)
    time.sleep(0.3)
    wait_readout(probe, name, str(value), calls)
    u.SetCursorPos(2, 2)

    focus_field(probe, name)
    for code, shown in ((UP, '51'), (DOWN, '50'), (PAGE_UP, '60'), (PAGE_DOWN, '50')):
        key(probe.hwnd, code)
        calls += 1
        wait_readout(probe, name, shown, calls)

    # Wheel up then down over the focused field: SmallChange on each notch.
    wheel(probe, name, 1)
    calls += 1
    wait_readout(probe, name, '51', calls)
    wheel(probe, name, -1)
    calls += 1
    wait_readout(probe, name, '50', calls)
    u.SetCursorPos(2, 2)

    # The inline buttons step by SmallChange, too.
    found = field_buttons(tree(probe), name)
    click_button(probe, found['Increase'])
    calls += 1
    wait_readout(probe, name, '51', calls)
    found = field_buttons(tree(probe), name)
    click_button(probe, found['Decrease'])
    calls += 1
    wait_readout(probe, name, '50', calls)
    wait_focus(probe, name)  # The buttons must not steal keyboard focus.

    # Typing is a draft; Enter commits it once and reformats the text.
    replace_text(probe, name, '75')
    wait_readout(probe, name, '50', calls)
    key(probe.hwnd, ENTER)
    calls += 1
    wait_readout(probe, name, '75', calls)
    wait_edit(probe, name, '75')
    assert range_matches(node(probe, name, SPINNER), (0.0, 100.0, 75.0))

    # Invalid text is overwritten with the current value: no change call.
    submit(probe, name, 'abc')
    wait_edit(probe, name, '75')
    wait_readout(probe, name, '75', calls)

    # Escape drops the draft and restores the value's text.
    replace_text(probe, name, '99')
    key(probe.hwnd, ESCAPE)
    wait_edit(probe, name, '75')
    wait_readout(probe, name, '75', calls)

    # Leaving the field commits the draft; the click lands on Expression.
    replace_text(probe, name, '88')
    click_field(probe, 'Expression')
    wait_focus(probe, 'Expression')
    calls += 1
    wait_readout(probe, name, '88', calls)
    wait_edit(probe, name, '88')

    # Out-of-range numbers are clamped to the nearer bound.
    focus_field(probe, name)
    submit(probe, name, '200')
    calls += 1
    wait_readout(probe, name, '100', calls)
    wait_edit(probe, name, '100')
    submit(probe, name, '-5')
    calls += 1
    wait_readout(probe, name, '0', calls)
    wait_edit(probe, name, '0')
    submit(probe, name, '1.25')
    calls += 1
    wait_readout(probe, name, '1.25', calls)
    wait_edit(probe, name, '1.25')
    assert range_matches(node(probe, name, SPINNER), (0.0, 100.0, 1.25))


def assert_expression(probe):
    name = 'Expression'
    focus_field(probe, name)
    # Entering a fresh field selects its text, so typing replaces the draft.
    type_text(probe, '2 + 3 * 4')
    wait_edit(probe, name, '2 + 3 * 4')
    key(probe.hwnd, ENTER)
    wait_readout(probe, name, '14', 1)
    wait_edit(probe, name, '14')
    for text, shown, calls in (('2 ^ 3 ^ 2', '64', 2),
                               ('(1 + 2) * 3', '9', 3),
                               ('200', '100', 4),
                               ('1 +', '100', 4),
                               ('10 / 0', 'NaN', 5)):
        submit(probe, name, text)
        wait_readout(probe, name, shown, calls)
    wait_edit(probe, name, '')
    assert node(probe, name, SPINNER).get('range') is None


def assert_validation(probe):
    name = 'Validation'
    focus_field(probe, name)
    # ValidationMode::Disabled hands the number to the page; 150 is refused.
    submit(probe, name, '150')
    wait_readout(probe, name, '50', 1)
    wait_edit(probe, name, '50')
    found = field_buttons(tree(probe), name)
    assert all(b['enabled'] for b in found.values()), 'Validation: buttons should stay enabled'
    # 100 is accepted.
    submit(probe, name, '100')
    wait_readout(probe, name, '100', 2)
    # One more step proposes 101, which the page refuses; both buttons stay on.
    found = field_buttons(tree(probe), name)
    assert found['Increase']['enabled'] and found['Decrease']['enabled']
    click_button(probe, found['Increase'])
    wait_readout(probe, name, '100', 3)
    wait_edit(probe, name, '100')
    found = field_buttons(tree(probe), name)
    assert found['Increase']['enabled'] and found['Decrease']['enabled'], \
        'Validation: both buttons stay enabled under page validation'
    assert range_matches(node(probe, name, SPINNER), (0.0, 100.0, 100.0))


def assert_wrap(probe):
    name = 'Wrap'
    focus_field(probe, name)
    found = field_buttons(tree(probe), name)
    click_button(probe, found['Increase'])  # 10 wraps to 0
    wait_readout(probe, name, '0', 1)
    found = field_buttons(tree(probe), name)
    click_button(probe, found['Decrease'])  # 0 wraps to 10
    wait_readout(probe, name, '10', 2)
    key(probe.hwnd, PAGE_UP)  # 10 + 5 wraps to 0
    wait_readout(probe, name, '0', 3)
    key(probe.hwnd, PAGE_DOWN)  # 0 - 5 wraps to 10
    wait_readout(probe, name, '10', 4)
    key(probe.hwnd, UP)  # 10 + 1 wraps to 0
    wait_readout(probe, name, '0', 5)
    key(probe.hwnd, DOWN)
    wait_readout(probe, name, '10', 6)


def assert_empty(probe):
    name = 'Empty'
    focus_field(probe, name)
    type_text(probe, '8')
    wait_edit(probe, name, '8')
    key(probe.hwnd, ENTER)
    wait_readout(probe, name, '8', 1)
    wait_edit(probe, name, '8')
    found = field_buttons(tree(probe), name)
    assert all(b['enabled'] for b in found.values()), 'Empty: buttons should enable once a number exists'
    assert range_matches(node(probe, name, SPINNER), (0.0, 100.0, 8.0))
    # Clearing the text commits NaN again and disables the buttons.
    replace_text(probe, name, '')
    key(probe.hwnd, ENTER)
    wait_readout(probe, name, 'NaN', 2)
    wait_edit(probe, name, '')
    found = field_buttons(tree(probe), name)
    assert not any(b['enabled'] for b in found.values()), 'Empty: clearing should disable buttons'
    assert node(probe, name, SPINNER).get('range') is None


def assert_steps(probe):
    name = 'StepSizes'
    focus_field(probe, name)
    found = field_buttons(tree(probe), name)
    click_button(probe, found['Increase'])  # 10.5 + 0.5
    wait_readout(probe, name, '11', 1)
    wait_focus(probe, name)
    key(probe.hwnd, PAGE_UP)  # + LargeChange 25
    wait_readout(probe, name, '36', 2)
    key(probe.hwnd, PAGE_DOWN)
    wait_readout(probe, name, '11', 3)
    key(probe.hwnd, UP)  # + SmallChange 0.5
    wait_readout(probe, name, '11.5', 4)
    key(probe.hwnd, DOWN)
    wait_readout(probe, name, '11', 5)


def assert_plain(probe):
    name = 'Plain'
    assert not field_buttons(tree(probe), name), 'Plain: no buttons should be present'
    focus_field(probe, name)
    for code, shown, calls in ((UP, '8', 1), (DOWN, '7', 2),
                               (PAGE_UP, '17', 3), (PAGE_DOWN, '7', 4)):
        key(probe.hwnd, code)
        wait_readout(probe, name, shown, calls)
    wheel(probe, name, 1)
    wait_readout(probe, name, '8', 5)
    wheel(probe, name, -1)
    wait_readout(probe, name, '7', 6)
    u.SetCursorPos(2, 2)


def assert_rejected(probe):
    name = 'Rejected'
    focus_field(probe, name)
    found = field_buttons(tree(probe), name)
    assert all(b['enabled'] for b in found.values())
    click_button(probe, found['Increase'])
    wait_readout(probe, name, '20', 1)
    wait_edit(probe, name, '20')
    found = field_buttons(tree(probe), name)
    assert all(b['enabled'] for b in found.values()), 'Rejected: both buttons stay enabled'
    # Typed proposals follow the same path.
    submit(probe, name, '55')
    wait_readout(probe, name, '20', 2)
    assert range_matches(node(probe, name, SPINNER), (0.0, 100.0, 20.0))


def assert_disabled(probe):
    name = 'Disabled'
    # Clicking the disabled field must not focus its edit box or change anything.
    click_field(probe, name)
    click_plain_area(probe)
    time.sleep(0.3)
    nodes = tree(probe)
    focused = [n['name'] for n in nodes if n['role'] == EDIT and n['focused']]
    assert name not in focused, f'Disabled: the disabled edit box took focus ({focused})'
    assert not node_from(nodes, name, EDIT)['enabled']
    assert readout_from(nodes, name) == ('5', 0)
    assert node_from(nodes, name, EDIT)['value'] == '5'
    # Typing at the disabled field changes nothing.
    type_text(probe, '99')
    time.sleep(0.3)
    nodes = tree(probe)
    assert node_from(nodes, name, EDIT)['value'] == '5', 'Disabled: typing reached the field'
    assert readout_from(nodes, name) == ('5', 0)


def assert_core(probe):
    """Everything that must hold in every appearance."""
    assert_inline_and_wheel(probe)
    # Compact: focusing opens the flyout under the field's right edge.
    focus_field(probe, 'Compact')
    wait_popup(probe, 2, 'Compact: flyout buttons did not appear on focus')
    nodes = tree(probe)
    field = node_from(nodes, 'Compact', SPINNER)
    fx, fy, fw, fh = field['bounds']
    popup = {b['name']: b for b in popup_buttons(nodes)}
    probe.capture('compact-open')
    probe.snapshot('compact-open')
    for label, button in popup.items():
        x, y, w, h = button['bounds']
        assert button['enabled'], f'Compact: {label} is disabled'
        assert abs(w - 36 * probe.scale) <= TOLERANCE, f'Compact: {label} width {w}'
        assert abs(h - 36 * probe.scale) <= TOLERANCE, f'Compact: {label} height {h}'
        # Below the field, beside its right edge. The pair is stacked, so
        # only the top button sits within the 6 DIP gap under the box.
        assert y >= fy + fh, f'Compact: {label} must sit below the field'
        assert x + w <= fx + fw + TOLERANCE and x + w >= fx + fw - 12 * probe.scale, \
            f'Compact: {label} is not beside the right edge'
    top = min(button['bounds'][1] for button in popup.values())
    assert top - (fy + fh) <= 10 * probe.scale, 'Compact: the flyout is far below the field'
    assert abs((popup['Decrease']['bounds'][1] - (popup['Increase']['bounds'][1]
                                                  + popup['Increase']['bounds'][3]))
               - 4 * probe.scale) <= TOLERANCE, 'Compact: flyout buttons need a 4 DIP gap'
    assert abs(popup['Increase']['bounds'][0] - popup['Decrease']['bounds'][0]) <= TOLERANCE

    # The flyout buttons step by SmallChange (0.5) and keep the draft in step.
    click_button(probe, popup['Increase'])
    wait_readout(probe, 'Compact', '50.5', 1)
    wait_focus(probe, 'Compact')
    wait_edit(probe, 'Compact', '50.5')
    nodes = tree(probe)
    popup = {b['name']: b for b in popup_buttons(nodes)}
    assert len(popup) == 2, 'Compact: the flyout closed on its own step'
    click_button(probe, popup['Decrease'])
    wait_readout(probe, 'Compact', '50', 2)
    wait_edit(probe, 'Compact', '50')

    # Arrow keys reach the compact field too.
    key(probe.hwnd, UP)
    wait_readout(probe, 'Compact', '50.5', 3)
    key(probe.hwnd, DOWN)
    wait_readout(probe, 'Compact', '50', 4)

    # Escape drops a draft but leaves the flyout open; a press outside closes it.
    replace_text(probe, 'Compact', '77')
    key(probe.hwnd, ESCAPE)
    wait_edit(probe, 'Compact', '50')
    wait_readout(probe, 'Compact', '50', 4)
    wait_popup(probe, 2, 'Compact: Escape should not close the flyout')
    click_field(probe, 'Wrap')
    wait_focus(probe, 'Wrap')
    wait_popup(probe, 0, 'Compact: pressing outside did not close the flyout')
    wait_readout(probe, 'Compact', '50', 4)


def one_case(case, out):
    with running_case(out, case, CASES[case]) as probe:
        # Start from a clean page and record the resting fixture.
        probe.capture(f'{case}-rest')
        probe.snapshot(f'{case}-rest')
        check_initial(probe)
        assert_focus_order(probe)
        assert_core(probe)
        if case == 'light':
            assert_expression(probe)
            assert_validation(probe)
            assert_wrap(probe)
            assert_empty(probe)
            assert_steps(probe)
            assert_plain(probe)
            assert_rejected(probe)
            assert_disabled(probe)
        probe.capture(f'{case}-end')
        probe.snapshot(f'{case}-end')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'number-box')
    parser.add_argument('--case', action='append', choices=tuple(CASES),
                        help='run only this case (repeat to select multiple; default: all)')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    for case in arguments.case or tuple(CASES):
        print(f'--- {case}', flush=True)
        for attempt in range(1, 4):
            try:
                one_case(case, arguments.out)
                break
            except AssertionError as error:
                if not INTERRUPTED["count"] or attempt == 3:
                    raise
                print(f'{case}: the desktop took the foreground during the case; '
                      f'starting it again ({error})', flush=True)
    print('number_box specimen: ok', flush=True)


if __name__ == '__main__':
    main()
