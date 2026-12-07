"""Exercise the standalone AutoSuggestBox specimen.

The specimen reproduces the two examples of the WinUI Gallery AutoSuggestBox
page: the basic cats field and the search field with its details pane. The
probe checks filtering, the keyboard highlight, choosing with Enter, Escape,
query submission by Enter and by the query button, and the UIA structure.
"""

import argparse
import subprocess
import sys
import time
from pathlib import Path

from smoke_windows import (
    Automation,
    Probe,
    ROOT,
    capture,
    close_app,
    eventually,
    helpers,
    named,
)

BASIC = 'Type a cat breed'
SEARCH = 'Type a control name'
SUBMIT = 'Submit query'
DETAIL = 'A control that responds to user input.'


def executable() -> Path:
    name = 'auto_suggest_box.exe' if sys.platform.startswith('win') else 'auto_suggest_box'
    return ROOT / 'target' / 'debug' / name


def launch(errors):
    app = subprocess.Popen([str(executable())], stdout=subprocess.DEVNULL, stderr=errors)
    hwnd = None
    for _ in range(200):
        if app.poll() is not None:
            raise AssertionError(f'the specimen exited with {app.returncode}')
        try:
            hwnd = helpers.find_window(app.pid)
            break
        except RuntimeError:
            time.sleep(0.05)
    if hwnd is None:
        app.kill()
        raise AssertionError('the specimen never showed a window')
    time.sleep(0.8)
    return app, hwnd


def session(out: Path, name: str, body):
    with (out / f'{name}-stderr.txt').open('w', encoding='utf-8') as errors:
        app, hwnd = launch(errors)
        automation = Automation(hwnd, errors)
        probe = Probe(hwnd, out, automation)
        try:
            body(probe, hwnd)
        finally:
            try:
                automation.close()
            finally:
                close_app(app, hwnd)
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
    capture(hwnd).save(probe.out / 'light.png')
    focus(probe, BASIC)
    capture(hwnd).save(probe.out / 'focused.png')
    probe.type_text('bri')
    eventually(lambda: {'British Longhair', 'British Shorthair'} <= set(rows(probe)),
               'typing did not filter the cat suggestions')
    capture(hwnd).save(probe.out / 'basic-open.png')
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


def run(out: Path):
    out.mkdir(parents=True, exist_ok=True)
    session(out, 'run', basic_and_search)
    session(out, 'query', query_button)
    print('auto_suggest_box specimen: ok')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'auto-suggest')
    arguments = parser.parse_args()
    run(arguments.out)


if __name__ == '__main__':
    main()
