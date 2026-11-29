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
