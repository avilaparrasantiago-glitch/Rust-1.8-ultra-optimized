import sys, os, time, struct, urllib.request, pathlib, re, concurrent.futures
sys.path.insert(0,str(pathlib.Path("FONTS EXTRAS/tests").resolve()))
import protocol47 as p
from t31_affinity import main_thread_mask

def metrics(port):
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/metrics", timeout=4) as r:
        return {k: int(v) for k,v in (row.split() for row in r.read().decode().splitlines())}

def requests(c):
    for _ in range(60):
        c.send(0x14, p.string("/ti") + bytes([0]))
        c.until(0x3a)

for label,exe in (("base","target/t31-baseline/artifacts/debug/syrust.exe"), ("T3.1","target/debug/syrust.exe")):
    p.BINARY=pathlib.Path(exe).resolve()
    with p.server(worlds=["arena"],started=main_thread_mask) as (port, m):
        clients=[p.Client(port,2) for _ in range(4)]
        for i,c in enumerate(clients):
            c.login("Bot"+str(i))
            c.confirm_pos()
        time.sleep(1)
        before=metrics(m)
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            list(pool.map(requests, clients))
        after=metrics(m)
        diff={k:v-before[k] for k,v in after.items()}
        count=diff["coral_tick_seconds_count"]
        bound=next(k for k,v in diff.items() if "bucket" in k and v>=0.99*count)
        print(label, count, bound, "overruns",diff["coral_tick_overruns_total"],"overflow",diff["coral_queue_overflows_total"],"wire bytes",diff["coral_wire_bytes_total"],flush=True)
        for c in clients: c.s.close()

