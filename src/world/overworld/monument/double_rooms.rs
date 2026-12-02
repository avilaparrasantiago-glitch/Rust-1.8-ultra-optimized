use super::*;
impl<W: DungeonWorld> Placement<'_, W> {
    pub(super) fn core(&mut self) {
        self.fill([1, 8, 0], [14, 8, 14], ROUGH, Mode::WaterOnly);
        let ceiling = 7;
        let mut material = BRICK;
        self.fill([0, ceiling, 0], [0, ceiling, 15], material, Mode::Solid);
        self.fill([15, ceiling, 0], [15, ceiling, 15], material, Mode::Solid);
        self.fill([1, ceiling, 0], [15, ceiling, 0], material, Mode::Solid);
        self.fill([1, ceiling, 15], [14, ceiling, 15], material, Mode::Solid);
        for y in 1..=6 {
            material = BRICK;
            if y == 2 || y == 6 {
                material = ROUGH;
            }
            for edge in (0..=15).step_by(15) {
                self.fill([edge, y, 0], [edge, y, 1], material, Mode::Solid);
                self.fill([edge, y, 6], [edge, y, 9], material, Mode::Solid);
                self.fill([edge, y, 14], [edge, y, 15], material, Mode::Solid);
            }
            self.fill([1, y, 0], [1, y, 0], material, Mode::Solid);
            self.fill([6, y, 0], [9, y, 0], material, Mode::Solid);
            self.fill([14, y, 0], [14, y, 0], material, Mode::Solid);
            self.fill([1, y, 15], [14, y, 15], material, Mode::Solid);
        }
        self.fill([6, 3, 6], [9, 6, 9], DARK, Mode::Solid);
        self.fill([7, 4, 7], [8, 5, 8], GOLD, Mode::Solid);
        for offset in (3..=6).step_by(3) {
            for center in (6..=9).step_by(3) {
                self.block([center, offset, 6], LANTERN);
                self.block([center, offset, 9], LANTERN);
            }
        }
        self.fill([5, 1, 6], [5, 2, 6], BRICK, Mode::Solid);
        self.fill([5, 1, 9], [5, 2, 9], BRICK, Mode::Solid);
        self.fill([10, 1, 6], [10, 2, 6], BRICK, Mode::Solid);
        self.fill([10, 1, 9], [10, 2, 9], BRICK, Mode::Solid);
        self.fill([6, 1, 5], [6, 2, 5], BRICK, Mode::Solid);
        self.fill([9, 1, 5], [9, 2, 5], BRICK, Mode::Solid);
        self.fill([6, 1, 10], [6, 2, 10], BRICK, Mode::Solid);
        self.fill([9, 1, 10], [9, 2, 10], BRICK, Mode::Solid);
        self.fill([5, 2, 5], [5, 6, 5], BRICK, Mode::Solid);
        self.fill([5, 2, 10], [5, 6, 10], BRICK, Mode::Solid);
        self.fill([10, 2, 5], [10, 6, 5], BRICK, Mode::Solid);
        self.fill([10, 2, 10], [10, 6, 10], BRICK, Mode::Solid);
        self.fill([5, 7, 1], [5, 7, 6], BRICK, Mode::Solid);
        self.fill([10, 7, 1], [10, 7, 6], BRICK, Mode::Solid);
        self.fill([5, 7, 9], [5, 7, 14], BRICK, Mode::Solid);
        self.fill([10, 7, 9], [10, 7, 14], BRICK, Mode::Solid);
        self.fill([1, 7, 5], [6, 7, 5], BRICK, Mode::Solid);
        self.fill([1, 7, 10], [6, 7, 10], BRICK, Mode::Solid);
        self.fill([9, 7, 5], [14, 7, 5], BRICK, Mode::Solid);
        self.fill([9, 7, 10], [14, 7, 10], BRICK, Mode::Solid);
        self.fill([2, 1, 2], [2, 1, 3], BRICK, Mode::Solid);
        self.fill([3, 1, 2], [3, 1, 2], BRICK, Mode::Solid);
        self.fill([13, 1, 2], [13, 1, 3], BRICK, Mode::Solid);
        self.fill([12, 1, 2], [12, 1, 2], BRICK, Mode::Solid);
        self.fill([2, 1, 12], [2, 1, 13], BRICK, Mode::Solid);
        self.fill([3, 1, 13], [3, 1, 13], BRICK, Mode::Solid);
        self.fill([13, 1, 12], [13, 1, 13], BRICK, Mode::Solid);
        self.fill([12, 1, 13], [12, 1, 13], BRICK, Mode::Solid);
    }
    pub(super) fn double_x(&mut self) {
        let east = self.graph[self.room].neighbor[5];
        let west = self.room;
        if (self.room / 25) > 0 {
            self.floor(8, 0, self.graph[east].open[0]);
            self.floor(0, 0, self.graph[west].open[0]);
        }
        if self.graph[west].neighbor[1] == NONE {
            self.fill([1, 4, 1], [7, 4, 6], ROUGH, Mode::WaterOnly);
        }
        if self.graph[east].neighbor[1] == NONE {
            self.fill([8, 4, 1], [14, 4, 6], ROUGH, Mode::WaterOnly);
        }
        self.fill([0, 3, 0], [0, 3, 7], BRICK, Mode::Solid);
        self.fill([15, 3, 0], [15, 3, 7], BRICK, Mode::Solid);
        self.fill([1, 3, 0], [15, 3, 0], BRICK, Mode::Solid);
        self.fill([1, 3, 7], [14, 3, 7], BRICK, Mode::Solid);
        self.fill([0, 2, 0], [0, 2, 7], ROUGH, Mode::Solid);
        self.fill([15, 2, 0], [15, 2, 7], ROUGH, Mode::Solid);
        self.fill([1, 2, 0], [15, 2, 0], ROUGH, Mode::Solid);
        self.fill([1, 2, 7], [14, 2, 7], ROUGH, Mode::Solid);
        self.fill([0, 1, 0], [0, 1, 7], BRICK, Mode::Solid);
        self.fill([15, 1, 0], [15, 1, 7], BRICK, Mode::Solid);
        self.fill([1, 1, 0], [15, 1, 0], BRICK, Mode::Solid);
        self.fill([1, 1, 7], [14, 1, 7], BRICK, Mode::Solid);
        self.fill([5, 1, 0], [10, 1, 4], BRICK, Mode::Solid);
        self.fill([6, 2, 0], [9, 2, 3], ROUGH, Mode::Solid);
        self.fill([5, 3, 0], [10, 3, 4], BRICK, Mode::Solid);
        self.block([6, 2, 3], LANTERN);
        self.block([9, 2, 3], LANTERN);
        if self.graph[west].open[3] {
            self.fill([3, 1, 0], [4, 2, 0], WATER, Mode::Flood);
        }
        if self.graph[west].open[2] {
            self.fill([3, 1, 7], [4, 2, 7], WATER, Mode::Flood);
        }
        if self.graph[west].open[4] {
            self.fill([0, 1, 3], [0, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[east].open[3] {
            self.fill([11, 1, 0], [12, 2, 0], WATER, Mode::Flood);
        }
        if self.graph[east].open[2] {
            self.fill([11, 1, 7], [12, 2, 7], WATER, Mode::Flood);
        }
        if self.graph[east].open[5] {
            self.fill([15, 1, 3], [15, 2, 4], WATER, Mode::Flood);
        }
    }
    pub(super) fn double_xy(&mut self) {
        let east = self.graph[self.room].neighbor[5];
        let west = self.room;
        let upper_west = self.graph[west].neighbor[1];
        let upper_east = self.graph[east].neighbor[1];
        if (self.room / 25) > 0 {
            self.floor(8, 0, self.graph[east].open[0]);
            self.floor(0, 0, self.graph[west].open[0]);
        }
        if self.graph[upper_west].neighbor[1] == NONE {
            self.fill([1, 8, 1], [7, 8, 6], ROUGH, Mode::WaterOnly);
        }
        if self.graph[upper_east].neighbor[1] == NONE {
            self.fill([8, 8, 1], [14, 8, 6], ROUGH, Mode::WaterOnly);
        }
        for y in 1..=7 {
            let mut material = BRICK;
            if y == 2 || y == 6 {
                material = ROUGH;
            }
            self.fill([0, y, 0], [0, y, 7], material, Mode::Solid);
            self.fill([15, y, 0], [15, y, 7], material, Mode::Solid);
            self.fill([1, y, 0], [15, y, 0], material, Mode::Solid);
            self.fill([1, y, 7], [14, y, 7], material, Mode::Solid);
        }
        self.fill([2, 1, 3], [2, 7, 4], BRICK, Mode::Solid);
        self.fill([3, 1, 2], [4, 7, 2], BRICK, Mode::Solid);
        self.fill([3, 1, 5], [4, 7, 5], BRICK, Mode::Solid);
        self.fill([13, 1, 3], [13, 7, 4], BRICK, Mode::Solid);
        self.fill([11, 1, 2], [12, 7, 2], BRICK, Mode::Solid);
        self.fill([11, 1, 5], [12, 7, 5], BRICK, Mode::Solid);
        self.fill([5, 1, 3], [5, 3, 4], BRICK, Mode::Solid);
        self.fill([10, 1, 3], [10, 3, 4], BRICK, Mode::Solid);
        self.fill([5, 7, 2], [10, 7, 5], BRICK, Mode::Solid);
        self.fill([5, 5, 2], [5, 7, 2], BRICK, Mode::Solid);
        self.fill([10, 5, 2], [10, 7, 2], BRICK, Mode::Solid);
        self.fill([5, 5, 5], [5, 7, 5], BRICK, Mode::Solid);
        self.fill([10, 5, 5], [10, 7, 5], BRICK, Mode::Solid);
        self.block([6, 6, 2], BRICK);
        self.block([9, 6, 2], BRICK);
        self.block([6, 6, 5], BRICK);
        self.block([9, 6, 5], BRICK);
        self.fill([5, 4, 3], [6, 4, 4], BRICK, Mode::Solid);
        self.fill([9, 4, 3], [10, 4, 4], BRICK, Mode::Solid);
        self.block([5, 4, 2], LANTERN);
        self.block([5, 4, 5], LANTERN);
        self.block([10, 4, 2], LANTERN);
        self.block([10, 4, 5], LANTERN);
        if self.graph[west].open[3] {
            self.fill([3, 1, 0], [4, 2, 0], WATER, Mode::Flood);
        }
        if self.graph[west].open[2] {
            self.fill([3, 1, 7], [4, 2, 7], WATER, Mode::Flood);
        }
        if self.graph[west].open[4] {
            self.fill([0, 1, 3], [0, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[east].open[3] {
            self.fill([11, 1, 0], [12, 2, 0], WATER, Mode::Flood);
        }
        if self.graph[east].open[2] {
            self.fill([11, 1, 7], [12, 2, 7], WATER, Mode::Flood);
        }
        if self.graph[east].open[5] {
            self.fill([15, 1, 3], [15, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[upper_west].open[3] {
            self.fill([3, 5, 0], [4, 6, 0], WATER, Mode::Flood);
        }
        if self.graph[upper_west].open[2] {
            self.fill([3, 5, 7], [4, 6, 7], WATER, Mode::Flood);
        }
        if self.graph[upper_west].open[4] {
            self.fill([0, 5, 3], [0, 6, 4], WATER, Mode::Flood);
        }
        if self.graph[upper_east].open[3] {
            self.fill([11, 5, 0], [12, 6, 0], WATER, Mode::Flood);
        }
        if self.graph[upper_east].open[2] {
            self.fill([11, 5, 7], [12, 6, 7], WATER, Mode::Flood);
        }
        if self.graph[upper_east].open[5] {
            self.fill([15, 5, 3], [15, 6, 4], WATER, Mode::Flood);
        }
    }
    pub(super) fn double_y(&mut self) {
        if (self.room / 25) > 0 {
            self.floor(0, 0, self.graph[self.room].open[0]);
        }
        let upper = self.graph[self.room].neighbor[1];
        if self.graph[upper].neighbor[1] == NONE {
            self.fill([1, 8, 1], [6, 8, 6], ROUGH, Mode::WaterOnly);
        }
        self.fill([0, 4, 0], [0, 4, 7], BRICK, Mode::Solid);
        self.fill([7, 4, 0], [7, 4, 7], BRICK, Mode::Solid);
        self.fill([1, 4, 0], [6, 4, 0], BRICK, Mode::Solid);
        self.fill([1, 4, 7], [6, 4, 7], BRICK, Mode::Solid);
        self.fill([2, 4, 1], [2, 4, 2], BRICK, Mode::Solid);
        self.fill([1, 4, 2], [1, 4, 2], BRICK, Mode::Solid);
        self.fill([5, 4, 1], [5, 4, 2], BRICK, Mode::Solid);
        self.fill([6, 4, 2], [6, 4, 2], BRICK, Mode::Solid);
        self.fill([2, 4, 5], [2, 4, 6], BRICK, Mode::Solid);
        self.fill([1, 4, 5], [1, 4, 5], BRICK, Mode::Solid);
        self.fill([5, 4, 5], [5, 4, 6], BRICK, Mode::Solid);
        self.fill([6, 4, 5], [6, 4, 5], BRICK, Mode::Solid);
        let mut level = self.room;
        for base_y in (1..=5).step_by(4) {
            let mut z = 0;
            if self.graph[level].open[3] {
                self.fill([2, base_y, z], [2, base_y + 2, z], BRICK, Mode::Solid);
                self.fill([5, base_y, z], [5, base_y + 2, z], BRICK, Mode::Solid);
                self.fill([3, base_y + 2, z], [4, base_y + 2, z], BRICK, Mode::Solid);
            } else {
                self.fill([0, base_y, z], [7, base_y + 2, z], BRICK, Mode::Solid);
                self.fill([0, base_y + 1, z], [7, base_y + 1, z], ROUGH, Mode::Solid);
            }
            z = 7;
            if self.graph[level].open[2] {
                self.fill([2, base_y, z], [2, base_y + 2, z], BRICK, Mode::Solid);
                self.fill([5, base_y, z], [5, base_y + 2, z], BRICK, Mode::Solid);
                self.fill([3, base_y + 2, z], [4, base_y + 2, z], BRICK, Mode::Solid);
            } else {
                self.fill([0, base_y, z], [7, base_y + 2, z], BRICK, Mode::Solid);
                self.fill([0, base_y + 1, z], [7, base_y + 1, z], ROUGH, Mode::Solid);
            }
            let mut x = 0;
            if self.graph[level].open[4] {
                self.fill([x, base_y, 2], [x, base_y + 2, 2], BRICK, Mode::Solid);
                self.fill([x, base_y, 5], [x, base_y + 2, 5], BRICK, Mode::Solid);
                self.fill([x, base_y + 2, 3], [x, base_y + 2, 4], BRICK, Mode::Solid);
            } else {
                self.fill([x, base_y, 0], [x, base_y + 2, 7], BRICK, Mode::Solid);
                self.fill([x, base_y + 1, 0], [x, base_y + 1, 7], ROUGH, Mode::Solid);
            }
            x = 7;
            if self.graph[level].open[5] {
                self.fill([x, base_y, 2], [x, base_y + 2, 2], BRICK, Mode::Solid);
                self.fill([x, base_y, 5], [x, base_y + 2, 5], BRICK, Mode::Solid);
                self.fill([x, base_y + 2, 3], [x, base_y + 2, 4], BRICK, Mode::Solid);
            } else {
                self.fill([x, base_y, 0], [x, base_y + 2, 7], BRICK, Mode::Solid);
                self.fill([x, base_y + 1, 0], [x, base_y + 1, 7], ROUGH, Mode::Solid);
            }
            level = upper;
        }
    }
    pub(super) fn double_yz(&mut self) {
        let north = self.graph[self.room].neighbor[2];
        let south = self.room;
        let upper_north = self.graph[north].neighbor[1];
        let upper_south = self.graph[south].neighbor[1];
        if (self.room / 25) > 0 {
            self.floor(0, 8, self.graph[north].open[0]);
            self.floor(0, 0, self.graph[south].open[0]);
        }
        if self.graph[upper_south].neighbor[1] == NONE {
            self.fill([1, 8, 1], [6, 8, 7], ROUGH, Mode::WaterOnly);
        }
        if self.graph[upper_north].neighbor[1] == NONE {
            self.fill([1, 8, 8], [6, 8, 14], ROUGH, Mode::WaterOnly);
        }
        for y in 1..=7 {
            let mut material = BRICK;
            if y == 2 || y == 6 {
                material = ROUGH;
            }
            self.fill([0, y, 0], [0, y, 15], material, Mode::Solid);
            self.fill([7, y, 0], [7, y, 15], material, Mode::Solid);
            self.fill([1, y, 0], [6, y, 0], material, Mode::Solid);
            self.fill([1, y, 15], [6, y, 15], material, Mode::Solid);
        }
        for height in 1..=7 {
            let mut trim = DARK;
            if height == 2 || height == 6 {
                trim = LANTERN;
            }
            self.fill([3, height, 7], [4, height, 8], trim, Mode::Solid);
        }
        if self.graph[south].open[3] {
            self.fill([3, 1, 0], [4, 2, 0], WATER, Mode::Flood);
        }
        if self.graph[south].open[5] {
            self.fill([7, 1, 3], [7, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[south].open[4] {
            self.fill([0, 1, 3], [0, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[north].open[2] {
            self.fill([3, 1, 15], [4, 2, 15], WATER, Mode::Flood);
        }
        if self.graph[north].open[4] {
            self.fill([0, 1, 11], [0, 2, 12], WATER, Mode::Flood);
        }
        if self.graph[north].open[5] {
            self.fill([7, 1, 11], [7, 2, 12], WATER, Mode::Flood);
        }
        if self.graph[upper_south].open[3] {
            self.fill([3, 5, 0], [4, 6, 0], WATER, Mode::Flood);
        }
        if self.graph[upper_south].open[5] {
            self.fill([7, 5, 3], [7, 6, 4], WATER, Mode::Flood);
            self.fill([5, 4, 2], [6, 4, 5], BRICK, Mode::Solid);
            self.fill([6, 1, 2], [6, 3, 2], BRICK, Mode::Solid);
            self.fill([6, 1, 5], [6, 3, 5], BRICK, Mode::Solid);
        }
        if self.graph[upper_south].open[4] {
            self.fill([0, 5, 3], [0, 6, 4], WATER, Mode::Flood);
            self.fill([1, 4, 2], [2, 4, 5], BRICK, Mode::Solid);
            self.fill([1, 1, 2], [1, 3, 2], BRICK, Mode::Solid);
            self.fill([1, 1, 5], [1, 3, 5], BRICK, Mode::Solid);
        }
        if self.graph[upper_north].open[2] {
            self.fill([3, 5, 15], [4, 6, 15], WATER, Mode::Flood);
        }
        if self.graph[upper_north].open[4] {
            self.fill([0, 5, 11], [0, 6, 12], WATER, Mode::Flood);
            self.fill([1, 4, 10], [2, 4, 13], BRICK, Mode::Solid);
            self.fill([1, 1, 10], [1, 3, 10], BRICK, Mode::Solid);
            self.fill([1, 1, 13], [1, 3, 13], BRICK, Mode::Solid);
        }
        if self.graph[upper_north].open[5] {
            self.fill([7, 5, 11], [7, 6, 12], WATER, Mode::Flood);
            self.fill([5, 4, 10], [6, 4, 13], BRICK, Mode::Solid);
            self.fill([6, 1, 10], [6, 3, 10], BRICK, Mode::Solid);
            self.fill([6, 1, 13], [6, 3, 13], BRICK, Mode::Solid);
        }
    }
    pub(super) fn double_z(&mut self) {
        let north = self.graph[self.room].neighbor[2];
        let south = self.room;
        if (self.room / 25) > 0 {
            self.floor(0, 8, self.graph[north].open[0]);
            self.floor(0, 0, self.graph[south].open[0]);
        }
        if self.graph[south].neighbor[1] == NONE {
            self.fill([1, 4, 1], [6, 4, 7], ROUGH, Mode::WaterOnly);
        }
        if self.graph[north].neighbor[1] == NONE {
            self.fill([1, 4, 8], [6, 4, 14], ROUGH, Mode::WaterOnly);
        }
        self.fill([0, 3, 0], [0, 3, 15], BRICK, Mode::Solid);
        self.fill([7, 3, 0], [7, 3, 15], BRICK, Mode::Solid);
        self.fill([1, 3, 0], [7, 3, 0], BRICK, Mode::Solid);
        self.fill([1, 3, 15], [6, 3, 15], BRICK, Mode::Solid);
        self.fill([0, 2, 0], [0, 2, 15], ROUGH, Mode::Solid);
        self.fill([7, 2, 0], [7, 2, 15], ROUGH, Mode::Solid);
        self.fill([1, 2, 0], [7, 2, 0], ROUGH, Mode::Solid);
        self.fill([1, 2, 15], [6, 2, 15], ROUGH, Mode::Solid);
        self.fill([0, 1, 0], [0, 1, 15], BRICK, Mode::Solid);
        self.fill([7, 1, 0], [7, 1, 15], BRICK, Mode::Solid);
        self.fill([1, 1, 0], [7, 1, 0], BRICK, Mode::Solid);
        self.fill([1, 1, 15], [6, 1, 15], BRICK, Mode::Solid);
        self.fill([1, 1, 1], [1, 1, 2], BRICK, Mode::Solid);
        self.fill([6, 1, 1], [6, 1, 2], BRICK, Mode::Solid);
        self.fill([1, 3, 1], [1, 3, 2], BRICK, Mode::Solid);
        self.fill([6, 3, 1], [6, 3, 2], BRICK, Mode::Solid);
        self.fill([1, 1, 13], [1, 1, 14], BRICK, Mode::Solid);
        self.fill([6, 1, 13], [6, 1, 14], BRICK, Mode::Solid);
        self.fill([1, 3, 13], [1, 3, 14], BRICK, Mode::Solid);
        self.fill([6, 3, 13], [6, 3, 14], BRICK, Mode::Solid);
        self.fill([2, 1, 6], [2, 3, 6], BRICK, Mode::Solid);
        self.fill([5, 1, 6], [5, 3, 6], BRICK, Mode::Solid);
        self.fill([2, 1, 9], [2, 3, 9], BRICK, Mode::Solid);
        self.fill([5, 1, 9], [5, 3, 9], BRICK, Mode::Solid);
        self.fill([3, 2, 6], [4, 2, 6], BRICK, Mode::Solid);
        self.fill([3, 2, 9], [4, 2, 9], BRICK, Mode::Solid);
        self.fill([2, 2, 7], [2, 2, 8], BRICK, Mode::Solid);
        self.fill([5, 2, 7], [5, 2, 8], BRICK, Mode::Solid);
        self.block([2, 2, 5], LANTERN);
        self.block([5, 2, 5], LANTERN);
        self.block([2, 2, 10], LANTERN);
        self.block([5, 2, 10], LANTERN);
        self.block([2, 3, 5], BRICK);
        self.block([5, 3, 5], BRICK);
        self.block([2, 3, 10], BRICK);
        self.block([5, 3, 10], BRICK);
        if self.graph[south].open[3] {
            self.fill([3, 1, 0], [4, 2, 0], WATER, Mode::Flood);
        }
        if self.graph[south].open[5] {
            self.fill([7, 1, 3], [7, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[south].open[4] {
            self.fill([0, 1, 3], [0, 2, 4], WATER, Mode::Flood);
        }
        if self.graph[north].open[2] {
            self.fill([3, 1, 15], [4, 2, 15], WATER, Mode::Flood);
        }
        if self.graph[north].open[4] {
            self.fill([0, 1, 11], [0, 2, 12], WATER, Mode::Flood);
        }
        if self.graph[north].open[5] {
            self.fill([7, 1, 11], [7, 2, 12], WATER, Mode::Flood);
        }
    }
}
