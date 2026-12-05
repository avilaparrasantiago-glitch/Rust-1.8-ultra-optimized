import java.io.*;
import java.util.*;

// Compile against the official dedicated server and run with Java 8.
public class WorkstationReference {
    public static void main(String[] args) throws Exception {
        kb.c();
        try (PrintWriter out = new PrintWriter(args[0], "UTF-8")) {
            for (aci ench : aci.b) {
                long conflicts = 0;
                for (aci other : aci.b)
                    if (!ench.a(other)) conflicts |= 1L << other.B;
                out.printf("E %d %d %x", ench.B, ench.d(), conflicts);
                for (int level = 1; level <= ench.b(); level++)
                    out.printf(" %d:%d", ench.a(level), ench.b(level));
                out.println();
            }
            for (int id = 1; id < 430; id++) {
                zw item = zw.b(id);
                if (item == null) continue;
                zx stack = new zx(item);
                long table = 0, anvil = 0;
                for (aci ench : aci.b) {
                    if (ench.C.a(item) || id == 340) table |= 1L << ench.B;
                    if (ench.a(stack) || id == 403) anvil |= 1L << ench.B;
                }
                int material = 0;
                for (int m = 1; m < 430; m++) {
                    if (zw.b(m) != null && item.a(stack, new zx(zw.b(m)))) material = m;
                }
                if (item.l() > 0 || item.b() > 0 || id == 403)
                    out.printf("I %d %d %d %d %x %x%n", id, item.l(), item.b(), material, table, anvil);
            }
        }
        try (PrintWriter out = new PrintWriter(args[1], "UTF-8")) {
            for (int id : new int[]{340, 276, 261, 310, 346, 285})
                for (int seed : new int[]{0, -76431, 12345, Integer.MAX_VALUE})
                    for (int shelves : new int[]{0, 7, 15}) {
                        zx stack = new zx(zw.b(id));
                        Random costs = new Random(seed);
                        for (int slot = 0; slot < 3; slot++) {
                            int cost = ack.a(costs, slot, shelves, stack);
                            Random selection = new Random(seed + slot);
                            List<acl> list = cost < slot + 1 ? null : ack.b(selection, stack, cost);
                            if (list != null && id == 340 && list.size() > 1)
                                list.remove(selection.nextInt(list.size()));
                            int clue = -1;
                            if (list != null && !list.isEmpty()) {
                                acl hint = list.get(selection.nextInt(list.size()));
                                clue = hint.b.B | (hint.c << 8);
                            }
                            out.printf("%d %d %d %d %d %d", id, seed, shelves, slot, cost < slot+1 ? 0 : cost, clue);
                            if (list != null) for (acl e : list) out.printf(" %d:%d", e.b.B, e.c);
                            out.println();
                        }
                    }
        }
    }
}
