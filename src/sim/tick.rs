use bytes::BufMut;
use super::*;
use crossbeam_channel::{Receiver, TryRecvError};
use crate::net::Packet;
use std::sync::atomic::Ordering::{Acquire, Release};
use std::time::Instant;

impl Room {
    pub(super) fn run(&mut self, rx: &Receiver<(Box<Player>, bool)>) {
        let start = Instant::now();
        self.ingress(rx);
        self.core();
        self.game();
        self.egress();
        self.mgr.metrics.tick(start.elapsed().as_micros() as u64);
    }
    pub(super) fn finish(&mut self) {
        if let Some(worker) = self.generation.take() {
            worker.finish();
        }
        if let Some(store) = &mut self.store
            && let Err(e) = store.close_circuit(
                self.world.edits.clone(),
                Some(self.circuit.snapshot(self.tick)),
            )
        {
            eprintln!("Final world save failed: {e}");
        }
    }
    fn ingress(&mut self, rx: &Receiver<(Box<Player>, bool)>) {
        self.arrivals.extend(rx.try_iter().take(16));
        self.tier.update(self.players.len() + self.arrivals.len());
        if self.tier.0 == 6 {
            self.cell_counts.clear();
            for player in &self.players {
                self.cell_counts
                    .entry(self.tier.cell(player.pos))
                    .or_default()
                    .0 += 1;
            }
        }
        for player in &mut self.players {
            player.allowance = if self.tier.0 == 6 {
                let (count, rank) = self
                    .cell_counts
                    .entry(self.tier.cell(player.pos))
                    .or_default();
                let slots = elastic::allowance(self.tick, *rank, *count);
                *rank += 1;
                slots
            } else {
                48
            };
        }
        self.tier
            .each(&self.mgr.compute, &mut self.players, |player| {
                while player.actions.len() < player.allowance {
                    match player.input.try_recv() {
                        Ok(a) => player.actions.push_back(a),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            player.disconnected = true;
                            break;
                        }
                    }
                }
            });
    }
    fn core(&mut self) {
        let mut arrivals = std::mem::take(&mut self.arrivals);
        for (mut player, transfer) in arrivals.drain(..) {
            // An arrival starts consuming actions at its destination's next ingress.
            player.allowance = 0;
            self.join(player, transfer);
        }
        self.arrivals = arrivals;
        if let Some(generation) = &mut self.generation {
            generation.collect_ready(
                &mut self.world.generated,
                &mut self.entities,
                self.horizon.as_mut(),
                self.tier.0 < 2,
                Some(&mut self.circuit),
            );
        }
        if self.end_origin_pending
            && [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .all(|pos| self.world.contains(pos))
        {
            let dragon = crate::sim::entities::Entity {
                kind: crate::sim::entities::EntityKind::Mob { kind: 63 },
                position: [0., 128., 0.],
                velocity: [0.; 3],
                age: 0,
            };
            self.end_origin_pending = self.entities.insert(dragon).is_err();
        }
        self.tick += 1;
        self.time = self.time.wrapping_add(1);
        let mut i = 0;
        while i < self.players.len() {
            self.players[i].moved_tick = 0.;
            self.players[i].age += 1;
            self.players[i].credit = (self.players[i].credit + 1).min(200);
            let mut transfer = None;
            let mut quit =
                self.players[i].output.wire.is_closed() || self.players[i].failed.load(Acquire);
            if !quit {
                for _ in 0..self.players[i].allowance {
                    let Some(action) = self.players[i].actions.pop_front() else {
                        break;
                    };
                    transfer = self.action(i, action);
                    if transfer.is_some() {
                        break;
                    }
                }
                quit = self.players[i].disconnected && self.players[i].actions.is_empty();
            }
            if let Some(target) = transfer {
                self.close_window(i);
                let mut player = Box::new(self.players.swap_remove(i));
                let (uuid, id) = (player.identity.uuid, player.id);
                if target != self.world.name {
                    match self.mgr.enter(&target, player, true) {
                        Ok(()) => {
                            self.depart(uuid, id);
                            continue;
                        }
                        Err(p) => player = p,
                    }
                }
                player.tell("World unavailable.");
                self.players.insert(i, *player);
                i += 1;
                continue;
            }
            if quit {
                self.close_window(i);
                let p = self.players.swap_remove(i);
                self.depart(p.identity.uuid, p.id);
                continue;
            }
            self.check_station(i);
            self.advance(i);
            self.advance_horizon(i);
            i += 1;
        }
        if let Some(generation) = &mut self.generation {
            generation.trim_view(
                &self.players,
                i32::from(self.distances.simulation_distance),
                self.distances.horizon_view_distance,
                &mut self.world.generated,
                &mut self.entities,
            );
        }
        if let Some(horizon) = &mut self.horizon {
            horizon.maintain(&self.players, self.distances.horizon_view_distance);
        }
        let radius = self.distances.simulation_distance;
        let bounded = self.mgr.cfg.world_distances.contains_key(&self.world.name);
        let centers = &mut self.active_centers;
        centers.clear();
        if bounded {
            centers.extend(self.players.iter().map(|p| column(p.pos)));
            centers.sort_unstable();
            centers.dedup();
        }
        let active = |pos| !bounded || centers.iter().any(|&c| horizon::in_range(pos, c, radius));
        let tier = self.tier;
        let tick_entity = |entity: &crate::sim::entities::Entity| {
            (tier.0 < 5
                || matches!(
                    entity.kind,
                    crate::sim::entities::EntityKind::Arrow
                        | crate::sim::entities::EntityKind::EnderEye { .. }
                ))
                && active(entity.column())
        };
        if tier.0 == 0 {
            self.entities.tick_filtered(tick_entity);
        } else {
            self.entities.tick_parallel(
                &self.mgr.compute,
                tier.workers(&self.mgr.compute),
                tick_entity,
            );
        }
        if self.tier.0 < 5 {
            drops::collect_drops(&mut self.entities, &mut self.players);
        }
        if self.tier.0 < 5 {
            self.circuit.step_profile(
                &mut self.world,
                self.tick,
                &mut self.changed,
                self.tier.0 < 4,
                |p| active((p.0 >> 4, p.2 >> 4)),
            );
            self.circuit.sample(
                &mut self.world,
                (self.tick, self.time, self.weather, self.dimension),
                &self.players,
                &self.entities,
                |p| active((p.0 >> 4, p.2 >> 4)),
                &mut self.changed,
            );
            self.circuit.tick_devices(
                &mut self.world,
                self.tick,
                &mut self.furnaces,
                &mut self.entities,
                &mut self.changed,
                |p| active((p.0 >> 4, p.2 >> 4)),
            );
            self.circuit.explosions(
                &mut self.world,
                &mut self.entities,
                &mut self.changed,
                &mut self.players,
                active,
            );
            for pos in self.circuit.inventory_updates.drain(..) {
                for player in &self.players {
                    if matches!(player.window,Some(Window::Container(p,_ )|Window::Furnace(p)) if p==pos)
                    {
                        let slots = self
                            .circuit
                            .storage
                            .get(&pos)
                            .map(Vec::as_slice)
                            .or_else(|| self.furnaces.get(&pos).map(|f| f.slots.as_slice()));
                        if let Some(slots) = slots {
                            for (i, item) in slots.iter().enumerate() {
                                player.send(p::slot(
                                    player.window_id as i8,
                                    i as i16,
                                    item.clone(),
                                ));
                            }
                        }
                    }
                }
            }
        } else {
            self.changed.clear();
        }
        for (pos, id, event, face) in self.circuit.block_actions.drain(..) {
            use crate::net::wire::WriteWire;
            let block_action = Packet::inline(0x24, |w| {
                w.put_i64(p::packed(pos));
                w.put_u8(event);
                w.put_u8(face);
                w.var(i32::from(id));
            });
            let col = (pos.0 >> 4, pos.2 >> 4);
            for player in &self.players {
                if player.loaded.contains(&col) || player.far_loaded.contains(&col) {
                    player.send(block_action.clone());
                }
            }
        }
        for &(pos, state) in &self.changed {
            let pkt = p::block(pos, state);
            for p in &self.players {
                let col = (pos.0 >> 4, pos.2 >> 4);
                if p.loaded.contains(&col) || p.far_loaded.contains(&col) {
                    p.send(pkt.clone());
                }
            }
        }
        for (&pos, f) in &mut self.furnaces {
            if self.tier.0 >= 5 || !active((pos.0 >> 4, pos.2 >> 4)) {
                continue;
            }
            let changed = f.tick();
            for p in &self.players {
                if p.window == Some(Window::Furnace(pos)) {
                    if changed {
                        for (i, s) in f.slots.iter().enumerate() {
                            p.send(p::slot(p.window_id as i8, i as i16, s.clone()));
                        }
                    }
                    if self.tick.is_multiple_of(4) {
                        for (id, value) in [(0, f.burn), (1, f.fuel_time), (2, f.cook), (3, 200)] {
                            p.send(Packet::new(0x31, |w| {
                                w.put_u8(p.window_id);
                                w.put_i16(id);
                                w.put_u16(value);
                            }));
                        }
                    }
                }
            }
        }
        if self.tier.0 < 3 && self.autosave && self.tick.is_multiple_of(1200) {
            self.save_world();
        }
    }
    fn game(&mut self) {
        if let Some(scripts) = &mut self.scripts {
            scripts.begin_tick();
        }
        // Keep the remaining FIFO events for the next tick (each handler has a 3 ms limit).
        for _ in 0..8 {
            let Some(event) = self.events.pop_front() else {
                break;
            };
            if let Some(reply) = self.scripts.as_mut().and_then(|s| s.handle(event)) {
                self.apply_reply(reply);
            }
        }
    }
    fn egress(&mut self) {
        for p in self.notifications.try_iter().take(64) {
            self.broadcast(p);
        }
        self.visibility();
        self.tier.each(&self.mgr.compute, &mut self.players, |p| {
            if !p.output.flush() {
                p.failed.store(true, Release);
            }
        });
    }
}
