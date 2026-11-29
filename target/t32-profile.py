from pathlib import Path
import ctypes as ct,sys,subprocess as sp,time,concurrent.futures,threading
from ctypes import wintypes as wt
root=Path.cwd()
sys.path.insert(0,str(root/"FONTS EXTRAS/tests"))
import protocol47 as p
def start(proc):
    base=wt.HMODULE();size=wt.DWORD()
    assert ct.windll.psapi.EnumProcessModules(wt.HANDLE(int(proc._handle)),ct.byref(base),ct.sizeof(base),ct.byref(size))
    (root/"target/t32-profile-base").write_text(str(base.value))
    args=[root/"target/coral-tools/profiler/bin/flamegraph.exe","-o",root/"target/t32-net.svg","-p",str(proc.pid)]
    trace.append(sp.Popen(args))
trace=[]
with p.server(worlds=["arena"],started=start) as (port,metrics):
    clients=[p.Client(port,2) for _ in range(8)]
    for i,c in enumerate(clients):
        c.login(f"Trace{i}");c.confirm_pos()
    def run(c):
        for _ in range(100):
            c.send(0x14,p.string("/ti")+b"\0");c.until(0x3a)
    with concurrent.futures.ThreadPoolExecutor(8) as pool:list(pool.map(run,clients))
    for c in clients:c.s.close()
try:sys.exit(trace[0].wait(20))
except sp.TimeoutExpired:
    trace[0].terminate();trace[0].wait();raise
