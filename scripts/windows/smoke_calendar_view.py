"""Optional desktop check for the Gallery CalendarView. Uses UIA only."""
from datetime import date, timedelta

from smoke_windows import eventually, named
from specimen_cli import read_tree, run, save_frame


def check(probe):
    """Check all six weeks, column alignment and the five Gallery settings."""
    first = date.today().replace(day=1)
    start = first - timedelta(days=first.isoweekday() % 7)
    names = [(start + timedelta(days=i)).isoformat() for i in range(42)]
    months = 'January February March April May June July August September October November December'.split()
    title = f'{months[first.month - 1]} {first.year}'
    settings = ['IsGroupLabelVisible', 'IsOutOfScopeEnabled', 'SelectionMode',
                'CalendarIdentifier', 'Language']

    def ready():
        tree = read_tree(probe) or []
        return all(named(tree, name) for name in [title, *settings, *names])

    eventually(ready, 'CalendarView or settings did not mount')
    tree = read_tree(probe)
    cells = []
    for name in names:
        node, = named(tree, name, 'Button')
        x, y, width, height = node['bounds']
        assert width > 0 and height > 0, name
        cells.append((x, y))
    for i, (x, y) in enumerate(cells):
        assert abs(x - cells[i % 7][0]) <= 1, names[i]
        assert abs(y - cells[i // 7 * 7][1]) <= 1, names[i]
        if i % 7:
            assert x > cells[i - 1][0], names[i]
        if i >= 7:
            assert y > cells[i - 7][1], names[i]
    assert named(tree, settings[0])[0]['bounds'][0] > cells[6][0]
    save_frame(probe, 'calendar-view')


if __name__ == '__main__':
    run('calendar_view', check)
