mod actions;
pub(crate) use actions::RoomCommands;
mod streaming;

use super::{
    elastic,
    entities::EntityArena,
    generation, horizon,
    inventory::Inventory,
    visibility,
    world_manager::{Lane, Manager},
};
use crate::{ infra::identity::Identity, net::{
        input::Action,
        lanes,
        packets::{self as p, Stack},
        wire::{Packet, WriteWire},
    }, world::arena::{BlockPos, ColumnPos, World, column} };
use bytes::BufMut;
use crossbeam_channel::Receiver;
use std::{
    collections::BTreeMap,
    collections::{HashMap, HashSet},
    io,
    sync::{
        Arc,
        atomic::{
            AtomicBool,
            Ordering::{Relaxed, Release},
        },
    },
    time::{Duration, Instant},
};

pub(crate) const ENTITIES_PER_ROOM: usize = 1024;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Window {
    Table(BlockPos),
    Furnace(BlockPos),
}
pub struct Player {
    pub lease: Option<crate::infra::profiles::Lease>,
    pub id: i32,
    pub identity: Identity,
    pub pos: [f64; 3],
    pub look: [f32; 2],
    pub(super) view: visibility::View,
    pub mode: u8,
    pub hp: f32,
    pub xp: i32,
    pub scores: HashMap<String, i32>,
    pub team: String,
    pub inv: Inventory,
    pub(super) input: lanes::Consumer<Action>,
    pub(super) output: Outbox,
    pub(super) actions: std::collections::VecDeque<Action>,
    pub(super) disconnected: bool,
    pub(super) allowance: usize,
    pub(super) review_visibility: bool,
    pub(super) removed: Vec<i32>,
    pub(super) next_seen: HashMap<i32, u64>,
    pub(super) candidates: std::collections::BinaryHeap<(u64, i32, usize)>,
    pub(super) failed: AtomicBool,
    pub ground: bool,
    pub flying: bool,
    pub(crate) spectator_flight_multiplier: f32,
    pub(super) sprint: bool,
    pub(super) fall: f64,
    pub spawn: [f64; 3],
    pub(super) pending: Option<([f64; 3], u64)>,
    pub(crate) window: Option<Window>,
    pub(super) table: [Option<Stack>; 9],
    pub(super) dig: Option<(BlockPos, u64, u16)>,
    pub age: u64,
    pub(super) keep: Option<(i32, u64)>,
    pub(super) last_hit: u64,
    pub(super) credit: u32,
    pub(super) loaded: HashSet<ColumnPos>,
    pub(super) pending_cols: Vec<ColumnPos>,
    pub(super) far_loaded: HashSet<ColumnPos>,
    pub(super) far_pending: Vec<ColumnPos>,
    pub(super) far_unload: Vec<ColumnPos>,
    pub(super) far_overlay: Option<(ColumnPos, Option<BlockPos>)>,
    pub(super) center: Option<ColumnPos>,
    pub(super) seen: HashMap<i32, u64>,
    pub(super) seen_entities: visibility::Seen,
    pub(super) revision: u64,
    pub(super) moved_tick: f64,
    pub(super) previous: [f64; 3],
    pub kills: i32,
    pub deaths: i32,
}
pub(super) struct Outbox {
    pub(super) wire: lanes::Producer<Packet>,
    pub(super) pending: std::cell::RefCell<Vec<Packet>>,
    pub(super) staged: bool,
}

impl Outbox {
    fn new(wire: lanes::Producer<Packet>) -> Self {
        Self {
            wire,
            pending: std::cell::RefCell::new(Vec::with_capacity(192)),
            staged: false,
        }
    }
    pub(super) fn remaining(&self) -> usize {
        self.wire
            .remaining()
            .saturating_sub(self.pending.borrow().len())
    }
    fn try_send(&self, packet: Packet) -> Result<(), ()> {
        if self.staged {
            if self.remaining() == 0 {
                return Err(());
            }
            self.pending.borrow_mut().push(packet);
            Ok(())
        } else {
            self.wire.try_send(packet).map_err(|_| ())
        }
    }
    pub(super) fn flush(&mut self) -> bool {
        self.pending
            .get_mut()
            .drain(..)
            .all(|p| self.wire.try_send(p).is_ok())
    }
}
impl Player {
    pub(crate) fn new(
        id: i32,
        identity: Identity,
        input: lanes::Consumer<Action>,
        output: lanes::Producer<Packet>,
    ) -> Self {
        Self {
            lease: None,
            id,
            identity,
            input,
            output: Outbox::new(output),
            actions: std::collections::VecDeque::with_capacity(48),
            disconnected: false,
            allowance: 48,
            review_visibility: true,
            removed: Vec::new(),
            next_seen: HashMap::new(),
            candidates: Default::default(),
            failed: AtomicBool::new(false),
            pos: [0.; 3],
            look: [0.; 2],
            view: visibility::View::new([0.; 2]),
            mode: 0,
            hp: 20.,
            xp: 0,
            scores: HashMap::new(),
            team: String::new(),
            inv: Inventory::default(),
            window: None,
            table: [None; 9],
            dig: None,
            ground: false,
            flying: false,
            spectator_flight_multiplier: 1.0,
            sprint: false,
            fall: 0.,
            spawn: [0.; 3],
            pending: None,
            age: 0,
            keep: None,
            last_hit: 0,
            credit: 200,
            loaded: HashSet::new(),
            pending_cols: Vec::new(),
            far_loaded: HashSet::new(),
            far_pending: Vec::new(),
            far_unload: Vec::new(),
            far_overlay: None,
            center: None,
            seen: HashMap::new(),
            seen_entities: visibility::empty_seen(),
            revision: 1,
            moved_tick: 0.,
            previous: [0.; 3],
            kills: 0,
            deaths: 0,
        }
    }
    pub fn restore(&mut self, lease: crate::infra::profiles::Lease, profile: crate::infra::profiles::Profile) {
        self.lease = Some(lease);
        self.xp = profile.xp;
        self.age = profile.age;
        self.deaths = profile.deaths;
        self.kills = profile.kills;
        self.team = profile.team;
        self.scores = profile.scores;
        self.inv.cursor = profile.cursor;
        if let Ok(slots) = profile.slots.try_into() {
            self.inv.slots = slots;
        }
        if let Ok(table) = profile.table.try_into() {
            self.table = table;
        }
    }
    pub(super) fn snapshot(&self) -> crate::infra::profiles::Profile {
        crate::infra::profiles::Profile {
            slots: self.inv.slots.to_vec(),
            table: self.table.to_vec(),
            cursor: self.inv.cursor,
            xp: self.xp,
            age: self.age,
            deaths: self.deaths,
            kills: self.kills,
            team: self.team.clone(),
            scores: self.scores.clone(),
        }
    }
    fn flight_multiplier(&self) -> f32 {
        if self.mode == 3 { self.spectator_flight_multiplier } else { 1.0 }
    }
    pub(crate) fn abilities(&self) -> Packet {
        p::abilities_with_speed(self.mode, self.flying, 0.05 * self.flight_multiplier())
    }
    pub fn send(&self, p: Packet) {
        if self.output.try_send(p).is_err() {
            self.failed.store(true, Release);
        }
    }
    pub fn tell(&self, s: impl Into<String>) {
        self.send(p::text(s));
    }
    pub fn teleport(&mut self, pos: [f64; 3]) {
        self.pos = pos;
        self.previous = pos;
        self.pending = Some((pos, self.age + 100));
        self.fall = 0.;
        self.moved_tick = 0.;
        self.center = None;
        self.revision += 1;
        self.send(p::position(pos, self.look));
    }
    pub(super) fn eye(&self) -> [f64; 3] {
        [self.pos[0], self.pos[1] + 1.62, self.pos[2]]
    }
    fn limited(&mut self, cost: u32) -> bool {
        if self.credit < cost {
            return true;
        }
        self.credit -= cost;
        false
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(lease) = self.lease.take() {
            lease.finish(self.snapshot());
        }
    }
}


type EyeLocations = ([(i32, i32); 3], Arc<std::sync::RwLock<Vec<[i32; 3]>>>);

pub struct Room {
    pub(super) arrivals: Vec<(Box<Player>, bool)>,
    pub(super) tier: elastic::Tier,
    pub(super) targets: elastic::Index,
    pub(super) cell_counts: HashMap<ColumnPos, (usize, usize)>,
    pub(super) active_centers: Vec<ColumnPos>,
    pub(super) events: std::collections::VecDeque<crate::scripting::Event>,
    pub(super) distances: crate::infra::config::WorldDistances,
    pub(super) horizon: Option<horizon::Horizon>,
    pub(super) strongholds: Option<EyeLocations>,
    pub(super) dimension: i32,
    pub(super) end_origin_pending: bool,
    pub(super) generation: Option<generation::Generation>,
    pub(super) notifications: Receiver<Packet>,
    pub world: World,
    pub mgr: Arc<Manager>,
    pub(super) local: Arc<Lane>,
    pub players: Vec<Player>,
    pub(super) entities: EntityArena,
    pub(super) last_bulk: Option<([ColumnPos; 2], Packet)>,
    pub(super) tick: u64,
    pub(super) circuit: crate::sim::redstone::Circuit,
    pub(super) changed: Vec<(BlockPos, u16)>,
    pub(super) furnaces: HashMap<BlockPos, crate::sim::crafting::Furnace>,
    pub(super) scripts: Option<crate::scripting::Scripts>,
    pub store: Option<crate::world::persistence::Store>,
    pub autosave: bool,
    pub(super) signs: HashMap<BlockPos, [serde_json::Value; 4]>,
    pub time: i64,
    pub weather: bool,
    pub(super) grid: HashMap<ColumnPos, Vec<usize>>,
}
pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}
impl Room {
    pub(super) fn join(&mut self, mut player: Box<Player>, transfer: bool) {
        player.output.staged = true;
        if self.dimension == 1 {
            for x in 98..=102 {
                for z in -2..=2 {
                    for y in 48..=51 {
                        let pos = (x, y, z);
                        let state = if y == 48 { 49 << 4 } else { 0 };
                        if self.world.block(pos) != state
                            && let Err(error) = self.set_block(pos, state)
                        {
                            self.local.occupants.fetch_sub(1, Release);
                            player.tell(format!("End arrival failed: {error}"));
                            return;
                        }
                    }
                }
            }
        }
        let Ok(spawn) = self.world.template.spawn() else {
            self.local.occupants.fetch_sub(1, Release);
            return;
        };
        player.window = None;
        player.dig = None;
        if transfer {
            player.send(p::respawn(
                if self.dimension == -1 { 0 } else { -1 },
                player.mode,
            ));
            player.send(p::respawn(self.dimension, player.mode));
        } else {
            player.send(p::join_dimension(
                player.id,
                player.mode,
                self.dimension as i8,
            ));
        }
        player.review_visibility = true;
        player.loaded.clear();
        player.far_loaded.clear();
        player.far_overlay = None;
        player.far_pending.clear();
        player.far_unload.clear();
        if self.horizon.is_some() {
            let footprint = (2 * usize::from(self.distances.horizon_view_distance) + 1).pow(2);
            player.far_loaded.reserve(footprint);
            player.far_pending.reserve(footprint);
            player.far_unload.reserve(footprint);
        }
        player.pending_cols.clear();
        player.seen.clear();
        player.seen_entities.clear();
        player.center = None;
        player.spawn = spawn;
        player.send(p::spawn_point(spawn));
        if player.xp > 0 {
            player.send_xp();
        }
        player.send(player.abilities());
        player.send(p::health(player.hp, 20, 5.));
        player.send(p::game_state(if self.weather { 1 } else { 2 }, 0.));
        player.send(p::list_add(
            player.identity.uuid,
            &player.identity.name,
            player.mode,
        ));
        for peers in self.players.chunks(128) {
            player.send(p::list_add_many(
                peers
                    .iter()
                    .map(|p| (p.identity.uuid, p.identity.name.as_str(), p.mode)),
            ));
        }
        self.broadcast(p::list_add(
            player.identity.uuid,
            &player.identity.name,
            player.mode,
        ));
        for (i, item) in player.inv.slots.iter().enumerate() {
            if item.is_some() {
                player.send(p::slot(0, i as i16, *item));
            }
        }
        player.send(p::slot(-1, -1, player.inv.cursor));
        player.teleport(spawn);
        self.players.push(*player);
        self.notify_script(self.players.len() - 1, "join", 0);
    }
    pub(super) fn notify_script(&mut self, i: usize, kind: &'static str, block: u16) {
        if self.scripts.is_some() && self.events.len() < 256 {
            let p = &self.players[i];
            self.events.push_back(crate::scripting::Event {
                kind,
                player: p.id,
                name: p.identity.name.clone(),
                pos: p.pos,
                block,
            });
        }
    }
    pub(super) fn apply_reply(&mut self, reply: crate::scripting::Reply) {
        let Some(p) = self.players.iter_mut().find(|p| p.id == reply.player) else {
            return;
        };
        if let Some(s) = reply.message {
            p.tell(s);
        }
        if let Some(mode) = reply.mode {
            p.mode = mode;
            p.flying = mode == 3;
            p.send(p::game_state(3, mode as f32));
            p.send(p.abilities());
        }
        if let Some(stack) = reply.kit {
            let before = p.inv.slots;
            if p.inv.add(stack) {
                for (i, item) in p.inv.slots.iter().enumerate() {
                    if before[i] != *item {
                        p.send(p::slot(0, i as i16, *item));
                    }
                }
            }
        }
        if let Some(s) = reply.broadcast {
            self.broadcast(p::text(s));
        }
    }
    pub(super) fn depart(&mut self, uuid: uuid::Uuid, id: i32) {
        let remove = p::list_remove(uuid);
        let destroy = p::destroy(id);
        for other in &mut self.players {
            other.send(remove.clone());
            if other.seen.remove(&id).is_some() {
                other.send(destroy.clone());
            }
        }
        self.local.occupants.fetch_sub(1, Release);
    }
    pub fn broadcast(&self, p: Packet) {
        for player in &self.players {
            player.send(p.clone());
        }
    }
    pub fn set_block(&mut self, pos: BlockPos, state: u16) -> io::Result<()> {
        self.world.set(pos, state)?;
        self.circuit.changed(pos);
        self.signs.remove(&pos);
        self.furnaces.remove(&pos);
        let col = (pos.0 >> 4, pos.2 >> 4);
        let packet = p::block(pos, state);
        for peer in &self.players {
            if peer.loaded.contains(&col) || peer.far_loaded.contains(&col) {
                peer.send(packet.clone());
            }
        }
        Ok(())
    }
    pub fn edit_many(&mut self, edits: Vec<(BlockPos, u16)>) -> io::Result<()> {
        let mut by_col: BTreeMap<ColumnPos, Vec<(BlockPos, u16)>> = BTreeMap::new();
        for (pos, state) in edits {
            self.world.set(pos, state)?;
            self.circuit.changed(pos);
            self.signs.remove(&pos);
            self.furnaces.remove(&pos);
            by_col
                .entry((pos.0 >> 4, pos.2 >> 4))
                .or_default()
                .push((pos, state));
        }
        for ((cx, cz), records) in by_col {
            let packet = Packet::new(0x22, |w| {
                w.put_i32(cx);
                w.put_i32(cz);
                w.var(records.len() as i32);
                for ((x, y, z), state) in records {
                    w.put_u8((((x & 15) << 4) | (z & 15)) as u8);
                    w.put_u8(y);
                    w.var(i32::from(state));
                }
            });
            for a in &self.players {
                if a.loaded.contains(&(cx, cz)) || a.far_loaded.contains(&(cx, cz)) {
                    a.send(packet.clone());
                }
            }
        }
        Ok(())
    }
    pub(super) fn visibility(&mut self) {
        for v in self.grid.values_mut() {
            v.clear();
        }
        for (i, p) in self.players.iter().enumerate() {
            self.grid.entry(column(p.pos)).or_default().push(i);
        }
        visibility::broadcast(
            &self.world,
            self.tick,
            &self.entities,
            &self.grid,
            &mut self.players,
            self.tier,
        );
        let changed = self.targets.refresh(&self.players,self.tier,self.world.block_revision);
        // Generated columns can arrive or be evicted independently of block edits.
        let review_all = changed || self.generation.is_some();
        let (tier, tick, world, targets) = (self.tier, self.tick, &self.world, &self.targets);
        tier.each(&self.mgr.compute, &mut self.players, |viewer| {
            if review_all || viewer.review_visibility {
                targets.track(viewer, world, tier, tick);
            }
        });
    }
}
pub(crate) fn reachable(a: &Player, (x, y, z): BlockPos) -> bool {
    distance(
        [a.pos[0], a.pos[1] + 1.62, a.pos[2]],
        [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5],
    ) <= 36.
}
pub(crate) fn solid(world: &World, p: [f64; 3]) -> bool {
    (0.0..256.).contains(&p[1])
        && matches!(world.block((p[0].floor() as i32,p[1].floor() as u8,p[2].floor() as i32))>>4,1..=5|7|12..=17|21..=25|35|41..=43|45..=49|56..=58|73..=74|80|82|87..=89|98|112|121|133|152|155|159|172..=174)
}
fn body_blocked(w: &World, p: [f64; 3]) -> bool {
    solid(w, p) || solid(w, [p[0], p[1] + 1.62, p[2]])
}
