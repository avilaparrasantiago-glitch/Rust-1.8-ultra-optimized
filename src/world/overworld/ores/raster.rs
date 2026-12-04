use super::Sphere;

pub(super) fn sample(
    random: &mut super::JavaRandom,
    a: [f64; 3],
    b: [f64; 3],
    size: i32,
    state: u16,
    mut replace: impl FnMut([i32; 3], u16),
) {
    let mut visible = [Sphere::default(); 33]; // largest DEFAULT vein
    let mut count = 0;
    // The centers move along a line. Among earlier centers the sphere
    // reaching furthest along it is the only containment candidate needed.
    // Confirm in 3D before discarding to retain exact tangent behavior.
    let axis = (0..3)
        .max_by(|&i, &j| (b[i] - a[i]).abs().total_cmp(&(b[j] - a[j]).abs()))
        .unwrap_or(0);
    let length = a
        .iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt();
    let scale = if b[axis] != a[axis] {
        length / (b[axis] - a[axis])
    } else {
        0.
    };
    let mut furthest = Sphere::default();
    let mut extent = f64::NEG_INFINITY;
    super::sample_spheres(random, a, b, size, |sphere| {
        if furthest.contains(sphere) {
            return;
        }
        let right = (sphere.center[axis] - a[axis]) * scale + sphere.radius;
        if right > extent {
            furthest = sphere;
            extent = right;
        }
        // Larger spheres frequently enclose the most recent ones.
        while count > 0 && sphere.contains(visible[count - 1]) {
            count -= 1;
        }
        visible[count] = sphere;
        count += 1;
    });
    vein(&visible[..count], state, &mut replace);
}

// Each row represents the Z coordinates touched by one DEFAULT vein at
// fixed X/Y. Union first: repeated hits within a vein have the same ore.
pub(super) fn vein(spheres: &[Sphere], state: u16, replace: &mut impl FnMut([i32; 3], u16)) {
    let Some(first) = spheres.first() else { return };
    let base = first.center.map(|c| c.floor() as i32);
    let mut rows = [[0u32; 9]; 28];
    let mut used = [0u16; 28];
    for sphere in spheres {
        // Relative coordinates stay small even at the world border. Compute
        // squared distances in block units, using the original divisions for
        // near-tangent voxel centers where rounding could affect membership.
        let local: [f64; 3] = std::array::from_fn(|i| sphere.center[i] - f64::from(base[i]));
        let lower = local.map(|v| ((v - sphere.radius + 31.5 - 1e-12) as i32) - 31);
        let upper = local.map(|v| ((v + sphere.radius + 31.5 + 1e-12) as i32) - 32);
        let [x0, y0, z0] = lower;
        let [x1, y1, z1] = upper;
        if x0 > x1 || y0 > y1 || z0 > z1 {
            continue;
        }
        if x0 < -14 || x1 >= 14 || y0 < -4 || y1 >= 5 || z0 < -16 || z1 >= 16 || z1 - z0 >= 7 {
            sphere.visit(|p| replace(p, state));
            continue;
        }
        let delta = |n: i32, axis: usize| f64::from(n) + 0.5 - local[axis];
        let squared = sphere.radius * sphere.radius;
        let mut zz = [0.; 7];
        for (i, z) in (z0..=z1).enumerate() {
            let v = delta(z, 2);
            zz[i] = v * v;
        }
        for x in x0..=x1 {
            let dx = delta(x, 0);
            let xx = dx * dx;
            if xx > squared + 1e-12 {
                continue;
            }
            for y in y0..=y1 {
                let dy = delta(y, 1);
                let xy = xx + dy * dy;
                if xy > squared + 1e-12 {
                    continue;
                }
                let mut bits = 0;
                for (i, &z_square) in zz[..(z1 - z0 + 1) as usize].iter().enumerate() {
                    let dist = xy + z_square;
                    let inside = if (dist - squared).abs() < 1e-12 {
                        let pos = [x, y, z0 + i as i32];
                        let [a, b, c]: [f64; 3] = std::array::from_fn(|k| {
                            (f64::from(base[k]) + f64::from(pos[k]) + 0.5 - sphere.center[k])
                                / sphere.radius
                        });
                        a * a + b * b + c * c < 1.
                    } else {
                        dist < squared
                    };
                    bits |= u32::from(inside) << i;
                }
                if bits != 0 {
                    let ix = (x + 14) as usize;
                    let iy = (y + 4) as usize;
                    rows[ix][iy] |= bits << (z0 + 16);
                    used[ix] |= 1 << iy;
                }
            }
        }
    }
    for (x, row) in rows.iter().enumerate() {
        let mut active = used[x];
        while active != 0 {
            let y = active.trailing_zeros() as usize;
            active &= active - 1;
            let mut bits = row[y];
            while bits != 0 {
                let z = bits.trailing_zeros() as i32 - 16;
                bits &= bits - 1;
                replace(
                    [
                        base[0] + (x as i32 - 14),
                        base[1] + (y as i32 - 4),
                        base[2] + z,
                    ],
                    state,
                );
            }
        }
    }
}
