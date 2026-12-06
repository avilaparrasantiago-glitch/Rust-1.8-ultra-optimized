mod anvil;
mod enchant;
mod registry;
mod station;
mod tags;
pub(super) use station::{Click, Station};

use super::redstone::slots;
use super::{Player, Room, Window, p, reachable};
use crate::{
    net::packets::Stack,
    net::wire::{Packet, WriteWire},
    sim::crafting::{self, Furnace},
    sim::inventory::{click_one, transfer},
    world::arena::BlockPos,
};
use bytes::BufMut;

impl Room {
    pub(super) fn open_window(&mut self, i: usize, pos: BlockPos, id: u16) {
        self.close_window(i);
        let p = &mut self.players[i];
        if p.station.inputs.iter().any(Option::is_some) {
            return;
        }
        p.window_id = p.window_id % 100 + 1;
        p.station.reset_transaction();
        let (window, kind, name, count) = if id == 58 {
            (
                Window::Table(pos),
                "minecraft:crafting_table",
                "Crafting",
                0,
            )
        } else if slots(id) > 0 {
            self.circuit
                .storage
                .entry(pos)
                .or_insert_with(|| vec![None; slots(id)]);
            let (kind, title) = match id {
                154 => ("minecraft:hopper", "Hopper"),
                23 => ("minecraft:dispenser", "Dispenser"),
                158 => ("minecraft:dropper", "Dropper"),
                146 => ("minecraft:chest", "Trapped Chest"),
                _ => ("minecraft:chest", "Chest"),
            };
            (Window::Container(pos, id), kind, title, slots(id) as u8)
        } else if id == 145 {
            (Window::Anvil(pos), "minecraft:anvil", "Repair & Name", 0)
        } else if id == 116 {
            (
                Window::Enchantment(pos),
                "minecraft:enchanting_table",
                "Enchant",
                0,
            )
        } else {
            self.furnaces.entry(pos).or_default();
            (Window::Furnace(pos), "minecraft:furnace", "Furnace", 3)
        };
        p.window = Some(window);
        p.send(Packet::new(0x2d, |w| {
            w.put_u8(p.window_id);
            w.string(kind);
            w.string(&serde_json::json!({"text":name}).to_string());
            w.put_u8(count);
        }));
        if window.station() {
            self.refresh_station(i);
        } else {
            send_contents(
                p,
                window,
                self.furnaces.get(&pos),
                self.circuit.storage.get(&pos),
            );
        }
    }
    fn window_click(&mut self, i: usize, click: Click) {
        let Click {
            window,
            slot: idx,
            button,
            sequence: seq,
            mode,
            ..
        } = click;
        let active = self.players[i].window;
        let player = &mut self.players[i];
        let before = player.inv.clone();
        let table = player.table.clone();
        let furnace = match active {
            Some(Window::Furnace(pos)) => self.furnaces.get(&pos).map(|f| (pos, f.slots.clone())),
            _ => None,
        };
        let container = match active {
            Some(Window::Container(pos, _)) => {
                self.circuit.storage.get(&pos).map(|s| (pos, s.clone()))
            }
            _ => None,
        };
        let original = match active {
            Some(Window::Container(_, _)) if idx >= 0 && idx < active.map_or(0, Window::offset) => {
                container
                    .as_ref()
                    .and_then(|(_, s)| s.get(idx as usize))
                    .cloned()
                    .flatten()
            }
            None => before.slots.get(idx as usize).cloned().flatten(),
            Some(w) if (w.offset()..w.offset() + 36).contains(&idx) => {
                before.slots[(idx - w.offset() + 9) as usize].clone()
            }
            Some(Window::Table(_)) if idx == 0 => crafting::craft(&table, 3),
            Some(Window::Table(_)) if (1..=9).contains(&idx) => table[idx as usize - 1].clone(),
            Some(Window::Furnace(_)) => furnace
                .as_ref()
                .and_then(|(_, slots)| slots.get(idx as usize))
                .cloned()
                .flatten(),
            _ => None,
        };
        let mut refresh = None;
        let applied = match (active, window) {
            (None, 0) => {
                let ok = player.inv.click(idx, button, mode);
                player.inv.slots[0] = crafting::craft(&player.inv.slots[1..5], 2);
                ok
            }
            (Some(w), id) if id == player.window_id => {
                let (pos, offset) = match w {
                    Window::Table(p) => (p, 10),
                    Window::Container(p, _) => (p, w.offset()),
                    Window::Furnace(p) => (p, 3),
                    Window::Anvil(_) | Window::Enchantment(_) => return,
                };
                if !reachable(player, pos)
                    || !(matches!((w,self.world.block(pos)>>4),(Window::Container(_,a),b) if a==b)
                        || matches!(
                            (w, self.world.block(pos) >> 4),
                            (Window::Table(_), 58) | (Window::Furnace(_), 61 | 62)
                        ))
                {
                    player.send(Packet::new(0x2e, |w| w.put_u8(player.window_id)));
                    player.window = None;
                    return;
                }
                refresh = Some(pos);
                if (offset..offset + 36).contains(&idx) {
                    let source = (9 + idx - offset) as usize;
                    if mode == 1 && button <= 1 {
                        match w {
                            Window::Anvil(_) | Window::Enchantment(_) => false,
                            Window::Table(_) => player.inv.click(source as i16, button, 1),
                            Window::Container(_, _) => {
                                if let Some(slots) = self.circuit.storage.get_mut(&pos) {
                                    for slot in slots {
                                        transfer(&mut player.inv.slots[source], slot, 64);
                                    }
                                }
                                true
                            }
                            Window::Furnace(_) => {
                                let machine = self.furnaces.entry(pos).or_default();
                                let slot = usize::from(
                                    player.inv.slots[source]
                                        .as_ref()
                                        .is_some_and(|s| matches!(s.id, 263 | 5 | 17 | 280)),
                                );
                                transfer(
                                    &mut player.inv.slots[source],
                                    &mut machine.slots[slot],
                                    64,
                                );
                                true
                            }
                        }
                    } else {
                        player.inv.click(source as i16, button, mode)
                    }
                } else {
                    match w {
                        Window::Container(_, _) => self
                            .circuit
                            .storage
                            .get_mut(&pos)
                            .and_then(|s| s.get_mut(idx as usize))
                            .is_some_and(|s| {
                                container_click(&mut player.inv, s, mode, button, false)
                            }),
                        Window::Table(_) if idx == 0 && mode <= 1 && button <= 1 => {
                            while let Some(result) = crafting::craft(&player.table, 3) {
                                if !player.inv.take_result(result, mode == 1) {
                                    break;
                                }
                                for s in &mut player.table {
                                    crafting::consume(s);
                                }
                                if mode == 0 {
                                    break;
                                }
                            }
                            true
                        }
                        Window::Table(_) if (1..=9).contains(&idx) => container_click(
                            &mut player.inv,
                            &mut player.table[idx as usize - 1],
                            mode,
                            button,
                            false,
                        ),
                        Window::Furnace(_) if (0..=2).contains(&idx) => container_click(
                            &mut player.inv,
                            &mut self.furnaces.entry(pos).or_default().slots[idx as usize],
                            mode,
                            button,
                            idx == 2,
                        ),
                        _ => false,
                    }
                }
            }
            _ => false,
        };
        let moved = before.slots != player.inv.slots
            || table != player.table
            || container
                .as_ref()
                .is_some_and(|(p, old)| self.circuit.storage.get(p) != Some(old))
            || furnace.as_ref().is_some_and(|(pos, slots)| {
                self.furnaces.get(pos).is_some_and(|f| f.slots != *slots)
            });
        let expected = if mode == 0 || (mode == 1 && moved) {
            original.as_ref()
        } else {
            None
        };
        let ok =
            applied && click.matches_prediction(expected) && player.hp > 0. && player.mode != 3;
        if !ok {
            if let Some((pos, old)) = container {
                self.circuit.storage.insert(pos, old);
            }
            player.inv = before.clone();
            player.table = table;
            if let Some((pos, slots)) = furnace
                && let Some(f) = self.furnaces.get_mut(&pos)
            {
                f.slots = slots;
            }
            player.station.rejected = Some((window, seq));
        }
        player.send(Packet::inline(0x32, |w| {
            w.put_u8(window);
            w.put_i16(seq);
            w.put_u8(ok as u8);
        }));
        if let Some(pos) = refresh
            && let Some(w) = active
        {
            send_contents(
                player,
                w,
                self.furnaces.get(&pos),
                self.circuit.storage.get(&pos),
            );
            if ok && matches!(w, Window::Container(_, _)) {
                self.circuit.contents_changed(&self.world, pos);
            }
            if matches!(w, Window::Furnace(_))
                && let Some(f) = self.furnaces.get(&pos)
            {
                for (j, peer) in self.players.iter().enumerate() {
                    if j != i && peer.window == Some(w) {
                        for (slot, item) in f.slots.iter().enumerate() {
                            peer.send(p::slot(peer.window_id as i8, slot as i16, item.clone()));
                        }
                    }
                }
            }
        } else {
            for (j, item) in player.inv.slots.iter().enumerate() {
                if !ok || before.slots[j] != *item {
                    player.send(p::slot(0, j as i16, item.clone()));
                }
            }
        }
        let player = &self.players[i];
        player.send(p::slot(-1, -1, player.inv.cursor.clone()));
    }
}
fn send_contents(p: &Player, w: Window, f: Option<&Furnace>, storage: Option<&Vec<Option<Stack>>>) {
    let offset = match w {
        Window::Container(_, _) => {
            if let Some(items) = storage {
                for (i, s) in items.iter().enumerate() {
                    p.send(p::slot(p.window_id as i8, i as i16, s.clone()));
                }
            }
            w.offset()
        }
        Window::Table(_) => {
            p.send(p::slot(p.window_id as i8, 0, crafting::craft(&p.table, 3)));
            for (j, item) in p.table.iter().enumerate() {
                p.send(p::slot(p.window_id as i8, 1 + j as i16, item.clone()));
            }
            10
        }
        Window::Anvil(_) | Window::Enchantment(_) => return,
        Window::Furnace(_) => {
            if let Some(f) = f {
                for (j, item) in f.slots.iter().enumerate() {
                    p.send(p::slot(p.window_id as i8, j as i16, item.clone()));
                }
            }
            3
        }
    };
    for (j, item) in p.inv.slots[9..].iter().enumerate() {
        p.send(p::slot(p.window_id as i8, offset + j as i16, item.clone()));
    }
}
fn container_click(
    inv: &mut crate::sim::inventory::Inventory,
    slot: &mut Option<Stack>,
    mode: u8,
    button: u8,
    output: bool,
) -> bool {
    if button > 1 {
        return false;
    }
    if mode == 1 {
        if let Some(stack) = slot.as_ref()
            && inv.add(stack.clone())
        {
            *slot = None;
        }
        return true;
    }
    if mode != 0 {
        return false;
    }
    if output {
        transfer(slot, &mut inv.cursor, 64);
    } else {
        click_one(&mut inv.cursor, slot, button);
    }
    true
}
