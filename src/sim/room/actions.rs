use super::*;

/// Command handlers supplied by the command registry for a room.
pub(crate) trait RoomCommands {
    fn execute_command(&mut self, sender: usize, line: &str) -> Option<String>;
    fn complete_command(&self, sender: usize, text: &str) -> Vec<String>;
}

impl Room {
    pub(in crate::sim) fn action(&mut self, i: usize, a: Action) -> Option<String> {
        match a {
            Action::Chat(s) => {
                if !self.players[i].limited(20) {
                    if let Some(cmd) = s.strip_prefix('/') {
                        return self.execute_command(i, cmd);
                    }
                    let msg = format!("<{}> {}", self.players[i].identity.name, s);
                    println!("{msg}");
                    self.mgr.global_chat(msg);
                }
            }
            Action::Complete(s) => {
                if !self.players[i].limited(4) {
                    self.players[i].send(p::completions(&self.complete_command(i, &s)));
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
            Action::Sneak(b) => self.players[i].sneak = b,
            Action::Sprint(b) => self.players[i].sprint = b,
            Action::Ability(b) => {
                let a = &mut self.players[i];
                a.flying = a.mode == 3 || (a.mode == 1 && b);
            }
            Action::Held(s) => self.players[i].inv.held = s,
            Action::Creative(idx, item) => {
                let a = &mut self.players[i];
                if a.mode == 1 && (9..45).contains(&idx) {
                    a.inv.slots[idx as usize] = item.clone();
                    a.send(p::slot(0, idx, item));
                }
            }
            Action::Click {
                window,
                slot,
                button,
                sequence,
                mode,
                claimed,
            } => {
                self.handle_click(i, super::super::windows::Click {window, slot, button, sequence, mode, claimed});
            }
            Action::Close(window) => {
                if window == self.players[i].window_id {
                    self.close_window(i);
                }
            }
            Action::Confirm(window, seq, accepted) => self.players[i].confirm_window(window,seq,accepted),
            Action::Enchant(window, option) => self.enchant_item(i,window,option),
            Action::Rename(name) => self.rename_item(i,name),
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
                    a.send(p::slot(0, slot as i16, a.inv.slots[slot].clone()));
                    return None;
                }
                let id = block >> 4;
                let player=&self.players[i];
                let use_block=!player.sneak || player.inv.slots[36+usize::from(player.inv.held)].is_none();
                if use_block && matches!(id, 23 | 54 | 58 | 61 | 62 | 116 | 145 | 146 | 154 | 158) {
                    self.open_window(i, pos, id);
                    return None;
                }
                if use_block && player.mode!=3 && let Some(next) = super::super::redstone::interact(block) {
                    if next != block {
                        let _ = self.set_block(pos, next);
                    }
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
                    {
                        let at = (pos.0 + offset.0, y, pos.2 + offset.2);
                        if self.world.block(at) == 0
                            && let Some(state) = super::super::redstone::placed(
                                id, damage, face, a.look[0], a.pos, at,
                            )
                            && self.set_block(at, state).is_ok()
                        {
                            let a = &mut self.players[i];
                            if a.mode == 0 {
                                crate::sim::crafting::consume(&mut a.inv.slots[slot]);
                                a.send(p::slot(0, slot as i16, a.inv.slots[slot].clone()));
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
                    && player.inv.slots[slot].as_ref().is_some_and(|s| s.id == 381)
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
                        player.send(p::slot(0, slot as i16, player.inv.slots[slot].clone()));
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
}
