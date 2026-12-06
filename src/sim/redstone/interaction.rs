use super::*;

pub(crate) fn interact(s: u16) -> Option<u16> {
    Some(match s >> 4 {
        69 => s ^ 8,
        77 | 143 => s | 8,
        93 | 94 => (s & !12) | ((s + 4) & 12),
        149 | 150 => s ^ 4,
        151 => (178 << 4) | (s & 15),
        178 => (151 << 4) | (s & 15),
        _ => return None,
    })
}

pub(crate) fn placed(
    id: i16,
    damage: i16,
    face: u8,
    yaw: f32,
    player: [f64; 3],
    p: BlockPos,
) -> Option<u16> {
    let horizontal = ((yaw / 90. + 0.5).floor() as i32 & 3) as usize;
    let towards = FRONT[horizontal];
    let machine =
        if (player[0] - f64::from(p.0)).abs() < 2. && (player[2] - f64::from(p.2)).abs() < 2. {
            let dy = player[1] + 1.62 - f64::from(p.1);
            if dy > 2. {
                1
            } else if dy < 0. {
                0
            } else {
                towards
            }
        } else {
            towards
        };
    let (id, meta) = match id {
        331 => (55, 0),
        287 => (132, 0),
        131 if face >= 2 => (131, [0, 0, 2, 0, 1, 3][face as usize]),
        131 => return None,
        356 => (93, ((horizontal + 2) & 3) as u16),
        404 => (149, ((horizontal + 2) & 3) as u16),
        76 if face != 0 => (76, [0, 5, 4, 3, 2, 1][face as usize]),
        76 => return None,
        69 if face < 2 => (
            69,
            match (face, horizontal & 1) {
                (0, 0) => 7,
                (0, _) => 0,
                (1, 0) => 5,
                _ => 6,
            },
        ),
        69 | 77 | 143 => (id, [0, 5, 4, 3, 2, 1][face as usize]),
        23 | 29 | 33 | 158 => (id, machine as u16),
        154 => (id, if face < 2 { 0 } else { u16::from(face) ^ 1 }),
        1..=197 => (id, damage as u16 & 15),
        _ => return None,
    };
    Some((id as u16) << 4 | meta)
}
