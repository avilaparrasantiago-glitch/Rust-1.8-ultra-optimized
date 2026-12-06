import java.io.*;
import java.util.*;

// A one-component circuit. Vanilla computes input, scheduling priority, delay
// and every state transition. The host supplies only cells and a ticking clock.
public class RedstoneTrace extends RedstoneReference.World {
    final cj p = new cj(0,64,0), rear = new cj(0,64,1);
    int now, seq;
    static class Event {
        int time,priority,seq; afh block;
        Event(int t,int pr,int s,afh b){time=t;priority=pr;seq=s;block=b;}
    }
    final PriorityQueue<Event> events = new PriorityQueue<>(
        Comparator.comparingInt((Event e)->e.time).thenComparingInt(e->e.priority).thenComparingInt(e->e.seq));
    public long K(){return now;}
    public boolean a(cj q,afh b){return q.equals(p) && events.stream().anyMatch(e->e.block==b);}
    public void a(cj q,afh b,int delay){a(q,b,delay,0);}
    public void a(cj q,afh b,int delay,int priority){
        if(q.equals(p) && !a(q,b)) events.add(new Event(now+delay,priority,seq++,b));
    }
    public boolean a(cj q,alz state,int flags){cells.put(q,state);return true;}
    public void c(cj q,afh block){}
    public void a(cj q,afh block,cq side){}
    void scenario(PrintWriter out,int id,int meta,int pulse,int length){
        events.clear();cells.clear();
        cells.put(p,afh.c(id).a(meta));
        cells.put(p.b(),afi.b.Q());
        for(now=0;now<length;now++){
            if(now==0 || now==pulse){
                cells.put(rear,afh.c(now==0?152:0).Q());
                alz state=p(p);
                state.c().a(this,p,state,afh.c(152));
            }
            while(!events.isEmpty() && events.peek().time<=now){
                Event e=events.remove();alz state=p(p);
                if(state.c()==e.block)e.block.b(this,p,state,s);
            }
            alz state=p(p);
            out.printf("%d %d %d %d %d%n",id,meta,pulse,now,afh.a(state.c())*16+state.c().c(state));
        }
    }
    public static void main(String[] args)throws Exception{
        kb.c(); RedstoneTrace w=new RedstoneTrace();
        try(PrintWriter out=new PrintWriter(args[0],"UTF-8")){
            for(int delay:new int[]{0,4,8,12}) for(int pulse:new int[]{1,3,10})
                w.scenario(out,93,delay,pulse,22);
            for(int pulse:new int[]{1,3,10}) w.scenario(out,123,0,pulse,18);
        }
    }
}
