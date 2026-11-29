/*
 * Decompiled with CFR 0.152.
 */
import java.util.Random;

public class apd
extends aot {
    @Override
    public boolean b(adm adm22, Random random, cj cj2) {
        if (!adm22.d(cj2)) {
            return false;
        }
        if (adm22.p(cj2.a()).c() != afi.aV) {
            return false;
        }
        adm22.a(cj2, afi.aX.Q(), 2);
        for (int i = 0; i < 1500; ++i) {
            adm adm22;
            cj cj3 = cj2.a(random.nextInt(8) - random.nextInt(8), -random.nextInt(12), random.nextInt(8) - random.nextInt(8));
            if (adm22.p(cj3).c().t() != arm.a) continue;
            int cfr_renamed_0 = 0;
            for (cq cq2 : cq.values()) {
                if (adm22.p(cj3.a(cq2)).c() == afi.aX) {
                    ++cfr_renamed_0;
                }
                if (cfr_renamed_0 > 1) break;
            }
            if (cfr_renamed_0 != true) continue;
            adm22.a(cj3, afi.aX.Q(), 2);
        }
        return true;
    }
}
