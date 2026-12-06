"""Exercise redstone via Protocol 47 placement, interaction and inventory transactions."""
import math
import struct
import unittest
from protocol47 import Client, server, number, text_at
from workstations import click, stack, EMPTY

def packed(p):
    x,y,z=p
    return struct.pack(">Q",((x&0x3ffffff)<<38)|(y<<26)|(z&0x3ffffff))

class RedstoneTests(unittest.TestCase):
    def test_lever_lamp_and_locked_hopper(self):
        with server() as (port,_):
            c=Client(port,2)
            self.addCleanup(c.s.close)
            c.login("Alice")
            pos=c.until(8)
            c.send(6,pos[:32]+b"\x01")
            x,y,z=map(math.floor,struct.unpack_from(">ddd",pos))
            def change(p,block,meta=0):
                c.chat("/setblock %d %d %d %d %d"%(*p,block,meta))
                observe(p,block,meta)
            def observe(p,block,meta):
                c.until(0x23,lambda b:b[:8]==packed(p) and number(b,8)[0]==block*16+meta)
            def use(p):
                c.send(0x08,packed(p)+b"\x01"+EMPTY+bytes(3))
            lamp=(x+1,y+1,z)
            lever=(x+1,y+2,z)
            change(lamp,123)
            change(lever,69,5)
            use(lever)
            observe(lamp,124,0)
            use(lever)
            observe(lamp,123,0)
            hopper=(x+1,y,z+1)
            chest=(x+1,y-1,z+1)
            lock=(x+2,y,z+1)
            change(chest,54)
            change(lock,152)
            change(hopper,154)
            observe(hopper,154,8)
            c.chat("/gamemode creative")
            c.until(0x2b,lambda b:b[0]==3)
            stone=stack(1)
            c.send(0x10,struct.pack(">h",9)+stone)
            c.until(0x2f,lambda b:b[3:]==stone)
            use(hopper)
            window=c.until(0x2d)
            self.assertEqual(text_at(window,1)[0],"minecraft:hopper")
            click(c,window[0],5,1,stone,True)
            c.send(0x0d,window[:1])
            change(lock,0)
            observe(hopper,154,0)
            use(chest)
            window=c.until(0x2d)
            self.assertEqual(text_at(window,1)[0],"minecraft:chest")
            c.until(0x2f,lambda b:b[:3]==struct.pack(">Bh",window[0],0) and b[3:]==stone)

if __name__=="__main__":
    unittest.main()
