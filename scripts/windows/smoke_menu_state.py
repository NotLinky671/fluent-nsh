"""Check the three menu triggers against the same callback and dismissal contract."""
import ctypes as c
from ctypes import wintypes as w

from smoke_session import eventually
from smoke_windows import click, helpers, key, named, u
from specimen_cli import read_tree, run


def move_to_bottom(probe, trigger):
    # Leave room for the trigger but not the popup. Use the primary work area,
    # not the host's lower edge: the popup has a separate native window.
    area, window = w.RECT(), w.RECT()
    assert u.SystemParametersInfoW(0x30, 0, c.byref(area), 0)  # SPI_GETWORKAREA
    assert u.GetWindowRect(probe.hwnd, c.byref(window))
    _, top, _, height = trigger['bounds']
    target = area.bottom - height - round(24 * probe.scale)
    assert u.SetWindowPos(probe.hwnd, None, area.left + 32, window.top + target - top,
                          0, 0, 0x0001 | 0x0004)  # NOSIZE | NOZORDER
    return target


def check(probe, case, args):
    """Check menu requests, callback order, both placement directions and hit isolation."""
    expected = 'Events:'

    def tree():
        nodes = read_tree(probe)
        return nodes if nodes and all(n['role'] for n in nodes) else []

    def button(name='Actions'):
        return eventually(lambda: named(tree(), name, 'Button'), f'no {name} button')[0]

    def action(command):
        assert probe.automation.request(f'{command} Actions') is True

    def press(node, fraction=0.5):
        x, y, width, height = node['bounds']
        ox, oy = helpers.client_origin(probe.hwnd)
        click(probe.hwnd, round(x + width * fraction - ox), y + height // 2 - oy)

    def expect(events, *, closed=False):
        nonlocal expected
        expected += ' ' + events

        def observed():
            nodes = tree()
            traces = [n['name'] for n in nodes if n['name'].startswith('Events:')]
            if traces != [expected]:
                assert not traces or expected.startswith(traces[0]), (expected, traces)
                return False
            if not closed:
                return True
            triggers = named(nodes, 'Actions', 'Button')
            return (len(triggers) == 1 and triggers[0]['focused']
                    and triggers[0]['expanded'] == 'Collapsed'
                    and not any(n['role'] in ('ControlType.Menu', 'ControlType.MenuItem') for n in nodes))

        eventually(observed, f'{case}: wrong trace or focus after {expected}')

    def open_menu(above=False):
        _, y, _, height = button()['bounds']
        action('expand')
        samples = []

        def positioned():
            nodes = tree()
            panels = [n for n in nodes if n['role'] == 'ControlType.Menu']
            if not panels:
                return False
            panel, = panels
            _, top, _, h = panel['bounds']
            gap = y - top - h if above else top - y - height
            assert abs(gap - 4 * probe.scale) <= 2, (above, gap, panel)
            first = named(nodes, 'First', 'MenuItem')
            if not first:
                return False
            offset = first[0]['bounds'][1] - top
            samples.append(offset)
            edge = 6 if args.high_contrast_preview else 5
            return (first[0]['focused'] and abs(offset - edge * probe.scale) <= 2
                    and any(n['expanded'] == 'Expanded' for n in named(nodes, 'Actions', 'Button')))

        eventually(positioned, f'{case}: menu did not settle with first item focused')
        print(case, 'above' if above else 'below', 'first row offsets:', samples, flush=True)
        # A flipped menu must travel away from the trigger, not through it.
        # UIA may miss the entire animation; never count that as motion coverage.
        if not args.reduced_motion:
            distance = samples[0] - samples[-1] if above else samples[-1] - samples[0]
            assert distance > 2, f'wrong direction or no entrance captured: {samples}'
        expect('open')

    if case != 'drop-down':
        press(button(), 0.25)
        expect('on press' if case == 'toggle' else 'press')
        action('toggle' if case == 'toggle' else 'invoke')
        expect('off' if case == 'toggle' else 'press')

    # Prove both background controls work before checking the shield and popup.
    behind, outside = button('Behind'), button('Outside')
    for node in (behind, outside):
        press(node)
        expect('background')
    open_menu()
    press(outside)
    expect('close', closed=True)
    open_menu()
    x, y, width, height = behind['bounds']
    first, = eventually(lambda: named(tree(), 'First', 'MenuItem'), 'no first row')
    left, top, w_row, h_row = first['bounds']
    assert left <= x + width / 2 < left + w_row and top <= y + height / 2 < top + h_row
    press(behind)
    expect('pick close', closed=True)

    # A successful UIA call is not an acknowledgement from the app. Reverse
    # as soon as the trigger changes, without waiting for the popup animation.
    for _ in range(2):
        action('expand')
        eventually(lambda: button()['expanded'] == 'Expanded', 'rapid expand not observed')
        action('collapse')
        eventually(lambda: button()['expanded'] == 'Collapsed', 'rapid collapse not observed')
    expect('open close open close', closed=True)
    target = move_to_bottom(probe, button())
    eventually(lambda: abs(button()['bounds'][1] - target) <= 2, 'trigger did not move')
    open_menu(above=True)
    key(probe.hwnd, 0x1B)
    expect('close', closed=True)
    print(case, expected, flush=True)


if __name__ == '__main__':
    run('menu_state', check, cases=('drop-down', 'split', 'toggle'))
