use super::Player;
use rayon::prelude::*;

const LIMITS: [usize; 6] = [150, 500, 1000, 3000, 5000, 8000];

#[derive(Default, Copy, Clone)]
pub(super) struct Tier(pub(super) usize);

impl Tier {
    pub(super) fn update(&mut self, players: usize) {
        while self.0 < LIMITS.len() && players > LIMITS[self.0] {
            self.0 += 1;
        }
        while self.0 > 0 && players <= LIMITS[self.0 - 1] * 9 / 10 {
            self.0 -= 1;
        }
    }

    pub(super) fn cell(self, pos: [f64; 3]) -> (i32, i32) {
        let size = [16, 256, 192, 128, 96, 64, 64][self.0];
        (
            (pos[0].floor() as i32).div_euclid(size),
            (pos[2].floor() as i32).div_euclid(size),
        )
    }

    pub(super) fn cap(self) -> usize {
        [usize::MAX, 150, 120, 100, 85, 70, 60][self.0]
    }

    pub(super) fn due(self, tick: u64, d2: f64) -> bool {
        let near = [16., 16., 16., 12., 10., 8., 8.][self.0];
        let per_40 = if d2 < near * near {
            40
        } else if d2 < 48. * 48. {
            [20, 20, 16, 12, 10, 8, 8][self.0]
        } else {
            [10, 8, 4, 4, 2, 2, 1][self.0]
        };
        ((tick % 40) * per_40) % 40 < per_40
    }

    pub(super) fn workers(self, pool: &rayon::ThreadPool) -> usize {
        [1, 4, 8, 12, 16, 24, usize::MAX][self.0].min(pool.current_num_threads())
    }

    pub(super) fn each(
        self,
        pool: &rayon::ThreadPool,
        players: &mut [Player],
        f: impl Fn(&mut Player) + Sync + Send,
    ) {
        if self.0 == 0 || players.is_empty() {
            players.iter_mut().for_each(f);
            return;
        }
        let workers = self.workers(pool);
        let batch = players.len().div_ceil(workers);
        pool.install(|| {
            players
                .par_chunks_mut(batch)
                .for_each(|group| group.iter_mut().for_each(&f))
        });
    }
}

// Rotate a fixed number of FIFO action slots across the occupants of each cell.
// A crowded cell cannot starve a stationary player or borrow another cell's budget.
pub(super) fn allowance(tick: u64, rank: usize, count: usize) -> usize {
    const BUDGET: usize = 256;
    let start = ((u128::from(tick) * BUDGET as u128) % count as u128) as usize;
    let offset = (rank + count - start) % count;
    (BUDGET / count + usize::from(offset < BUDGET % count)).min(48)
}
pub(super) struct Target {
    pub(super) cell: (i32, i32),
    pub(super) id: i32,
    pos: [f64; 3],
    uuid: uuid::Uuid,
    look: [f32; 2],
    revision: u64,
    ground: bool,
    spawn: std::sync::OnceLock<crate::wire::Packet>,
    movement: std::sync::OnceLock<(crate::wire::Packet, crate::wire::Packet)>,
}

impl Target {
    pub(super) fn new(p: &Player, tier: Tier) -> Self {
        Self {
            cell: tier.cell(p.pos),
            id: p.id,
            pos: p.pos,
            uuid: p.identity.uuid,
            look: p.look,
            revision: p.revision,
            ground: p.ground,
            spawn: Default::default(),
            movement: Default::default(),
        }
    }
}

// Compare authoritative state, including direct command teleports and rotation.
// Keep the source order separately because BVH construction partitions the targets.
#[derive(PartialEq)]
struct Pose {
    id: i32,
    revision: u64,
    pos: [f64; 3],
    look: [f32; 2],
    ground: bool,
}
impl From<&Player> for Pose {
    fn from(p: &Player) -> Self {
        Self {
            id: p.id,
            revision: p.revision,
            pos: p.pos,
            look: p.look,
            ground: p.ground,
        }
    }
}
#[derive(Default)]
pub(super) struct Index {
    poses: Vec<Pose>,
    tier: Option<usize>,
    revision: u64,
    targets: Vec<Target>,
    nodes: Vec<Node>,
    cells: Vec<((i32, i32), usize)>,
}

struct Node {
    min_id: i32,
    min: [f64; 3],
    max: [f64; 3],
    range: std::ops::Range<usize>,
    children: Option<[usize; 2]>,
}

impl Node {
    fn distance(&self, pos: [f64; 3]) -> f64 {
        super::distance(
            pos,
            std::array::from_fn(|i| pos[i].clamp(self.min[i], self.max[i])),
        )
    }
}

impl Index {
    pub(super) fn refresh(&mut self, players: &[Player], tier: Tier, revision: u64) -> bool {
        if self.tier == Some(tier.0)
            && self.poses.len() == players.len()
            && self
                .poses
                .iter()
                .zip(players)
                .all(|(old, p)| *old == Pose::from(p))
        {
            let changed = self.revision != revision;
            self.revision = revision;
            return changed;
        }
        self.revision = revision;
        self.tier = Some(tier.0);
        self.poses.clear();
        self.poses.extend(players.iter().map(Pose::from));
        self.targets.clear();
        self.nodes.clear();
        self.cells.clear();
        self.targets
            .extend(players.iter().map(|p| Target::new(p, tier)));
        self.build_cells(tier);
        true
    }

    fn build_cells(&mut self, tier: Tier) {
        self.targets.sort_unstable_by_key(|t| (t.cell, t.id));
        let mut start = 0;
        while start < self.targets.len() {
            let cell = self.targets[start].cell;
            let end = start + self.targets[start..].partition_point(|t| t.cell == cell);
            let root = self.build(start..end, tier.0 > 0);
            self.cells.push((cell, root));
            start = end;
        }
    }

    fn build(&mut self, range: std::ops::Range<usize>, split: bool) -> usize {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let mut min_id = i32::MAX;
        for t in &self.targets[range.clone()] {
            min_id = min_id.min(t.id);
            for i in 0..3 {
                min[i] = min[i].min(t.pos[i]);
                max[i] = max[i].max(t.pos[i]);
            }
        }
        let index = self.nodes.len();
        self.nodes.push(Node {
            min_id,
            min,
            max,
            range: range.clone(),
            children: None,
        });
        if split && range.len() > 12 {
            let mut axis = 0;
            for i in 1..3 {
                if max[i] - min[i] > max[axis] - min[axis] {
                    axis = i;
                }
            }
            let mid = range.len() / 2;
            self.targets[range.clone()].select_nth_unstable_by(mid, |a, b| {
                a.pos[axis].total_cmp(&b.pos[axis]).then(a.id.cmp(&b.id))
            });
            let at = range.start + mid;
            let left = self.build(range.start..at, true);
            let right = self.build(at..range.end, true);
            self.nodes[index].children = Some([left, right]);
        }
        index
    }

    fn visit(
        &self,
        node: usize,
        viewer: &mut Player,
        world: &crate::arena::World,
        tier: Tier,
        tick: u64,
    ) {
        let n = &self.nodes[node];
        let lower = n.distance(viewer.pos);
        if lower > 6400.
            || (viewer.candidates.len() == tier.cap()
                && viewer
                    .candidates
                    .peek()
                    .is_some_and(|&(d, id, _)| (lower.to_bits(), n.min_id) >= (d, id)))
        {
            return;
        }
        if let Some([mut a, mut b]) = n.children {
            if self.nodes[b].distance(viewer.pos) < self.nodes[a].distance(viewer.pos) {
                std::mem::swap(&mut a, &mut b);
            }
            self.visit(a, viewer, world, tier, tick);
            self.visit(b, viewer, world, tier, tick);
            return;
        }
        for idx in n.range.clone() {
            let t = &self.targets[idx];
            if t.id == viewer.id || !viewer.loaded.contains(&crate::arena::column(t.pos)) {
                continue;
            }
            let d = super::distance(viewer.pos, t.pos);
            let candidate = (d.to_bits(), t.id, idx);
            if d > 6400.
                || (viewer.candidates.len() == tier.cap()
                    && viewer.candidates.peek().is_some_and(|c| candidate >= *c))
            {
                continue;
            }
            if d >= 256.
                && (!viewer.seen.contains_key(&t.id) || tier.due(tick, d))
                && !viewer.view.visible(world, viewer.eye(), t.pos, 1.8)
            {
                continue;
            }
            if viewer.candidates.len() == tier.cap() {
                viewer.candidates.pop();
            }
            viewer.candidates.push(candidate);
        }
    }

    pub(super) fn track(
        &self,
        viewer: &mut Player,
        world: &crate::arena::World,
        tier: Tier,
        tick: u64,
    ) {
        let [x, y, z] = viewer.pos;
        let lo = tier.cell([x - 80., y, z - 80.]);
        let hi = tier.cell([x + 80., y, z + 80.]);
        for cx in lo.0..=hi.0 {
            let start = self.cells.partition_point(|&(cell, _)| cell < (cx, lo.1));
            for &(cell, root) in &self.cells[start..] {
                if cell > (cx, hi.1) {
                    break;
                }
                self.visit(root, viewer, world, tier, tick);
            }
        }
        let sorted = std::mem::take(&mut viewer.candidates).into_sorted_vec();
        viewer.next_seen.clear();
        for &(_, id, _) in &sorted {
            if let Some(&revision) = viewer.seen.get(&id) {
                viewer.next_seen.insert(id, revision);
            }
        }
        viewer.removed.clear();
        viewer.removed.extend(
            viewer
                .seen
                .keys()
                .filter(|id| !viewer.next_seen.contains_key(id))
                .copied(),
        );
        viewer.removed.sort_unstable();
        if !viewer.removed.is_empty() {
            viewer.send(crate::packets::destroy_many(&viewer.removed));
        }
        for &(bits, id, idx) in &sorted {
            let t = &self.targets[idx];
            match viewer.seen.get(&id) {
                None if viewer.output.remaining() > 0 => viewer.send(
                    t.spawn
                        .get_or_init(|| crate::packets::spawn_player(id, t.uuid, t.pos, t.look))
                        .clone(),
                ),
                Some(&old)
                    if old != t.revision
                        && tier.due(tick, f64::from_bits(bits))
                        && viewer.output.remaining() >= 2 =>
                {
                    let (position, head) = t.movement.get_or_init(|| {
                        (
                            crate::packets::entity_pos(id, t.pos, t.look, t.ground),
                            crate::packets::head(id, t.look[0]),
                        )
                    });
                    viewer.send(position.clone());
                    viewer.send(head.clone());
                }
                _ => continue,
            }
            viewer.next_seen.insert(id, t.revision);
        }
        std::mem::swap(&mut viewer.seen, &mut viewer.next_seen);
        // At a common cadence boundary every distance band has evaluated occlusion.
        // Retry earlier snapshots and any movement deferred by outbound backpressure.
        viewer.review_visibility = !tick.is_multiple_of(40)
            || sorted
                .iter()
                .any(|&(_, id, idx)| viewer.seen.get(&id) != Some(&self.targets[idx].revision));
        let mut sorted = sorted;
        sorted.clear();
        viewer.candidates = sorted.into();
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stationary_views_invalidate_on_geometry_membership_tier_and_edit() {
        let (_, input) = crate::lanes::bounded(1);
        let (out, _rx) = crate::lanes::bounded(192);
        let mut players = [Player::new(
            1,
            crate::identity::offline("Viewer", [127, 0, 0, 1].into()),
            input,
            out,
        )];
        let mut index = Index::default();
        assert!(index.refresh(&players, Tier(1), 0));
        assert!(!index.refresh(&players, Tier(1), 0));
        assert!(index.refresh(&players, Tier(1), 1));
        players[0].pos[0] = -0.5;
        assert!(index.refresh(&players, Tier(1), 1));
        players[0].look[1] = 10.;
        assert!(index.refresh(&players, Tier(1), 1));
        assert!(index.refresh(&players, Tier(2), 1));
        assert!(index.refresh(&[], Tier(2), 1));
    }

    #[test]
    fn bvh_matches_nearest_visible_players_with_ties_and_unloads() {
        let (_, input) = crate::lanes::bounded(1);
        let (out, packets) = crate::lanes::bounded(192);
        let mut viewer = Player::new(
            -1,
            crate::identity::offline("Viewer", [127, 0, 0, 1].into()),
            input,
            out,
        );
        viewer.pos = [-0.25, 128., 0.];
        viewer.loaded.extend([(-1, 0), (0, 0)]);
        viewer.output.staged = true;
        let world = crate::arena::World::new(
            "room".into(),
            std::sync::Arc::new(crate::arena::Template::flat(0)),
        );
        let mut index = Index::default();
        let tier = Tier(6);
        let mut expected = Vec::new();
        for id in (0..10000).rev() {
            let mut target = Target::new(&viewer, tier);
            target.id = id;
            target.pos[0] += f64::from(id % 9) - 4.;
            target.cell = tier.cell(target.pos);
            expected.push((super::super::distance(target.pos, viewer.pos).to_bits(), id));
            index.targets.push(target);
        }
        index.build_cells(tier);
        expected.sort_unstable();
        index.track(&mut viewer, &world, tier, 1);
        assert_eq!(viewer.seen.len(), 60);
        assert!(
            expected[..60]
                .iter()
                .all(|(_, id)| viewer.seen.contains_key(id))
        );
        assert!(packets.try_recv().is_err());
        assert!(viewer.output.flush());
        for _ in 0..60 {
            assert_eq!(packets.try_recv().unwrap().body()[0], 0x0c);
        }
        viewer.loaded.clear();
        index.track(&mut viewer, &world, tier, 2);
        assert!(viewer.seen.is_empty());
        assert!(viewer.output.flush());
        assert_eq!(packets.try_recv().unwrap().body()[..2], [0x13, 60]);
    }

    #[test]
    fn crowded_cells_keep_fifo_budget_and_rotate_through_every_player() {
        for count in [1, 16, 80, 255, 256, 257, 10000] {
            let mut served = vec![0; count];
            for tick in 0..count.div_ceil(256) {
                let mut total = 0;
                for (rank, served) in served.iter_mut().enumerate() {
                    let n = allowance(tick as u64, rank, count);
                    *served += n;
                    total += n;
                }
                assert_eq!(total, (count * 48).min(256));
            }
            assert!(served.iter().all(|n| *n > 0));
        }
    }

    #[test]
    fn negative_cell_edges_use_floor_division() {
        for (i, width) in [16., 256., 192., 128., 96., 64., 64.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(Tier(i).cell([-0.25, 0., -width]), (-1, -1));
            assert_eq!(Tier(i).cell([-width - 0.25, 0., width]), (-2, 1));
        }
    }
    #[test]
    fn promotions_and_demotions_cover_every_boundary() {
        let mut tier = Tier::default();
        for (i, limit) in [150, 500, 1000, 3000, 5000, 8000].into_iter().enumerate() {
            tier.update(limit + 1);
            assert_eq!(tier.0, i + 1);
            tier.update(limit);
            assert_eq!(tier.0, i + 1);
            tier.update(limit * 9 / 10);
            assert_eq!(tier.0, i);
        }
        tier.update(12000);
        assert_eq!(tier.0, 6);
        tier.update(0);
        assert_eq!(tier.0, 0);
    }

    #[test]
    fn cadence_is_exact_over_two_seconds() {
        for (level, mid, far) in [
            (0, 20, 10),
            (1, 20, 8),
            (2, 16, 4),
            (3, 12, 4),
            (4, 10, 2),
            (5, 8, 2),
            (6, 8, 1),
        ] {
            for (distance, expected) in [(1., 40), (32., mid), (60., far)] {
                assert_eq!(
                    (0..40)
                        .filter(|&t| Tier(level).due(t, distance * distance))
                        .count(),
                    expected
                );
            }
        }
    }
}
