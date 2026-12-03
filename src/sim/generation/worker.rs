use super::{CAPACITY, Column, ColumnPos, GeneratedColumn, Metrics};
use crate::world::{
    DimensionTerrain,
    legacy_terrain::Generator,
    overworld::{Overworld, populated::Population},
};
use crossbeam_channel::{Receiver, Sender};
use rayon::prelude::*;
use std::{
    collections::HashMap,
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

type Request = (ColumnPos, Arc<AtomicBool>, bool);
type Reply = (ColumnPos, Option<GeneratedColumn>);

pub(super) struct ColumnWorker {
    dimension: Option<Arc<DimensionTerrain>>,
    overworld: Option<Overworld>,
    legacy: Generator,
    metrics: Arc<Metrics>,
}

impl ColumnWorker {
    pub(super) fn new(
        seed: i64,
        legacy: bool,
        revision: u32,
        dimension: Option<Arc<DimensionTerrain>>,
        metrics: Arc<Metrics>,
        populated: bool,
    ) -> Self {
        let overworld = (!legacy && dimension.is_none() && !populated).then(|| {
            let mut provider = Overworld::new(seed);
            provider.structures = revision >= 2;
            provider
        });
        Self {
            dimension,
            overworld,
            legacy: Generator(seed as u64),
            metrics,
        }
    }

    pub(super) fn run(
        self,
        rx: Receiver<Request>,
        tx: Sender<Reply>,
        mut population: Option<Population>,
    ) {
        let mut batch = Vec::with_capacity(CAPACITY);
        let mut positions = Vec::with_capacity(CAPACITY);
        let mut prepared = HashMap::with_capacity(CAPACITY);
        let mut jobs = Vec::with_capacity(CAPACITY);
        let mut replies = Vec::with_capacity(CAPACITY);
        while let Ok(first) = rx.recv() {
            batch.push(first);
            batch.extend(rx.try_iter().take(CAPACITY - 1));
            if let Some(generator) = &mut population {
                positions.extend(
                    batch
                        .iter()
                        .filter(|(_, wanted, _)| wanted.load(Ordering::Acquire))
                        .map(|job| job.0),
                );
                let start = Instant::now();
                match generator.columns(&positions) {
                    Ok(cols) => prepared.extend(positions.drain(..).zip(cols)),
                    Err(error) => {
                        eprintln!("Overworld population batch failed: {error}");
                        for pos in positions.drain(..) {
                            match generator.column(pos) {
                                Ok(col) => {
                                    prepared.insert(pos, col);
                                }
                                Err(error) => {
                                    eprintln!("Overworld population failed at {pos:?}: {error}")
                                }
                            }
                        }
                    }
                }
                self.metrics
                    .generation_ns
                    .fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
            }
            // Population commits in request order. Independent providers and
            // packet encoding run on Rayon; publish replies in that same order.
            jobs.extend(batch.drain(..).map(|job| {
                let col = prepared.remove(&job.0);
                (job, col)
            }));
            let populated = population.is_some();
            jobs.par_drain(..)
                .map(|((pos, wanted, distant), col)| {
                    let result = if wanted.load(Ordering::Acquire) {
                        self.prepare(pos, col, distant, populated)
                            .unwrap_or_else(|error| {
                                eprintln!("Cannot prepare column {pos:?}: {error}");
                                None
                            })
                    } else {
                        None
                    };
                    (pos, result)
                })
                .collect_into_vec(&mut replies);
            for reply in replies.drain(..) {
                if tx.send(reply).is_err() {
                    return;
                }
            }
        }
    }

    fn prepare(
        &self,
        pos: ColumnPos,
        col: Option<Column>,
        distant: bool,
        populated: bool,
    ) -> io::Result<Option<GeneratedColumn>> {
        let start = Instant::now();
        let col = match col {
            Some(column) => column,
            None if populated => return Ok(None),
            None => match (&self.dimension, &self.overworld) {
                (Some(d), _) => d.column(pos.0, pos.1),
                (_, Some(p)) => p.column(pos.0, pos.1),
                _ => self.legacy.column(pos.0, pos.1),
            },
        };
        let packet = col.packet(pos);
        packet.encoded(256)?;
        packet.encoded(512)?;
        self.metrics
            .generation_ns
            .fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        self.metrics
            .generated_columns
            .fetch_add(1, Ordering::Relaxed);
        if distant {
            return Ok(Some(GeneratedColumn::Horizon(packet)));
        }
        let mobs = if populated {
            crate::sim::entities::saved::population_entities(&col)?
        } else {
            Vec::new()
        };
        Ok(Some(GeneratedColumn::Active(Box::new(col), mobs)))
    }
}
