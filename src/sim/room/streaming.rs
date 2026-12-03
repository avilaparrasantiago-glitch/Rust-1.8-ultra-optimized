use super::*;

impl Room {
    pub(in crate::sim) fn advance(&mut self, i: usize) {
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
            player.send(Packet::inline(0, |w| w.var(token)));
        }
        if player.lease.is_some() && player.age.is_multiple_of(200) {
            let snapshot = player.snapshot();
            if let Some(l) = &mut player.lease {
                l.checkpoint(snapshot);
            }
        }
        if player.age.is_multiple_of(20) {
            player.send(Packet::inline(3, |w| {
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
        let moved = player.center != Some(c);
        let yaw = f64::from(player.look[0]).to_radians();
        let dir = [
            -yaw.sin() + player.pos[0] - player.previous[0],
            yaw.cos() + player.pos[2] - player.previous[2],
        ];
        if moved {
            player.review_visibility = true;
            player.center = Some(c);
            player.pending_cols.clear();
            let out = &player.output;
            let failed = &player.failed;
            player.loaded.retain(|&(x, z)| {
                let keep = (x - c.0).abs() <= radius && (z - c.1).abs() <= radius;
                if !keep {
                    if self.horizon.is_some() {
                        player.far_loaded.insert((x, z));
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
            if self.horizon.is_some() {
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
            }
            player.pending_cols.sort_unstable_by_key(|&(x, z)| {
                let dx = f64::from(x - c.0);
                let dz = f64::from(z - c.1);
                -((dx * dx + dz * dz - (dx * dir[0] + dz * dir[1]).clamp(-0.9, 0.9)) * 100.) as i32
            });
        }
        if let Some(horizon) = &self.horizon {
            player
                .far_cursor
                .refill(horizon, c, dir, moved, &mut player.far_pending, |pos| {
                    !player.far_loaded.contains(&pos)
                        && (self.generation.is_some() || self.world.template.contains(pos))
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
    pub(in crate::sim) fn advance_horizon(&mut self, i: usize) {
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
                && packet.wire_len().is_some_and(|bytes| bytes <= budget)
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
                // Both negotiated profiles were primed on the worker. Charge
                // the larger wire frame, including its compression header.
                let Some(bytes) = packet.wire_len() else {
                    continue;
                };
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
            } else if let Some(packet) = self
                .world
                .generated
                .columns
                .get(&pos)
                .and_then(|col| col.packet.get())
            {
                horizon.insert(pos, packet.clone());
            } else if let Some(generator) = &mut self.generation {
                generator.request_distant(pos);
            }
        }
    }
}
