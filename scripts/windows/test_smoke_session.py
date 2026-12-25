"""Exercise real pipes and child processes without opening a desktop window."""

from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
import unittest
from unittest.mock import patch

from smoke_session import Automation, eventually


HELPER = r'''
import json, sys, time
for line in sys.stdin:
    command = line.strip()
    if command == 'partial':
        print('{"result":', end='')
        time.sleep(4)
    elif command == 'pause':
        print('{"result":true}')
        time.sleep(4)
        continue
    elif command == 'truncated':
        print('{"result":true}', end='')
        sys.exit(0)
    elif command == 'late':
        time.sleep(2)
    elif command == 'exit':
        sys.exit(7)
    elif command == 'bad':
        print('invalid JSON')
        continue
    elif command == 'missing':
        print('{}')
        continue
    elif command == 'stale':
        print('{"error":"stale tree"}')
        continue
    print(json.dumps({'result': command}))
'''


def python_helper(**kwargs):
    return subprocess.Popen([sys.executable, '-u', '-c', HELPER], **kwargs)


class CommunicationTests(unittest.TestCase):
    def start(self):
        process = python_helper(stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding='utf-8')
        self.addCleanup(stop, process)
        with patch('smoke_session.subprocess.Popen', return_value=process):
            client = Automation(0, None)
        self.addCleanup(client.close)
        self.assertEqual(client.request('ready'), 'ready')
        return client

    def assert_closed(self, client):
        self.assertIsNotNone(client.process.returncode)
        self.assertTrue(client.process.stdin.closed and client.process.stdout.closed)
        self.assertFalse(client._worker.is_alive())
        client.close()

    def test_normal_commands_and_retryable_error(self):
        client = self.start()
        with self.assertRaisesRegex(AssertionError, '^stale tree$'):
            client.request('stale')
        self.assertEqual(client.request('tree'), 'tree')
        client.close()
        self.assert_closed(client)

    def test_request_timeout_interrupts_incomplete_line(self):
        client = self.start()
        start = time.monotonic()
        with self.assertRaisesRegex(TimeoutError, rf'partial .*pid={client.process.pid}, elapsed=.*log=stderr'):
            client.request('partial', timeout=0.05)
        self.assertLess(time.monotonic() - start, 1.5)
        self.assert_closed(client)
        with self.assertRaisesRegex(RuntimeError, 'closed'):
            client.request('tree')
        self.assertEqual(self.start().request('fresh'), 'fresh')

    def test_predicate_deadline_does_not_interrupt_inflight_read(self):
        client = self.start()
        start = time.monotonic()
        with self.assertRaisesRegex(AssertionError, 'inner'):
            eventually(lambda: eventually(lambda: client.request('late'), 'inner'),
                       'outer', timeout=0.05)
        self.assertGreaterEqual(time.monotonic() - start, 1.5)
        self.assertEqual(client.request('tree'), 'tree')
        client.close()
        self.assert_closed(client)

    def test_slow_helper_without_outer_deadline(self):
        client = self.start()
        with self.assertRaisesRegex(TimeoutError, 'late'):
            client.request('late', timeout=0.05)
        self.assert_closed(client)

    def test_full_input_pipe_cannot_block_caller(self):
        client = self.start()
        self.assertTrue(client.request('pause'))
        start = time.monotonic()
        with self.assertRaises(TimeoutError):
            client.request('x' * (1024 * 1024), timeout=0.05)
        self.assertLess(time.monotonic() - start, 1.5)
        self.assert_closed(client)

    def test_exit_and_protocol_errors_are_terminal(self):
        for command, error in [('exit', EOFError), ('truncated', EOFError),
                               ('bad', ValueError), ('missing', ValueError)]:
            with self.subTest(command=command):
                client = self.start()
                with self.assertRaisesRegex(error, command):
                    client.request(command)
                self.assert_closed(client)

    def test_late_predicate_is_not_success(self):
        with patch('smoke_session.time.monotonic', side_effect=[0, 0, 2]):
            with self.assertRaisesRegex(AssertionError, 'late predicate'):
                eventually(lambda: True, 'late predicate', timeout=1)
        self.assertTrue(eventually(lambda: True, 'deadline was not restored'))

    def test_worker_start_failure_reaps_helper(self):
        process = python_helper(stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.addCleanup(stop, process)
        with patch('smoke_session.subprocess.Popen', return_value=process), \
                patch('threading.Thread.start', side_effect=RuntimeError('thread failed')):
            with self.assertRaisesRegex(RuntimeError, 'thread failed'):
                Automation(0, None)
        self.assertIsNotNone(process.returncode)
        self.assertTrue(process.stdin.closed and process.stdout.closed)


def stop(process):
    if process.poll() is None:
        process.kill()
    process.wait(timeout=5)
    if process.stdin:
        process.stdin.close()


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe entry points')
class SpecimenTests(unittest.TestCase):
    def test_reused_window_handle_is_not_closed(self):
        import smoke_windows as smoke

        app = python_helper(stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.addCleanup(stop, app)
        self.addCleanup(app.stdout.close)

        def other_owner(hwnd, pid):
            pid._obj.value = app.pid + 1

        with patch.object(smoke.u, 'GetWindowThreadProcessId', other_owner), \
                patch.object(smoke, 'post') as post:
            smoke.close_app(app, 123)
        post.assert_not_called()
        self.assertIsNotNone(app.returncode)

    def test_pilot_cleanup(self):
        import smoke_windows as smoke
        import smoke_button_specimen as button
        import smoke_auto_suggest_box_specimen as suggest

        def render(out, body):
            button.render([], out, 'test', body)

        def session(out, body):
            suggest.session(out, 'test', lambda probe, hwnd: body(probe))

        for run in (render, session):
            for failure in ('none', 'window', 'helper', 'probe', 'assertion', 'close', 'both'):
                with self.subTest(entry=run.__name__, failure=failure), TemporaryDirectory() as tmp:
                    self.check_case(smoke, button, run, Path(tmp), failure)

    def check_case(self, smoke, button, run, out, failure):
        # Only replace the GUI and the commands. Exercise both real child handles.
        popen = subprocess.Popen
        children = []

        def launch(command, **kwargs):
            if children and failure == 'helper':
                raise OSError('helper')
            if not children:
                kwargs['stdin'] = subprocess.PIPE
            program = HELPER if children else 'import sys; sys.stdin.read()'
            child = popen([sys.executable, '-u', '-c', program], **kwargs)
            self.addCleanup(stop, child)
            children.append(child)
            return child

        def body(probe):
            if failure in ('assertion', 'both'):
                raise AssertionError('original assertion')

        close = Automation.close

        def close_helper(client):
            close(client)
            if failure in ('close', 'both'):
                raise OSError('close')

        def owner(hwnd, pid):
            pid._obj.value = children[0].pid

        # The console fixture exits on stdin EOF in place of handling WM_CLOSE.
        with patch('subprocess.Popen', launch), patch.object(Automation, 'close', close_helper), \
                patch.object(smoke.helpers, 'find_window', return_value=123) as window, \
                patch.object(smoke.helpers, 'scale_of', return_value=1) as scale, \
                patch.object(smoke.u, 'GetWindowThreadProcessId', owner), \
                patch.object(smoke, 'post', lambda *args: children[0].stdin.close()), \
                patch.object(button, 'clear_hover'), patch.object(button, 'capture'):
            if failure == 'window':
                window.side_effect = OSError('window')
            if failure == 'probe':
                scale.side_effect = OSError('probe')
            if failure == 'none':
                run(out, body)
            else:
                expected = 'original assertion' if failure in ('assertion', 'both') else failure
                with self.assertRaisesRegex((OSError, AssertionError), expected):
                    run(out, body)
        self.assertEqual(len(children), 1 if failure in ('window', 'helper') else 2)
        for child in children:
            self.assertIsNotNone(child.returncode)
