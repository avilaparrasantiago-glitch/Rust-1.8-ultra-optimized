"""Measure a dense 129 by 129 template over real Protocol 47 connections."""
import json
import struct
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from exploration_load import metrics, rss
from protocol47 import Client, number, server


def dense_arena(path):
    radius = 64
    payload = bytearray(b"CORAL47\x01" + struct.pack(">I", (2 * radius + 1) ** 2))
    suffix = struct.pack(">BBHHB", 1, 0, 1, 16, 0) + bytes([1]) * 256 + bytes(4)
    for x in range(-radius, radius + 1):
        for z in range(-radius, radius + 1):
            payload.extend(struct.pack(">ii", x, z) + suffix)
    with path.open("wb") as out:
        out.write(bytes.fromhex("28b52ffda0") + struct.pack("<I", len(payload)))
        size = 128 * 1024
        for offset in range(0, len(payload), size):
            block = payload[offset:offset + size]
            last = offset + len(block) == len(payload)
            out.write((len(block) * 8 + last).to_bytes(3, "little"))
            out.write(block)


def receive(port, player, ready, stop):
    client = Client(port, 2)
    try:
        client.login(f"View{player}")
        client.confirm_pos()
        near = set()
        far = set()
        measuring = False
        while not stop.is_set():
            packet, data = client.read()
            if packet == 0:
                client.send(0, data)
                continue
            if packet == 0x21:
                positions = [struct.unpack_from(">ii", data)]
            elif packet == 0x26:
                count, offset = number(data, 1)
                positions = [struct.unpack_from(">ii", data, offset + 10 * i)
                             for i in range(count)]
            else:
                continue
            for pos in positions:
                distance = max(map(abs, pos))
                assert distance <= 64, pos
                target = near if distance <= 8 else far
                assert pos not in target, pos
                target.add(pos)
            if len(near) == 17 * 17 and not measuring:
                ready.wait(timeout=45)
                measuring = True
                initial = len(far)
        assert measuring
        return len(far) - initial
    except Exception:
        ready.abort()
        raise
    finally:
        client.s.close()


def run(players=8, seconds=60):
    stop = threading.Event()
    ready = threading.Barrier(players + 1)
    with tempfile.TemporaryDirectory() as temp:
        arena = Path(temp, "dense.car")
        dense_arena(arena)
        procs = []
        with server(started=procs.append, arena_file=str(arena), worlds=["lobby"],
                    world_distances={"lobby": {"simulation_distance": 8,
                                                "horizon_view_distance": 64}}) as (port, monitor):
            with ThreadPoolExecutor(max_workers=players) as pool:
                clients = [pool.submit(receive, port, i, ready, stop) for i in range(players)]
                try:
                    ready.wait(timeout=60)
                    before = metrics(monitor)
                    start = time.monotonic()
                    peak = rss(procs[0])
                    while time.monotonic() - start < seconds:
                        time.sleep(0.1)
                        peak = max(peak, rss(procs[0]))
                    after = metrics(monitor)
                    elapsed = time.monotonic() - start
                finally:
                    stop.set()
                columns = [client.result(timeout=10) for client in clients]
            ticks = after["coral_tick_seconds_count"] - before["coral_tick_seconds_count"]
            overruns = after["coral_tick_overruns_total"] - before["coral_tick_overruns_total"]
            print(json.dumps(dict(players=players, seconds=elapsed, ticks=ticks, tps=ticks / elapsed,
                                  distant_columns_per_player=columns, peak_rss_bytes=peak,
                                  overruns=overruns), indent=2))
            assert ticks > 0 and min(columns) > 0
            assert overruns == 0 and peak < 150_000_000


if __name__ == "__main__":
    run()
