import java.io.*;
import java.util.*;
import sun.reflect.ReflectionFactory;

// Exercise ContainerRepair itself. Preview calculation only uses the player's capabilities.
public class AnvilReference {
    public static void main(String[] args) throws Exception {
        kb.c();
        wn player = (wn)ReflectionFactory.getReflectionFactory()
            .newConstructorForSerialization(lf.class, Object.class.getConstructor()).newInstance();
        player.bA = new wl();
        java.lang.reflect.Field materials = xk.class.getDeclaredField("k");
        materials.setAccessible(true);
        try (PrintWriter out = new PrintWriter(args[0], "UTF-8")) {
            for (int penalty : new int[]{0, 38, 63})
                for (boolean creative : new boolean[]{false,true})
                    for (int donor : new int[]{0,264,276,403,265})
                        for (boolean rename : new boolean[]{false,true}) {
                            player.bA.d = creative;
                            xk container = new xk(new wm(player), null, null, player);
                            zx base = new zx(zw.b(276),1,900);
                            base.c(penalty);
                            base.a(aci.c(16),1);
                            container.a(0).d(base);
                            if (donor != 0) {
                                zx right = new zx(zw.b(donor), donor==264 ? 4 : 1, donor==276 ? 1100 : 0);
                                if (donor==403) {
                                    Map<Integer,Integer> enchantments = new LinkedHashMap<>();
                                    enchantments.put(16,1);
                                    ack.a(enchantments,right);
                                }
                                container.a(1).d(right);
                            }
                            if (rename) container.a("Blade");
                            zx result = container.a(2).d();
                            out.printf("%d %d %d %d %d %d %d %d %d%n",penalty,creative?1:0,donor,rename?1:0,
                                container.a,materials.getInt(container), result==null?-1:result.i(),
                                result==null?-1:result.A(),result==null?-1:ack.a(16,result));
                        }
        }
    }
}
