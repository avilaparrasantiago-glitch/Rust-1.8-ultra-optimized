use super::*;
impl<W: DungeonWorld> Placement<'_, W> {
    pub(super) fn entry(&mut self) {
        self.fill([0, 3, 0], [2, 3, 7], BRICK, Mode::Solid);
        self.fill([5, 3, 0], [7, 3, 7], BRICK, Mode::Solid);
        self.fill([0, 2, 0], [1, 2, 7], BRICK, Mode::Solid);
        self.fill([6, 2, 0], [7, 2, 7], BRICK, Mode::Solid);
        self.fill([0, 1, 0], [0, 1, 7], BRICK, Mode::Solid);
        self.fill([7, 1, 0], [7, 1, 7], BRICK, Mode::Solid);
        self.fill([0, 1, 7], [7, 3, 7], BRICK, Mode::Solid);
        self.fill([1, 1, 0], [2, 3, 0], BRICK, Mode::Solid);
        self.fill([5, 1, 0], [6, 3, 0], BRICK, Mode::Solid);
        if self.graph[self.room].open[2] {
            self.fill([3, 1, 7], [4, 2, 7], WATER, Mode::Flood);
        }
        if self.graph[self.room].open[4] {
            self.fill([0, 1, 3], [1, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[self.room].open[5] {
            self.fill([6, 1, 3], [7, 2, 4], WATER, Mode::Flood);
        }
    }
    pub(super) fn penthouse(&mut self) {
        self.fill([2, -1, 2], [11, -1, 11], BRICK, Mode::Solid);
        self.fill([0, -1, 0], [1, -1, 11], ROUGH, Mode::Solid);
        self.fill([12, -1, 0], [13, -1, 11], ROUGH, Mode::Solid);
        self.fill([2, -1, 0], [11, -1, 1], ROUGH, Mode::Solid);
        self.fill([2, -1, 12], [11, -1, 13], ROUGH, Mode::Solid);
        self.fill([0, 0, 0], [0, 0, 13], BRICK, Mode::Solid);
        self.fill([13, 0, 0], [13, 0, 13], BRICK, Mode::Solid);
        self.fill([1, 0, 0], [12, 0, 0], BRICK, Mode::Solid);
        self.fill([1, 0, 13], [12, 0, 13], BRICK, Mode::Solid);
        for offset in (2..=11).step_by(3) {
            self.block([0, 0, offset], LANTERN);
            self.block([13, 0, offset], LANTERN);
            self.block([offset, 0, 0], LANTERN);
        }
        self.fill([2, 0, 3], [4, 0, 9], BRICK, Mode::Solid);
        self.fill([9, 0, 3], [11, 0, 9], BRICK, Mode::Solid);
        self.fill([4, 0, 9], [9, 0, 11], BRICK, Mode::Solid);
        self.block([5, 0, 8], BRICK);
        self.block([8, 0, 8], BRICK);
        self.block([10, 0, 10], BRICK);
        self.block([3, 0, 10], BRICK);
        self.fill([3, 0, 3], [3, 0, 7], DARK, Mode::Solid);
        self.fill([10, 0, 3], [10, 0, 7], DARK, Mode::Solid);
        self.fill([6, 0, 10], [7, 0, 10], DARK, Mode::Solid);
        let mut x = 3;
        for _var5 in 0..2 {
            for z in (2..=8).step_by(3) {
                self.fill([x, 0, z], [x, 2, z], BRICK, Mode::Solid);
            }
            x = 10;
        }
        self.fill([5, 0, 10], [5, 2, 10], BRICK, Mode::Solid);
        self.fill([8, 0, 10], [8, 2, 10], BRICK, Mode::Solid);
        self.fill([6, -1, 7], [7, -1, 8], DARK, Mode::Solid);
        self.fill([6, -1, 3], [7, -1, 4], WATER, Mode::Flood);
        self.elder([6, 1, 6]);
    }
    pub(super) fn simple(&mut self) {
        if (self.room / 25) > 0 {
            self.floor(0, 0, self.graph[self.room].open[0]);
        }
        if self.graph[self.room].neighbor[1] == NONE {
            self.fill([1, 4, 1], [6, 4, 6], ROUGH, Mode::WaterOnly);
        }
        let pillar = self.variant != 0
            && (self.rng.bits(1) != 0)
            && !self.graph[self.room].open[0]
            && !self.graph[self.room].open[1]
            && self.graph[self.room].open.iter().filter(|v| **v).count() > 1;
        if self.variant == 0 {
            self.fill([0, 1, 0], [2, 1, 2], BRICK, Mode::Solid);
            self.fill([0, 3, 0], [2, 3, 2], BRICK, Mode::Solid);
            self.fill([0, 2, 0], [0, 2, 2], ROUGH, Mode::Solid);
            self.fill([1, 2, 0], [2, 2, 0], ROUGH, Mode::Solid);
            self.block([1, 2, 1], LANTERN);
            self.fill([5, 1, 0], [7, 1, 2], BRICK, Mode::Solid);
            self.fill([5, 3, 0], [7, 3, 2], BRICK, Mode::Solid);
            self.fill([7, 2, 0], [7, 2, 2], ROUGH, Mode::Solid);
            self.fill([5, 2, 0], [6, 2, 0], ROUGH, Mode::Solid);
            self.block([6, 2, 1], LANTERN);
            self.fill([0, 1, 5], [2, 1, 7], BRICK, Mode::Solid);
            self.fill([0, 3, 5], [2, 3, 7], BRICK, Mode::Solid);
            self.fill([0, 2, 5], [0, 2, 7], ROUGH, Mode::Solid);
            self.fill([1, 2, 7], [2, 2, 7], ROUGH, Mode::Solid);
            self.block([1, 2, 6], LANTERN);
            self.fill([5, 1, 5], [7, 1, 7], BRICK, Mode::Solid);
            self.fill([5, 3, 5], [7, 3, 7], BRICK, Mode::Solid);
            self.fill([7, 2, 5], [7, 2, 7], ROUGH, Mode::Solid);
            self.fill([5, 2, 7], [6, 2, 7], ROUGH, Mode::Solid);
            self.block([6, 2, 6], LANTERN);
            if self.graph[self.room].open[3] {
                self.fill([3, 3, 0], [4, 3, 0], BRICK, Mode::Solid);
            } else {
                self.fill([3, 3, 0], [4, 3, 1], BRICK, Mode::Solid);
                self.fill([3, 2, 0], [4, 2, 0], ROUGH, Mode::Solid);
                self.fill([3, 1, 0], [4, 1, 1], BRICK, Mode::Solid);
            }
            if self.graph[self.room].open[2] {
                self.fill([3, 3, 7], [4, 3, 7], BRICK, Mode::Solid);
            } else {
                self.fill([3, 3, 6], [4, 3, 7], BRICK, Mode::Solid);
                self.fill([3, 2, 7], [4, 2, 7], ROUGH, Mode::Solid);
                self.fill([3, 1, 6], [4, 1, 7], BRICK, Mode::Solid);
            }
            if self.graph[self.room].open[4] {
                self.fill([0, 3, 3], [0, 3, 4], BRICK, Mode::Solid);
            } else {
                self.fill([0, 3, 3], [1, 3, 4], BRICK, Mode::Solid);
                self.fill([0, 2, 3], [0, 2, 4], ROUGH, Mode::Solid);
                self.fill([0, 1, 3], [1, 1, 4], BRICK, Mode::Solid);
            }
            if self.graph[self.room].open[5] {
                self.fill([7, 3, 3], [7, 3, 4], BRICK, Mode::Solid);
            } else {
                self.fill([6, 3, 3], [7, 3, 4], BRICK, Mode::Solid);
                self.fill([7, 2, 3], [7, 2, 4], ROUGH, Mode::Solid);
                self.fill([6, 1, 3], [7, 1, 4], BRICK, Mode::Solid);
            }
        } else if self.variant == 1 {
            self.fill([2, 1, 2], [2, 3, 2], BRICK, Mode::Solid);
            self.fill([2, 1, 5], [2, 3, 5], BRICK, Mode::Solid);
            self.fill([5, 1, 5], [5, 3, 5], BRICK, Mode::Solid);
            self.fill([5, 1, 2], [5, 3, 2], BRICK, Mode::Solid);
            self.block([2, 2, 2], LANTERN);
            self.block([2, 2, 5], LANTERN);
            self.block([5, 2, 5], LANTERN);
            self.block([5, 2, 2], LANTERN);
            self.fill([0, 1, 0], [1, 3, 0], BRICK, Mode::Solid);
            self.fill([0, 1, 1], [0, 3, 1], BRICK, Mode::Solid);
            self.fill([0, 1, 7], [1, 3, 7], BRICK, Mode::Solid);
            self.fill([0, 1, 6], [0, 3, 6], BRICK, Mode::Solid);
            self.fill([6, 1, 7], [7, 3, 7], BRICK, Mode::Solid);
            self.fill([7, 1, 6], [7, 3, 6], BRICK, Mode::Solid);
            self.fill([6, 1, 0], [7, 3, 0], BRICK, Mode::Solid);
            self.fill([7, 1, 1], [7, 3, 1], BRICK, Mode::Solid);
            self.block([1, 2, 0], ROUGH);
            self.block([0, 2, 1], ROUGH);
            self.block([1, 2, 7], ROUGH);
            self.block([0, 2, 6], ROUGH);
            self.block([6, 2, 7], ROUGH);
            self.block([7, 2, 6], ROUGH);
            self.block([6, 2, 0], ROUGH);
            self.block([7, 2, 1], ROUGH);
            if !self.graph[self.room].open[3] {
                self.fill([1, 3, 0], [6, 3, 0], BRICK, Mode::Solid);
                self.fill([1, 2, 0], [6, 2, 0], ROUGH, Mode::Solid);
                self.fill([1, 1, 0], [6, 1, 0], BRICK, Mode::Solid);
            }
            if !self.graph[self.room].open[2] {
                self.fill([1, 3, 7], [6, 3, 7], BRICK, Mode::Solid);
                self.fill([1, 2, 7], [6, 2, 7], ROUGH, Mode::Solid);
                self.fill([1, 1, 7], [6, 1, 7], BRICK, Mode::Solid);
            }
            if !self.graph[self.room].open[4] {
                self.fill([0, 3, 1], [0, 3, 6], BRICK, Mode::Solid);
                self.fill([0, 2, 1], [0, 2, 6], ROUGH, Mode::Solid);
                self.fill([0, 1, 1], [0, 1, 6], BRICK, Mode::Solid);
            }
            if !self.graph[self.room].open[5] {
                self.fill([7, 3, 1], [7, 3, 6], BRICK, Mode::Solid);
                self.fill([7, 2, 1], [7, 2, 6], ROUGH, Mode::Solid);
                self.fill([7, 1, 1], [7, 1, 6], BRICK, Mode::Solid);
            }
        } else if self.variant == 2 {
            self.fill([0, 1, 0], [0, 1, 7], BRICK, Mode::Solid);
            self.fill([7, 1, 0], [7, 1, 7], BRICK, Mode::Solid);
            self.fill([1, 1, 0], [6, 1, 0], BRICK, Mode::Solid);
            self.fill([1, 1, 7], [6, 1, 7], BRICK, Mode::Solid);
            self.fill([0, 2, 0], [0, 2, 7], DARK, Mode::Solid);
            self.fill([7, 2, 0], [7, 2, 7], DARK, Mode::Solid);
            self.fill([1, 2, 0], [6, 2, 0], DARK, Mode::Solid);
            self.fill([1, 2, 7], [6, 2, 7], DARK, Mode::Solid);
            self.fill([0, 3, 0], [0, 3, 7], BRICK, Mode::Solid);
            self.fill([7, 3, 0], [7, 3, 7], BRICK, Mode::Solid);
            self.fill([1, 3, 0], [6, 3, 0], BRICK, Mode::Solid);
            self.fill([1, 3, 7], [6, 3, 7], BRICK, Mode::Solid);
            self.fill([0, 1, 3], [0, 2, 4], DARK, Mode::Solid);
            self.fill([7, 1, 3], [7, 2, 4], DARK, Mode::Solid);
            self.fill([3, 1, 0], [4, 2, 0], DARK, Mode::Solid);
            self.fill([3, 1, 7], [4, 2, 7], DARK, Mode::Solid);
            if self.graph[self.room].open[3] {
                self.fill([3, 1, 0], [4, 2, 0], WATER, Mode::Flood);
            }
            if self.graph[self.room].open[2] {
                self.fill([3, 1, 7], [4, 2, 7], WATER, Mode::Flood);
            }
            if self.graph[self.room].open[4] {
                self.fill([0, 1, 3], [0, 2, 4], WATER, Mode::Flood);
            }
            if self.graph[self.room].open[5] {
                self.fill([7, 1, 3], [7, 2, 4], WATER, Mode::Flood);
            }
        }
        if pillar {
            self.fill([3, 1, 3], [4, 1, 4], BRICK, Mode::Solid);
            self.fill([3, 2, 3], [4, 2, 4], ROUGH, Mode::Solid);
            self.fill([3, 3, 3], [4, 3, 4], BRICK, Mode::Solid);
        }
    }
    pub(super) fn sponge(&mut self) {
        if (self.room / 25) > 0 {
            self.floor(0, 0, self.graph[self.room].open[0]);
        }
        if self.graph[self.room].neighbor[1] == NONE {
            self.fill([1, 4, 1], [6, 4, 6], ROUGH, Mode::WaterOnly);
        }
        for x in 1..=6 {
            for z in 1..=6 {
                if self.rng.bounded(3) != 0 {
                    let bottom = if self.rng.bounded(4) == 0 { 2 } else { 3 };
                    self.fill([x, bottom, z], [x, 3, z], SPONGE, Mode::Solid);
                }
            }
        }
        self.fill([0, 1, 0], [0, 1, 7], BRICK, Mode::Solid);
        self.fill([7, 1, 0], [7, 1, 7], BRICK, Mode::Solid);
        self.fill([1, 1, 0], [6, 1, 0], BRICK, Mode::Solid);
        self.fill([1, 1, 7], [6, 1, 7], BRICK, Mode::Solid);
        self.fill([0, 2, 0], [0, 2, 7], DARK, Mode::Solid);
        self.fill([7, 2, 0], [7, 2, 7], DARK, Mode::Solid);
        self.fill([1, 2, 0], [6, 2, 0], DARK, Mode::Solid);
        self.fill([1, 2, 7], [6, 2, 7], DARK, Mode::Solid);
        self.fill([0, 3, 0], [0, 3, 7], BRICK, Mode::Solid);
        self.fill([7, 3, 0], [7, 3, 7], BRICK, Mode::Solid);
        self.fill([1, 3, 0], [6, 3, 0], BRICK, Mode::Solid);
        self.fill([1, 3, 7], [6, 3, 7], BRICK, Mode::Solid);
        self.fill([0, 1, 3], [0, 2, 4], DARK, Mode::Solid);
        self.fill([7, 1, 3], [7, 2, 4], DARK, Mode::Solid);
        self.fill([3, 1, 0], [4, 2, 0], DARK, Mode::Solid);
        self.fill([3, 1, 7], [4, 2, 7], DARK, Mode::Solid);
        if self.graph[self.room].open[3] {
            self.fill([3, 1, 0], [4, 2, 0], WATER, Mode::Flood);
        }
    }
    pub(super) fn wing(&mut self) {
        if self.variant == 0 {
            for step in 0..4 {
                self.fill(
                    [10 - step, 3 - step, 20 - step],
                    [12 + step, 3 - step, 20],
                    BRICK,
                    Mode::Solid,
                );
            }
            self.fill([7, 0, 6], [15, 0, 16], BRICK, Mode::Solid);
            self.fill([6, 0, 6], [6, 3, 20], BRICK, Mode::Solid);
            self.fill([16, 0, 6], [16, 3, 20], BRICK, Mode::Solid);
            self.fill([7, 1, 7], [7, 1, 20], BRICK, Mode::Solid);
            self.fill([15, 1, 7], [15, 1, 20], BRICK, Mode::Solid);
            self.fill([7, 1, 6], [9, 3, 6], BRICK, Mode::Solid);
            self.fill([13, 1, 6], [15, 3, 6], BRICK, Mode::Solid);
            self.fill([8, 1, 7], [9, 1, 7], BRICK, Mode::Solid);
            self.fill([13, 1, 7], [14, 1, 7], BRICK, Mode::Solid);
            self.fill([9, 0, 5], [13, 0, 5], BRICK, Mode::Solid);
            self.fill([10, 0, 7], [12, 0, 7], DARK, Mode::Solid);
            self.fill([8, 0, 10], [8, 0, 12], DARK, Mode::Solid);
            self.fill([14, 0, 10], [14, 0, 12], DARK, Mode::Solid);
            for z in (7..=18).rev().step_by(3) {
                self.block([6, 3, z], LANTERN);
                self.block([16, 3, z], LANTERN);
            }
            self.block([10, 0, 10], LANTERN);
            self.block([12, 0, 10], LANTERN);
            self.block([10, 0, 12], LANTERN);
            self.block([12, 0, 12], LANTERN);
            self.block([8, 3, 6], LANTERN);
            self.block([14, 3, 6], LANTERN);
            self.block([4, 2, 4], BRICK);
            self.block([4, 1, 4], LANTERN);
            self.block([4, 0, 4], BRICK);
            self.block([18, 2, 4], BRICK);
            self.block([18, 1, 4], LANTERN);
            self.block([18, 0, 4], BRICK);
            self.block([4, 2, 18], BRICK);
            self.block([4, 1, 18], LANTERN);
            self.block([4, 0, 18], BRICK);
            self.block([18, 2, 18], BRICK);
            self.block([18, 1, 18], LANTERN);
            self.block([18, 0, 18], BRICK);
            self.block([9, 7, 20], BRICK);
            self.block([13, 7, 20], BRICK);
            self.fill([6, 0, 21], [7, 4, 21], BRICK, Mode::Solid);
            self.fill([15, 0, 21], [16, 4, 21], BRICK, Mode::Solid);
            self.elder([11, 2, 16]);
        } else if self.variant == 1 {
            self.fill([9, 3, 18], [13, 3, 20], BRICK, Mode::Solid);
            self.fill([9, 0, 18], [9, 2, 18], BRICK, Mode::Solid);
            self.fill([13, 0, 18], [13, 2, 18], BRICK, Mode::Solid);
            let mut x = 9;
            let z = 20;
            let y = 5;
            for _var7 in 0..2 {
                self.block([x, y + 1, z], BRICK);
                self.block([x, y, z], LANTERN);
                self.block([x, y - 1, z], BRICK);
                x = 13;
            }
            self.fill([7, 3, 7], [15, 3, 14], BRICK, Mode::Solid);
            x = 10;
            for _var12 in 0..2 {
                self.fill([x, 0, 10], [x, 6, 10], BRICK, Mode::Solid);
                self.fill([x, 0, 12], [x, 6, 12], BRICK, Mode::Solid);
                self.block([x, 0, 10], LANTERN);
                self.block([x, 0, 12], LANTERN);
                self.block([x, 4, 10], LANTERN);
                self.block([x, 4, 12], LANTERN);
                x = 12;
            }
            x = 8;
            for _var13 in 0..2 {
                self.fill([x, 0, 7], [x, 2, 7], BRICK, Mode::Solid);
                self.fill([x, 0, 14], [x, 2, 14], BRICK, Mode::Solid);
                x = 14;
            }
            self.fill([8, 3, 8], [8, 3, 13], DARK, Mode::Solid);
            self.fill([14, 3, 8], [14, 3, 13], DARK, Mode::Solid);
            self.elder([11, 5, 13]);
        }
    }
}
