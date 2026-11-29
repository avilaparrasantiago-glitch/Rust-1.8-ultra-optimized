"""Run a local Protocol 47 room through the T3.3 population thresholds.

Set SYRUST_BIN to the server under test. Report every measured population and enforce the 50 ms gate at the end.
Stop admissions if a client disconnects or the server loses occupancy.
"""
import asyncio
import struct
import time
import urllib.request
import zlib

import protocol47 as wire


async def read_varint(stream):
    n = 0
    for shift in range(0, 35, 7):
        byte = (await stream.readexactly(1))[0]
        n |= (byte & 127) << shift
        if byte < 128:
            return n
    raise ValueError("invalid VarInt")


async def bot(port, index, ready, writers):
    reader, writer = await asyncio.open_connection("127.0.0.1", port)
    writers.append(writer)
    compressed = False

    def send(pid, payload):
        body = wire.var(pid) + payload
        if compressed:
            body = b"\0" + body
        writer.write(wire.var(len(body)) + body)

    send(0, wire.var(47) + wire.string("localhost") + struct.pack(">H",port) + wire.var(2))
    send(0, wire.string(f"Load{index}"))
    play = False
    while True:
        frame = await reader.readexactly(await read_varint(reader))
        if compressed:
            size, off = wire.number(frame)
            frame = zlib.decompress(frame[off:]) if size else frame[off:]
        pid, off = wire.number(frame)
        if not play:
            if pid == 3:
                compressed = True
            elif pid == 2:
                play = True
            elif pid == 0:
                raise RuntimeError(f"login rejected: {frame[off:]!r}")
        elif pid == 8:
            send(6, frame[off:off+32] + b"\1")
            ready.add(index)
        elif pid == 0:
            send(0, frame[off:])
        elif pid == 0x40:
            raise RuntimeError(f"disconnected: {frame[off:]!r}")


def metrics(port):
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/metrics", timeout=10) as response:
        return dict((key,int(n)) for key,n in
                    (line.split() for line in response.read().decode().splitlines()))


async def measure(port, monitor, levels):
    ready, tasks, writers = set(), [], []
    missed = []
    try:
        for target in levels:
            while len(tasks) < target:
                for i in range(len(tasks), min(len(tasks)+8, target)):
                    tasks.append(asyncio.create_task(bot(port, i, ready, writers)))
                await asyncio.sleep(0.08)
                for t in tasks:
                    if t.done():
                        t.result()
            deadline = time.monotonic()+30
            while len(ready) < target:
                for t in tasks:
                    if t.done():
                        t.result()
                if time.monotonic() > deadline:
                    raise TimeoutError(f"only {len(ready)} of {target} bots entered play")
                await asyncio.sleep(0.05)
            await asyncio.sleep(2)
            before = await asyncio.to_thread(metrics, monitor)
            start = time.monotonic()
            await asyncio.sleep(6)
            after = await asyncio.to_thread(metrics, monitor)
            duration = time.monotonic()-start
            for t in tasks:
                if t.done():
                    t.result()
            delta = {k:v-before[k] for k,v in after.items()}
            ticks = delta["coral_tick_seconds_count"]
            p99 = next(k for k,v in delta.items() if "bucket" in k and v>=ticks*.99)
            late = delta["coral_tick_overruns_total"]
            print(f"{target} players, {ticks/duration:.2f} TPS, {p99}, {late} overruns",flush=True)
            if after["coral_players"] != target:
                raise RuntimeError(f"server reports {after['coral_players']} of {target} players")
            if late:
                missed.append(target)
        if missed:
            raise RuntimeError(f"50 ms gate missed at {missed}")
    except (ConnectionError, asyncio.IncompleteReadError, TimeoutError) as error:
        raise RuntimeError(f"load stopped with {len(ready)} confirmed logins of {len(tasks)} attempted") from error
    finally:
        for t in tasks:
            t.cancel()
        for writer in writers:
            writer.close()
        await asyncio.gather(*tasks,return_exceptions=True)


if __name__ == "__main__":
    import sys
    levels = list(map(int,sys.argv[1:])) or [150,151,501,1001,3001,5001,8001,10000]
    # Drain the server log so thousands of login messages cannot block the I/O workers.
    import threading
    def drain(proc):
        threading.Thread(target=proc.stderr.read, daemon=True).start()
    with wire.server(worlds=["arena"],terrain="flat",max_players=max(levels),started=drain) as ports:
        asyncio.run(measure(*ports,levels))
