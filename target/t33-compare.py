import sys,os,time,pathlib,urllib.request,subprocess,socket,concurrent.futures,ctypes as ct
from ctypes import wintypes as wt
root=pathlib.Path.cwd()
sys.path.insert(0,str(root/"FONTS EXTRAS/tests"))
import protocol47 as p
def values(port):
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/metrics") as r:
        return {k:int(v) for k,v in (line.split() for line in r.read().decode().splitlines())}
def world_allocs():
    port=int(pathlib.Path(os.environ["T32_ALLOC_PORT"]).read_text())
    with socket.create_connection(("127.0.0.1",port)) as s:return int(s.makefile("rb").readline())
def load(c,n):
    for _ in range(n):
        c.send(0x16,b"\x01")
        c.until(0x37)
def affinity(proc):
    k=ct.WinDLL("kernel32",use_last_error=True)
    class Entry(ct.Structure):
        _fields_=[(n,wt.DWORD) for n in ("size","usage","tid","pid","a","b","c")]
    class Group(ct.Structure):
        _fields_=[("mask",ct.c_size_t),("group",wt.WORD),("reserved",wt.WORD*3)]
    k.CreateToolhelp32Snapshot.restype=wt.HANDLE
    k.OpenThread.restype=wt.HANDLE
    snap=wt.HANDLE(k.CreateToolhelp32Snapshot(4,0));e=Entry();e.size=ct.sizeof(e)
    masks={}
    try:
        ok=k.Thread32First(snap,ct.byref(e))
        while ok:
            if e.pid==proc.pid:
                h=wt.HANDLE(k.OpenThread(0x0800,False,e.tid))
                if h:
                    group=Group();name=wt.LPWSTR()
                    if k.GetThreadDescription(h,ct.byref(name))==0 and name:
                        if name.value.startswith("net-") and k.GetThreadGroupAffinity(h,ct.byref(group)):masks[name.value]=hex(group.mask)
                        k.LocalFree(ct.cast(name,wt.HANDLE))
                    k.CloseHandle(h)
            ok=k.Thread32Next(snap,ct.byref(e))
    finally:k.CloseHandle(snap)
    return masks
for label in sys.argv[1:]:
    exe={"base":"target/t33-before.exe","T3.3":"target/debug/syrust.exe","alloc":"target/t32-instrumented/artifacts/debug/t32-alloc-host.exe"}[label]
    p.BINARY=(root/exe).resolve()
    os.environ["T32_ALLOC_PORT"]=str(root/"target/t32-alloc-port.txt")
    procs=[]
    with p.server(worlds=["arena"],started=procs.append) as (port,m):
        clients=[p.Client(port,2) for _ in range(12)]
        for i,c in enumerate(clients):
            c.login("Bot"+str(i));c.confirm_pos()
        with concurrent.futures.ThreadPoolExecutor(len(clients)) as pool:
            list(pool.map(lambda c:load(c,10),clients))
            print(label,"affinity",affinity(procs[0]),flush=True)
            counts=values(m)
            a=world_allocs() if label=="alloc" else 0
            begin=time.perf_counter()
            list(pool.map(lambda c:load(c,300),clients))
            elapsed=time.perf_counter()-begin
            a=world_allocs()-a if label=="alloc" else 0
            after=values(m)
            d={k:v-counts[k] for k,v in after.items()}
            count=d["coral_tick_seconds_count"]
            p99=next(k for k,v in d.items() if "bucket" in k and v>=count*.99)
            print(label,round(elapsed,2),"s",count,"ticks",p99,"overruns",d["coral_tick_overruns_total"],"overflow",d["coral_queue_overflows_total"],"workers",[v for k,v in after.items() if "io_connections" in k],"world allocations",a if label=="alloc" else "unmeasured",flush=True)
        for c in clients:c.s.close()
        if label!="alloc":
            os.environ["SYRUST_BENCH_ADDRESS"]=f"127.0.0.1:{port}"
            subprocess.run([root/"target/t32-criterion.exe","--bench","--sample-size","30","--warm-up-time","1","--measurement-time","3","--noplot"],check=True)

