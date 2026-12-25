"""Exercise the RichEditBox structured math editing specimen without system input.

Uses posted window messages, PrintWindow and UI Automation only. Never moves the
desktop cursor or sends foreground input. Drives the `--probe` fixture with
posted clicks, keys and text and reads the fixture status lines back. The
geometry lines come from the layout tree the editor rendered, not from screen
pixels; screenshots are kept as evidence under the output directory.

The real-clipboard Ctrl+C / Ctrl+X regression runs only when the clipboard is
already empty. A nonempty clipboard is skipped and left untouched, because its
image, file, rich-text and private formats cannot all be reconstructed.
"""

from __future__ import annotations

import argparse
import ctypes as c
from ctypes import wintypes as w
import re
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'windows'))

from smoke_windows import capture, click, eventually as _eventually, helpers, named, specimen


def eventually(check, description, timeout=20):
    """More than the helper's five seconds: a debug build lays math out slowly."""
    return _eventually(check, description, timeout)


def tree(probe):
    for attempt in range(30):
        try:
            return probe.automation.request('tree')
        except (AssertionError, TimeoutError, OSError):
            if attempt == 29:
                raise
            time.sleep(0.08)


def one(probe, name, role=None):
    for _ in range(25):
        rows = named(tree(probe), name, role)
        if len(rows) == 1:
            return rows[0]
        time.sleep(0.08)
    raise AssertionError(f'{name!r} ({role}) appears {len(rows)} times, expected 1')


def centre(probe, node):
    left, top, width, height = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left - ox + width / 2), round(top - oy + height / 2)


def press(probe, name, role='Button'):
    # UIA invokes the button wherever layout put it: growing a formula can
    # move the row of commands below the visible client area.
    probe.automation.request('invoke ' + name)
    time.sleep(0.15)


def point(probe, node, dx, dy):
    left, top, _, _ = node['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return round(left - ox + dx), round(top - oy + dy)


def pane_for(probe, edit_name='Probe editor'):
    """The RichEditBox Pane that holds the 1px wide Edit UIA reports."""
    edit = one(probe, edit_name, 'Edit')
    ex, ey, ew, eh = edit['bounds']
    rows = [n for n in tree(probe) if n['role'] == 'ControlType.Pane' and n['bounds'][2] > 200
            and n['bounds'][0] <= ex and n['bounds'][1] <= ey
            and n['bounds'][0] + n['bounds'][2] >= ex
            and n['bounds'][1] + n['bounds'][3] >= ey]
    rows.sort(key=lambda n: n['bounds'][2] * n['bounds'][3])
    assert rows, f'no Pane holds the Edit {edit_name!r}'
    return rows[0]


def pane_rect(probe, edit_name='Probe editor'):
    node = pane_for(probe, edit_name)
    ox, oy = helpers.client_origin(probe.hwnd)
    x, y, w, h = node['bounds']
    return x - ox, y - oy, w, h


def status(probe, prefix):
    rows = [n['name'] for n in tree(probe) if (n.get('name') or '').startswith(prefix)]
    assert len(rows) == 1, f'expected one status starting {prefix!r}, got {rows!r}'
    return rows[0][len(prefix):].strip()


def wait_status(probe, prefix, expected, description):
    eventually(lambda: status(probe, prefix) == expected,
               f'{description}: {prefix!r} is {status(probe, prefix)!r}, expected {expected!r}')
    return expected


# The rich editor content box inside the field Pane: the 1 DIP field border
# plus the RichEditBox content padding (left 10, top 5).
PANE_INSET = (0.0, 0.0)  # DIPs: the Pane's bounds are the editor's content origin


def geom(probe):
    text = status(probe, 'probe geom:')
    m = re.match(r'origin=(-?[\d.]+),(-?[\d.]+) size=(-?[\d.]+),(-?[\d.]+) baseline=(-?[\d.]+) stops=(.*) slots=(.*)$', text)
    assert m, f'geometry line does not parse: {text!r}'
    ox, oy, w, h, baseline = map(float, m.groups()[:5])
    stops = []
    for rec in (m.group(6) or '').split(';'):
        if not rec:
            continue
        parts = rec.split('|')
        assert len(parts) == 7, f'stop record {rec!r}'
        stops.append(dict(label=parts[0], slot=int(parts[1]), cx=float(parts[2]), cy=float(parts[3]),
                          height=float(parts[4]), size=float(parts[5]), left=float(parts[6])))
    slots = []
    for rec in (m.group(7) or '').split(';'):
        if not rec:
            continue
        parts = rec.split('|')
        assert len(parts) == 6, f'slot record {rec!r}'
        slots.append(dict(index=int(parts[0]), steps=parts[1], x=float(parts[2]), y=float(parts[3]),
                          w=float(parts[4]), h=float(parts[5])))
    return dict(ox=ox, oy=oy, w=w, h=h, baseline=baseline, stops=stops, slots=slots)


def find_stop(g, label=None, offset=None, word=None):
    out = []
    for stop in g['stops']:
        head, _, off = stop['label'].rpartition('@')
        if head.startswith('[') and head.endswith(']'):
            head = head[1:-1]
        units = [part.strip() for part in head.split(',')] if head else []
        if label is not None and head != label:
            continue
        if word is not None and word not in head:
            continue
        if offset is not None and int(off) != offset:
            continue
        out.append(stop)
    assert out, f"no stop label={label!r} word={word!r} offset={offset} in {[s['label'] for s in g['stops']]}"
    return out[0]


def click_stop(probe, stop, edit_name='Probe editor'):
    px, py, _, _ = pane_rect(probe, edit_name)
    scale = probe.scale
    x = round(px + (PANE_INSET[0] + stop['cx']) * scale)
    y = round(py + (PANE_INSET[1] + stop['cy']) * scale)
    click(probe.hwnd, x, y)
    time.sleep(0.3)


def caret(probe):
    text = status(probe, 'probe caret:')
    if text == 'none':
        return None
    m = re.match(r'pos=(\d+) anchor=(.*?) head=(.*?) collapsed=(true|false) editing=(true|false)$', text, re.I)
    assert m, f'caret line does not parse: {text!r}'
    return dict(pos=int(m.group(1)), anchor=m.group(2), head=m.group(3),
                collapsed=m.group(4).lower() == 'true', editing=m.group(5).lower() == 'true')


def latex(probe):
    return status(probe, 'probe latex:')


def plain(probe):
    return status(probe, 'probe plain:')


def stored_input(probe):
    return status(probe, 'probe input:')


def load_fixture(probe, button):
    press(probe, button)
    eventually(lambda: status(probe, 'probe geom:').startswith('origin=')
               and status(probe, 'probe caret:') == 'none',
               f'{button} did not load a formula with a geometry map')
    return geom(probe)


VK = dict(left=0x25, up=0x26, right=0x27, down=0x28, back=0x08, delete=0x2E,
          home=0x24, end=0x23, tab=0x09, enter=0x0D, esc=0x1B,
          a=0x41, c=0x43, x=0x58)


def key(probe, name):
    probe.key(VK[name])
    time.sleep(0.18)


def chord(probe, name, *modifiers):
    """Post a shortcut with modifier state on the specimen's UI thread.

    NSH reads held modifiers through GetKeyState, which posted key messages
    do not change. Attach only this probe thread's input state to the target
    while setting the state, restore it after the posted key is processed,
    then detach. No physical or foreground input is sent.
    """
    user32 = c.windll.user32
    kernel32 = c.windll.kernel32
    modifier_keys = dict(ctrl=0x11, shift=0x10, alt=0x12)
    assert set(modifiers) <= modifier_keys.keys(), modifiers
    target = user32.GetWindowThreadProcessId(probe.hwnd, None)
    current = kernel32.GetCurrentThreadId()
    user32.GetKeyboardState.argtypes = (c.c_void_p,)
    user32.SetKeyboardState.argtypes = (c.c_void_p,)
    state = (c.c_ubyte * 256)()
    assert user32.AttachThreadInput(current, target, True), c.get_last_error()
    try:
        assert user32.GetKeyboardState(state), c.get_last_error()
        saved = bytes(state)
        for modifier in modifiers:
            state[modifier_keys[modifier]] |= 0x80
        assert user32.SetKeyboardState(state), c.get_last_error()
        try:
            probe.key(VK[name])
            time.sleep(0.25)
        finally:
            restore = (c.c_ubyte * 256).from_buffer_copy(saved)
            assert user32.SetKeyboardState(restore), c.get_last_error()
    finally:
        assert user32.AttachThreadInput(current, target, False), c.get_last_error()
    time.sleep(0.18)


CF_UNICODETEXT = 13
GMEM_MOVEABLE = 0x0002

# Dedicated handles retain GetLastError for the enumeration checks.
_CLIPBOARD_USER32 = c.WinDLL('user32', use_last_error=True)
_CLIPBOARD_KERNEL32 = c.WinDLL('kernel32', use_last_error=True)
_CLIPBOARD_USER32.OpenClipboard.argtypes = (w.HWND,)
_CLIPBOARD_USER32.OpenClipboard.restype = w.BOOL
_CLIPBOARD_USER32.CloseClipboard.argtypes = ()
_CLIPBOARD_USER32.CloseClipboard.restype = w.BOOL
_CLIPBOARD_USER32.EmptyClipboard.argtypes = ()
_CLIPBOARD_USER32.EmptyClipboard.restype = w.BOOL
_CLIPBOARD_USER32.EnumClipboardFormats.argtypes = (w.UINT,)
_CLIPBOARD_USER32.EnumClipboardFormats.restype = w.UINT
_CLIPBOARD_USER32.GetClipboardData.argtypes = (w.UINT,)
_CLIPBOARD_USER32.GetClipboardData.restype = c.c_void_p
_CLIPBOARD_USER32.SetClipboardData.argtypes = (w.UINT, c.c_void_p)
_CLIPBOARD_USER32.SetClipboardData.restype = c.c_void_p
_CLIPBOARD_USER32.GetClipboardSequenceNumber.argtypes = ()
_CLIPBOARD_USER32.GetClipboardSequenceNumber.restype = w.DWORD
_CLIPBOARD_KERNEL32.GlobalAlloc.argtypes = (w.UINT, c.c_size_t)
_CLIPBOARD_KERNEL32.GlobalAlloc.restype = c.c_void_p
_CLIPBOARD_KERNEL32.GlobalLock.argtypes = (c.c_void_p,)
_CLIPBOARD_KERNEL32.GlobalLock.restype = c.c_void_p
_CLIPBOARD_KERNEL32.GlobalUnlock.argtypes = (c.c_void_p,)
_CLIPBOARD_KERNEL32.GlobalUnlock.restype = w.BOOL
_CLIPBOARD_KERNEL32.GlobalSize.argtypes = (c.c_void_p,)
_CLIPBOARD_KERNEL32.GlobalSize.restype = c.c_size_t
_CLIPBOARD_KERNEL32.GlobalFree.argtypes = (c.c_void_p,)
_CLIPBOARD_KERNEL32.GlobalFree.restype = c.c_void_p


def _open_clipboard():
    for _ in range(20):
        if _CLIPBOARD_USER32.OpenClipboard(None):
            return True
        time.sleep(0.025)
    return False


def _clipboard_text_locked():
    handle = _CLIPBOARD_USER32.GetClipboardData(CF_UNICODETEXT)
    if not handle:
        return None
    pointer = _CLIPBOARD_KERNEL32.GlobalLock(handle)
    assert pointer, 'GlobalLock failed'
    try:
        raw = c.string_at(pointer, _CLIPBOARD_KERNEL32.GlobalSize(handle))
    finally:
        _CLIPBOARD_KERNEL32.GlobalUnlock(handle)
    return raw.decode('utf-16-le', errors='replace').split('\0', 1)[0]


def clipboard_text():
    assert _open_clipboard(), 'OpenClipboard failed'
    try:
        return _clipboard_text_locked()
    finally:
        assert _CLIPBOARD_USER32.CloseClipboard(), 'CloseClipboard failed'


def clipboard_sequence():
    return int(_CLIPBOARD_USER32.GetClipboardSequenceNumber())


def _set_clipboard_text_locked(text):
    data = (text + '\0').encode('utf-16-le')
    handle = _CLIPBOARD_KERNEL32.GlobalAlloc(GMEM_MOVEABLE, len(data))
    assert handle, 'GlobalAlloc failed'
    pointer = _CLIPBOARD_KERNEL32.GlobalLock(handle)
    if not pointer:
        _CLIPBOARD_KERNEL32.GlobalFree(handle)
        raise AssertionError('GlobalLock failed')
    try:
        c.memmove(pointer, data, len(data))
    finally:
        _CLIPBOARD_KERNEL32.GlobalUnlock(handle)
    if not _CLIPBOARD_USER32.SetClipboardData(CF_UNICODETEXT, handle):
        error = c.get_last_error()
        _CLIPBOARD_KERNEL32.GlobalFree(handle)
        raise OSError(error, 'SetClipboardData failed')


def clipboard_seed_if_empty(text):
    """Seed text only when the clipboard already has no formats.

    Enumeration and the first write run under the same OpenClipboard lock.
    A nonempty clipboard is never cleared: image, file, rich-text and private
    formats cannot all be reconstructed, so those cases must be skipped.
    """
    if not _open_clipboard():
        return False, 'the clipboard is busy and could not be opened'
    try:
        c.set_last_error(0)
        if _CLIPBOARD_USER32.EnumClipboardFormats(0):
            return False, 'the clipboard is not empty'
        error = c.get_last_error()
        if error:
            return False, f'could not enumerate clipboard formats (Win32 {error})'
        assert _CLIPBOARD_USER32.EmptyClipboard(), 'EmptyClipboard failed on an empty clipboard'
        _set_clipboard_text_locked(text)
        return True, ''
    finally:
        assert _CLIPBOARD_USER32.CloseClipboard(), 'CloseClipboard failed'


def restore_empty_if_owned(expected_text, expected_sequence):
    """Clear the seeded clipboard only if no other writer has changed it."""
    if not _open_clipboard():
        print('warning: clipboard busy at cleanup; leaving its contents untouched', flush=True)
        return False
    try:
        unchanged = (clipboard_sequence() == expected_sequence
                     and _clipboard_text_locked() == expected_text)
        if not unchanged:
            print('warning: clipboard changed during the test; leaving the new contents untouched', flush=True)
            return False
        assert _CLIPBOARD_USER32.EmptyClipboard(), 'EmptyClipboard failed while restoring the original empty clipboard'
        return True
    finally:
        assert _CLIPBOARD_USER32.CloseClipboard(), 'CloseClipboard failed'


def type_text(probe, text):
    probe.type_text(text)
    time.sleep(0.4)


def wait_latex(probe, expected, label):
    eventually(lambda: latex(probe) == expected,
               f'{label}: latex is {latex(probe)!r}, expected {expected!r}')


def wait_head(probe, predicate, label):
    def reached():
        c = caret(probe)
        return c is not None and predicate(c['head'])
    eventually(reached, f'{label}: caret is {status(probe, "probe caret:")!r}')
    return caret(probe)


def enter(probe, stop, label):
    click_stop(probe, stop)
    wait_head(probe, lambda head: head == stop['label'], label)
    print(label, status(probe, 'probe caret:'), flush=True)


def matrix_cells(g):
    out = set()
    for stop in g['stops']:
        found = re.search(r'Cell \{ row: (\d+), column: (\d+) \}', stop['label'])
        if found:
            out.add((int(found.group(1)), int(found.group(2))))
    return out


def check_basic(probe, out):
    g = load_fixture(probe, 'Probe fraction')
    original = r'\frac{a}{b}'
    wait_latex(probe, original, 'fraction fixture')
    stop = find_stop(g, word='Numerator', offset=1)
    enter(probe, stop, 'fraction caret')
    capture(probe.hwnd, output_size=None).save(out / 'caret-fraction.png')
    type_text(probe, 'c')
    wait_latex(probe, r'\frac{ac}{b}', 'typing in the numerator')
    wait_head(probe, lambda head: head == '[Numerator]@2', 'typing moves the caret')
    capture(probe.hwnd, output_size=None).save(out / 'edited-fraction.png')
    press(probe, 'Probe undo')
    wait_latex(probe, original, 'undo one structured edit')
    press(probe, 'Probe redo')
    wait_latex(probe, r'\frac{ac}{b}', 'redo one structured edit')
    press(probe, 'Probe undo')
    wait_latex(probe, original, 'undo again')
    print('ok: hit test, typing, undo and redo', flush=True)


def check_nested_and_root(probe, out):
    g = load_fixture(probe, 'Probe nested')
    original = r'\frac{a+\frac{b}{c}}{d}'
    wait_latex(probe, original, 'nested fixture')
    nested = [s for s in g['stops'] if s['label'].count('Numerator') >= 2 and s['label'].endswith('@0')]
    assert nested, 'the nested numerator has no caret stop'
    enter(probe, nested[0], 'deepest numerator')
    type_text(probe, 'z')
    wait_latex(probe, r'\frac{a+\frac{zb}{c}}{d}', 'typing in the inner numerator')
    press(probe, 'Probe undo')
    wait_latex(probe, original, 'undo nested edit')
    g = load_fixture(probe, 'Probe root')
    original = r'\sqrt{x^{2}+y^{2}}'
    wait_latex(probe, original, 'root fixture')
    assert any('Radicand' in s['label'] for s in g['stops']), 'the radicand has no stop'
    enter(probe, find_stop(g, word='Radicand', offset=1), 'radicand')
    type_text(probe, 'z')
    eventually(lambda: latex(probe) != original and 'z' in latex(probe), 'typing in the radicand')
    print('radicand after typing z:', latex(probe), flush=True)
    press(probe, 'Probe undo')
    wait_latex(probe, original, 'undo radical edit')
    print('ok: nested slot hit testing and radicand editing', flush=True)


def check_keyboard(probe):
    g = load_fixture(probe, 'Probe fraction')
    enter(probe, find_stop(g, word='Numerator', offset=1), 'keyboard start')
    key(probe, 'down')
    wait_head(probe, lambda head: head.startswith('[Denominator]'), 'Down to denominator')
    key(probe, 'up')
    wait_head(probe, lambda head: head.startswith('[Numerator]'), 'Up to numerator')
    key(probe, 'back')
    wait_latex(probe, r'\frac{}{b}', 'Backspace in numerator')
    press(probe, 'Probe undo')
    wait_latex(probe, r'\frac{a}{b}', 'undo Backspace')
    g = load_fixture(probe, 'Probe x')
    enter(probe, find_stop(g, label='', offset=1), 'end of x')
    press(probe, 'Probe cmd sup')
    wait_latex(probe, 'x^{}', 'superscript command')
    wait_head(probe, lambda head: head.startswith('[Superscript]'), 'superscript command places caret')
    # A toolbar click takes focus, so click the newly placed caret stop to return to the editor.
    enter(probe, find_stop(geom(probe), word='Superscript', offset=0), 'new superscript')
    type_text(probe, '2')
    wait_latex(probe, 'x^{2}', 'type into the new superscript')
    press(probe, 'Probe undo')
    wait_latex(probe, 'x^{}', 'undo typed superscript')
    print('ok: vertical keys, Backspace, and command-built superscript', flush=True)


def check_owned_keys(probe):
    # The host's NodeSelection only draws the inner caret. Delete at the end of
    # a formula has no structured result; falling through would delete the node.
    g = load_fixture(probe, 'Probe sum')
    wait_latex(probe, 'a+b', 'sum fixture')
    # The final stop's centre is half a DIP beyond the glyph run's right edge;
    # click the right half of `b` so the geometry hit test places offset 3.
    end = dict(find_stop(g, label='', offset=3))
    end['cx'] -= 2.0
    enter(probe, end, 'end of a+b')
    before = stored_input(probe)
    key(probe, 'delete')
    time.sleep(0.25)
    assert latex(probe) == 'a+b', 'Delete at the root end deleted the whole formula'
    assert stored_input(probe) == before, 'Delete at the root end changed the stored input'
    c = caret(probe)
    assert c and c['editing'] and c['collapsed'] and c['head'] == '[]@3', c
    chord(probe, 'delete', 'ctrl')
    time.sleep(0.25)
    assert latex(probe) == 'a+b', 'Ctrl+Delete at the root end deleted the whole formula'
    assert stored_input(probe) == before, 'Ctrl+Delete at the root end changed the stored input'
    c = caret(probe)
    assert c and c['editing'] and c['collapsed'] and c['head'] == '[]@3', c
    # The caret is still live: typing after both no-ops appends to this formula.
    type_text(probe, 'c')
    # `b` and `c` stay one adjacent Text node, so LaTeX joins them as `bc`.
    wait_latex(probe, 'a+bc', 'typing after the consumed Delete keys')
    print('ok: root-end Delete and Ctrl+Delete stay with the formula', flush=True)

    # Ctrl+C / Ctrl+X with no internal selection must neither copy nor cut the
    # formula through the host node selection. Only enter this real-clipboard
    # case when the original clipboard is empty. A nonempty clipboard is
    # skipped without calling EmptyClipboard or SetClipboardData: Windows
    # formats include image, file, rich text and private data that this probe
    # cannot reconstruct faithfully.
    sentinel = 'rich-edit-math-editor-probe'
    seeded, reason = clipboard_seed_if_empty(sentinel)
    if not seeded:
        print(f'skip: native collapsed Copy/Cut clipboard case ({reason}); original clipboard untouched', flush=True)
        return
    owned_text = sentinel
    owned_sequence = clipboard_sequence()
    assert owned_sequence, 'clipboard sequence number is unavailable'
    try:
        g = load_fixture(probe, 'Probe fraction')
        original = r'\frac{a}{b}'
        # Offset 0's tiny numerator boundary is not a reliable pointer target;
        # enter the right edge, then move left to the same collapsed caret.
        enter(probe, find_stop(g, word='Numerator', offset=1), 'fraction numerator end')
        key(probe, 'left')
        c = wait_head(probe, lambda head: head == '[Numerator]@0', 'numerator start')
        assert c['editing'] and c['collapsed'], c
        before = stored_input(probe)
        chord(probe, 'c', 'ctrl')
        assert latex(probe) == original, 'Ctrl+C with a collapsed caret changed the formula'
        assert stored_input(probe) == before, 'Ctrl+C with a collapsed caret changed stored input'
        assert clipboard_text() == sentinel, 'Ctrl+C with a collapsed caret replaced the clipboard'
        assert clipboard_sequence() == owned_sequence, 'Ctrl+C with a collapsed caret touched the clipboard'
        chord(probe, 'x', 'ctrl')
        time.sleep(0.25)
        assert latex(probe) == original, 'Ctrl+X with a collapsed caret cut the whole formula'
        assert stored_input(probe) == before, 'Ctrl+X with a collapsed caret changed stored input'
        assert clipboard_text() == sentinel, 'Ctrl+X with a collapsed caret replaced the clipboard'
        assert clipboard_sequence() == owned_sequence, 'Ctrl+X with a collapsed caret touched the clipboard'
        c = caret(probe)
        assert c and c['editing'] and c['collapsed'] and c['head'] == '[Numerator]@0', c
        # Positive control: the posted chord reaches the real shortcut handler.
        chord(probe, 'right', 'shift')
        wait_head(probe, lambda head: head == '[Numerator]@1', 'Shift+Right selects a')
        c = caret(probe)
        assert c and not c['collapsed'], c
        chord(probe, 'c', 'ctrl')
        eventually(lambda: clipboard_text() == '$a$', 'Ctrl+C copies only the selected character')
        # From this point cleanup owns the copied text, not the sentinel.
        owned_text = '$a$'
        copied_sequence = clipboard_sequence()
        assert copied_sequence != owned_sequence, 'the positive copy did not change the clipboard sequence'
        owned_sequence = copied_sequence
        assert latex(probe) == original, 'copying an internal selection changed the formula'
        print('ok: collapsed Copy and Cut keep the formula and clipboard', flush=True)
    finally:
        if restore_empty_if_owned(owned_text, owned_sequence):
            print('ok: clipboard case restored the originally empty clipboard', flush=True)


def check_matrix(probe):
    g = load_fixture(probe, 'Probe matrix')
    before = latex(probe)
    assert matrix_cells(g) == {(0, 0), (0, 1), (1, 0), (1, 1)}, matrix_cells(g)
    capture(probe.hwnd, output_size=None).save(probe.out / 'matrix-before.png')
    enter(probe, find_stop(g, word='Cell { row: 0, column: 0 }', offset=0), 'matrix cell 0,0')
    type_text(probe, 'x')
    eventually(lambda: latex(probe) != before, 'typing into the first matrix cell changes the matrix')
    changed = latex(probe)
    assert 'x' in changed, changed
    key(probe, 'tab')
    wait_head(probe, lambda head: 'row: 0, column: 1' in head, 'Tab to the next cell')
    type_text(probe, 'y')
    eventually(lambda: latex(probe) != changed and 'y' in latex(probe), 'typing into the second cell')
    g = geom(probe)
    press(probe, 'Probe add row')
    eventually(lambda: max(r for r, _ in matrix_cells(geom(probe))) == 2, 'Add row grows the matrix')
    press(probe, 'Probe delete row')
    eventually(lambda: max(r for r, _ in matrix_cells(geom(probe))) == 1, 'Delete row removes the last row')
    press(probe, 'Probe add column')
    eventually(lambda: max(c for _, c in matrix_cells(geom(probe))) == 2, 'Add column grows the matrix')
    press(probe, 'Probe delete column')
    eventually(lambda: max(c for _, c in matrix_cells(geom(probe))) == 1, 'Delete column removes the last column')
    assert matrix_cells(geom(probe)) == {(0, 0), (0, 1), (1, 0), (1, 1)}
    print('ok: matrix cells, Tab, add/delete row and column', flush=True)


def saved_count(probe):
    m = re.search(r'saved=(\d+)', status(probe, 'probe flags:'))
    assert m, 'saved count is missing from the probe flags'
    return int(m.group(1))


def check_release_and_persistence(probe, out):
    g = load_fixture(probe, 'Probe fraction')
    original = r'\frac{a}{b}'
    enter(probe, find_stop(g, word='Numerator', offset=1), 'before release')
    assert stored_input(probe) == r'latex|\frac{a}{b}', 'the fixture keeps its LaTeX input'
    press(probe, 'Probe release')
    eventually(lambda: stored_input(probe) == 'unicodemath|a/b', 'explicit release stores UnicodeMath input')
    assert latex(probe) == original, 'the canonical structure is unchanged by release'
    print('released input:', stored_input(probe), 'canonical:', latex(probe), flush=True)
    capture(probe.hwnd, output_size=None).save(out / 'released-fraction.png')
    press(probe, 'Probe save')
    eventually(lambda: saved_count(probe) > 0, 'save stores the released formula')
    first_save = saved_count(probe)
    press(probe, 'Probe undo')
    wait_latex(probe, original, 'undo release')
    eventually(lambda: stored_input(probe) == r'latex|\frac{a}{b}', 'undo restores the stored LaTeX input')
    print('after release undo:', caret(probe), flush=True)
    capture(probe.hwnd, output_size=None).save(out / 'after-release-undo.png')
    enter(probe, find_stop(geom(probe), word='Numerator', offset=1), 'edit after release undo')
    type_text(probe, 'c')
    edited = r'\frac{ac}{b}'
    wait_latex(probe, edited, 'edit before restore')
    eventually(lambda: stored_input(probe) == r'latex|\frac{ac}{b}', 'undo restores the format and editing keeps it')
    press(probe, 'Probe restore')
    wait_latex(probe, original, 'restore returns to the saved released formula')
    eventually(lambda: stored_input(probe) == 'unicodemath|a/b', 'restore returns to the saved input and format')
    enter(probe, find_stop(geom(probe), word='Numerator', offset=1), 'edit after save')
    type_text(probe, 'c')
    wait_latex(probe, edited, 'edit after save')
    press(probe, 'Probe save')
    eventually(lambda: saved_count(probe) > first_save, 'second save stores the edited formula')
    enter(probe, find_stop(geom(probe), word='Numerator', offset=2), 'edit after second save')
    type_text(probe, 'z')
    wait_latex(probe, r'\frac{acz}{b}', 'edit after second save')
    press(probe, 'Probe restore')
    wait_latex(probe, edited, 'restore returns to the edited formula')
    print('after final restore:', stored_input(probe), flush=True)
    eventually(lambda: stored_input(probe) == 'unicodemath|(a c)/b', 'restore keeps the edited input and format')
    print('ok: explicit release, undo, save and restore', flush=True)


def check_protection_and_modes(probe):
    g = load_fixture(probe, 'Probe fraction')
    original = r'\frac{a}{b}'
    stop = find_stop(g, word='Numerator', offset=1)
    press(probe, 'Probe readonly')
    eventually(lambda: 'readonly=true' in status(probe, 'probe flags:'), 'readonly is set')
    click_stop(probe, stop)
    time.sleep(0.25)
    assert caret(probe) is None, 'readonly must not place a structured caret'
    type_text(probe, 'q')
    assert latex(probe) == original, 'readonly must not change the formula'
    press(probe, 'Probe editable')
    eventually(lambda: 'readonly=false' in status(probe, 'probe flags:'), 'readonly is cleared')
    enter(probe, stop, 'editable again')
    press(probe, 'Probe disable')
    eventually(lambda: 'disabled=true' in status(probe, 'probe flags:'), 'disabled is set')
    click_stop(probe, stop)
    time.sleep(0.25)
    assert caret(probe) is None, 'disabled must not place a structured caret'
    type_text(probe, 'q')
    assert latex(probe) == original, 'disabled must not change the formula'
    press(probe, 'Probe enable')
    eventually(lambda: 'disabled=false' in status(probe, 'probe flags:'), 'disabled is cleared')
    press(probe, 'Probe mathonly')
    eventually(lambda: status(probe, 'probe mode:') == 'mathonly', 'MathOnly mode is reported')
    eventually(lambda: status(probe, 'probe geom:') == 'none', 'a real mode switch clears the formula')
    assert plain(probe) == '', 'a real mode switch clears the document text'
    g = load_fixture(probe, 'Probe root')
    wait_latex(probe, r'\sqrt{x^{2}+y^{2}}', 'MathOnly fixture')
    assert any('Radicand' in s['label'] for s in g['stops']), 'MathOnly formulas remain editable'
    press(probe, 'Probe nomath')
    eventually(lambda: status(probe, 'probe mode:') == 'nomath', 'NoMath mode is reported')
    print('ok: readonly, disabled and mode state', flush=True)


def check_mixed_and_mathml(probe, out):
    g = load_fixture(probe, 'Probe mixed')
    mixed = r'$\frac{a}{b}$, so the energy is known.'
    time.sleep(0.6)
    assert plain(probe) == mixed, f'the mixed fixture projection is {plain(probe)!r}, expected {mixed!r}'
    enter(probe, find_stop(g, word='Numerator', offset=1), 'mixed formula numerator')
    type_text(probe, 'c')
    wait_latex(probe, r'\frac{ac}{b}', 'mixed formula edit')
    edited = r'$\frac{ac}{b}$, so the energy is known.'
    eventually(lambda: plain(probe) == edited, 'editing the formula cannot flatten the surrounding text')
    capture(probe.hwnd, output_size=None).save(out / 'mixed-formula-edit.png')
    key(probe, 'esc')
    wait_head(probe, lambda head: head == '[]@1', 'Escape leaves the numerator for the root slot')
    assert caret(probe)['editing'], 'leaving a nested slot keeps the structured caret'
    key(probe, 'esc')
    eventually(lambda: caret(probe) is None, 'Escape exits the formula')
    type_text(probe, ' It holds.')
    typed = r'$\frac{ac}{b}$ It holds., so the energy is known.'
    eventually(lambda: plain(probe) == typed, 'typing after Escape lands in the outer text')
    enter(probe, find_stop(geom(probe), word='Denominator', offset=1), 'reenter mixed formula')
    type_text(probe, 'z')
    wait_latex(probe, r'\frac{ac}{bz}', 'reenter and edit the denominator')
    reentered = r'$\frac{ac}{bz}$ It holds., so the energy is known.'
    eventually(lambda: plain(probe) == reentered, 'the outer text survives a second formula edit')
    key(probe, 'esc')
    wait_head(probe, lambda head: head == '[]@1', 'Escape leaves the reentered denominator for the root slot')
    assert caret(probe)['editing'], 'the denominator Escape stays in the formula'
    key(probe, 'esc')
    eventually(lambda: caret(probe) is None, 'Escape exits the reentered formula from the root slot')
    capture(probe.hwnd, output_size=None).save(out / 'mixed-text-reentered.png')
    print('ok: mixed text, focus handoff, reenter formula, and surrounding text intact', flush=True)

    # GetMathML/SetMathML are math-only calls. A real switch clears the mixed
    # prose, so install the replacement fixture after entering MathOnly mode.
    press(probe, 'Probe mathonly')
    eventually(lambda: status(probe, 'probe mode:') == 'mathonly', 'MathOnly before SetMathML')
    eventually(lambda: status(probe, 'probe geom:') == 'none', 'MathOnly clears the mixed prose')
    g = load_fixture(probe, 'Probe fraction')
    enter(probe, find_stop(g, word='Numerator', offset=1), 'before replacing with MathML')
    press(probe, 'Probe set mathml')
    eventually(lambda: caret(probe) is None, 'SetMathML invalidates the old structured caret')
    eventually(lambda: latex(probe) == r'x^{2}+y^{2}', 'SetMathML installs the new formula')
    eventually(lambda: stored_input(probe).startswith('mathml|<math'), 'SetMathML keeps its original input and format')
    g = geom(probe)
    assert any('Superscript' in s['label'] for s in g['stops']), 'the new formula has structured stops'
    enter(probe, find_stop(g, word='Superscript', offset=1), 'edit the formula installed by SetMathML')
    type_text(probe, '3')
    # The click placed the caret after the existing exponent 2, so the typed
    # digit appends there and does not overwrite the imported child.
    wait_latex(probe, r'x^{23}+y^{2}', 'editing the new MathML formula')
    assert 'b' not in latex(probe), 'the replaced formula cannot return through editing'
    press(probe, 'Probe undo')
    wait_latex(probe, r'x^{2}+y^{2}', 'undo keeps the installed formula, not the old one')
    print('ok: SetMathML clears the inner caret and the new formula is editable', flush=True)


def check_all(probe, out):
    check_basic(probe, out)
    check_nested_and_root(probe, out)
    check_keyboard(probe)
    check_owned_keys(probe)
    check_matrix(probe)
    check_release_and_persistence(probe, out)
    check_protection_and_modes(probe)
    check_mixed_and_mathml(probe, out)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--exe', default=str(ROOT / 'target' / 'debug' / 'rich_edit_math_editor.exe'))
    parser.add_argument('--out', default=str(ROOT / 'target' / 'rich-edit-math-editor-probe'))
    args = parser.parse_args()
    exe = Path(args.exe).resolve()
    assert exe.is_file(), f'missing executable: {exe}'
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    log = (out / 'app.log').open('w', encoding='utf-8')
    with log:
        with specimen(exe, ['--probe'], out, log) as probe:
            image = capture(probe.hwnd, output_size=None)
            image.save(out / 'probe.png')
            check_all(probe, out)
            print('ok: structured math editing', flush=True)


if __name__ == '__main__':
    main()
