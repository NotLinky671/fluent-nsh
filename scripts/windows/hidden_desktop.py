"""Private desktop and process launching for no-focus Windows probes.

A window on a hidden desktop can never become the interactive desktop's
foreground window, so posted mouse input that reaches NSH's SetFocus cannot
take the user's keyboard focus. The specimen and its UI Automation helper both
run on that desktop; all handles, pipes and PrintWindow keep working across it.
"""

import atexit
import ctypes as c
from ctypes import wintypes as w
import io
import msvcrt
import os
import subprocess

_state = None
_k32 = c.WinDLL('kernel32', use_last_error=True)

_k32.CreateProcessW.argtypes = [
    w.LPCWSTR, w.LPWSTR, c.c_void_p, c.c_void_p, w.BOOL, w.DWORD,
    c.c_void_p, w.LPCWSTR, c.c_void_p, c.c_void_p,
]
_k32.CreateProcessW.restype = w.BOOL
_k32.CreateFileW.argtypes = [
    w.LPCWSTR, w.DWORD, w.DWORD, c.c_void_p, w.DWORD, w.DWORD, w.HANDLE,
]
_k32.CreateFileW.restype = w.HANDLE
_k32.CreatePipe.argtypes = [c.POINTER(w.HANDLE), c.POINTER(w.HANDLE), c.c_void_p, w.DWORD]
_k32.CreatePipe.restype = w.BOOL
_k32.DuplicateHandle.argtypes = [
    w.HANDLE, w.HANDLE, w.HANDLE, c.POINTER(w.HANDLE), w.DWORD, w.BOOL, w.DWORD,
]
_k32.DuplicateHandle.restype = w.BOOL
_k32.GetCurrentProcess.argtypes = []
_k32.GetCurrentProcess.restype = w.HANDLE
_k32.SetHandleInformation.argtypes = [w.HANDLE, w.DWORD, w.DWORD]
_k32.SetHandleInformation.restype = w.BOOL
_k32.CloseHandle.argtypes = [w.HANDLE]
_k32.CloseHandle.restype = w.BOOL
_k32.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
_k32.WaitForSingleObject.restype = w.DWORD
_k32.GetExitCodeProcess.argtypes = [w.HANDLE, c.POINTER(w.DWORD)]
_k32.GetExitCodeProcess.restype = w.BOOL
_k32.TerminateProcess.argtypes = [w.HANDLE, w.UINT]
_k32.TerminateProcess.restype = w.BOOL

_INVALID_HANDLE = w.HANDLE(-1).value
_INHERIT = 1
_WAIT_TIMEOUT = 0x102


class _StartupInfo(c.Structure):
    _fields_ = [
        ('cb', w.DWORD), ('lpReserved', w.LPWSTR), ('lpDesktop', w.LPWSTR),
        ('lpTitle', w.LPWSTR), ('dwX', w.DWORD), ('dwY', w.DWORD),
        ('dwXSize', w.DWORD), ('dwYSize', w.DWORD),
        ('dwXCountChars', w.DWORD), ('dwYCountChars', w.DWORD),
        ('dwFillAttribute', w.DWORD), ('dwFlags', w.DWORD),
        ('wShowWindow', w.WORD), ('cbReserved2', w.WORD),
        ('lpReserved2', c.c_void_p), ('hStdInput', w.HANDLE),
        ('hStdOutput', w.HANDLE), ('hStdError', w.HANDLE),
    ]


class _ProcessInfo(c.Structure):
    _fields_ = [
        ('hProcess', w.HANDLE), ('hThread', w.HANDLE),
        ('dwProcessId', w.DWORD), ('dwThreadId', w.DWORD),
    ]


def enable():
    """Create the private desktop once and return its handle."""
    global _state
    if _state is None:
        user32 = c.WinDLL('user32', use_last_error=True)
        create = user32.CreateDesktopW
        create.argtypes = [w.LPCWSTR, w.LPCWSTR, c.c_void_p, w.DWORD, w.DWORD, c.c_void_p]
        create.restype = w.HANDLE
        close = user32.CloseDesktop
        close.argtypes = [w.HANDLE]
        close.restype = w.BOOL
        name = f'FluentSmoke-{os.getpid()}'
        handle = create(name, None, None, 0, 0x000F01FF, None)
        if not handle:
            raise c.WinError(c.get_last_error())
        _state = (handle, name)
        atexit.register(lambda: close(handle))
    return _state[0]


def active():
    return _state is not None


def handle():
    return _state[0] if _state is not None else None


class Process:
    """The subset of Popen the probes use, backed by a Win32 process handle."""

    def __init__(self, pid, process, thread, stdin=None, stdout=None, stderr=None):
        self.pid = pid
        self._handle = process
        self.returncode = None
        self.stdin = stdin
        self.stdout = stdout
        self.stderr = stderr
        _k32.CloseHandle(thread)

    def poll(self):
        if self.returncode is None:
            status = _k32.WaitForSingleObject(self._handle, 0)
            if status == 0:
                self.returncode = self._exit_code()
            elif status != _WAIT_TIMEOUT:
                raise c.WinError(c.get_last_error())
        return self.returncode

    def _exit_code(self):
        code = w.DWORD()
        if not _k32.GetExitCodeProcess(self._handle, c.byref(code)):
            raise c.WinError(c.get_last_error())
        return code.value

    def wait(self, timeout=None):
        if self.returncode is None:
            milliseconds = 0xFFFFFFFF if timeout is None else max(0, int(timeout * 1000))
            status = _k32.WaitForSingleObject(self._handle, milliseconds)
            if status == _WAIT_TIMEOUT:
                raise subprocess.TimeoutExpired('desktop process', timeout)
            if status != 0:
                raise c.WinError(c.get_last_error())
            self.returncode = self._exit_code()
        return self.returncode

    def terminate(self):
        _k32.TerminateProcess(self._handle, 1)

    kill = terminate

    def __del__(self):
        handle = getattr(self, '_handle', None)
        if handle:
            _k32.CloseHandle(handle)
            self._handle = None


def _nul_handle(write):
    access = 0x40000000 if write else 0x80000000
    handle = _k32.CreateFileW('NUL', access, 3, None, 3, 0, None)
    if handle == _INVALID_HANDLE or not handle:
        raise c.WinError(c.get_last_error())
    if not _k32.SetHandleInformation(handle, _INHERIT, _INHERIT):
        raise c.WinError(c.get_last_error())
    return handle


def _file_handle(stream):
    source = w.HANDLE(msvcrt.get_osfhandle(stream.fileno()))
    duplicate = w.HANDLE()
    if not _k32.DuplicateHandle(
        _k32.GetCurrentProcess(), source, _k32.GetCurrentProcess(),
        c.byref(duplicate), 0, True, 2,
    ):
        raise c.WinError(c.get_last_error())
    return duplicate


def _pipe_handles(child_reads):
    read_end, write_end = w.HANDLE(), w.HANDLE()
    if not _k32.CreatePipe(c.byref(read_end), c.byref(write_end), None, 0):
        raise c.WinError(c.get_last_error())
    child, parent = (read_end, write_end) if child_reads else (write_end, read_end)
    if not _k32.SetHandleInformation(child, _INHERIT, _INHERIT):
        _k32.CloseHandle(read_end)
        _k32.CloseHandle(write_end)
        raise c.WinError(c.get_last_error())
    return child, parent


def _text_writer(handle):
    raw = os.fdopen(msvcrt.open_osfhandle(int(handle.value if isinstance(handle, c.c_void_p) else handle), 0), 'wb', 0)
    return io.TextIOWrapper(raw, encoding='utf-8', newline='\n', write_through=True)


def _text_reader(handle):
    raw = os.fdopen(msvcrt.open_osfhandle(int(handle.value if isinstance(handle, c.c_void_p) else handle), os.O_RDONLY), 'rb', 0)
    return io.TextIOWrapper(io.BufferedReader(raw), encoding='utf-8')


def _prepare(stream, *, child_reads):
    """Return (child handle, parent handle or None, wrapper or None)."""
    if stream == subprocess.PIPE:
        child, parent = _pipe_handles(child_reads)
        wrapper = _text_writer(parent) if child_reads else _text_reader(parent)
        return child, wrapper
    if stream is None or stream == subprocess.DEVNULL:
        return _nul_handle(not child_reads), None
    return _file_handle(stream), None


def spawn(command, *, stdin=None, stdout=None, stderr=None):
    """Start command on the hidden desktop with Popen-like file arguments."""
    assert _state is not None, 'enable() the hidden desktop first'
    child_in, wrapper_in = _prepare(stdin, child_reads=True)
    child_out, wrapper_out = _prepare(stdout, child_reads=False)
    child_err, wrapper_err = _prepare(stderr, child_reads=False)
    handles = [child_in, child_out, child_err]
    try:
        startup = _StartupInfo()
        startup.cb = c.sizeof(_StartupInfo)
        startup.lpDesktop = _state[1]
        startup.dwFlags = 0x100  # STARTF_USESTDHANDLES
        startup.hStdInput, startup.hStdOutput, startup.hStdError = handles
        info = _ProcessInfo()
        line = c.create_unicode_buffer(subprocess.list2cmdline([str(arg) for arg in command]))
        if not _k32.CreateProcessW(
            None, line, None, None, True,
            getattr(subprocess, 'CREATE_NO_WINDOW', 0), None, None,
            c.byref(startup), c.byref(info),
        ):
            raise c.WinError(c.get_last_error())
    except BaseException:
        for handle in handles:
            _k32.CloseHandle(handle)
        for wrapper in (wrapper_in, wrapper_out, wrapper_err):
            if wrapper is not None:
                wrapper.close()
        raise
    for handle in handles:
        _k32.CloseHandle(handle)
    return Process(info.dwProcessId, info.hProcess, info.hThread,
                   wrapper_in, wrapper_out, wrapper_err)
