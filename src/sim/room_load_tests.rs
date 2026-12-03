use super::*;
use crate::infra::config::{Config, WorldDistances};
use crate::infra::identity::Identity;
use crate::net::input::Action;
use crate::net::lanes;
use crate::sim::entities::EntityArena;
use crate::world::arena::{Template, World};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering::Acquire;
use std::time::{Duration, Instant};

// Drive the production tick with already-admitted local sessions. The TCP load
// driver independently measures login, socket delivery and client backpressure.
#[test]
#[ignore = "10,000 simultaneous player sessions; run explicitly for T3.3"]
fn ten_thousand_players_through_room_pipeline() {
    let (mut room, rx) = local_room(Template::flat(0), None);
    let mut clients = Vec::with_capacity(10000);
    for (count, tier, visible) in [
        (150, 0, 149),
        (151, 1, 150),
        (501, 2, 120),
        (1001, 3, 100),
        (3001, 4, 85),
        (5001, 5, 70),
        (8001, 6, 60),
        (10000, 6, 60),
    ] {
        for i in clients.len()..count {
            let (actions, input) = lanes::bounded(1);
            let (out, packets) = lanes::bounded(192);
            let id = i as i32 + 1;
            let identity = Identity {
                name: format!("Load{id}"),
                uuid: uuid::Uuid::from_u128(id as u128),
                ip: [127, 0, 0, 1].into(),
            };
            let mut p = Player::new(id, identity, input, out);
            // This fixture has no non-player entities.
            p.seen_entities.shrink_to_fit();
            p.pos = [0.5, 64., 0.5];
            p.center = Some((0, 0));
            p.loaded.insert((0, 0));
            p.output.staged = true;
            clients.push((actions, packets));
            room.players.push(p);
        }
        room.run(&rx);
        assert_eq!(room.tier.0, tier);
        for (p, (_, packets)) in room.players.iter().zip(&clients) {
            assert_eq!(p.seen.len(), visible);
            assert!(!p.failed.load(Acquire));
            while packets.try_recv().is_ok() {}
        }
    }
    // All bots send one action in the same cell. The bounded round-robin must
    // reach even the last occupant without admitting more than 256 per tick.
    for (actions, _) in &clients {
        actions.try_send(Action::Sprint(true)).unwrap();
    }
    let mut served = 0;
    let mut elapsed = Vec::with_capacity(120);
    for _ in 0..120 {
        let start = Instant::now();
        room.run(&rx);
        elapsed.push(start.elapsed());
        let now = room.players.iter().filter(|p| p.sprint).count();
        assert!(now - served <= 256);
        served = now;
        for (_, packets) in &clients {
            while packets.try_recv().is_ok() {}
        }
    }
    assert_eq!(served, 10000);
    let late = elapsed
        .iter()
        .filter(|d| **d > Duration::from_millis(50))
        .count();
    elapsed.sort_unstable();
    eprintln!(
        "10000 local sessions, 120 ticks: p50 {:?}, p95 {:?}, p99 {:?}, overruns {late}",
        elapsed[59], elapsed[113], elapsed[118]
    );
    room.mgr.shutdown();
}

fn local_room(
    template: Template,
    limits: Option<WorldDistances>,
) -> (Room, crossbeam_channel::Receiver<(Box<Player>, bool)>) {
    let mut cfg = Config {
        worlds: Vec::new(),
        ..Config::default()
    };
    if let Some(distances) = limits {
        cfg.world_distances.insert("load".to_owned(), distances);
    }
    let mgr = Manager::new(cfg, template, 1).unwrap();
    let (enter, rx) = crossbeam_channel::bounded(1);
    let (notices, notifications) = crossbeam_channel::bounded(1);
    let room = Room {
        arrivals: Vec::with_capacity(16),
        tier: Default::default(),
        targets: Default::default(),
        cell_counts: HashMap::new(),
        active_centers: Vec::new(),
        events: Default::default(),
        distances: limits.unwrap_or(WorldDistances {
            simulation_distance: 1,
            horizon_view_distance: 1,
        }),
        horizon: None,
        strongholds: None,
        dimension: 0,
        end_origin_pending: false,
        world: World::new("load".into(), mgr.template.clone()),
        generation: None,
        notifications,
        scripts: None,
        store: None,
        circuit: Default::default(),
        changed: Vec::new(),
        furnaces: HashMap::new(),
        autosave: false,
        mgr: mgr.clone(),
        local: Arc::new(Lane {
            notices,
            enter,
            occupants: AtomicUsize::new(0),
        }),
        players: Vec::with_capacity(10000),
        last_bulk: None,
        entities: EntityArena::with_capacity(1),
        tick: 39,
        signs: HashMap::new(),
        time: 0,
        weather: false,
        grid: HashMap::new(),
    };
    (room, rx)
}

#[test]
#[ignore = "release measurement of allocations and latency across complete room ticks"]
fn dense_horizon_tick_timing() {
    use crate::allocations::ALLOCATIONS;
    let limits = WorldDistances {
        simulation_distance: 8,
        horizon_view_distance: 64,
    };
    let (mut room, rx) = local_room(Template::flat(64), Some(limits));
    room.horizon =
        Some(horizon::Horizon::new(room.world.template.clone(), room.distances).unwrap());
    let mut clients = Vec::new();
    for i in 0..8 {
        let (actions, input) = lanes::bounded(8);
        let (output, packets) = lanes::bounded(512);
        let identity = crate::infra::identity::offline(&format!("View{i}"), [127, 0, 0, 1].into());
        room.join(Box::new(Player::new(i + 1, identity, input, output)), false);
        clients.push((actions, packets));
    }
    let mut ticks = Vec::with_capacity(160);
    let mut allocations = 0;
    let mut far_before = 0;
    for tick in 0..200 {
        let start = Instant::now();
        ALLOCATIONS.with(|count| count.set(Some(0)));
        room.run(&rx);
        let count = ALLOCATIONS.with(|count| count.replace(None)).unwrap();
        let elapsed = start.elapsed();
        if tick == 39 {
            far_before = room
                .players
                .iter()
                .map(|p| p.far_loaded.len())
                .sum::<usize>();
        }
        if tick >= 40 {
            allocations += count;
            ticks.push(elapsed);
        }
        for (actions, packets) in &clients {
            while let Ok(packet) = packets.try_recv() {
                let mut wire = crate::net::wire::Cursor(packet.body());
                if wire.var().unwrap() == 0 {
                    actions
                        .try_send(Action::KeepAlive(wire.var().unwrap()))
                        .unwrap();
                }
            }
        }
        if tick == 0 {
            for player in &mut room.players {
                player.pending = None; // Local sessions acknowledge their spawn.
            }
        }
        std::thread::sleep(Duration::from_millis(50).saturating_sub(start.elapsed()));
    }
    let far_after = room
        .players
        .iter()
        .map(|p| p.far_loaded.len())
        .sum::<usize>();
    assert_eq!(room.players.len(), 8);
    assert!(far_after > far_before);
    ticks.sort_unstable();
    let overruns = ticks
        .iter()
        .filter(|&&d| d > Duration::from_millis(50))
        .count();
    eprintln!(
        "8 sessions, 160 ticks: p50 {:?}, p95 {:?}, p99 {:?}, max {:?}, overruns {overruns}, room-thread allocations {allocations}, distant deliveries {}",
        ticks[79],
        ticks[151],
        ticks[158],
        ticks[159],
        far_after - far_before
    );
    room.mgr.shutdown();
    assert_eq!(overruns, 0);
    assert_eq!(allocations, 0);
}
