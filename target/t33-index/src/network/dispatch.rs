use super::{Network, Socket, TcpStream, read_frames, session};
use bytes::BytesMut;
use core_affinity::CoreId;
use std::{
    cell::RefCell,
    io,
    net::{IpAddr, TcpStream as StdStream},
    rc::Rc,
    sync::{Arc, atomic::Ordering::Relaxed},
    thread::{self, JoinHandle},
};
use tokio::sync::{OwnedSemaphorePermit, mpsc, oneshot};

pub(super) struct Connection {
    pub stream: StdStream,
    pub ip: IpAddr,
    pub permit: OwnedSemaphorePermit,
}

pub(super) struct Dispatch {
    senders: Vec<mpsc::Sender<Connection>>,
    threads: Vec<JoinHandle<()>>,
    next: usize,
}

impl Dispatch {
    pub async fn start(net: &Arc<Network>) -> io::Result<Self> {
        let mut pool = Self {
            senders: Vec::new(),
            threads: Vec::new(),
            next: 0,
        };
        for (index, &core) in net.manager.io_cores().iter().enumerate() {
            let (tx, rx) = mpsc::channel(32);
            let (ready, started) = oneshot::channel();
            let net = net.clone();
            let thread = thread::Builder::new()
                .name(format!("net-{}", core.id))
                .spawn(move || {
                    run(core, index, rx, net, ready);
                })?;
            pool.senders.push(tx);
            pool.threads.push(thread);
            started.await.map_err(io::Error::other)??;
        }
        Ok(pool)
    }

    pub async fn submit(&mut self, connection: Connection) -> io::Result<()> {
        self.senders[self.next]
            .send(connection)
            .await
            .map_err(|_| io::Error::other("network worker stopped"))?;
        self.next = (self.next + 1) % self.senders.len();
        Ok(())
    }
}

impl Drop for Dispatch {
    fn drop(&mut self) {
        self.senders.clear();
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                eprintln!("Network worker panicked");
            }
        }
    }
}

fn run(
    core: CoreId,
    index: usize,
    mut rx: mpsc::Receiver<Connection>,
    net: Arc<Network>,
    ready: oneshot::Sender<io::Result<()>>,
) {
    if !core_affinity::set_for_current(core) {
        let _ = ready.send(Err(io::Error::other(format!(
            "could not pin network worker to CPU {}",
            core.id
        ))));
        return;
    }
    #[cfg(target_os = "linux")]
    let runtime = tokio_uring::Runtime::new(&tokio_uring::builder());
    #[cfg(not(target_os = "linux"))]
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let runtime = match runtime {
        Ok(runtime) => runtime,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let work = async move {
        let buffers = Rc::new(RefCell::new(Vec::new()));
        if ready.send(Ok(())).is_err() {
            return;
        }
        while let Some(conn) = rx.recv().await {
            let stream = match attach(conn.stream) {
                Ok(stream) => stream,
                Err(e) => {
                    eprintln!("Could not attach connection: {e}");
                    continue;
                }
            };
            net.manager.metrics.io_connections[index].fetch_add(1, Relaxed);
            let net = net.clone();
            let mut pending = FrameBuffer::take(&buffers);
            tokio::task::spawn_local(async move {
                let sock = Socket(stream);
                let (tx, rx) = mpsc::channel(4);
                tokio::select! {
                    _ = read_frames(&sock, tx, &mut pending) => {},
                    _ = session(&sock, rx, &net, conn.ip, conn.permit) => {},
                }
            });
        }
    };
    #[cfg(target_os = "linux")]
    runtime.block_on(work);
    #[cfg(not(target_os = "linux"))]
    tokio::task::LocalSet::new().block_on(&runtime, work);
}

fn attach(stream: StdStream) -> io::Result<TcpStream> {
    stream.set_nodelay(true)?;
    #[cfg(target_os = "linux")]
    {
        Ok(TcpStream::from_std(stream))
    }
    #[cfg(not(target_os = "linux"))]
    {
        TcpStream::from_std(stream)
    }
}

pub(super) const READ_SIZE: usize = 8192;
const IDLE_BUFFERS: usize = 16;

pub(super) struct FrameBuffer {
    pub(super) reusable: bool,
    pub(super) bytes: BytesMut,
    pool: Rc<RefCell<Vec<BytesMut>>>,
}

impl FrameBuffer {
    fn take(pool: &Rc<RefCell<Vec<BytesMut>>>) -> Self {
        let bytes = pool
            .borrow_mut()
            .pop()
            .unwrap_or_else(|| BytesMut::with_capacity(READ_SIZE));
        Self {
            bytes,
            reusable: true,
            pool: pool.clone(),
        }
    }
}

impl Drop for FrameBuffer {
    fn drop(&mut self) {
        let mut idle = self.pool.borrow_mut();
        if !self.reusable || idle.len() >= IDLE_BUFFERS || self.bytes.capacity() > READ_SIZE {
            return;
        }
        self.bytes.clear();
        if self.bytes.try_reclaim(READ_SIZE) && self.bytes.capacity() == READ_SIZE {
            idle.push(std::mem::take(&mut self.bytes));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_buffers_reuse_storage_without_retaining_large_frames() {
        let pool = Rc::new(RefCell::new(Vec::new()));
        let mut first = FrameBuffer::take(&pool);
        first.bytes.extend_from_slice(b"previous session");
        let ptr = first.bytes.as_ptr();
        drop(first);
        let mut next = FrameBuffer::take(&pool);
        assert!(next.bytes.is_empty());
        assert_eq!(next.bytes.as_ptr(), ptr);
        next.bytes.reserve(READ_SIZE + 1);
        drop(next);
        assert!(pool.borrow().is_empty());
    }
}
