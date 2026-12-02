use super::*;
impl<W: DungeonWorld> Placement<'_, W> {
    pub(super) fn building(&mut self) {
        let clear_height = 25;
        self.fill([0, 0, 0], [58, clear_height, 58], WATER, Mode::Flood);
        self.facade(false, 0);
        self.facade(true, 33);
        self.entrance();
        self.arch();
        self.roof();
        self.lower_walls();
        self.middle_walls();
        self.upper_walls();
        for footing_x in 0..7 {
            let mut footing_z = 0;
            while footing_z < 7 {
                if footing_z == 0 && footing_x == 3 {
                    footing_z = 6;
                }
                let base_x = footing_x * 9;
                let base_z = footing_z * 9;
                for dx in 0..4 {
                    for dz in 0..4 {
                        self.block([base_x + dx, 0, base_z + dz], BRICK);
                        self.support([base_x + dx, -1, base_z + dz], BRICK);
                    }
                }
                if footing_x != 0 && footing_x != 6 {
                    footing_z += 6;
                } else {
                    footing_z += 1;
                }
            }
        }
        for ring in 0..5 {
            self.fill(
                [-1 - ring, (ring * 2), -1 - ring],
                [-1 - ring, 23, 58 + ring],
                WATER,
                Mode::Flood,
            );
            self.fill(
                [58 + ring, (ring * 2), -1 - ring],
                [58 + ring, 23, 58 + ring],
                WATER,
                Mode::Flood,
            );
            self.fill(
                [0 - ring, (ring * 2), -1 - ring],
                [57 + ring, 23, -1 - ring],
                WATER,
                Mode::Flood,
            );
            self.fill(
                [0 - ring, (ring * 2), 58 + ring],
                [57 + ring, 23, 58 + ring],
                WATER,
                Mode::Flood,
            );
        }
    }
    fn facade(&mut self, mirror: bool, offset: i32) {
        if self.intersects([offset, 0, offset + 23, 20]) {
            self.fill([offset, 0, 0], [offset + 24, 0, 20], ROUGH, Mode::Solid);
            self.fill([offset, 1, 0], [offset + 24, 10, 20], WATER, Mode::Flood);
            for step in 0..4 {
                self.fill(
                    [offset + step, step + 1, step],
                    [offset + step, step + 1, 20],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [offset + step + 7, step + 5, step + 7],
                    [offset + step + 7, step + 5, 20],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [offset + 17 - step, step + 5, step + 7],
                    [offset + 17 - step, step + 5, 20],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [offset + 24 - step, step + 1, step],
                    [offset + 24 - step, step + 1, 20],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [offset + step + 1, step + 1, step],
                    [offset + 23 - step, step + 1, step],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [offset + step + 8, step + 5, step + 7],
                    [offset + 16 - step, step + 5, step + 7],
                    BRICK,
                    Mode::Solid,
                );
            }
            self.fill([offset + 4, 4, 4], [offset + 6, 4, 20], ROUGH, Mode::Solid);
            self.fill([offset + 7, 4, 4], [offset + 17, 4, 6], ROUGH, Mode::Solid);
            self.fill(
                [offset + 18, 4, 4],
                [offset + 20, 4, 20],
                ROUGH,
                Mode::Solid,
            );
            self.fill(
                [offset + 11, 8, 11],
                [offset + 13, 8, 20],
                ROUGH,
                Mode::Solid,
            );
            self.block([offset + 12, 9, 12], BRICK);
            self.block([offset + 12, 9, 15], BRICK);
            self.block([offset + 12, 9, 18], BRICK);
            let outer_x = if mirror { offset + 19 } else { offset + 5 };
            let inner_x = if mirror { offset + 5 } else { offset + 19 };
            for z in (5..=20).rev().step_by(3) {
                self.block([outer_x, 5, z], BRICK);
            }
            for z in (7..=19).rev().step_by(3) {
                self.block([inner_x, 5, z], BRICK);
            }
            for index in 0..4 {
                let x = if mirror {
                    offset + (24 - (17 - index * 3))
                } else {
                    offset + 17 - index * 3
                };
                self.block([x, 5, 5], BRICK);
            }
            self.block([inner_x, 5, 5], BRICK);
            self.fill(
                [offset + 11, 1, 12],
                [offset + 13, 7, 12],
                ROUGH,
                Mode::Solid,
            );
            self.fill(
                [offset + 12, 1, 11],
                [offset + 12, 7, 13],
                ROUGH,
                Mode::Solid,
            );
        }
    }
    fn entrance(&mut self) {
        if self.intersects([22, 5, 35, 17]) {
            self.fill([25, 0, 0], [32, 8, 20], WATER, Mode::Flood);
            for step in 0..4 {
                self.fill(
                    [24, 2, 5 + step * 4],
                    [24, 4, 5 + step * 4],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [22, 4, 5 + step * 4],
                    [23, 4, 5 + step * 4],
                    BRICK,
                    Mode::Solid,
                );
                self.block([25, 5, 5 + step * 4], BRICK);
                self.block([26, 6, 5 + step * 4], BRICK);
                self.block([26, 5, 5 + step * 4], LANTERN);
                self.fill(
                    [33, 2, 5 + step * 4],
                    [33, 4, 5 + step * 4],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [34, 4, 5 + step * 4],
                    [35, 4, 5 + step * 4],
                    BRICK,
                    Mode::Solid,
                );
                self.block([32, 5, 5 + step * 4], BRICK);
                self.block([31, 6, 5 + step * 4], BRICK);
                self.block([31, 5, 5 + step * 4], LANTERN);
                self.fill(
                    [27, 6, 5 + step * 4],
                    [30, 6, 5 + step * 4],
                    ROUGH,
                    Mode::Solid,
                );
            }
        }
    }
    fn arch(&mut self) {
        if self.intersects([15, 20, 42, 21]) {
            self.fill([15, 0, 21], [42, 0, 21], ROUGH, Mode::Solid);
            self.fill([26, 1, 21], [31, 3, 21], WATER, Mode::Flood);
            self.fill([21, 12, 21], [36, 12, 21], ROUGH, Mode::Solid);
            self.fill([17, 11, 21], [40, 11, 21], ROUGH, Mode::Solid);
            self.fill([16, 10, 21], [41, 10, 21], ROUGH, Mode::Solid);
            self.fill([15, 7, 21], [42, 9, 21], ROUGH, Mode::Solid);
            self.fill([16, 6, 21], [41, 6, 21], ROUGH, Mode::Solid);
            self.fill([17, 5, 21], [40, 5, 21], ROUGH, Mode::Solid);
            self.fill([21, 4, 21], [36, 4, 21], ROUGH, Mode::Solid);
            self.fill([22, 3, 21], [26, 3, 21], ROUGH, Mode::Solid);
            self.fill([31, 3, 21], [35, 3, 21], ROUGH, Mode::Solid);
            self.fill([23, 2, 21], [25, 2, 21], ROUGH, Mode::Solid);
            self.fill([32, 2, 21], [34, 2, 21], ROUGH, Mode::Solid);
            self.fill([28, 4, 20], [29, 4, 21], BRICK, Mode::Solid);
            self.block([27, 3, 21], BRICK);
            self.block([30, 3, 21], BRICK);
            self.block([26, 2, 21], BRICK);
            self.block([31, 2, 21], BRICK);
            self.block([25, 1, 21], BRICK);
            self.block([32, 1, 21], BRICK);
            for step in 0..7 {
                self.block([28 - step, 6 + step, 21], DARK);
                self.block([29 + step, 6 + step, 21], DARK);
            }
            for offset in 0..4 {
                self.block([28 - offset, 9 + offset, 21], DARK);
                self.block([29 + offset, 9 + offset, 21], DARK);
            }
            self.block([28, 12, 21], DARK);
            self.block([29, 12, 21], DARK);
            for inset in 0..3 {
                self.block([22 - inset * 2, 8, 21], DARK);
                self.block([22 - inset * 2, 9, 21], DARK);
                self.block([35 + inset * 2, 8, 21], DARK);
                self.block([35 + inset * 2, 9, 21], DARK);
            }
            self.fill([15, 13, 21], [42, 15, 21], WATER, Mode::Flood);
            self.fill([15, 1, 21], [15, 6, 21], WATER, Mode::Flood);
            self.fill([16, 1, 21], [16, 5, 21], WATER, Mode::Flood);
            self.fill([17, 1, 21], [20, 4, 21], WATER, Mode::Flood);
            self.fill([21, 1, 21], [21, 3, 21], WATER, Mode::Flood);
            self.fill([22, 1, 21], [22, 2, 21], WATER, Mode::Flood);
            self.fill([23, 1, 21], [24, 1, 21], WATER, Mode::Flood);
            self.fill([42, 1, 21], [42, 6, 21], WATER, Mode::Flood);
            self.fill([41, 1, 21], [41, 5, 21], WATER, Mode::Flood);
            self.fill([37, 1, 21], [40, 4, 21], WATER, Mode::Flood);
            self.fill([36, 1, 21], [36, 3, 21], WATER, Mode::Flood);
            self.fill([33, 1, 21], [34, 1, 21], WATER, Mode::Flood);
            self.fill([35, 1, 21], [35, 2, 21], WATER, Mode::Flood);
        }
    }
    fn roof(&mut self) {
        if self.intersects([21, 21, 36, 36]) {
            self.fill([21, 0, 22], [36, 0, 36], ROUGH, Mode::Solid);
            self.fill([21, 1, 22], [36, 23, 36], WATER, Mode::Flood);
            for step in 0..4 {
                self.fill(
                    [21 + step, 13 + step, 21 + step],
                    [36 - step, 13 + step, 21 + step],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [21 + step, 13 + step, 36 - step],
                    [36 - step, 13 + step, 36 - step],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [21 + step, 13 + step, 22 + step],
                    [21 + step, 13 + step, 35 - step],
                    BRICK,
                    Mode::Solid,
                );
                self.fill(
                    [36 - step, 13 + step, 22 + step],
                    [36 - step, 13 + step, 35 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            self.fill([25, 16, 25], [32, 16, 32], ROUGH, Mode::Solid);
            self.fill([25, 17, 25], [25, 19, 25], BRICK, Mode::Solid);
            self.fill([32, 17, 25], [32, 19, 25], BRICK, Mode::Solid);
            self.fill([25, 17, 32], [25, 19, 32], BRICK, Mode::Solid);
            self.fill([32, 17, 32], [32, 19, 32], BRICK, Mode::Solid);
            self.block([26, 20, 26], BRICK);
            self.block([27, 21, 27], BRICK);
            self.block([27, 20, 27], LANTERN);
            self.block([26, 20, 31], BRICK);
            self.block([27, 21, 30], BRICK);
            self.block([27, 20, 30], LANTERN);
            self.block([31, 20, 31], BRICK);
            self.block([30, 21, 30], BRICK);
            self.block([30, 20, 30], LANTERN);
            self.block([31, 20, 26], BRICK);
            self.block([30, 21, 27], BRICK);
            self.block([30, 20, 27], LANTERN);
            self.fill([28, 21, 27], [29, 21, 27], ROUGH, Mode::Solid);
            self.fill([27, 21, 28], [27, 21, 29], ROUGH, Mode::Solid);
            self.fill([28, 21, 30], [29, 21, 30], ROUGH, Mode::Solid);
            self.fill([30, 21, 28], [30, 21, 29], ROUGH, Mode::Solid);
        }
    }
    fn lower_walls(&mut self) {
        if self.intersects([0, 21, 6, 58]) {
            self.fill([0, 0, 21], [6, 0, 57], ROUGH, Mode::Solid);
            self.fill([0, 1, 21], [6, 7, 57], WATER, Mode::Flood);
            self.fill([4, 4, 21], [6, 4, 53], ROUGH, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [step, step + 1, 21],
                    [step, step + 1, 57 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            for z in (23..53).step_by(3) {
                self.block([5, 5, z], BRICK);
            }
            self.block([5, 5, 52], BRICK);
            for step in 0..4 {
                self.fill(
                    [step, step + 1, 21],
                    [step, step + 1, 57 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            self.fill([4, 1, 52], [6, 3, 52], ROUGH, Mode::Solid);
            self.fill([5, 1, 51], [5, 3, 53], ROUGH, Mode::Solid);
        }
        if self.intersects([51, 21, 58, 58]) {
            self.fill([51, 0, 21], [57, 0, 57], ROUGH, Mode::Solid);
            self.fill([51, 1, 21], [57, 7, 57], WATER, Mode::Flood);
            self.fill([51, 4, 21], [53, 4, 53], ROUGH, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [57 - step, step + 1, 21],
                    [57 - step, step + 1, 57 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            for z in (23..53).step_by(3) {
                self.block([52, 5, z], BRICK);
            }
            self.block([52, 5, 52], BRICK);
            self.fill([51, 1, 52], [53, 3, 52], ROUGH, Mode::Solid);
            self.fill([52, 1, 51], [52, 3, 53], ROUGH, Mode::Solid);
        }
        if self.intersects([0, 51, 57, 57]) {
            self.fill([7, 0, 51], [50, 0, 57], ROUGH, Mode::Solid);
            self.fill([7, 1, 51], [50, 10, 57], WATER, Mode::Flood);
            for step in 0..4 {
                self.fill(
                    [step + 1, step + 1, 57 - step],
                    [56 - step, step + 1, 57 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
        }
    }
    fn middle_walls(&mut self) {
        if self.intersects([7, 21, 13, 50]) {
            self.fill([7, 0, 21], [13, 0, 50], ROUGH, Mode::Solid);
            self.fill([7, 1, 21], [13, 10, 50], WATER, Mode::Flood);
            self.fill([11, 8, 21], [13, 8, 53], ROUGH, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [step + 7, step + 5, 21],
                    [step + 7, step + 5, 54],
                    BRICK,
                    Mode::Solid,
                );
            }
            for z in (21..=45).step_by(3) {
                self.block([12, 9, z], BRICK);
            }
        }
        if self.intersects([44, 21, 50, 54]) {
            self.fill([44, 0, 21], [50, 0, 50], ROUGH, Mode::Solid);
            self.fill([44, 1, 21], [50, 10, 50], WATER, Mode::Flood);
            self.fill([44, 8, 21], [46, 8, 53], ROUGH, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [50 - step, step + 5, 21],
                    [50 - step, step + 5, 54],
                    BRICK,
                    Mode::Solid,
                );
            }
            for z in (21..=45).step_by(3) {
                self.block([45, 9, z], BRICK);
            }
        }
        if self.intersects([8, 44, 49, 54]) {
            self.fill([14, 0, 44], [43, 0, 50], ROUGH, Mode::Solid);
            self.fill([14, 1, 44], [43, 10, 50], WATER, Mode::Flood);
            for x in (12..=45).step_by(3) {
                self.block([x, 9, 45], BRICK);
                self.block([x, 9, 52], BRICK);
                if x == 12 || x == 18 || x == 24 || x == 33 || x == 39 || x == 45 {
                    self.block([x, 9, 47], BRICK);
                    self.block([x, 9, 50], BRICK);
                    self.block([x, 10, 45], BRICK);
                    self.block([x, 10, 46], BRICK);
                    self.block([x, 10, 51], BRICK);
                    self.block([x, 10, 52], BRICK);
                    self.block([x, 11, 47], BRICK);
                    self.block([x, 11, 50], BRICK);
                    self.block([x, 12, 48], BRICK);
                    self.block([x, 12, 49], BRICK);
                }
            }
            for step in 0..3 {
                self.fill(
                    [8 + step, 5 + step, 54],
                    [49 - step, 5 + step, 54],
                    ROUGH,
                    Mode::Solid,
                );
            }
            self.fill([11, 8, 54], [46, 8, 54], BRICK, Mode::Solid);
            self.fill([14, 8, 44], [43, 8, 53], ROUGH, Mode::Solid);
        }
    }
    fn upper_walls(&mut self) {
        if self.intersects([14, 21, 20, 43]) {
            self.fill([14, 0, 21], [20, 0, 43], ROUGH, Mode::Solid);
            self.fill([14, 1, 22], [20, 14, 43], WATER, Mode::Flood);
            self.fill([18, 12, 22], [20, 12, 39], ROUGH, Mode::Solid);
            self.fill([18, 12, 21], [20, 12, 21], BRICK, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [step + 14, step + 9, 21],
                    [step + 14, step + 9, 43 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            for z in (23..=39).step_by(3) {
                self.block([19, 13, z], BRICK);
            }
        }
        if self.intersects([37, 21, 43, 43]) {
            self.fill([37, 0, 21], [43, 0, 43], ROUGH, Mode::Solid);
            self.fill([37, 1, 22], [43, 14, 43], WATER, Mode::Flood);
            self.fill([37, 12, 22], [39, 12, 39], ROUGH, Mode::Solid);
            self.fill([37, 12, 21], [39, 12, 21], BRICK, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [43 - step, step + 9, 21],
                    [43 - step, step + 9, 43 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            for z in (23..=39).step_by(3) {
                self.block([38, 13, z], BRICK);
            }
        }
        if self.intersects([15, 37, 42, 43]) {
            self.fill([21, 0, 37], [36, 0, 43], ROUGH, Mode::Solid);
            self.fill([21, 1, 37], [36, 14, 43], WATER, Mode::Flood);
            self.fill([21, 12, 37], [36, 12, 39], ROUGH, Mode::Solid);
            for step in 0..4 {
                self.fill(
                    [15 + step, step + 9, 43 - step],
                    [42 - step, step + 9, 43 - step],
                    BRICK,
                    Mode::Solid,
                );
            }
            for x in (21..=36).step_by(3) {
                self.block([x, 13, 38], BRICK);
            }
        }
    }
}
