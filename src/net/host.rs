use super::{Packet, input::Action, lanes};
use std::{
    future::Future,
    io,
    net::{IpAddr, SocketAddr},
    sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize},
};
use uuid::Uuid;

pub struct Identity {
    pub uuid: Uuid,
    pub name: String,
    pub ip: IpAddr,
}

pub struct ConnectionCounters<'a> {
    pub players: &'a AtomicUsize,
    pub dropped: &'a AtomicU64,
    pub body_bytes: &'a AtomicU64,
    pub wire_bytes: &'a AtomicU64,
    pub io_connections: &'a [AtomicU64],
}

pub struct Admission {
    pub(crate) id: i32,
    pub(crate) identity: Identity,
    pub(crate) inbox: lanes::Consumer<Action>,
    pub(crate) out: lanes::Producer<Packet>,
    pub(crate) in_limbo: bool,
}

pub enum AdmissionError {
    Profile(io::Error),
    Busy,
}

/// Application services required by the Protocol 47 listener.
pub trait SessionHost: Send + Sync + 'static {
    type Profiles: Send + Sync;
    type Forwarding: Send + Sync;

    fn listen_address(&self) -> SocketAddr;
    fn start_metrics(&self) -> impl Future<Output = io::Result<()>>;
    fn io_cores(&self) -> &[core_affinity::CoreId];
    fn max_players(&self) -> usize;
    fn motd(&self) -> &str;
    fn counters(&self) -> ConnectionCounters<'_>;
    fn next_id(&self) -> &AtomicI32;
    fn stopping(&self) -> &AtomicBool;
    fn identify(
        forward: Option<&Self::Forwarding>,
        host: &str,
        name: &str,
        ip: IpAddr,
    ) -> io::Result<Identity>;
    fn admit(
        &self,
        profiles: &Self::Profiles,
        player: Admission,
    ) -> impl Future<Output = Result<(), AdmissionError>>;
}
