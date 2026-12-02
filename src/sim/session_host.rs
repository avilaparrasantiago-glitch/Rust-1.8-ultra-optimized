use super::{Manager, Player};
use crate::{
    infra::{
        identity::{self, Forwarding, Identity},
        metrics,
        profiles::Profiles,
    },
    net::{
        host::{Admission, AdmissionError, ConnectionCounters, SessionHost},
        invalid,
    },
};
use std::{
    io,
    net::{IpAddr, SocketAddr},
    sync::atomic::{AtomicBool, AtomicI32},
};

impl SessionHost for Manager {
    type Profiles = Profiles;
    type Forwarding = Forwarding;

    fn listen_address(&self) -> SocketAddr {
        self.cfg.listen
    }
    fn io_cores(&self) -> &[core_affinity::CoreId] {
        self.io_cores()
    }
    fn max_players(&self) -> usize {
        self.cfg.max_players
    }
    fn motd(&self) -> &str {
        &self.cfg.motd
    }
    fn next_id(&self) -> &AtomicI32 {
        &self.next
    }
    fn stopping(&self) -> &AtomicBool {
        &self.stopping
    }
    fn counters(&self) -> ConnectionCounters<'_> {
        ConnectionCounters {
            players: &self.metrics.players,
            dropped: &self.metrics.dropped,
            body_bytes: &self.metrics.body_bytes,
            wire_bytes: &self.metrics.wire_bytes,
            io_connections: &self.metrics.io_connections,
        }
    }
    async fn start_metrics(&self) -> io::Result<()> {
        let listener = tokio::net::TcpListener::bind(self.cfg.metrics).await?;
        tokio::task::spawn_local(metrics::serve(listener, self.metrics.clone()));
        Ok(())
    }
    fn identify(
        forward: Option<&Forwarding>,
        host: &str,
        name: &str,
        ip: IpAddr,
    ) -> io::Result<Identity> {
        if !identity::username(name) {
            return Err(invalid("invalid username"));
        }
        match forward {
            Some(f) => f.verify(host, name),
            None => Ok(identity::offline(name, ip)),
        }
    }
    async fn admit(&self, profiles: &Profiles, request: Admission) -> Result<(), AdmissionError> {
        let Admission {
            id,
            identity,
            inbox,
            out,
            in_limbo,
        } = request;
        let (lease, profile) = profiles
            .claim(identity.uuid)
            .await
            .map_err(AdmissionError::Profile)?;
        let mut player = Box::new(Player::new(id, identity, inbox, out));
        player.restore(lease, profile);
        if let Some(&speed) = self
            .cfg
            .spectator_flight_multipliers
            .get(&player.identity.uuid)
        {
            player.mode = 3;
            player.flying = true;
            player.spectator_flight_multiplier = speed;
        }
        self.enter(&self.cfg.worlds[0], player, in_limbo)
            .map_err(|_| AdmissionError::Busy)
    }
}
