mod worker;
use super::Player;
use crate::infra::metrics::Metrics;
use crate::sim::entities::{Entity, EntityArena, EntityId};
use crate::world::arena::{Column, ColumnPos, Template, column};
use crossbeam_channel::{Receiver, Sender, bounded};
#[cfg(test)]
use std::time::Instant;
use std::{
    collections::HashMap,
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const CAPACITY: usize = 32;
const IDLE_COLUMNS: usize = 32;
enum GeneratedColumn {
    Active(Box<Column>, Vec<Entity>),
    Horizon(crate::net::wire::Packet),
}

pub(super) struct Generation {
    thread: std::thread::JoinHandle<()>,
    jobs: Sender<(ColumnPos, Arc<AtomicBool>, bool)>,
    ready: Receiver<(ColumnPos, Option<GeneratedColumn>)>,
    mobs: HashMap<ColumnPos, Vec<EntityId>>,
    tokens: Vec<Arc<AtomicBool>>,
    pending: HashMap<ColumnPos, Arc<AtomicBool>>,
    distant: std::collections::HashSet<ColumnPos>,
}

impl Generation {
    pub(super) fn new(
        seed: i64,
        legacy: bool,
        revision: u32,
        dimension: Option<Arc<crate::world::DimensionTerrain>>,
        population: Option<crate::world::overworld::populated::Population>,
        metrics: Arc<Metrics>,
    ) -> io::Result<Self> {
        let (jobs, rx) = bounded::<(ColumnPos, Arc<AtomicBool>, bool)>(CAPACITY);
        let (tx, ready) = bounded(CAPACITY);
        let thread = std::thread::Builder::new()
            .name("overworld-generator".into())
            .spawn(move || {
                let worker = worker::ColumnWorker::new(
                    seed,
                    legacy,
                    revision,
                    dimension,
                    metrics,
                    population.is_some(),
                );
                worker.run(rx, tx, population);
            })?;
        Ok(Self {
            thread,
            jobs,
            ready,
            mobs: HashMap::new(),
            pending: HashMap::with_capacity(CAPACITY),
            distant: std::collections::HashSet::with_capacity(CAPACITY),
            tokens: (0..CAPACITY)
                .map(|_| Arc::new(AtomicBool::new(false)))
                .collect(),
        })
    }

    pub(super) fn finish(self) {
        for token in self.pending.values() {
            token.store(false, Ordering::Release);
        }
        drop(self.jobs);
        drop(self.ready);
        if self.thread.join().is_err() {
            eprintln!("Generation worker panicked on shutdown");
        }
    }

    pub(super) fn request(&mut self, pos: ColumnPos) {
        self.distant.remove(&pos);
        self.enqueue(pos, false);
    }

    pub(super) fn request_distant(&mut self, pos: ColumnPos) {
        // Reserve half of the worker slots for active terrain.
        if self.pending.len() < CAPACITY / 2 && !self.pending.contains_key(&pos) {
            self.enqueue(pos, true);
            if self.pending.contains_key(&pos) {
                self.distant.insert(pos);
            }
        }
    }

    fn enqueue(&mut self, pos: ColumnPos, distant: bool) {
        if self.pending.len() >= CAPACITY || self.pending.contains_key(&pos) {
            return;
        }
        let Some(wanted) = self.tokens.pop() else {
            return;
        };
        wanted.store(true, Ordering::Release);
        if self.jobs.try_send((pos, wanted.clone(), distant)).is_ok() {
            self.pending.insert(pos, wanted);
        } else {
            self.tokens.push(wanted);
        }
    }

    #[cfg(test)]
    fn collect(&mut self, cache: &mut Template, entities: &mut EntityArena) {
        self.collect_ready(cache, entities, None, true, None);
    }

    pub(super) fn collect_ready(
        &mut self,
        cache: &mut Template,
        entities: &mut EntityArena,
        mut horizon: Option<&mut super::horizon::Horizon>,
        spawn_passive: bool,
        mut circuit: Option<&mut super::redstone::Circuit>,
    ) {
        while let Ok((pos, col)) = self.ready.try_recv() {
            let distant = self.distant.remove(&pos);
            if let Some(token) = self.pending.remove(&pos) {
                let wanted = token.load(Ordering::Acquire);
                self.tokens.push(token);
                if wanted && let Some(result) = col {
                    let (col, mobs) = match result {
                        GeneratedColumn::Active(col, mobs) => (*col, mobs),
                        GeneratedColumn::Horizon(packet) => {
                            if let Some(h) = horizon.as_deref_mut() {
                                h.insert(pos, packet);
                            }
                            if !distant {
                                self.request(pos);
                            }
                            continue;
                        }
                    };
                    if spawn_passive && !mobs.is_empty() && !cache.columns.contains_key(&pos) {
                        self.mobs.insert(
                            pos,
                            mobs.into_iter()
                                .filter_map(|e| entities.insert(e).ok())
                                .collect(),
                        );
                    }
                    if let Some(c) = circuit.as_deref_mut() {
                        c.discover(pos, &col);
                    }
                    cache.columns.insert(pos, col);
                }
            }
        }
    }

    #[cfg(test)]
    fn trim(
        &mut self,
        players: &[Player],
        radius: i32,
        cache: &mut Template,
        entities: &mut EntityArena,
    ) {
        self.trim_view(players, radius, radius as u8, cache, entities);
    }
    pub(super) fn trim_view(
        &mut self,
        players: &[Player],
        radius: i32,
        horizon_radius: u8,
        cache: &mut Template,
        entities: &mut EntityArena,
    ) {
        let visible = |&(x, z): &ColumnPos| {
            players.iter().any(|p| {
                let (cx, cz) = column(p.pos);
                x.abs_diff(cx) <= radius as u32 && z.abs_diff(cz) <= radius as u32
            })
        };
        for (pos, token) in &self.pending {
            let far_visible = self.distant.contains(pos)
                && players
                    .iter()
                    .any(|p| super::horizon::in_range(*pos, column(p.pos), horizon_radius));
            if !far_visible && !visible(pos) {
                token.store(false, Ordering::Release);
            }
        }
        let limit = players.len() * (2 * radius as usize + 1).pow(2) + IDLE_COLUMNS;
        if horizon_radius > radius as u8 || cache.columns.len() > limit {
            cache.columns.retain(|pos, _| visible(pos));
            self.mobs.retain(|pos, ids| {
                if cache.contains(*pos) {
                    return true;
                }
                for &id in ids.iter() {
                    entities.remove(id);
                }
                false
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distant_generation_stays_out_of_simulation_and_cancels() -> io::Result<()> {
        use crate::infra::config::WorldDistances;
        let pos = (64, 0);
        let mut cache = Template::flat(0);
        let mut horizon = super::super::horizon::Horizon::new(
            Arc::new(Template::flat(0)),
            WorldDistances {
                simulation_distance: 8,
                horizon_view_distance: 64,
            },
        )?;
        let mut queue = Generation::new(12345, true, 1, None, None, Arc::default())?;
        let mut entities = EntityArena::with_capacity(32);
        let drain = |queue: &mut Generation,
                     entities: &mut EntityArena,
                     cache: &mut Template,
                     horizon: &mut super::super::horizon::Horizon| {
            let until = Instant::now() + std::time::Duration::from_secs(10);
            while !queue.pending.is_empty() {
                assert!(Instant::now() < until);
                queue.collect_ready(cache, entities, Some(horizon), true, None);
                std::thread::yield_now();
            }
        };
        queue.request_distant(pos);
        drain(&mut queue, &mut entities, &mut cache, &mut horizon);
        assert!(horizon.get(pos).is_some());
        assert!(!cache.contains(pos));
        queue.request_distant((63, 0));
        queue.trim_view(&[], 8, 64, &mut cache, &mut entities);
        drain(&mut queue, &mut entities, &mut cache, &mut horizon);
        assert!(horizon.get((63, 0)).is_none());
        queue.request_distant(pos);
        queue.request(pos);
        drain(&mut queue, &mut entities, &mut cache, &mut horizon);
        assert!(cache.contains(pos));
        queue.finish();
        Ok(())
    }

    #[test]
    fn returning_to_same_coordinates_cannot_publish_other_dimensions_work() {
        use crate::world::Dimension;
        let pos = (9, -7);
        let mut hell = Generation::new(
            12345,
            false,
            2,
            Some(Arc::new(crate::world::DimensionTerrain::new(
                12345,
                Dimension::Nether,
            ))),
            None,
            Arc::default(),
        )
        .unwrap();
        let mut end = Generation::new(
            12345,
            false,
            2,
            Some(Arc::new(crate::world::DimensionTerrain::new(
                12345,
                Dimension::End,
            ))),
            None,
            Arc::default(),
        )
        .unwrap();
        let mut entities = EntityArena::with_capacity(32);
        let mut first = Template::flat(0);
        let mut second = Template::flat(0);
        hell.request(pos);
        hell.request(pos);
        end.request(pos);
        assert_eq!(hell.pending.len(), 1);
        hell.trim(&[], 1, &mut first, &mut entities);
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while !hell.pending.is_empty() || !end.pending.is_empty() {
            assert!(Instant::now() < until);
            hell.collect(&mut first, &mut entities);
            end.collect(&mut second, &mut entities);
            std::thread::yield_now();
        }
        assert!(!first.contains(pos));
        assert_eq!(second.columns[&pos].biomes, [9; 256]);
        hell.request(pos);
        while !first.contains(pos) {
            assert!(Instant::now() < until);
            hell.collect(&mut first, &mut entities);
            std::thread::yield_now();
        }
        assert_eq!(first.columns[&pos].biomes, [8; 256]);
        let before_eviction = first.columns[&pos].packet(pos);
        first.columns.extend(Template::flat(3).columns);
        hell.trim(&[], 1, &mut first, &mut entities);
        assert!(first.columns.is_empty());
        hell.request(pos);
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while !first.contains(pos) {
            assert!(Instant::now() < until);
            hell.collect(&mut first, &mut entities);
            std::thread::yield_now();
        }
        assert_eq!(
            first.columns[&pos].packet(pos).body(),
            before_eviction.body()
        );
    }

    #[test]
    fn abandoned_work_is_bounded_discarded_and_retryable() {
        let mut queue = Generation::new(9581, false, 2, None, None, Arc::default()).unwrap();
        let mut entities = EntityArena::with_capacity(32);
        let mut cache = Template::flat(3);
        for x in 0..64 {
            queue.request((x, 9));
        }
        assert_eq!(queue.pending.len(), CAPACITY);
        queue.trim(&[], 1, &mut cache, &mut entities);
        assert!(cache.columns.is_empty());
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        while !queue.pending.is_empty() {
            assert!(Instant::now() < deadline);
            queue.collect(&mut cache, &mut entities);
            std::thread::yield_now();
        }
        assert!(cache.columns.is_empty());
        assert_eq!(queue.tokens.len(), CAPACITY);
        queue.request((0, 9));
        while !cache.contains((0, 9)) {
            assert!(Instant::now() < deadline);
            queue.collect(&mut cache, &mut entities);
            std::thread::yield_now();
        }
        assert!(cache.cached((0, 9)));
    }
}
