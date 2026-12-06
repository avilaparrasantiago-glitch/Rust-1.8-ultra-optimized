import java.io.*;
import java.util.*;

// Vanilla neighbor dispatch, wire propagation and block callbacks. An in-memory
// floor and the official NextTickListEntry comparator keep the example deterministic.
public class LineTrace extends RedstoneReference.World {
    final TreeSet<adw> events=new TreeSet<>();
    final Set<adw> pending=new HashSet<>();
    int tick;
    public long K(){return tick;}
    public boolean e(cj pos){return true;}
    public alz p(cj pos){return cells.getOrDefault(pos,pos.o()<64?afi.b.Q():afi.a.Q());}
    public void b(cj from,cj to){}
    public boolean a(cj pos,afh block){return pending.contains(new adw(pos,block));}
    public void a(cj pos,afh block,int delay){a(pos,block,delay,0);}
    public void a(cj pos,afh block,int delay,int priority){
        adw e=new adw(pos,block).a((long)tick+delay);e.a(priority);
        if(pending.add(e))events.add(e);
    }
    public boolean a(cj pos,alz state,int flags){
        alz old=p(pos);
        if(old==state)return false;
        cells.put(pos,state);
        if(old.c()!=state.c()){old.c().b(this,pos,old);state.c().c(this,pos,state);}
        if((flags&1)!=0)c(pos,old.c());
        return true;
    }
    void run(PrintWriter out){
        for(int x=1;x<=5;x++)cells.put(new cj(x,64,0),afh.c(x==3?93:x==5?123:55).a(x==3?5:0));
        for(tick=0;tick<36;tick++){
            if(tick==0 || tick==1 || tick==12 || tick==24)
                a(new cj(0,64,0),afh.c(tick==0 || tick==12?152:0).Q(),3);
            while(!events.isEmpty() && events.first().b<=tick){
                adw e=events.pollFirst();pending.remove(e);
                alz state=p(e.a);if(state.c()==e.a())state.c().b(this,e.a,state,s);
            }
            out.print(tick);
            for(int x=0;x<=5;x++){
                alz v=p(new cj(x,64,0));out.printf(" %d",afh.a(v.c())*16+v.c().c(v));
            }
            out.println();
        }
    }
    public static void main(String[] args)throws Exception{
        kb.c();try(PrintWriter out=new PrintWriter(args[0],"UTF-8")){new LineTrace().run(out);}
    }
}
