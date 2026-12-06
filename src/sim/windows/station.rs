use super::{anvil, enchant, tags::Tags};
use crate::{
    net::{
        packets::{self as p, Stack},
        wire::Packet,
    },
    sim::{
        Player, Room, Window,
        entities::{Entity, EntityKind},
        inventory::{click_one, transfer},
    },
    world::arena::BlockPos,
};
use bytes::BufMut;

pub(in crate::sim) struct Click {
    pub window: u8,
    pub slot: i16,
    pub button: u8,
    pub sequence: i16,
    pub mode: u8,
    pub claimed: Option<Stack>,
}
impl Click {
    pub(super) fn matches_prediction(&self, expected: Option<&Stack>) -> bool {
        match (expected, self.claimed.as_ref()) {
            (None, None) => true,
            (Some(a), Some(b)) => a.count == b.count && a.same_item(b),
            _ => false,
        }
    }
}
pub(in crate::sim) struct Station {
    pub inputs: [Option<Stack>; 2],
    pub seed: i32,
    pub(super) rejected: Option<(u8, i16)>,
    last: Option<i16>,
    name: Option<String>,
    offers: [enchant::Offer; 3],
    repair: anvil::Repair,
    creative: bool,
}
fn fresh_seed() -> i32 {
    uuid::Uuid::new_v4().as_u128() as i32
}
impl Default for Station {
    fn default() -> Self {
        Self {
            creative: false,
            inputs: Default::default(),
            seed: fresh_seed(),
            rejected: None,
            last: None,
            name: None,
            offers: Default::default(),
            repair: Default::default(),
        }
    }
}
impl Station {
    pub(super) fn reset_transaction(&mut self) {
        self.rejected = None;
        self.last = None;
        self.name = None;
        self.repair = Default::default();
        self.offers = Default::default();
    }
}
impl Window {
    pub(in crate::sim) fn offset(self) -> i16 {
        match self {
            Self::Table(_) => 10,
            Self::Furnace(_) | Self::Anvil(_) => 3,
            Self::Container(_, id) => super::super::redstone::slots(id) as i16,
            Self::Enchantment(_) => 2,
        }
    }
    pub(super) fn station(self) -> bool {
        matches!(self, Self::Anvil(_) | Self::Enchantment(_))
    }
    fn position(self) -> BlockPos {
        match self {
            Self::Table(p)
            | Self::Anvil(p)
            | Self::Enchantment(p)
            | Self::Furnace(p)
            | Self::Container(p, _) => p,
        }
    }
}
impl Room {
    pub(in crate::sim) fn close_window(&mut self, i: usize) {
        let p = &mut self.players[i];
        p.window = None;
        p.station.reset_transaction();
        // Vanilla drops the two real inputs. An output preview never becomes an entity.
        for slot in &mut p.station.inputs {
            if let Some(stack) = slot.take() {
                let entity = Entity {
                    kind: EntityKind::Item(stack),
                    position: p.pos,
                    velocity: [0.; 3],
                    age: 0,
                };
                if let Err(Entity {
                    kind: EntityKind::Item(stack),
                    ..
                }) = self.entities.insert(entity)
                {
                    // A saturated arena leaves ownership with the player, including across profile saves.
                    if !p.inv.add(stack.clone()) {
                        *slot = Some(stack);
                    }
                }
            }
        }
    }
    pub(in crate::sim) fn check_station(&mut self, i: usize) -> bool {
        let p = &self.players[i];
        let Some(w) = p.window.filter(|w| w.station()) else {
            return false;
        };
        let pos = w.position();
        let valid = p.hp > 0.
            && p.mode != 3
            && self.tier.0 < 5
            && crate::sim::distance(
                p.pos,
                [
                    f64::from(pos.0) + 0.5,
                    f64::from(pos.1) + 0.5,
                    f64::from(pos.2) + 0.5,
                ],
            ) <= 64.
            && matches!(
                (w, self.world.block(pos) >> 4),
                (Window::Anvil(_), 145) | (Window::Enchantment(_), 116)
            );
        if !valid {
            p.send(Packet::inline(0x2e, |b| b.put_u8(p.window_id)));
            self.close_window(i);
        } else if p.station.creative != (p.mode == 1) {
            self.refresh_station(i);
        }
        valid
    }
    pub(super) fn refresh_station(&mut self, i: usize) {
        let p = &mut self.players[i];
        p.station.creative = p.mode == 1;
        match p.window {
            Some(Window::Anvil(_)) => {
                p.station.repair =
                    anvil::preview(&p.station.inputs, p.station.name.as_deref(), p.mode == 1)
            }
            Some(Window::Enchantment(pos)) => {
                p.station.offers = enchant::offers(
                    p.station.inputs[0].as_ref(),
                    p.station.seed,
                    enchant::shelves(&self.world, pos),
                )
            }
            _ => return,
        }
        p.sync_station();
    }
    pub(in crate::sim) fn rename_item(&mut self, i: usize, name: String) {
        if self.check_station(i)
            && matches!(self.players[i].window, Some(Window::Anvil(_)))
            && self.players[i].station.rejected.is_none()
        {
            let p = &mut self.players[i];
            if p.station.name.as_ref() == Some(&name) {
                return;
            }
            p.station.name = Some(name);
            p.station.repair =
                anvil::preview(&p.station.inputs, p.station.name.as_deref(), p.mode == 1);
            // Replacing slot zero here resets the vanilla GUI's text field and sends MC|ItemName again.
            p.send(p::slot(
                p.window_id as i8,
                2,
                p.station.repair.result.clone(),
            ));
            p.property(0, p.station.repair.cost as i16);
        }
    }
    pub(in crate::sim) fn enchant_item(&mut self, i: usize, id: u8, option: u8) {
        if !self.check_station(i) {
            return;
        }
        let p = &mut self.players[i];
        if id != p.window_id
            || !matches!(p.window, Some(Window::Enchantment(_)))
            || p.station.rejected.is_some()
        {
            return;
        }
        let Some(offer) = p.station.offers.get(usize::from(option)) else {
            return;
        };
        let charge = option + 1;
        if offer.list.is_empty()
            || (p.mode != 1
                && (p.level() < offer.cost.max(i32::from(charge))
                    || !p.station.inputs[1]
                        .as_ref()
                        .is_some_and(|s| lapis(s) && s.count >= charge)))
        {
            p.sync_station();
            return;
        }
        let Some(stack) = p.station.inputs[0].as_mut() else {
            return;
        };
        let Some(mut tags) = Tags::read(stack) else {
            return;
        };
        let book = stack.id == 340;
        tags.set_enchants(&offer.list, book);
        if tags.apply(stack).is_none() {
            return;
        }
        if book {
            stack.id = 403;
        }
        if p.mode != 1 {
            consume(&mut p.station.inputs[1], charge);
        }
        p.spend_levels(i32::from(charge));
        p.station.seed = fresh_seed();
        self.refresh_station(i);
    }
    pub(in crate::sim) fn handle_click(&mut self, i: usize, c: Click) {
        let p = &self.players[i];
        if c.window != p.window.map_or(0, |_| p.window_id) {
            return;
        }
        if p.station.rejected.is_some() {
            return;
        }
        if !p.window.is_some_and(Window::station) {
            self.window_click(i, c);
            return;
        }
        if !self.check_station(i) {
            return;
        }
        let p = &mut self.players[i];
        let Some(w) = p.window else {
            return;
        };
        let mut inv = p.inv.clone();
        let mut inputs = p.station.inputs.clone();
        let original = match c.slot {
            0 | 1 => inputs[c.slot as usize].clone(),
            2 if matches!(w, Window::Anvil(_)) => p.station.repair.result.clone(),
            idx if (w.offset()..w.offset() + 36).contains(&idx) => {
                inv.slots[(idx - w.offset() + 9) as usize].clone()
            }
            _ => None,
        };
        let mut took_output = false;
        let mut valid = c.button <= 1
            && c.mode <= 1
            && p.station
                .last
                .is_none_or(|last| last.wrapping_add(1) == c.sequence);
        if valid {
            match c.slot {
                2 if matches!(w, Window::Anvil(_)) => {
                    if let Some(result) = &p.station.repair.result {
                        valid = p.mode == 1 || p.level() >= p.station.repair.cost;
                        if valid && c.mode == 1 {
                            let mut output = Some(result.clone());
                            inv.merge_storage(&mut output, true);
                            valid = output.is_none();
                        } else if valid {
                            valid = inv.take_result(result.clone(), false);
                        }
                        took_output = valid;
                    }
                }
                0 | 1 => {
                    let index = c.slot as usize;
                    if c.mode == 1 {
                        inv.merge_storage(&mut inputs[index], matches!(w, Window::Enchantment(_)));
                    } else if matches!(w, Window::Enchantment(_))
                        && index == 0
                        && inv.cursor.is_some()
                    {
                        if inputs[0].is_none() {
                            transfer(&mut inv.cursor, &mut inputs[0], 1);
                        } else if inv.cursor.as_ref().is_some_and(|s| {
                            s.count == 1 && inputs[0].as_ref().is_some_and(|t| !s.same_item(t))
                        }) {
                            std::mem::swap(&mut inv.cursor, &mut inputs[0]);
                        }
                    } else if matches!(w, Window::Anvil(_))
                        || index == 0
                        || inv.cursor.as_ref().is_none_or(lapis)
                    {
                        click_one(&mut inv.cursor, &mut inputs[index], c.button);
                    }
                }
                idx if (w.offset()..w.offset() + 36).contains(&idx) => {
                    let src = &mut inv.slots[(idx - w.offset() + 9) as usize];
                    if c.mode == 0 {
                        click_one(&mut inv.cursor, src, c.button);
                    } else if matches!(w, Window::Enchantment(_)) {
                        if src.as_ref().is_some_and(lapis) {
                            transfer(src, &mut inputs[1], 64);
                        } else if inputs[0].is_none() {
                            transfer(src, &mut inputs[0], 1);
                        }
                    } else {
                        for empty in [false, true] {
                            for dst in &mut inputs {
                                if dst.is_none() == empty {
                                    transfer(src, dst, 64);
                                }
                            }
                        }
                    }
                }
                _ => valid = false,
            }
        }
        // C0E carries Container.slotClick's return stack. A failed shift transfer returns null.
        let moved = inv.slots != p.inv.slots || inputs != p.station.inputs || took_output;
        let expected = if c.mode == 1 && !moved {
            None
        } else {
            original.as_ref()
        };
        valid &= c.matches_prediction(expected);
        p.send(Packet::inline(0x32, |b| {
            b.put_u8(c.window);
            b.put_i16(c.sequence);
            b.put_u8(u8::from(valid));
        }));
        if !valid {
            p.station.rejected = Some((c.window, c.sequence));
            p.sync_station();
            return;
        }
        p.station.last = Some(c.sequence);
        if inputs[0] != p.station.inputs[0] {
            p.station.name = None;
        }
        p.inv = inv;
        p.station.inputs = inputs;
        if took_output {
            let cost = p.station.repair.cost;
            let materials = p.station.repair.materials;
            p.station.inputs[0] = None;
            if materials == 0 {
                p.station.inputs[1] = None;
            } else {
                consume(&mut p.station.inputs[1], materials);
            }
            if p.mode != 1 {
                p.spend_levels(cost);
            }
            let pos = w.position();
            let state = self.world.block(pos);
            let mut effect = 1021;
            if p.mode != 1 && (fresh_seed() as u32 as f64) < 0.12 * 4294967296. {
                let damage = (state & 15) >> 2;
                let next = if damage >= 2 { 0 } else { state + 4 };
                if self.set_block(pos, next).is_ok() && next == 0 {
                    effect = 1020;
                }
            }
            self.broadcast(p::effect(effect, pos, 0));
        }
        self.refresh_station(i);
    }
}
impl Player {
    pub(in crate::sim) fn confirm_window(&mut self, id: u8, seq: i16, accepted: bool) {
        if accepted && self.station.rejected == Some((id, seq)) {
            self.station.rejected = None;
            self.station.last = Some(seq);
        }
    }
    fn property(&self, id: i16, value: i16) {
        self.send(Packet::inline(0x31, |b| {
            b.put_u8(self.window_id);
            b.put_i16(id);
            b.put_i16(value);
        }));
    }
    fn sync_station(&self) {
        let Some(w) = self.window else {
            return;
        };
        self.send(Packet::new(0x30, |b| {
            b.put_u8(self.window_id);
            b.put_i16(w.offset() + 36);
            let output = matches!(w, Window::Anvil(_)).then_some(&self.station.repair.result);
            for slot in self
                .station
                .inputs
                .iter()
                .chain(output)
                .chain(&self.inv.slots[9..])
            {
                if let Some(s) = slot {
                    s.write(b);
                } else {
                    b.put_i16(-1);
                }
            }
        }));
        if matches!(w, Window::Anvil(_)) {
            self.property(0, self.station.repair.cost as i16);
        } else {
            for (i, o) in self.station.offers.iter().enumerate() {
                self.property(i as i16, o.cost as i16);
                self.property(4 + i as i16, o.clue);
            }
            self.property(3, (self.station.seed & !15) as i16);
        }
        self.send(p::slot(-1, -1, self.inv.cursor.clone()));
    }
}
fn lapis(s: &Stack) -> bool {
    s.id == 351 && s.damage == 4
}
fn consume(slot: &mut Option<Stack>, amount: u8) {
    if let Some(s) = slot {
        s.count = s.count.saturating_sub(amount);
        if s.count == 0 {
            *slot = None;
        }
    }
}
