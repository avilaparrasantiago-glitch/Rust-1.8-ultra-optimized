"""Protocol 47 workstation transactions on the production TCP listener."""
import math
import struct
import unittest
from protocol47 import Client, server, string, text_at, number

EMPTY = b"\xff\xff"

def stack(item, count=1, damage=0):
    return struct.pack(">hBhB", item, count, damage, 0)

def click(c, window, slot, seq, claimed, shift=False, accepted=True):
    c.send(0x0e, struct.pack(">BhBhB", window, slot, 0, seq, int(shift)) + claimed)
    assert c.until(0x32) == struct.pack(">Bh?", window, seq, accepted)

def open_window(c, at, block, kind):
    x,y,z = at
    c.chat(f"/setblock {x} {y} {z} {block}")
    pos = struct.pack(">Q", ((x & 0x3ffffff)<<38) | (y<<26) | (z & 0x3ffffff))
    c.until(0x23, lambda b: b[:8] == pos)
    c.send(0x08, pos + b"\x01" + EMPTY + bytes(3))
    packet = c.until(0x2d)
    assert text_at(packet, 1)[0] == kind
    assert packet[-1] == 0
    return packet[0]

class WorkstationTests(unittest.TestCase):
    def test_anvil_and_enchanting_transactions(self):
        with server() as (port,_):
            c = Client(port, 2)
            self.addCleanup(c.s.close)
            c.login("Alice")
            pos = c.until(8)
            c.send(6,pos[:32]+b"\x01")
            x,y,z = map(math.floor, struct.unpack_from(">ddd",pos))
            at = x+1,y,z
            c.chat("/gamemode creative")
            c.until(0x2b,lambda b:b[0]==3)
            sword, book, dye = stack(276), stack(340), stack(351,3,4)
            for slot, item in [(9,sword),(10,book),(11,dye)]:
                c.send(0x10,struct.pack(">h",slot)+item)
                c.until(0x2f,lambda b:b[3:]==item)
            c.chat("/gamemode survival")
            c.until(0x2b,lambda b:b[0]==3)
            c.chat("/xp 1507")
            c.until(0x1f)
            w = open_window(c,at,145,"minecraft:anvil")
            click(c,w,3,1,sword,True)
            c.send(0x17,string("MC|ItemName")+string("Blade"))
            result = c.until(0x2f,lambda b:b[:3]==struct.pack(">Bh",w,2) and b"Blade" in b)[3:]
            self.assertIn(b"RepairCost",result)
            # Mismatched NBT cannot take or charge the result.
            click(c,w,2,2,sword,accepted=False)
            c.send(0x0f,struct.pack(">Bh?",w,1,True))
            c.send(0x0e,struct.pack(">BhBhB",w,2,0,3,0)+result)
            c.send(0x0f,struct.pack(">Bh?",w,2,True))
            click(c,w,2,3,result)
            self.assertEqual(number(c.until(0x1f),4)[0],30)
            c.until(0x2f,lambda b:b[:3]==b"\xff\xff\xff" and b[3:]==result)
            click(c,w,3,4,EMPTY)
            c.send(0x0d,bytes([w]))
            table = open_window(c,at,116,"minecraft:enchanting_table")
            self.assertNotEqual(w, table)
            click(c,table,3,1,book,True)
            c.send(0x11,bytes([table,0]))
            # Lapis is absent, so the input remains a plain book.
            self.assertEqual(c.until(0x30,lambda b:b[0]==table and b[3:9]==book)[3:9],book)
            click(c,table,4,2,dye,True)
            c.send(0x11,bytes([w,0]))
            c.send(0x11,bytes([table,0]))
            self.assertEqual(number(c.until(0x1f),4)[0],29)
            contents=c.until(0x30,lambda b:b[0]==table and b[3:5]==struct.pack(">h",403))
            self.assertIn(b"StoredEnchantments",contents)
            self.assertIn(stack(351,2,4),contents)
            c.send(0x0d,bytes([table]))
            # A closed window cannot spend a second level.
            c.send(0x11,bytes([table,0]))
            c.chat("/xp 0")
            self.assertEqual(number(c.until(0x1f),4)[0],29)

if __name__ == "__main__":
    unittest.main()
