"""Independent TCP interoperability checks for a local SyRust binary (Python standard library)."""
import contextlib
import hashlib
import hmac
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import time
import unittest
import urllib.request
import uuid
import zlib

ROOT = Path(__file__).resolve().parents[2]
BINARY = Path(os.environ.get("SYRUST_BIN") or os.environ.get("CORAL_BIN", ROOT / "target" / "debug" / ("syrust.exe" if os.name == "nt" else "syrust"))).resolve()


def var(n):
    n &= 0xFFFFFFFF
    b = bytearray()
    while n >= 128:
        b.append((n & 127) | 128)
        n >>= 7
    b.append(n)
    return bytes(b)


def number(data, offset=0):
    value = 0
    for i in range(5):
        b = data[offset + i]
        value |= (b & 127) << (7 * i)
        if b < 128:
            return value, offset + i + 1
    raise ValueError("invalid VarInt")


def string(text):
    raw = text.encode()
    return var(len(raw)) + raw


def text_at(data, offset=0):
    size, offset = number(data, offset)
    return data[offset:offset + size].decode(), offset + size


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Client:
    def __init__(self, port, state, host="localhost"):
        self.s = socket.create_connection(("127.0.0.1", port), timeout=4)
        self.threshold = None
        self.received_bytes = 0
        self.send(0, var(47) + string(host) + struct.pack(">H", port) + var(state))

    def send(self, pid, data=b""):
        body = var(pid) + data
        if self.threshold is not None:
            body = var(len(body)) + zlib.compress(body) if len(body) >= self.threshold else b"\0" + body
        self.s.sendall(var(len(body)) + body)

    def read(self):
        prefix = bytearray()
        while True:
            b = self.s.recv(1)
            if not b:
                raise EOFError()
            prefix += b
            if b[0] < 128:
                break
        size, _ = number(prefix)
        data = bytearray()
        while len(data) < size:
            part = self.s.recv(size - len(data))
            if not part:
                raise EOFError()
            data += part
        self.received_bytes += len(prefix) + size
        if self.threshold is not None:
            declared, offset = number(data)
            data = data[offset:]
            if declared:
                assert declared >= self.threshold
                data = zlib.decompress(data)
                assert len(data) == declared
            else:
                assert len(data) < self.threshold
        pid, start = number(data)
        return pid, bytes(data[start:])

    def until(self, pid, predicate=lambda _: True):
        end = time.monotonic() + 5
        while time.monotonic() < end:
            kind, body = self.read()
            if kind == pid and predicate(body):
                return body
            if self.threshold is not None and kind == 0:
                self.send(0, body)
        raise AssertionError(f"packet {pid:#x} missing")

    def login(self, name):
        self.send(0, string(name))
        self.threshold, _ = number(self.until(3))
        self.until(2)
        self.until(1)

    def confirm_pos(self):
        pos = self.until(8)
        self.send(6, pos[:32] + b"\1")

    def chat(self, command):
        self.send(1, string(command))


@contextlib.contextmanager
def server(*, started=None, **overrides):
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        port, metrics = free_port(), free_port()
        while metrics == port:
            metrics = free_port()
        arena = tmp / "arena.car"
        subprocess.run([BINARY, "arena-create", arena], check=True)
        name = "Alice"
        uid = uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3)
        config = dict(listen=f"127.0.0.1:{port}", metrics=f"127.0.0.1:{metrics}", data_dir=str(tmp / "data"),
                      arena_file=str(arena), operators={str(uid): 4}, view_distance=1)
        config.update(overrides)
        path = tmp / "config.json"
        path.write_text(json.dumps(config))
        env = dict(os.environ, CORAL_TEST_SECRET="regression-test-secret-of-at-least-32-bytes")
        with subprocess.Popen([BINARY, "--config", path], cwd=tmp, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as proc:
            try:
                for _ in range(100):
                    if proc.poll() is not None:
                        raise RuntimeError(proc.stderr.read().decode())
                    try:
                        with socket.create_connection(("127.0.0.1", port), timeout=.1):
                            break
                    except OSError:
                        time.sleep(.04)
                if started:
                    started(proc)
                yield port, metrics
            finally:
                proc.terminate()
                proc.wait(timeout=5)


class PlayTests(unittest.TestCase):
    def test_connections_rotate_across_io_workers(self):
        with server() as (port, metrics):
            def counts():
                with urllib.request.urlopen(f"http://127.0.0.1:{metrics}/metrics") as r:
                    return [int(line.split()[-1]) for line in r.read().decode().splitlines()
                            if line.startswith("coral_io_connections_total{")]

            before = counts()
            self.assertTrue(before, "expected one counter per pinned I/O worker")
            # Two complete rotations, even when the process is restricted to one CPU.
            for _ in range(2 * len(before)):
                client = Client(port, 1)
                try:
                    client.send(0)
                    client.until(0)
                    token = struct.pack(">q", 123456)
                    client.send(1, token)
                    self.assertEqual(client.until(1), token)
                finally:
                    client.s.close()
            after = counts()
            # server() also opens one readiness probe before yielding the port.
            self.assertEqual(sum(after), 2 * len(before) + 1)
            self.assertLessEqual(max(after) - min(after), 1)

    def test_duplicate_login_across_io_workers(self):
        with server() as (port, _):
            first = self.client(port)
            first.login("Alice")
            second = self.client(port)
            second.send(0, string("Alice"))
            self.assertIn(b"Already connected", second.until(0))
            first.chat("/list")
            first.until(2)

    def test_personal_spectator_flight(self):
        uid = uuid.UUID(bytes=hashlib.md5(b"OfflinePlayer:Alice").digest(), version=3)
        with server(spectator_flight_multipliers={str(uid): 5}) as (port, _):
            for name, expected in [("Alice", (7, 0.25)), ("Bob", (0, 0.05))]:
                client = self.client(port)
                client.login(name)
                flags, speed, _ = struct.unpack(">Bff", client.until(0x39))
                self.assertEqual(flags, expected[0])
                self.assertAlmostEqual(speed, expected[1])

    def test_read_only_horizon_at_1024_blocks(self):
        # A sparse arena puts a real column at the visual limit and another
        # just outside. Use a raw Zstandard block for a self-contained fixture.
        positions = [(0, 0), (63, 0), (64, 0), (65, 0)]
        payload = bytearray(b"CORAL47\x01" + struct.pack(">I", len(positions)))
        for x, z in positions:
            payload += struct.pack(">iiBBHHB", x, z, 1, 0, 1, 16, 0)
            payload += bytes([1]) * 256 + bytes(4)
        frame = (bytes.fromhex("28b52ffda0") + struct.pack("<I", len(payload))
                 + (len(payload) * 8 + 1).to_bytes(3, "little") + payload)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp, "horizon.car")
            path.write_bytes(frame)
            with server(arena_file=str(path), worlds=["lobby"], world_distances={
                    "lobby": {"simulation_distance": 8, "horizon_view_distance": 64}
            }) as (port, _):
                client = self.client(port)
                client.login("Alice")
                client.confirm_pos()
                seen = set()
                until = time.monotonic() + 10
                while not {(63, 0), (64, 0)} <= seen:
                    self.assertLess(time.monotonic(), until)
                    kind, body = client.read()
                    if kind == 0:
                        client.send(0, body)
                    elif kind == 0x21:
                        seen.add(struct.unpack_from(">ii", body))
                    elif kind == 0x26:
                        count, offset = number(body, 1)
                        seen.update(struct.unpack_from(">ii", body, offset + 10 * i)
                                    for i in range(count))
                self.assertNotIn((65, 0), seen)
                client.chat("/tp Alice 1040.5 32 0.5")
                client.confirm_pos()
                client.until(0x21, lambda p: struct.unpack_from(">ii", p) == (0, 0)
                             and p[9:11] == bytes(2))

    def test_eye_of_ender_launch(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "seed").write_text("12345")
            with server(arena_file=None, terrain="normal", data_dir=directory) as (port, _):
                c = self.client(port)
                c.login("Alice")
                c.confirm_pos()
                c.chat("/give Alice 381 1")
                update = c.until(0x2f, lambda b: len(b) >= 8 and struct.unpack_from(">h", b, 3)[0] == 381)
                slot = struct.unpack_from(">h", update, 1)[0]
                # /give can put the eye in the main inventory. Equip it before use.
                if slot != 36:
                    for sequence, clicked in enumerate((slot, 36), 1):
                        claimed = update[3:] if clicked == slot else b"\xff\xff"
                        c.send(0x0e, struct.pack(">BhBhB", 0, clicked, 0, sequence, 0) + claimed)
                    c.until(0x2f, lambda b: b[1:5] == struct.pack(">hh", 36, 381))
                c.send(0x08, bytes([255]) * 9 + struct.pack(">hbh", 381, 1, 0) + bytes(4))
                spawn = c.until(0x0e, lambda b: b[number(b)[1]] == 72)
                entity, offset = number(spawn)
                _, y, z = struct.unpack_from(">iii", spawn, offset + 1)
                def north_and_up(body):
                    handle, offset = number(body)
                    _, ny, nz = struct.unpack_from(">iii", body, offset)
                    return handle == entity and ny > y and nz < z
                c.until(0x18, north_and_up)

    def client(self, port, state=2, host="localhost"):
        c = Client(port, state, host)
        self.addCleanup(c.s.close)
        return c

    def test_two_players_and_world_transfer(self):
        with server() as (port, metrics):
            status = self.client(port, 1)
            status.send(0)
            self.assertEqual(json.loads(text_at(status.until(0))[0])["version"]["protocol"], 47)
            token = struct.pack(">q", 17819314)
            status.send(1, token)
            self.assertEqual(status.until(1), token)
            a = self.client(port)
            a.login("Alice")
            a.confirm_pos()
            bulk = a.until(0x26)
            sky, count = bulk[:2]
            self.assertEqual((sky, count), (1, 2))
            x0, z0, mask0, x1, z1, mask1 = struct.unpack(">iiHiiH", bulk[2:22])
            self.assertEqual((x0, z0, mask0, mask1), (0, 0, 1, 1))
            self.assertEqual(abs(x1 - x0) + abs(z1 - z0), 1)
            chunk = a.until(0x21)
            cx, cz, full, mask = struct.unpack(">iiBH", chunk[:11])
            self.assertEqual((full, mask), (1, 1))
            length, start = number(chunk, 11)
            self.assertEqual(length, 12288 + 256)
            # Vanilla 1.8 section in YZX order, then block light, sky light and biomes.
            blocks = (b"\x70\x00" * 256 + b"\x30\x00" * 512
                      + b"\x20\x00" * 256 + bytes(3072 * 2))
            expected = blocks + bytes(2048) + b"\xff" * 2048 + b"\x01" * 256
            self.assertEqual(chunk[start:], expected)
            self.assertEqual(bulk[22:], expected * 2)
            b = self.client(port)
            b.login("Bob")
            b.confirm_pos()
            a.until(0x0c)
            a.chat('hello Bob')
            self.assertIn("hello Bob", text_at(b.until(2))[0])
            b.send(0x14, string("/world tp ar") + b"\0")
            self.assertEqual(b.until(0x3a), var(1) + string("arena"))
            a.chat("/give Bob 1 3")
            slot = b.until(0x2f)
            self.assertEqual(struct.unpack(">bhhBhB", slot), (0, 9, 1, 3, 0, 0))
            b.send(0x16, var(1))
            self.assertIn(b"stat.playOneMinute", b.until(0x37))
            b.chat("/world tp arena")
            self.assertEqual(struct.unpack(">i", b.until(7)[:4])[0], -1)
            self.assertEqual(struct.unpack(">i", b.until(7)[:4])[0], 0)
            b.confirm_pos()
            a.until(0x13)
            with urllib.request.urlopen(f"http://127.0.0.1:{metrics}/metrics") as r:
                self.assertIn("coral_players 2", r.read().decode())

    def test_survival_block_drop_and_pickup(self):
        with server() as (port, _):
            a = self.client(port)
            a.login("Alice")
            a.confirm_pos()
            a.until(0x21)
            pos = struct.pack(">Q", (3 << 38) | (3 << 26))
            a.send(7, b"\x00" + pos + b"\x01")
            time.sleep(0.8)
            a.send(7, b"\x02" + pos + b"\x01")
            spawn = a.until(0x0e)
            eid, offset = number(spawn)
            self.assertEqual(spawn[offset], 2)
            self.assertEqual(a.until(0x1c), var(eid) + bytes.fromhex("aa0003010000007f"))
            a.chat("/tp Alice 3.5 4 0.5")
            a.confirm_pos()
            self.assertTrue(a.until(0x0d).startswith(var(eid)))
            self.assertEqual(a.until(0x2f), struct.pack(">bhhBhB", 0, 9, 3, 1, 0, 0))
            self.assertEqual(a.until(0x13), var(1) + var(eid))

    def test_pvp_orb_moves_and_grants_xp_once(self):
        with server() as (port, _):
            a = self.client(port)
            a.login("Alice")
            a.confirm_pos()
            b = self.client(port)
            b.login("Bob")
            b.confirm_pos()
            victim, _ = number(a.until(0x0c))
            a.chat("/xp 7 Bob")
            self.assertEqual(b.until(0x1f), bytes.fromhex("000000000107"))
            a.chat("/tp Bob 3.5 4 0.5")
            b.confirm_pos()
            a.chat("/gamemode creative Alice")
            a.until(0x2b)
            a.send(0x10, struct.pack(">hhBhB", 36, 276, 1, 0, 0))
            for _ in range(3):
                a.send(2, var(victim) + var(1))
                time.sleep(.6)
            spawn = a.until(0x11)
            orb, pos = number(spawn)
            self.assertEqual(struct.unpack(">h", spawn[-2:])[0], 7)
            move = a.until(0x18, lambda body: number(body)[0] == orb)
            self.assertLess(struct.unpack_from(">i", move, len(var(orb)))[0],
                            struct.unpack_from(">i", spawn, pos)[0])
            self.assertEqual(a.until(0x1f), bytes.fromhex("000000000107"))
            self.assertEqual(a.until(0x13), var(1) + var(orb))
            self.assertEqual(b.until(0x1f), bytes.fromhex("000000000000"))

    def test_turning_reveals_distant_player(self):
        with server() as (port, _):
            a = self.client(port)
            a.login("Alice")
            a.confirm_pos()
            b = self.client(port)
            b.login("Bob")
            b.confirm_pos()
            peer, _ = number(a.until(0x0c))
            a.send(5, struct.pack(">ffB", 0., 0., 1))
            a.chat("/tp Bob 0.5 4 -15.9")
            b.confirm_pos()
            self.assertEqual(a.until(0x13), var(1) + var(peer))
            a.send(5, struct.pack(">ffB", 180., 0., 1))
            self.assertEqual(number(a.until(0x0c))[0], peer)

    def test_normal_terrain_login_and_surface(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "seed").write_text("12345")
            with server(arena_file=None, terrain="normal", data_dir=directory) as (port, _):
                self.check_default_terrain(port)

    def check_default_terrain(self, port):
        a = self.client(port)
        a.login("Alice")
        pos = a.until(8)
        x, y, z = struct.unpack(">ddd", pos[:24])
        self.assertEqual((x, y, z), (-242.5, 84, 130.5))
        a.send(6, pos[:32] + b"\1")
        bulk = a.until(0x26)
        cx, cz, mask = struct.unpack_from(">iiH", bulk, 2)
        self.assertEqual(hashlib.sha256(bulk).hexdigest(),
                         "eebadf890b8fdca729c903b57a8042ac5c9fcca57abc18cd8c7033cdb92f3366")
        self.assertEqual((cx, cz), (-16, 8))
        self.assertTrue(mask & (1 << (int(y - 1) >> 4)))
        blocks = 22  # sky flag, count, then two column headers
        surface = struct.unpack_from("<H", bulk, blocks + (int(y) - 1) * 512 + (2 * 16 + 13) * 2)[0]
        self.assertNotEqual(surface, 0)
        states_bytes = mask.bit_count() * 8192
        states = bytearray(131072)
        offset = blocks
        for sy in range(16):
            if mask & (1 << sy):
                section = bulk[offset:offset + 8192]
                states[sy * 8192:(sy + 1) * 8192:2] = section[1::2]
                states[sy * 8192 + 1:(sy + 1) * 8192:2] = section[::2]
                offset += 8192
        self.assertEqual(offset - blocks, states_bytes)
        self.assertEqual(hashlib.sha256(states).hexdigest(),
                         "cb5d1ddd5fca4f2bb1c470b576244c4ed89ef4080a206124bf23407d2bb85853")
        self.assertEqual(struct.unpack_from("<H", bulk, blocks)[0], 7 << 4)

        single = a.until(0x21)
        b = self.client(port)
        b.login("Bob")
        b.confirm_pos()
        self.assertEqual(b.until(0x26), bulk)
        self.assertEqual(b.until(0x21), single)
        a.chat("/tp Alice -111.5 100 0.5")
        a.confirm_pos()
        column = a.until(0x21, lambda p: struct.unpack_from(">ii", p) == (-7, 0) and any(p[9:11]))
        self.assertEqual(hashlib.sha256(column).hexdigest(),
                         "1770d7157e2976fb39a1f17d7d4f726bdacac560231e8244e93c71ae0b3287c3")

    def test_explore_edit_and_reopen(self):
        with tempfile.TemporaryDirectory() as world_dir:
            # Start with a real unmarked legacy region and its sparse edits header.
            legacy_region = Path(world_dir, "lobby", "region")
            legacy_region.mkdir(parents=True)
            (legacy_region / "generated.edits").write_bytes(b"OWED1")
            settings = dict(arena_file=None, terrain="normal", worlds=["lobby"],
                            persistent_worlds=["lobby"], data_dir=world_dir,
                            operators={str(uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{n}".encode()).digest(),
                                                     version=3)): 4 for n in ("Alice", "Bob")})
            for restart in (False, True):
                marker = Path(world_dir) / "lobby/region/generator.json"
                if restart:
                    # The previous SyRust format had the seed, Anvil and edits only.
                    marker.unlink()
                with server(**settings) as (port, _):
                    a = self.client(port)
                    name = "Bob" if restart else "Alice"
                    a.login(name)
                    a.confirm_pos()
                    a.chat(f"/tp {name} -159.5 100 160.5")
                    a.confirm_pos()
                    column = a.until(0x21, lambda b: struct.unpack_from(">ii", b) == (-10, 10) and b[9:11] != bytes(2))
                    if restart:
                        self.assertEqual(column, original_column)
                        self.assertEqual(json.loads(marker.read_text()), identity)
                        self.assertEqual((legacy_region / "generated.edits").read_bytes(), saved_edits)
                    else:
                        original_column = column
                        identity = json.loads(marker.read_text())
                        self.assertEqual(identity["seed"], int(Path(world_dir, "seed").read_text()))
                    if not restart:
                        a.chat("/setblock -160 99 160 57")
                    change = a.until(0x23, lambda b: number(b, 8)[0] == 57 << 4)
                    self.assertEqual(struct.unpack_from(">Q", change)[0],
                                     ((-160 & 0x3ffffff) << 38) | (99 << 26) | 160)
                    if not restart:
                        a.chat("/save-all")
                        deadline = time.monotonic() + 10
                        while (legacy_region / "generated.edits").stat().st_size == 5:
                            self.assertLess(time.monotonic(), deadline)
                            time.sleep(.05)
                        saved_edits = (legacy_region / "generated.edits").read_bytes()
                        self.assertTrue(any(legacy_region.glob("*.mca")))
                    a.s.close()

    def test_dimension_transfer_and_return(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "seed").write_text("12345")
            settings = dict(arena_file=None, terrain="normal", worlds=["lobby", "hell", "end"],
                            dimensions={"hell": "nether", "end": "end"}, data_dir=directory)
            with server(**settings) as (port, _):
                client = self.client(port)
                client.login("Alice")
                client.confirm_pos()
                first = client.until(0x26)
                for name, dimension in [("hell", -1), ("end", 1), ("lobby", 0)]:
                    client.chat("/world tp " + name)
                    client.until(7, lambda b: struct.unpack_from(">i", b)[0] == dimension)
                    client.confirm_pos()
                    bulk = client.until(0x26)
                    self.assertEqual(bulk[0], int(dimension == 0))
                    count, offset = number(bulk, 1)
                    lengths = []
                    for _ in range(count):
                        _, _, mask = struct.unpack_from(">iiH", bulk, offset)
                        lengths.append(mask.bit_count() * (10240 + bulk[0] * 2048) + 256)
                        offset += 10
                    self.assertEqual(len(bulk), offset + sum(lengths))
                    if dimension == 1:
                        for x, y, z, block in [(98,48,-2,49),(102,48,2,49),(100,49,0,0),(102,51,-2,0)]:
                            client.chat(f"/testforblock {x} {y} {z} {block}")
                            client.until(2, lambda b: "Block matches" in text_at(b)[0])
                        client.chat("/tp Alice 0.5 128 0.5")
                        client.confirm_pos()
                        spawn = client.until(0x0f, lambda b: b[number(b)[1]] == 63)
                        _, offset = number(spawn)
                        self.assertEqual(struct.unpack_from(">iii", spawn, offset + 1), (0, 128 * 32, 0))
                    if dimension == 0:
                        self.assertEqual(bulk, first)

    def test_end_crystal_pillar_reopens(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "seed").write_text("12345")
            region = Path(directory, "end", "region")
            settings = dict(arena_file=None, terrain="normal", worlds=["lobby","end"],
                            persistent_worlds=["end"], dimensions={"end":"end"}, data_dir=directory,
                            operators={str(uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{n}".encode()).digest(),
                                                     version=3)): 4 for n in ("Alice", "Bob")})
            for name in ("Alice", "Bob"):
                with server(**settings) as (port, _):
                    c = self.client(port)
                    c.login(name)
                    c.confirm_pos()
                    c.chat("/world tp end")
                    c.until(7, lambda b: struct.unpack_from(">i", b)[0] == 1)
                    c.confirm_pos()
                    c.chat(f"/tp {name} 3.5 93 -80.5")
                    c.confirm_pos()
                    def crystal(b):
                        offset = number(b)[1]
                        return (b[offset] == 51 and struct.unpack_from(">iii", b, offset+1)
                                == (112,2944,-2576))
                    c.until(0x0e, crystal)
                    for y, block in [(92,7),(91,49)]:
                        c.chat(f"/testforblock 3 {y} -81 {block}")
                        c.until(2, lambda b: "Block matches" in text_at(b)[0])
                    c.chat("/save-all")
                    deadline = time.monotonic() + 10
                    while not (region / "generated.edits").exists():
                        self.assertLess(time.monotonic(),deadline)
                        time.sleep(.05)
                    self.assertEqual(json.loads((region / "generator.json").read_text())["revision"],2)
                    # The crystal is outside the spawn template. Check its actual Anvil column.
                    with (region / "r.0.-1.mca").open("rb") as f:
                        f.seek(4 * ((-6 & 31) * 32))
                        sector = int.from_bytes(f.read(3), "big")
                        self.assertGreater(sector, 1)
                        f.seek(4096 * sector)
                        size = int.from_bytes(f.read(4), "big")
                        self.assertEqual(f.read(1), b"\x02")
                        raw = zlib.decompress(f.read(size - 1))
                    self.assertEqual(raw.count(b"EnderCrystal"), 1)
                    self.assertIn(struct.pack(">ddd",3.5,92.0,-80.5),raw)
                    c.s.close()

    def test_end_before_decoration_keeps_its_generator(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "seed").write_text("12345")
            region = Path(directory, "end", "region")
            region.mkdir(parents=True)
            marker = dict(dimension=1, algorithm="syrust-default-1.8", revision=1, options="", seed=12345)
            (region / "generator.json").write_text(json.dumps(marker))
            with server(arena_file=None, terrain="normal", worlds=["lobby","end"],
                        persistent_worlds=["end"], dimensions={"end":"end"}, data_dir=directory) as (port,_):
                c = self.client(port)
                c.login("Alice")
                c.confirm_pos()
                c.chat("/world tp end")
                c.until(7, lambda b: struct.unpack_from(">i", b)[0] == 1)
                c.confirm_pos()
                c.chat("/tp Alice 3.5 93 -80.5")
                c.confirm_pos()
                c.until(0x21, lambda b: struct.unpack_from(">ii", b) == (0,-6) and b[9:11] != bytes(2))
                c.chat("/testforblock 3 92 -81 0")
                c.until(2, lambda b: "Block matches" in text_at(b)[0])
                self.assertEqual(json.loads((region / "generator.json").read_text()),marker)

    def test_nether_fortress_is_served_to_players(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "seed").write_text("12345")
            with server(arena_file=None, terrain="normal", worlds=["lobby","hell"],
                        dimensions={"hell":"nether"},data_dir=directory) as (port,_):
                c = self.client(port)
                c.login("Alice")
                c.confirm_pos()
                c.chat("/world tp hell")
                c.until(7,lambda b:struct.unpack_from(">i",b)[0] == -1)
                c.confirm_pos()
                for x,y,z,block,meta in [(365,58,-898,52,0),(-330,61,-762,54,3)]:
                    c.chat(f"/tp Alice {x}.5 {y+1} {z}.0")
                    c.confirm_pos()
                    c.until(0x21,lambda b: struct.unpack_from(">ii",b) == (x>>4,z>>4) and b[9:11] != bytes(2))
                    if block == 52:
                        packed = ((x & 0x3ffffff) << 38) | (y << 26) | (z & 0x3ffffff)
                        tile = c.until(0x35, lambda b: struct.unpack_from(">Q", b)[0] == packed)
                        self.assertEqual(tile[8:12], bytes([1,10,0,0]))
                        self.assertIn(b"\x08\x00\x08EntityId\x00\x05Blaze",tile[12:])
                    c.chat(f"/testforblock {x} {y} {z} {block} {meta}")
                    c.until(2,lambda b:"Block matches" in text_at(b)[0])

    def test_queue_promotion(self):
        with server(max_players=1) as (port, _):
            a = self.client(port)
            a.login("Alice")
            a.confirm_pos()
            b = self.client(port)
            b.login("Bob")
            self.assertIn("Waiting", text_at(b.until(2))[0])
            a.s.close()
            b.until(7)
            b.confirm_pos()
            b.until(0x21)

    def test_signed_forwarding_and_replay(self):
        with server(proxy_secret_env="CORAL_TEST_SECRET") as (port, _):
            raw = "\0".join(["Coral47/1", "Alice", str(uuid.uuid4()), "192.0.2.1", str(int(time.time())), str(uuid.uuid4())])
            signature = hmac.new(b"regression-test-secret-of-at-least-32-bytes", raw.encode(), hashlib.sha256).hexdigest()
            host = raw + "\0" + signature
            a = self.client(port, host=host)
            a.login("Alice")
            a.s.close()
            b = self.client(port, host=host)
            b.send(0, string("Alice"))
            with self.assertRaises((EOFError, ConnectionError)):
                b.read()

if __name__ == "__main__":
    unittest.main()
