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
    pub(super) fn advance(&mut self, i: usize) {
        let player = &mut self.players[i];
        if player.pending.is_some_and(|(_, t)| player.age >= t)
            || player.keep.is_some_and(|(_, t)| player.age - t > 600)
        {
            player.failed.store(true, Release);
            return;
        }
        if player.age.is_multiple_of(200) && player.keep.is_none() {
            let token = player.age as i32;
            player.keep = Some((token, player.age));
            player.send(Packet::new(0, |w| w.var(token)));
        }
        if player.age.is_multiple_of(200) {
            let snapshot = player.snapshot();
            if let Some(l) = &mut player.lease {
                l.checkpoint(snapshot);
            }
        }
        if player.age.is_multiple_of(20) {
            player.send(Packet::new(3, |w| {
                w.put_i64(self.tick as i64);
                w.put_i64(self.time);
            }));
        }
        if player.pos[1] < -64. && player.age.is_multiple_of(10) {
            player.harm(4.);
        }
        if player.hp > 0. && player.hp < 20. && player.age.is_multiple_of(80) {
            player.hp = (player.hp + 1.).min(20.);
            player.send(p::health(player.hp, 20, 5.));
        }
        let c = column(player.pos);
        let radius = i32::from(self.distances.simulation_distance);
        if player.center != Some(c) {
            player.review_visibility = true;
            player.center = Some(c);
            player.pending_cols.clear();
            let out = &player.output;
            let failed = &player.failed;
            player.loaded.retain(|&(x, z)| {
                let keep = (x - c.0).abs() <= radius && (z - c.1).abs() <= radius;
                if !keep {
                    if self.horizon.is_some() {
                        player.far_loaded.insert((x,z));
                    } else if out.try_send(p::unload((x, z))).is_err() {
                        failed.store(true, Release);
                    }
                }
                keep
            });
            for x in c.0 - radius..=c.0 + radius {
                for z in c.1 - radius..=c.1 + radius {
                    if !player.loaded.contains(&(x, z))
                        && (self.generation.is_some() || self.world.template.contains((x, z)))
                    {
                        player.pending_cols.push((x, z));
                    }
                }
            }
            let yaw = f64::from(player.look[0]).to_radians();
            let dir = [
                -yaw.sin() + player.pos[0] - player.previous[0],
                yaw.cos() + player.pos[2] - player.previous[2],
            ];
            if let Some(horizon) = &self.horizon {
                player.far_pending.clear();
                player.far_unload.clear();
                let far = self.distances.horizon_view_distance;
                player.far_unload.extend(
                    player
                        .far_loaded
                        .iter()
                        .copied()
                        .filter(|&p| !horizon::in_range(p, c, far)),
                );
                for &(dx, dz) in horizon.route(dir) {
                    let pos = (c.0 + i32::from(dx), c.1 + i32::from(dz));
                    if !player.far_loaded.contains(&pos)
                        && (self.generation.is_some() || self.world.template.contains(pos))
                    {
                        player.far_pending.push(pos);
                    }
                }
            }
            player.pending_cols.sort_unstable_by_key(|&(x, z)| {
                let dx = f64::from(x - c.0);
                let dz = f64::from(z - c.1);
                -((dx * dx + dz * dz - (dx * dir[0] + dz * dir[1]).clamp(-0.9, 0.9)) * 100.) as i32
            });
        }
        // Feed the worker ahead of delivery so adjacent missing primers can
        // share a Rayon batch. Pending entries stay in player priority order.
        if let Some(generation) = &mut self.generation {
            for &pos in player
                .pending_cols
                .iter()
                .rev()
                .filter(|&&pos| !self.world.contains(pos))
                .take(16)
            {
                generation.request(pos);
            }
        }
        let start = Instant::now();
        for pair in 0..16 {
            // Keep room for ordinary play packets on a slow connection.
            if player.output.remaining() < 16
                || (pair > 0 && start.elapsed() >= Duration::from_millis(2))
            {
                break;
            }
            let mut cols = [None; 2];
            for slot in &mut cols {
                let Some(index) = player
                    .pending_cols
                    .iter()
                    .rposition(|&pos| self.world.contains(pos))
                else {
                    break;
                };
                *slot = Some(player.pending_cols.remove(index));
            }
            if cols[0].is_none() {
                break;
            }
            for col in cols.into_iter().flatten() {
                self.mgr.metrics.chunk_lookups.fetch_add(1, Relaxed);
                if self.world.template.cached(col) || self.world.generated.cached(col) {
                    self.mgr.metrics.chunk_hits.fetch_add(1, Relaxed);
                }
            }
            let mut grouped = false;
            if let [Some(a), Some(b)] = cols
                && a.0.abs_diff(b.0) + a.1.abs_diff(b.1) == 1
            {
                let positions = [a, b];
                if self
                    .last_bulk
                    .as_ref()
                    .is_none_or(|(key, _)| *key != positions)
                {
                    self.last_bulk = self
                        .world
                        .template
                        .bulk_packet(positions)
                        .map(|p| (positions, p));
                }
                if let Some((_, packet)) = &self.last_bulk {
                    player.send(packet.clone());
                    grouped = true;
                }
            }
            for col in cols.into_iter().flatten() {
                if !grouped {
                    let Some(packet) = self
                        .world
                        .template
                        .packet(col)
                        .or_else(|| self.world.generated.packet(col))
                    else {
                        continue;
                    };
                    player.send(packet);
                }
                player.review_visibility = true;
                player.loaded.insert(col);
                player.far_loaded.remove(&col);
                if let Some(column) = self
                    .world
                    .template
                    .columns
                    .get(&col)
                    .or_else(|| self.world.generated.columns.get(&col))
                {
                    for spawner in &column.spawners {
                        if self.world.block(spawner.pos) >> 4 == 52
                            && !self
                                .world
                                .edits
                                .get(&col)
                                .is_some_and(|changes| changes.contains_key(&spawner.pos))
                        {
                            player.send(spawner.update.clone());
                        }
                    }
                }
                if let Some(edits) = self.world.edits.get(&col) {
                    for (&pos, &state) in edits {
                        player.send(p::block(pos, state));
                        if let Some(lines) = self.signs.get(&pos) {
                            player.send(p::sign(pos, lines));
                        }
                    }
                }
            }
        }
    }
    pub(super) fn advance_horizon(&mut self, i: usize) {
        let Some(horizon) = &mut self.horizon else {
            return;
        };
        let player = &mut self.players[i];
        for _ in 0..16 {
            if player.output.remaining() < 16 {
                return;
            }
            let Some(pos) = player.far_unload.pop() else {
                break;
            };
            if player.far_loaded.remove(&pos) {
                player.send(p::unload(pos));
            }
        }
        if !player.pending_cols.is_empty() || !player.far_unload.is_empty() {
            return;
        }
        if let Some((pos, after)) = player.far_overlay.take()
            && player.far_loaded.contains(&pos)
            && let Some(edits) = self.world.edits.get(&pos)
        {
            use std::ops::Bound::{Excluded, Unbounded};
            player.far_overlay = Some((pos, after));
            for (n, (&block, &state)) in edits
                .range((after.map_or(Unbounded, Excluded), Unbounded))
                .enumerate()
            {
                if n >= 16 || player.output.remaining() < 16 {
                    return;
                }
                player.send(p::block(block, state));
                if let Some(lines) = self.signs.get(&block) {
                    player.send(p::sign(block, lines));
                }
                player.far_overlay = Some((pos, Some(block)));
            }
            player.far_overlay = None;
        }
        let mut budget = 256 * 1024;
        let end = player.far_pending.len();
        if let Some((&first, rest)) = player.far_pending.split_last()
            && !self.world.edits.contains_key(&first)
            && horizon.get(first).is_some()
            && let Some((index, &second)) = rest.iter().enumerate().rev().take(7).find(|&(_, p)| {
                first.0.abs_diff(p.0) + first.1.abs_diff(p.1) == 1
                    && !self.world.edits.contains_key(p)
                    && horizon.get(*p).is_some()
            })
        {
            if player.output.remaining() >= 16
                && let Some(packet) = horizon.pair(first, second)
                && packet.encoded(256).is_ok_and(|frame| frame.len() <= budget)
            {
                player.send(packet);
                player.far_pending.pop();
                player.far_pending.remove(index);
                player.far_loaded.extend([first, second]);
                return;
            } else if horizon
                .get(first)
                .zip(horizon.get(second))
                .is_some_and(|(a, b)| a.body().len() + b.body().len() + 128 <= budget)
            {
                return;
            }
        }
        for index in (end.saturating_sub(8)..end).rev() {
            if player.output.remaining() < 16 {
                break;
            }
            let pos = player.far_pending[index];
            if let Some(packet) = horizon.get(pos) {
                let bytes = packet.body().len() + 128;
                if bytes > budget {
                    break;
                }
                budget -= bytes;
                player.send(packet.clone());
                player.far_pending.remove(index);
                player.far_loaded.insert(pos);
                if self.world.edits.contains_key(&pos) {
                    player.far_overlay = Some((pos, None));
                    break;
                }
            } else if self.world.template.contains(pos) {
                horizon.request_template(pos);
            } else if let Some(packet) = self.world.generated.columns.get(&pos).and_then(|col| col.packet.get()) {
                horizon.insert(pos, packet.clone());
            } else if let Some(generator) = &mut self.generation {
                generator.request_distant(pos);
            }
        }
    }
    pub(super) fn action(&mut self, i: usize, a: Action) -> Option<String> {
        match a {
            Action::Chat(s) => {
                if !self.players[i].limited(20) {
                    if let Some(cmd) = s.strip_prefix('/') {
                        return crate::commands::execute(self, i, cmd);
                    }
                    let msg = format!("<{}> {}", self.players[i].identity.name, s);
                    println!("{msg}");
                    self.mgr.global_chat(msg);
                }
            }
            Action::Complete(s) => {
                if !self.players[i].limited(4) {
                    self.players[i].send(p::completions(&crate::commands::complete(self, i, &s)));
                }
            }
            Action::KeepAlive(id) => {
                if self.players[i].keep.is_some_and(|(v, _)| v == id) {
                    self.players[i].keep = None;
                }
            }
            Action::Stats => {
                let a = &self.players[i];
                a.send(p::stats(&[
                    ("stat.playOneMinute", a.age.min(i32::MAX as u64) as i32),
                    ("stat.deaths", a.deaths),
                    ("stat.playerKills", a.kills),
                ]));
            }
            Action::Respawn => {
                let a = &mut self.players[i];
                if a.hp <= 0. {
                    a.hp = 20.;
                    a.send(p::respawn(self.dimension, a.mode));
                    a.send(p::health(20., 20, 5.));
                    a.review_visibility = true;
                    a.loaded.clear();
                    a.far_loaded.clear();
                    a.seen.clear();
                    a.seen_entities.clear();
                    a.teleport(a.spawn);
                }
            }
            Action::Move { pos, look, ground } => self.movement(i, pos, look, ground),
            Action::Sprint(b) => self.players[i].sprint = b,
            Action::Ability(b) => {
                let a = &mut self.players[i];
                a.flying = a.mode == 3 || (a.mode == 1 && b);
            }
            Action::Held(s) => self.players[i].inv.held = s,
            Action::Creative(idx, item) => {
                let a = &mut self.players[i];
                if a.mode == 1 && (9..45).contains(&idx) {
                    a.inv.slots[idx as usize] = item;
                    a.send(p::slot(0, idx, item));
                }
            }
            Action::Click {
                window,
                slot,
                button,
                sequence,
                mode,
            } => {
                self.window_click(i, window, slot, button, sequence, mode);
            }
            Action::Close(window) => {
                if window == 1 {
                    self.players[i].window = None;
                }
            }
            Action::Dig(status, pos) => {
                let a = &mut self.players[i];
                if a.hp <= 0. || !matches!(a.mode, 0 | 1) || !reachable(a, pos) {
                    return None;
                }
                let before = self.world.block(pos);
                if self.tier.0 >= 5 {
                    a.dig = None;
                    a.send(p::block(pos, before));
                    return None;
                }
                let id = before >> 4;
                if before == 0 || (id == 7 && a.mode != 1) {
                    return None;
                }
                let duration = match id {
                    2 | 3 | 12 | 13 => 12,
                    5 | 17 => 40,
                    1 | 4 => 100,
                    _ => 24,
                };
                let complete = match (a.mode, status) {
                    (1, 0) => true,
                    (0, 0) => {
                        a.dig = Some((pos, self.tick, before));
                        false
                    }
                    (0, 2) => a.dig.take().is_some_and(|(p, t, b)| {
                        p == pos && b == before && self.tick - t >= duration
                    }),
                    _ => {
                        a.dig = None;
                        false
                    }
                };
                if complete {
                    let survival = a.mode == 0;
                    self.break_block(i, pos, before, survival);
                }
            }
            Action::Place(pos, face) => {
                if !reachable(&self.players[i], pos) || self.players[i].hp <= 0. {
                    return None;
                }
                let block = self.world.block(pos);
                if self.tier.0 >= 5 {
                    let a = &self.players[i];
                    let offset = [
                        (0, -1, 0),
                        (0, 1, 0),
                        (0, 0, -1),
                        (0, 0, 1),
                        (-1, 0, 0),
                        (1, 0, 0),
                    ][usize::from(face)];
                    if let Ok(y) = u8::try_from(i32::from(pos.1) + offset.1) {
                        let at = (pos.0 + offset.0, y, pos.2 + offset.2);
                        a.send(p::block(at, self.world.block(at)));
                    }
                    let slot = 36 + usize::from(a.inv.held);
                    a.send(p::slot(0, slot as i16, a.inv.slots[slot]));
                    return None;
                }
                let id = block >> 4;
                if matches!(id, 58 | 61 | 62) {
                    self.open_window(i, pos, id);
                    return None;
                }
                if matches!(id, 69 | 77) {
                    let _ = self.set_block(pos, block ^ 8);
                    return None;
                }
                let a = &self.players[i];
                if matches!(a.mode, 0 | 1) {
                    let offset = [
                        (0, -1, 0),
                        (0, 1, 0),
                        (0, 0, -1),
                        (0, 0, 1),
                        (-1, 0, 0),
                        (1, 0, 0),
                    ][face as usize];
                    let slot = 36 + usize::from(a.inv.held);
                    if let Ok(y) = u8::try_from(i32::from(pos.1) + offset.1)
                        && let Some(Stack { id, damage, .. }) = a.inv.slots[slot]
                        && (1..=197).contains(&id)
                    {
                        let at = (pos.0 + offset.0, y, pos.2 + offset.2);
                        let state = ((id as u16) << 4) | (damage as u16 & 15);
                        if self.world.block(at) == 0 && self.set_block(at, state).is_ok() {
                            let a = &mut self.players[i];
                            if a.mode == 0 {
                                crate::sim::crafting::consume(&mut a.inv.slots[slot]);
                                a.send(p::slot(0, slot as i16, a.inv.slots[slot]));
                            }
                            self.notify_script(i, "place", state);
                        }
                    }
                }
            }
            Action::UseHeld => {
                let player = &mut self.players[i];
                let slot = 36 + usize::from(player.inv.held);
                if player.hp > 0.
                    && matches!(player.mode, 0..=2)
                    && player.inv.slots[slot].is_some_and(|s| s.id == 381)
                    && let Some((starts, loaded)) = &self.strongholds
                {
                    let pos = player.pos.map(f64::floor);
                    let loaded = loaded.read().ok()?;
                    let target = loaded
                        .iter()
                        .map(|point| point.map(f64::from))
                        .min_by(|a, b| distance(pos, *a).total_cmp(&distance(pos, *b)))
                        .unwrap_or_else(|| {
                            let (x, y, z) = crate::world::overworld::stronghold::unexplored_eye_target(
                                *starts,
                                pos[0] as i32,
                                pos[2] as i32,
                            );
                            [f64::from(x), f64::from(y), f64::from(z)]
                        });
                    let mut origin = player.pos;
                    origin[1] += 0.81;
                    if self
                        .entities
                        .insert(crate::sim::entities::Entity::ender_eye(origin, target))
                        .is_ok()
                        && player.mode != 1
                    {
                        crate::sim::crafting::consume(&mut player.inv.slots[slot]);
                        player.send(p::slot(0, slot as i16, player.inv.slots[slot]));
                    }
                }
            }
            Action::Attack(id) => self.attack(i, id),
            Action::Swing => {
                let id = self.players[i].id;
                let packet = Packet::new(0x0b, |w| {
                    w.var(id);
                    w.put_u8(0);
                });
                for a in &self.players {
                    if a.seen.contains_key(&id) {
                        a.send(packet.clone());
                    }
                }
            }
            Action::Sign(pos, lines) => {
                let a = &self.players[i];
                if a.mode == 1 && reachable(a, pos) && matches!(self.world.block(pos) >> 4, 63 | 68)
                {
                    let lines = lines.map(
                        |s| serde_json::json!({"text":s.chars().take(16).collect::<String>()}),
                    );
                    self.broadcast(p::sign(pos, &lines));
                    self.signs.insert(pos, lines);
                }
            }
            Action::Ignore => {}
        }
        None
    }
    fn movement(
        &mut self,
        i: usize,
        pos: Option<[f64; 3]>,
        look: Option<[f32; 2]>,
        _reported_ground: bool,
    ) {
        let a = &mut self.players[i];
        if a.hp <= 0. {
            return;
        }
        if let Some((target, _)) = a.pending {
            if !pos.is_some_and(|p| distance(p, target) < 0.0625) {
                return;
            }
            a.pending = None;
        }
        if let Some(look) = look {
            if look != a.look {
                a.revision += 1;
            }
            a.look = look;
            a.view = visibility::View::new(look);
        }
        let Some(pos) = pos else {
            return;
        };
        let moved = distance(a.pos, pos).sqrt();
        if a.moved_tick + moved > 10. * f64::from(a.flight_multiplier()) || (a.mode != 3 && body_blocked(&self.world, pos)) {
            a.teleport(a.pos);
            return;
        }
        a.moved_tick += moved;
        let ground = solid(&self.world, [pos[0], pos[1] - 0.05, pos[2]]);
        if !a.flying {
            a.fall += (a.pos[1] - pos[1]).max(0.);
            if ground && !a.ground {
                a.harm((a.fall - 3.).ceil().max(0.) as f32);
            }
            if ground || pos[1] > a.pos[1] {
                a.fall = 0.;
            }
        }
        a.ground = ground;
        a.previous = a.pos;
        if moved > 0. {
            a.revision += 1;
        }
        a.pos = pos;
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
