"""Exercise native UTF-16 selection, masked editing and submission with synthetic data."""

from smoke_windows import click, eventually, helpers, named, post
from specimen_cli import read_tree, run


INITIAL = 'A😀Z'


def wait_editor(probe, value, *, selection=None, submissions=0, focused=True):
    def ready():
        tree = read_tree(probe)
        if tree is None:
            return False
        edits = [node for node in tree if node['role'] == 'ControlType.Edit']
        if len(edits) != 1:
            return False
        editor = edits[0]
        if editor['name'] != 'Sample text' or not editor['enabled']:
            return False
        if focused and not editor['focused']:
            return False
        if value is None:
            protection = editor['protected']
            if not (editor['password'] and protection and protection['value_empty']
                    and protection['text_empty'] and editor['value'] is None):
                return False
        elif editor['password'] or editor['value'] != value or editor['readonly'] is not False:
            return False
        if selection and not named(tree, f'Selection (UTF-16): {selection}', 'Text'):
            return False
        receipt = f'Submissions: {submissions}' + (' (matches editor)' if submissions else '')
        return editor if named(tree, receipt, 'Text') else False

    mode = 'protected' if value is None else 'plain'
    return eventually(ready, f'expected one {mode} editor, selection={selection}, '
                             f'submissions={submissions}, require focus={focused}')


def check(probe):
    editor = wait_editor(probe, INITIAL, focused=False)
    x, y, width, height = editor['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    middle = round(x - ox + width / 2)
    line = round(y - oy + height / 2)
    click(probe.hwnd, middle, line)
    wait_editor(probe, INITIAL)
    probe.key(0x24)  # Home
    wait_editor(probe, INITIAL, selection='0..0')
    probe.key(0x23)  # End: the astral character occupies two UTF-16 units.
    wait_editor(probe, INITIAL, selection='4..4')

    # Drag across all glyphs. Posted Shift key messages would not set GetKeyState.
    start = round(x - ox + 5 * probe.scale) | (line << 16)
    end = middle | (line << 16)
    post(probe.hwnd, 0x0201, 1, start)
    try:
        post(probe.hwnd, 0x0200, 1, end)
    finally:
        post(probe.hwnd, 0x0202, 0, end)
    wait_editor(probe, INITIAL, selection='0..4')
    probe.snapshot('selection')

    probe.key(0x71)  # F2: the specimen changes masked; the library transfers focus/range.
    wait_editor(probe, None)
    probe.snapshot('masked')
    probe.type_text('xy')  # Replacement, not insertion, proves the new host got the range.
    wait_editor(probe, None, selection='2..2')
    probe.key(0x0D)
    wait_editor(probe, None, submissions=1, focused=False)
    probe.snapshot('submitted')
    # Enter may blur the native editor. F2 is scoped to the focused field.
    click(probe.hwnd, middle, line)
    wait_editor(probe, None, submissions=1)
    probe.key(0x71)
    wait_editor(probe, 'xy', submissions=1)
    probe.snapshot('revealed')


if __name__ == '__main__':
    run('text_input', check)
