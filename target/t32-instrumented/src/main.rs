use std::{alloc::{GlobalAlloc,Layout,System}, cell::Cell, io::{Write,Result}, net::TcpListener, sync::atomic::{AtomicU64,Ordering::Relaxed}};
struct Meter;
#[global_allocator]
static METER:Meter=Meter;
static WORLD:AtomicU64=AtomicU64::new(0);
thread_local! { static IS_WORLD:Cell<Option<bool>>=const{Cell::new(None)}; }
fn record(){
    let _=IS_WORLD.try_with(|state|{
        let yes=match state.get(){
            Some(value)=>value,
            None=>{
                state.set(Some(false));
                let value=std::thread::current().name().is_some_and(|n|n.starts_with("world-"));
                state.set(Some(value));
                value
            }
        };
        if yes{WORLD.fetch_add(1,Relaxed);}
    });
}
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self,l:Layout)->*mut u8{record();unsafe{System.alloc(l)}}
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8{record();unsafe{System.alloc_zeroed(l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{record();unsafe{System.realloc(p,l,n)}}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
}
mod server {
    include!("../../../src/main.rs");
    pub fn start()->std::io::Result<()>{main()}
}
fn main()->Result<()>{
    if std::env::args().any(|a|a=="--config"){
        let listener=TcpListener::bind("127.0.0.1:0")?;
        std::fs::write(std::env::var_os("T32_ALLOC_PORT").unwrap(),listener.local_addr()?.port().to_string())?;
        std::thread::spawn(move||{
            for mut socket in listener.incoming().flatten(){let _=writeln!(socket,"{}",WORLD.load(Relaxed));}
        });
    }
    server::start()
}

