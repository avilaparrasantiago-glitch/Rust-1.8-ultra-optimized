use super::{Player, Room};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, bounded};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Acquire},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const TICK: Duration = Duration::from_millis(50);

pub(super) struct Assignment {
    room: Box<Room>,
    ingress: Receiver<(Box<Player>, bool)>,
    due: Instant,
}
impl Assignment {
    pub(super) fn new(room: Room, ingress: Receiver<(Box<Player>, bool)>) -> Self {
        Self {
            room: Box::new(room),
            ingress,
            due: Instant::now(),
        }
    }
}

pub(super) fn start(
    core: core_affinity::CoreId,
    stop: Arc<AtomicBool>,
) -> io::Result<(Sender<Assignment>, JoinHandle<()>)> {
    let (tx, rx) = bounded::<Assignment>(128);
    let (ready, started) = bounded(1);
    let handle = std::thread::Builder::new()
        .name(format!("world-worker-{}", core.id))
        .spawn(move || {
            let pinned = core_affinity::set_for_current(core);
            if ready.send(pinned).is_err() || !pinned {
                return;
            }
            let mut rooms = Vec::<Assignment>::new();
            loop {
                rooms.extend(rx.try_iter());
                if stop.load(Acquire) {
                    break;
                }
                rooms.retain_mut(|task| {
                    // After unloading, only this worker owns the lane. Entrants hold reservations.
                    if Arc::strong_count(&task.room.local) == 1
                        && task.room.local.occupants.load(Acquire) == 0
                    {
                        task.room.finish();
                        return false;
                    }
                    if Instant::now() >= task.due {
                        task.room.run(&task.ingress);
                        task.due = (task.due + TICK).max(Instant::now());
                    }
                    true
                });
                let wait = rooms
                    .iter()
                    .map(|r| r.due.saturating_duration_since(Instant::now()))
                    .min()
                    .unwrap_or(TICK);
                match rx.recv_timeout(wait) {
                    Ok(r) => rooms.push(r),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            rooms.extend(rx.try_iter());
            for task in &mut rooms {
                task.room.finish();
            }
        })?;
    if !started.recv().map_err(io::Error::other)? {
        return Err(io::Error::other(format!(
            "cannot pin room worker to CPU {}",
            core.id
        )));
    }
    Ok((tx, handle))
}
