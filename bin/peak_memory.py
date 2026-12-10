"""Run a command, print its peak memory: `peak_memory.py label cmd args...`.

Linux: peak resident set from getrusage. Windows: peak working set and peak commit charge.
"""
import subprocess
import sys


def windows(handle):
    import ctypes
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (name, ctypes.c_size_t)
            for name in ("peak_ws", "ws", "qpp", "qp", "qpnp", "qnp", "pagefile", "peak_pagefile")
        ]

    c = Counters()
    c.cb = ctypes.sizeof(c)
    get = ctypes.WinDLL("psapi").GetProcessMemoryInfo
    get.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD]
    if not get(int(handle), ctypes.byref(c), c.cb):
        raise OSError("GetProcessMemoryInfo failed")
    return c.peak_ws / 1048576, c.peak_pagefile / 1048576


def main():
    label, cmd = sys.argv[1], sys.argv[2:]
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL)
    p.wait()
    if p.returncode != 0:
        sys.exit(f"{cmd} exited {p.returncode}")
    if sys.platform == "win32":
        rss, commit = windows(p._handle)
        print(f"ALK_MEM {label} peak_rss_mib {rss:.2f} peak_commit_mib {commit:.2f}")
    else:
        import resource

        rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024
        print(f"ALK_MEM {label} peak_rss_mib {rss:.2f}")


main()
