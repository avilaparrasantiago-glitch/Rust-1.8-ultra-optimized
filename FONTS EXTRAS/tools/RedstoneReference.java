import java.io.*;
import java.util.*;

// Compile beside TerrainReference with the official dedicated server on the classpath.
public class RedstoneReference {
    static final cj center = new cj(0, 64, 0);
    static class World extends TerrainReference.World {
        Map<cj,alz> cells = new HashMap<>();
        World() { super(0); }
        public alz p(cj pos) { return cells.getOrDefault(pos, afi.a.Q()); }
        public akw s(cj pos) { return null; }
    }

    public static void main(String[] args) throws Exception {
        kb.c();
        World w = new World();
        try (PrintWriter items=new PrintWriter(args[1],"UTF-8")) {
            for (zw item:zw.e) items.printf("%d %s %d%n",zw.b(item),zw.e.c(item),item.j());
        }
        try (PrintWriter out = new PrintWriter(args[0], "UTF-8")) {
            for (int id = 0; id <= 197; id++) {
                afh b = afh.c(id);
                w.cells.put(center, b.Q());
                out.printf("B %d %d %d %d%n", id, b.v()?1:0,
                    als.a(b,w,center,cq.f,false)?1:0, als.a(b,w,center,cq.f,true)?1:0);
            }
            for (int id=0;id<=197;id++) out.printf("R %d %d%n",id,Float.floatToIntBits(afh.c(id).a((pk)null)));
            for (int id : new int[]{28,55,69,70,72,75,76,77,93,94,131,143,147,148,151,152,178}) {
                afh b = afh.c(id);
                for (int meta=0; meta<16; meta++) {
                    alz state;
                    try { state = b.a(meta); } catch (IllegalArgumentException invalidMetadata) { continue; }
                    if (b.c(state)!=meta) continue;
                    w.cells.put(center,state);
                    out.printf("P %d %d",id,meta);
                    // The Vanilla argument points from the receiver to the source.
                    for (cq face : cq.values()) out.printf(" %d %d",
                        b.a(w,center,state,face.d()), b.b(w,center,state,face.d()));
                    out.println();
                }
            }
            for (int meta=0;meta<16;meta++) {
                agd b=(agd)afh.c(93);
                out.printf("D %d %d%n",meta,b.d(b.a(meta)));
            }
            afx comp=(afx)afh.c(149);
            for (int mode : new int[]{0,4}) for (int rear=0;rear<16;rear++) for (int side=0;side<16;side++) {
                alz state=comp.a(mode);
                cq direction=(cq)state.b(age.O);
                w.cells.clear();
                w.cells.put(center.a(direction),afh.c(55).a(rear));
                w.cells.put(center.a(direction.e()),afh.c(55).a(side));
                java.lang.reflect.Method method=afx.class.getDeclaredMethod("j",adm.class,cj.class,alz.class);
                method.setAccessible(true);
                out.printf("C %d %d %d %d %d%n",mode,rear,side,(Integer)method.invoke(comp,w,center,state),
                    comp.e(w,center,state)?1:0);
            }
        }
    }
}
