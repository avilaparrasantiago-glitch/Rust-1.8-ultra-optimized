import ctypes as ct
from ctypes import wintypes as wt

def main_thread_mask(proc):
    k=ct.WinDLL("kernel32",use_last_error=True)
    class ThreadEntry(ct.Structure):
        _fields_=[(name,wt.DWORD) for name in ("size","usage","tid","pid","priority","delta","flags")]
    class Group(ct.Structure):
        _fields_=[("mask",ct.c_size_t),("group",wt.WORD),("reserved",wt.WORD*3)]
    k.CreateToolhelp32Snapshot.restype=wt.HANDLE
    k.OpenThread.restype=wt.HANDLE
    snap=k.CreateToolhelp32Snapshot(4,0)
    e=ThreadEntry();e.size=ct.sizeof(e)
    rows=[]
    try:
        ok=k.Thread32First(wt.HANDLE(snap),ct.byref(e))
        while ok:
            if e.pid==proc.pid:
                h=wt.HANDLE(k.OpenThread(0x0800,False,e.tid))
                if h:
                    times=(ct.c_ulonglong*4)()
                    g=Group()
                    if k.GetThreadTimes(h,*(ct.byref(times,8*i) for i in range(4))) and k.GetThreadGroupAffinity(h,ct.byref(g)):
                        rows.append((times[0],e.tid,g.mask))
                    k.CloseHandle(h)
            ok=k.Thread32Next(wt.HANDLE(snap),ct.byref(e))
    finally:
        k.CloseHandle(wt.HANDLE(snap))
    print("main thread affinity mask:",hex(min(rows)[2]),flush=True)
