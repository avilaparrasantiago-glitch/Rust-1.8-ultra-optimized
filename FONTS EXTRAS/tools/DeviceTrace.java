import java.io.*;
import java.util.*;

public class DeviceTrace extends RedstoneTrace {
    final Map<cj,akw> tiles=new HashMap<>();
    final List<pk> spawned=new ArrayList<>();
    public akw s(cj q){return tiles.get(q);}
    public void a(cj q,akw tile){tile.a(this);tile.a(q);tiles.put(q,tile);}
    public void b(cj q,akw tile){}
    public void e(cj q,afh block){}
    public List<pk> a(pk excluded,aug box,com.google.common.base.Predicate<? super pk> predicate){return Collections.emptyList();}
    public boolean d(pk entity){spawned.add(entity);return true;}
    public void a(wn ignored,int event,cj q,int data){}
    public void a(double x,double y,double z,String sound,float volume,float pitch){}
    public void a(cy particle,double x,double y,double z,double vx,double vy,double vz,int... args){}
    void set(cj q,int id,int meta){cells.put(q,afh.c(id).a(meta));}
    void pistons(PrintWriter out)throws Exception{
        java.lang.reflect.Method powered=als.class.getDeclaredMethod("a",adm.class,cj.class,cq.class);
        powered.setAccessible(true);
        for(cq dir:cq.values())for(int dy=-1;dy<=2;dy++)for(int x=-1;x<=1;x++)for(int z=-1;z<=1;z++){
            if(x==0 && dy==0 && z==0)continue;
            cells.clear();set(p,33,dir.ordinal());set(new cj(x,64+dy,z),152,0);
            out.printf("Q %d %d %d %d %d%n",dir.ordinal(),x,dy,z,(Boolean)powered.invoke(afh.c(33),this,p,dir)?1:0);
        }
        for(int count=0;count<=13;count++)for(int slime=0;slime<2;slime++){
            cells.clear();set(p,33,5);
            for(int x=1;x<=count;x++)set(new cj(x,64,0),x==1 && slime==1?165:1,0);
            if(slime==1)set(new cj(1,64,1),1,0);
            alw plan=new alw(this,p,cq.f,true);
            boolean can=plan.a();
            out.printf("P %d %d %d %d%n",count,slime,can?1:0,can?plan.c().size():0);
        }
    }
    void wireAndOrder(PrintWriter out){
        for(int mask=0;mask<16;mask++){
            cells.clear();set(p,55,13);
            for(int f=2;f<6;f++) if((mask&(1<<(f-2)))!=0)set(p.a(cq.values()[f]),55,0);
            out.printf("W %d",mask);
            for(cq dir:cq.values())out.printf(" %d",afh.c(55).a(this,p,p(p),dir.d()));
            out.println();
        }
        List<adw> entries=new ArrayList<>();
        int[] priorities={0,-1,-3,-1,-2,0};
        for(int i=0;i<priorities.length;i++){
            adw entry=new adw(new cj(i,64,0),afh.c(93)).a(i==4?3L:2L);
            entry.a(priorities[i]);entries.add(entry);
        }
        Collections.sort(entries);
        out.print("O");for(adw entry:entries)out.printf(" %d",entry.a.n());out.println();
    }
    int sky;boolean raining;
    public long L(){return now;}
    public int b(ads kind,cj q){return sky;}
    public int ab(){return a(1.0F);}
    public float j(float partial){return raining?1:0;}
    void daylight(PrintWriter out){
        for(int id:new int[]{151,178}) for(int rain=0;rain<=1;rain++)for(int light:new int[]{0,7,15}) for(now=0;now<24000;now+=1000){
            x.c(now);raining=rain!=0;sky=light;set(p,id,0);
            ((aga)afh.c(id)).f(this,p);
            out.printf("S %d %d %d %d %d%n",id,rain,sky,now,p(p).c().c(p(p)));
        }
    }
    void torch(PrintWriter out){
        cells.clear();events.clear();set(p,76,5);set(p.b(),1,0);
        for(now=0;now<=205;now++){
            if(now<=45 && now%3==0){
                set(new cj(1,63,0),69,now%6==0?9:1);
                alz state=p(p);state.c().a(this,p,state,afh.c(69));
            }
            while(!events.isEmpty() && events.peek().time<=now){
                Event e=events.remove();alz state=p(p);
                if(state.c()==e.block)e.block.b(this,p,state,s);
            }
            out.printf("T %d %d%n",now,afh.a(p(p).c()));
        }
    }
    void hopper(PrintWriter out){
        cells.clear();tiles.clear();
        set(p,154,0);set(p.b(),23,0);set(p.a(),23,0);
        alj hopper=new alj();alc above=new alc(),below=new alc();
        a(p,hopper);a(p.a(),above);a(p.b(),below);
        above.a(0,new zx(zw.b(1),5));
        for(now=0;now<43;now++){
            set(p,154,now>=10 && now<22?8:0);
            hopper.E();hopper.c();
            out.printf("H %d %d %d %d%n",now,count(above),count(hopper),count(below));
        }
    }
    static int count(og inv){int count=0;for(int i=0;i<inv.o_();i++)if(inv.a(i)!=null)count+=inv.a(i).b;return count;}
    void dispenser(PrintWriter out,int id,int item){
        cells.clear();events.clear();tiles.clear();spawned.clear();
        set(p,id,5);set(rear,152,0);
        alc inv=new alc();a(p,inv);inv.a(0,new zx(zw.b(item),2));
        for(now=0;now<10;now++){
            alz state=p(p);
            if(now==0 || now==1){
                if(now==1)set(rear,0,0);
                state.c().a(this,p,state,afh.c(152));
            }
            while(!events.isEmpty() && events.peek().time<=now){
                Event e=events.remove();state=p(p);if(e.block==state.c())e.block.b(this,p,state,s);
            }
            int fuse=spawned.isEmpty() || !(spawned.get(0) instanceof vj)?-1:((vj)spawned.get(0)).a;
            out.printf("D %d %d %d %d %d %d %d%n",id,item,now,p(p).c().c(p(p)),count(inv),spawned.size(),fuse);
        }
    }
    public static void main(String[] args)throws Exception{
        kb.c();DeviceTrace w=new DeviceTrace();
        try(PrintWriter out=new PrintWriter(args[0],"UTF-8")){
            w.pistons(out);w.wireAndOrder(out);w.daylight(out);w.torch(out);w.hopper(out);
            for(int id:new int[]{23,158}) for(int item:new int[]{1,262,46}) w.dispenser(out,id,item);
        }
    }
}
