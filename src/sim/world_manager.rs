use crate::world::arena::column;
use crate::net::packets as p;
use super::{ENTITIES_PER_ROOM, Player, Room, entities::EntityArena, generation, horizon, scheduler};
use crate::{ infra::config::{Config, valid_world}, infra::metrics::Metrics, net::wire::{Packet, invalid}, world::arena::{Template, World} };
use crossbeam_channel::Sender;
use std::{
    collections::{BTreeMap, HashMap},
    io,
    sync::{
        Arc, RwLock,
        atomic::{
            AtomicBool, AtomicI32, AtomicUsize,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
};

pub struct Lane {
    pub(super) notices: Sender<Packet>,
    pub(super) enter: Sender<(Box<Player>, bool)>,
    pub(super) occupants: AtomicUsize,
}
fn room_core(cores: &[core_affinity::CoreId], index: usize) -> core_affinity::CoreId {
    let rooms = if cores.len() > 1 { &cores[1..] } else { cores };
    rooms[index % rooms.len()]
}

pub struct Manager {
    pub(super) compute: rayon::ThreadPool,
    cores: Vec<core_affinity::CoreId>,
    pub node_id: uuid::Uuid,
    pub mesh: std::sync::OnceLock<tokio::sync::mpsc::Sender<String>>,
    pub cfg: Arc<Config>,
    pub metrics: Arc<Metrics>,
    pub seed: i64,
    lanes: RwLock<BTreeMap<String, Arc<Lane>>>,
    pub template: Arc<Template>,
    pub next: AtomicI32,
    pub stopping: Arc<AtomicBool>,
    hosts: Vec<Sender<scheduler::Assignment>>,
    threads: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>>,
}
impl Manager {
    pub(crate) fn io_cores(&self) -> &[core_affinity::CoreId] {
        &self.cores
    }

    pub fn new(cfg: Config, template: Template, seed: i64) -> io::Result<Arc<Self>> {
        template.spawn()?;
        let cores = core_affinity::get_core_ids()
            .filter(|ids| !ids.is_empty())
            .ok_or_else(|| io::Error::other("no available CPU for network thread"))?;
        let metrics = Arc::new(Metrics::for_io(cores.len()));
        let pins = cores.clone();
        let compute = rayon::ThreadPoolBuilder::new()
            .num_threads(pins.len())
            .spawn_handler(move |worker| {
                let core = pins[worker.index()];
                let (tx, rx) = crossbeam_channel::bounded(1);
                std::thread::Builder::new()
                    .name(format!("room-compute-{}", core.id))
                    .spawn(move || {
                        let pinned = core_affinity::set_for_current(core);
                        if tx.send(pinned).is_ok() && pinned { worker.run(); }
                    })?;
                if rx.recv().map_err(io::Error::other)? {
                    Ok(())
                } else {
                    Err(io::Error::other(format!("cannot pin compute worker to CPU {}", core.id)))
                }
            })
            .build()
            .map_err(io::Error::other)?;
        let stopping = Arc::new(AtomicBool::new(false));
        let count = cores.len().saturating_sub(1).max(1);
        let mut hosts = Vec::with_capacity(count);
        let mut threads = Vec::with_capacity(count);
        for i in 0..count {
            let (sender, handle) = scheduler::start(room_core(&cores,i), stopping.clone())?;
            hosts.push(sender);
            threads.push(handle);
        }
        let mgr = Arc::new(Self {
            compute,
            cores,
            node_id: uuid::Uuid::new_v4(),
            mesh: Default::default(),
            cfg: Arc::new(cfg),
            metrics,
            seed,
            template: Arc::new(template),
            lanes: RwLock::new(BTreeMap::new()),
            next: AtomicI32::new(1),
            stopping,
            hosts,
            threads: std::sync::Mutex::new(threads),
        });
        for name in &mgr.cfg.worlds {
            if let Err(error) = mgr.create(name) {
                mgr.shutdown();
                return Err(error);
            }
        }
        Ok(mgr)
    }
    pub fn shutdown(&self) {
        // Finish any room registration before the workers drain their final assignments.
        {
            let _lanes = self.lanes.write().unwrap_or_else(|e| e.into_inner());
            self.stopping.store(true, Release);
        }
        let handles = std::mem::take(&mut *self.threads.lock().unwrap());
        for handle in handles {
            if handle.join().is_err() {
                eprintln!("World thread failed");
            }
        }
    }
    pub fn announce(&self, msg: Packet) {
        for l in self.lanes.read().unwrap().values() {
            if l.notices.try_send(msg.clone()).is_err() {
                self.metrics.dropped.fetch_add(1, Relaxed);
            }
        }
    }
    pub fn global_chat(&self, text: String) {
        self.announce(p::text(&text));
        if let Some(tx) = self.mesh.get()
            && tx.try_send(text).is_err()
        {
            self.metrics.dropped.fetch_add(1, Relaxed);
        }
    }
    pub fn names(&self) -> Vec<String> {
        self.lanes.read().unwrap().keys().cloned().collect()
    }
    pub fn create(self: &Arc<Self>, name: &str) -> io::Result<()> {
        if !valid_world(name) {
            return Err(invalid("invalid world name"));
        }
        let mut map = self.lanes.write().unwrap();
        if self.stopping.load(Acquire) || map.len() >= 128 || map.contains_key(name) {
            return Err(invalid("world exists or capacity reached"));
        }
        let (enter, rx) = crossbeam_channel::bounded(256);
        let (notices, notifications) = crossbeam_channel::bounded(256);
        let lane = Arc::new(Lane {
            enter,
            notices,
            occupants: AtomicUsize::new(0),
        });
        let scripts = self
            .cfg
            .scripts
            .get(name)
            .map(|p| crate::scripting::Scripts::start(p.clone()))
            .transpose()?;
        let host = &self.hosts[map.len() % self.hosts.len()];
        let mgr = self.clone();
        let local = lane.clone();
        let normal = self.cfg.arena_file.is_none()
            && matches!(self.cfg.terrain, crate::infra::config::Terrain::Normal);
        let dim = self.cfg.dimensions.get(name).copied();
        let dimension = match dim {
            None => 0,
            Some(crate::world::Dimension::Nether) => -1,
            Some(crate::world::Dimension::End) => 1,
        };
        let persistent = self.cfg.persistent_worlds.iter().any(|s| s == name);
        let dir = self.cfg.data_dir.join(name).join("region");
        let latest = if dimension == 0 { 3 } else { 2 };
        let revision = match (normal || dimension != 0, persistent) {
            (true, true) => crate::world::persistence::Store::dimension_revision(&dir, latest)?,
            (true, false) => latest,
            _ => 1,
        };
        let provider = dim.map(|kind| {
            let mut terrain = crate::world::DimensionTerrain::new(self.seed, kind);
            if revision == 1 {
                terrain.use_undecorated_terrain();
            }
            Arc::new(terrain)
        });
        let mut population = if revision == 3 && dimension == 0 {
            Some(crate::world::overworld::populated::Population::open_with_world(
                self.seed,
                persistent
                    .then_some(dir.with_file_name("population"))
                    .as_deref(),
                persistent
                    .then_some(self.cfg.data_dir.join(name))
                    .as_deref(),
            )?)
        } else {
            None
        };
        let template = match provider.as_deref().zip(dim) {
            Some((provider, d)) => {
                let mut t = Template::dimension(provider, i32::from(self.cfg.view_distance) + 1, d);
                if d == crate::world::Dimension::End && revision == 2 {
                    crate::world::anvil::store_end_crystals(&mut t, provider, self.seed)?;
                }
                Arc::new(t)
            }
            None if normal && revision == 1 => Arc::new(Template::overworld_revision(
                self.seed,
                i32::from(self.cfg.view_distance) + 1,
                1,
            )),
            None if population.is_some() => {
                let mut template = Template {
                    spawn_hint: self.template.spawn_hint,
                    columns: BTreeMap::new(),
                };
                if let Some(generator) = &mut population {
                    let positions: Vec<_> = self.template.columns.keys().copied().collect();
                    let columns = generator.columns(&positions)?;
                    template.columns.extend(positions.into_iter().zip(columns));
                }
                if let Some([x, mut y, z]) = template.spawn_hint {
                    while y < 254
                        && (template.block((x, y as u8, z)) != 0
                            || template.block((x, (y + 1) as u8, z)) != 0)
                    {
                        y += 1;
                    }
                    template.spawn_hint = Some([x, y, z]);
                }
                Arc::new(template)
            }
            None => self.template.clone(),
        };
        let (store, template, edits, legacy) = if persistent {
            let (s, t, edits) = crate::world::persistence::Store::open_with_journal(
                &dir,
                template,
                normal.then_some(self.seed),
                dimension,
                revision,
                population.as_mut().and_then(|p| p.journal.take()),
            )?;
            let legacy = s.legacy;
            (Some(s), t, edits, legacy)
        } else {
            (None, template, Default::default(), false)
        };
        // Prepare immutable spawn packets before admitting players. Later
        // exploration packets are prepared on the generation worker.
        let center = column(template.spawn()?);
        let radius = u32::from(self.cfg.view_distance);
        use rayon::prelude::*;
        template.columns.par_iter().for_each(|(&pos, col)| {
            if pos.0.abs_diff(center.0) <= radius && pos.1.abs_diff(center.1) <= radius {
                col.packet(pos);
            }
        });
        let mut entities = EntityArena::with_capacity(ENTITIES_PER_ROOM);
        if population.is_some() {
            for col in template.columns.values() {
                for mob in super::entities::saved::population_entities(col)? {
                    if entities.insert(mob).is_err() {
                        break;
                    }
                }
            }
        }
        if dimension == 1 && revision == 2 {
            super::entities::saved::load_end_crystals(&template, &mut entities)?;
        }
        let live_eyes = population
            .as_ref()
            .map(|population| (population.ring, population.eye_targets.clone()));
        let generation = normal
            .then(|| {
                generation::Generation::new(
                    self.seed,
                    legacy,
                    revision,
                    provider,
                    population,
                    self.metrics.clone(),
                )
            })
            .transpose()?;
        let distances = self.cfg.distances(name);
        let horizon = (distances.horizon_view_distance > distances.simulation_distance)
            .then(|| horizon::Horizon::new(template.clone(), distances))
            .transpose()?;
        let mut world = World::new(name.into(), template);
        world.edits = edits;
        let strongholds = if normal && !legacy && dimension == 0 && live_eyes.is_some() {
            live_eyes
        } else if normal && !legacy && dimension == 0 {
            use crate::world::anvil::structures::{Family, StructureFile};
            let loaded = if persistent {
                StructureFile::load(&self.cfg.data_dir.join(name), Family::Stronghold)?
                    .reopened_eye_targets()?
            } else {
                Vec::new()
            };
            Some((
                crate::world::overworld::Overworld::new(self.seed).stronghold_starts(),
                Arc::new(std::sync::RwLock::new(loaded)),
            ))
        } else {
            None
        };
        let mut store = store;
        let saved = store.as_mut().and_then(|store| store.circuit.take());
        let tick = saved.as_ref().map_or(0, |s| s.tick);
        let circuit = crate::sim::redstone::Circuit::load(&world, saved, self.seed);
        let room = Room {
            arrivals: Vec::with_capacity(16),
            tier: Default::default(),
            targets: Default::default(),
            cell_counts: HashMap::new(),
            active_centers: Vec::new(),
            events: std::collections::VecDeque::with_capacity(256),
            distances,
            horizon,
            strongholds,
            dimension,
            end_origin_pending: normal && dimension == 1,
            world,
            generation,
            notifications,
            scripts,
            store,
            circuit,
            changed: Vec::new(),
            furnaces: HashMap::new(),
            autosave: true,
            mgr,
            local,
            players: Vec::new(),
            last_bulk: None,
            entities,
            tick,
            signs: HashMap::new(),
            time: 0,
            weather: false,
            grid: HashMap::new(),
        };
        host.try_send(scheduler::Assignment::new(room, rx))
            .map_err(|_| io::Error::other("simulation worker unavailable"))?;
        map.insert(name.into(), lane);
        Ok(())
    }
    pub fn unload(&self, name: &str) -> io::Result<()> {
        let mut map = self.lanes.write().unwrap();
        let lane = map.get(name).ok_or(invalid("unknown world"))?;
        if name == self.cfg.worlds[0] || lane.occupants.load(Acquire) != 0 {
            return Err(invalid("world is occupied or is the lobby"));
        }
        map.remove(name);
        Ok(())
    }
    pub fn enter(&self, name: &str, p: Box<Player>, transfer: bool) -> Result<(), Box<Player>> {
        let map = self.lanes.read().unwrap();
        let Some(lane) = map.get(name) else {
            return Err(p);
        };
        lane.occupants.fetch_add(1, Relaxed);
        lane.enter.try_send((p, transfer)).map_err(|e| {
            lane.occupants.fetch_sub(1, Release);
            e.into_inner().0
        })
    }
}

#[cfg(test)]
mod io_affinity_tests {
    use super::room_core;

    #[test]
    fn rooms_rotate_over_non_io_cores() {
        let cores = [2, 5, 9].map(|id| core_affinity::CoreId { id });
        assert_eq!(room_core(&cores, 0).id, 5);
        assert_eq!(room_core(&cores, 1).id, 9);
        assert_eq!(room_core(&cores, 2).id, 5);
        assert_eq!(room_core(&cores[..1], 2).id, 2);
    }
}


impl crate::infra::mesh::MeshHost for Manager {
    fn node_id(&self) -> uuid::Uuid { self.node_id }
    fn config(&self) -> &Config { &self.cfg }
    fn metrics(&self) -> &Metrics { &self.metrics }
    fn attach_chat(&self, sender: tokio::sync::mpsc::Sender<String>) {
        let _ = self.mesh.set(sender);
    }
    fn announce_chat(&self, text: String) { self.announce(p::text(text)); }
    fn stopping(&self) -> bool { self.stopping.load(Acquire) }
    fn world_names(&self) -> Vec<String> { self.names() }
}
