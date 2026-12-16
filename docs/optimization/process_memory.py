"""Per-process KiB for replay checkpoints. An unavailable counter is reported as None."""
import os
import sys
from pathlib import Path


if os.name == "nt":
    import ctypes
    from ctypes import wintypes

    class _MemoryCounters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (name, ctypes.c_size_t) for name in (
                "peak_working_set", "working_set", "peak_paged", "paged",
                "peak_nonpaged", "nonpaged", "pagefile", "peak_pagefile", "private",
            )
        ]

    _kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    _open = _kernel.OpenProcess
    _open.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    _open.restype = wintypes.HANDLE
    _close = _kernel.CloseHandle
    _close.argtypes = [wintypes.HANDLE]
    _counters = _kernel.K32GetProcessMemoryInfo
    _counters.argtypes = [wintypes.HANDLE, ctypes.POINTER(_MemoryCounters), wintypes.DWORD]

    def _windows_kib(handle):
        values = _MemoryCounters()
        values.cb = ctypes.sizeof(values)
        if handle and _counters(handle, ctypes.byref(values), values.cb):
            return {"workingSet": values.working_set // 1024,
                    "peakWorkingSet": values.peak_working_set // 1024,
                    "private": values.private // 1024}
        return {"workingSet": None, "peakWorkingSet": None, "private": None}


def process_kib(pid):
    if os.name == "nt":
        handle = _open(0x0400 | 0x0010, False, pid)  # query information and read VM
        try:
            return _windows_kib(handle)
        finally:
            if handle:
                _close(handle)
    fields = {}
    status = Path(f"/proc/{pid}/status")
    if status.exists():
        for line in status.read_text().splitlines():
            name, _, value = line.partition(":")
            if name in ("VmRSS", "VmHWM"):
                fields[name] = int(value.split()[0])
    return {"workingSet": fields.get("VmRSS"), "peakWorkingSet": fields.get("VmHWM")}


def wait_peak_kib(process):
    """Reap exactly this child. A Windows process handle preserves its peak after exit."""
    if sys.platform.startswith("linux"):
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        return usage.ru_maxrss
    if os.name == "nt":
        handle = _open(0x0400 | 0x0010, False, process.pid)
        try:
            process.wait()
            return _windows_kib(handle)["peakWorkingSet"]
        finally:
            if handle:
                _close(handle)
    process.wait()
    return None
