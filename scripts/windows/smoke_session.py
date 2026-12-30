"""Deadline and subprocess handling for the line-oriented UI Automation helper."""

from contextlib import contextmanager
from contextvars import ContextVar
import json
from pathlib import Path
from queue import Empty, Queue
import subprocess
import threading
import time

import hidden_desktop


# Keep the existing zero-argument predicates, including nested retries.
_deadline = ContextVar('smoke_deadline', default=float('inf'))


def eventually(check, description, timeout=5, interval=0.025):
    """Poll `check` until it passes, or fail with `description`.

    `interval` is the gap between polls. A check that walks the accessibility
    tree for every attempt needs a wider gap than a cheap predicate: the
    automation server answers from a tree it is rebuilding, and asking hundreds
    of times a second can leave a read slow enough to look like a stale value.
    """
    deadline = min(_deadline.get(), time.monotonic() + timeout)
    token = _deadline.set(deadline)
    try:
        while time.monotonic() < deadline:
            result = check()
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                break
            if result:
                return result
            time.sleep(min(interval, remaining))
        raise AssertionError(description)
    finally:
        _deadline.reset(token)


@contextmanager
def cleanup(action):
    """Retain the original failure if releasing a resource fails as well."""
    try:
        yield
    except BaseException as failure:
        try:
            action()
        except Exception as error:
            if hasattr(failure, 'add_note'):
                failure.add_note(f'Cleanup failed: {error!r}')
            else:
                raise failure from error
        raise
    else:
        action()


class Automation:
    """One serial command stream per window. Only the worker touches the pipes."""

    def __init__(self, hwnd, log):
        self._commands = Queue()
        self._replies = Queue()
        self._worker = threading.Thread(target=self._exchange, daemon=True)
        self._closed = False
        self._log = getattr(log, 'name', 'stderr')
        command = ['powershell.exe', '-NoProfile', '-ExecutionPolicy', 'Bypass',
                   '-File', str(Path(__file__).with_name('read_uia.ps1')),
                   '-WindowHandle', str(hwnd)]
        if hidden_desktop.active():
            self.process = hidden_desktop.spawn(
                command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log)
        else:
            self.process = subprocess.Popen(
                command,
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log,
                encoding='utf-8', bufsize=1,
                creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
            )
        try:
            self._worker.start()
        except BaseException:
            self.process.kill()
            self.process.wait(timeout=5)
            self.process.stdin.close()
            self.process.stdout.close()
            raise

    def _exchange(self):
        try:
            with self.process.stdin as writer, self.process.stdout as reader:
                while (command := self._commands.get()) is not None:
                    writer.write(command + '\n')
                    writer.flush()
                    line = reader.readline()
                    if not line.endswith('\n'):
                        raise EOFError('incomplete reply' if line else 'closed output')
                    self._replies.put(json.loads(line))
        except (OSError, EOFError, ValueError) as error:
            self._replies.put(error)

    # The wait is this call's own `timeout`, not the enclosing `eventually`
    # deadline: `eventually` already stops calling `check` once its deadline
    # passes, so clamping here only shrinks a read that is already in flight,
    # and a shrunk read that gives up desynchronises the pipe and kills the
    # session. A slow read is recoverable; a closed session is not.
    def request(self, command, timeout=20):
        if self._closed:
            raise RuntimeError(f'UI Automation session closed: {command}')
        started = time.monotonic()
        try:
            self._commands.put(command)
            message = self._replies.get(timeout=timeout)
            if isinstance(message, (EOFError, OSError)):
                raise EOFError(f'UI Automation helper disconnected: {command} ({message})') from message
            if isinstance(message, ValueError):
                raise ValueError(f'Invalid UI Automation JSON: {command} ({message})') from message
            if not isinstance(message, dict) or ('result' in message) == ('error' in message):
                raise ValueError(f'Invalid UI Automation reply: {command}')
        except BaseException as error:
            # No request IDs: after an interrupted exchange the stream cannot be reused.
            with cleanup(lambda: self.close(abort=True)):
                if isinstance(error, Empty):
                    elapsed = time.monotonic() - started
                    raise TimeoutError(
                        f'UI Automation timed out: {command[:160]} '
                        f'(pid={self.process.pid}, elapsed={elapsed:.3f}s, log={self._log})'
                    ) from None
                raise
        # A complete UIA error response is retryable during tree changes.
        if 'error' in message:
            raise AssertionError(message['error'])
        return message['result']

    def snapshot(self, output, name):
        tree = self.request('tree')
        (output / (name + '.json')).write_text(
            json.dumps(tree, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
        return tree

    def close(self, *, abort=False):
        if self._closed:
            return
        self._closed = True
        self._commands.put(None)
        try:
            if not abort:
                self.process.wait(timeout=5)
        finally:
            if self.process.poll() is None:
                self.process.kill()
                self.process.wait(timeout=5)
            self._worker.join(timeout=1)
            if self._worker.is_alive():
                raise TimeoutError('UI Automation pipe worker did not stop')
