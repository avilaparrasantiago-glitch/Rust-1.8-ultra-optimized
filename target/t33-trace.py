import os,sys,subprocess as sp,tempfile,pathlib,json,time,socket,ctypes as ct
from concurrent.futures import ThreadPoolExecutor
from ctypes import wintypes as wt
root=pathlib.Path.cwd()
sys.path.insert(0,str(root/"FONTS EXTRAS/tests"))
import protocol47 as p
exe=(root/"target/debug/syrust.exe").resolve()
with tempfile.TemporaryDirectory() as d:
    d=pathlib.Path(d)
    port,m=p.free_port(),p.free_port()
    sp.run([exe,"arena-create",d/"arena.car"],check=True)
    cfg=d/"config.json";cfg.write_text(json.dumps(dict(listen=f"127.0.0.1:{port}",metrics=f"127.0.0.1:{m}",worlds=["arena"],arena_file=str(d/"arena.car"),view_distance=1,data_dir=str(d/"data"))))
    proc=sp.Popen([root/"target/coral-tools/profiler/bin/flamegraph.exe","-F","99","-o",root/"target/t33-room.svg","--",exe,"--config",cfg],cwd=d)
    handle=None;k=ct.windll.kernel32;k.OpenProcess.restype=wt.HANDLE
    try:
        for _ in range(200):
            if proc.poll() is not None:raise RuntimeError(proc.returncode)
            try:
                with socket.create_connection(("127.0.0.1",port),.2):break
            except OSError:time.sleep(.05)
        rows=[r.split() for r in sp.check_output(["netstat","-ano","-p","tcp"]).decode(errors="ignore").splitlines()]
        pid=next(int(r[-1]) for r in rows if len(r)==5 and r[1]==f"127.0.0.1:{port}" and r[2]=="0.0.0.0:0")
        h=wt.HANDLE(k.OpenProcess(0x0411,False,pid));name=ct.create_unicode_buffer(2048);n=wt.DWORD(len(name))
        assert k.QueryFullProcessImageNameW(h,0,name,ct.byref(n)) and pathlib.Path(name.value).resolve()==exe
        handle=h
        base=wt.HMODULE();size=wt.DWORD();assert ct.windll.psapi.EnumProcessModules(h,ct.byref(base),ct.sizeof(base),ct.byref(size))
        (root/"target/t33-profile-base").write_text(str(base.value))
        clients=[]
        for i in range(8):
            c=p.Client(port,2);c.login(f"Trace{i}");c.confirm_pos();clients.append(c)
        def run(c):
            for _ in range(80):c.send(0x16,b"\1");c.until(0x37)
        with ThreadPoolExecutor(8) as pool:list(pool.map(run,clients))
        for c in clients:c.s.close()
    finally:
        if handle:
            k.TerminateProcess(handle,0);k.CloseHandle(handle)
        proc.wait(30)
