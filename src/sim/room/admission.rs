use super::*;

impl Room {
    pub(in crate::sim) fn join(&mut self, mut player: Box<Player>, transfer: bool) {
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
            player.far_pending.reserve(horizon::HorizonCursor::WINDOW);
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
                player.send(p::slot(0, i as i16, item.clone()));
            }
        }
        player.send(p::slot(-1, -1, player.inv.cursor.clone()));
        player.teleport(spawn);
        self.players.push(*player);
        let index = self.players.len() - 1;
        if self.players[index].station.inputs.iter().any(Option::is_some) { self.close_window(index); }
        self.notify_script(self.players.len() - 1, "join", 0);
    }
}
