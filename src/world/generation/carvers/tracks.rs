use super::{Carver, JavaRandom, PI, Target, Tunnel, trig};
use rayon::prelude::*;

#[derive(Clone, Copy)]
pub(super) struct Step {
    pub(super) point: [f64; 3],
    pub(super) remaining_squared: f64,
    pub(super) reach_squared: f64,
    pub(super) radius: f64,
    pub(super) height: f64,
    pub(super) chamber: bool,
}

type Forks = Option<[(i64, Tunnel); 2]>;
pub(super) fn trace(
    kind: Carver,
    seed: i64,
    mut t: Tunnel,
    mut visit: impl FnMut(&Step, &[f32; 256]) -> bool,
) -> (Forks, [f32; 256]) {
    let mut r = JavaRandom::new(seed);
    if t.end <= 0 {
        t.end = 112 - r.bounded(28);
    }
    let chamber = t.start == -1;
    if chamber {
        t.start = t.end / 2;
    }
    let ravine = kind == Carver::Ravine;
    let mut weights = [0f32; 256];
    let (fork, gentle) = if ravine {
        let mut w = 1.;
        for (y, slot) in weights.iter_mut().enumerate() {
            if y == 0 || r.bounded(3) == 0 {
                w = 1. + r.float() * r.float();
            }
            *slot = w * w;
        }
        (-1, false)
    } else {
        (r.bounded(t.end / 2) + t.end / 4, r.bounded(6) == 0)
    };
    let (mut yaw_d, mut pitch_d) = (0., 0.);
    for step in t.start..t.end {
        let mut radius = 1.5 + f64::from(trig(step as f32 * PI / t.end as f32, false) * t.width);
        let mut height = radius * t.stretch;
        if ravine {
            radius *= f64::from(r.float()) * 0.25 + 0.75;
            height *= f64::from(r.float()) * 0.25 + 0.75;
        }
        let horiz = trig(t.pitch, true);
        t.point[0] += f64::from(trig(t.yaw, true) * horiz);
        t.point[1] += f64::from(trig(t.pitch, false));
        t.point[2] += f64::from(trig(t.yaw, false) * horiz);
        t.pitch *= if gentle { 0.92 } else { 0.7 };
        let drift = if ravine { 0.05 } else { 0.1 };
        t.pitch += pitch_d * drift;
        t.yaw += yaw_d * drift;
        pitch_d *= if ravine { 0.8 } else { 0.9 };
        yaw_d *= if ravine { 0.5 } else { 0.75 };
        pitch_d += r.wobble() * 2.;
        yaw_d += r.wobble() * 4.;
        if !chamber && step == fork && t.width > 1. {
            let branches = [-PI / 2., PI / 2.].map(|turn| {
                let seed = r.long();
                (
                    seed,
                    Tunnel {
                        width: r.float() * 0.5 + 0.5,
                        yaw: t.yaw + turn,
                        pitch: t.pitch / 3.,
                        start: step,
                        stretch: 1.,
                        ..t
                    },
                )
            });
            return (Some(branches), weights);
        }
        if !chamber && r.bounded(4) == 0 {
            continue;
        }
        let candidate = Step {
            point: t.point,
            radius,
            height,
            chamber,
            remaining_squared: f64::from(t.end - step).powi(2),
            reach_squared: f64::from(t.width + 18.).powi(2),
        };
        if !visit(&candidate, &weights) {
            break;
        }
    }
    (None, weights)
}

// A source tunnel follows the same random walk for every destination.
// Cache the walk, but replay Vanilla's distance cutoff and chamber success
// independently for each target, against that target's live water and blocks.
struct Track {
    steps: Vec<Step>,
    branches: Vec<Track>,
    weights: Option<Box<[f32; 256]>>,
    bounds: [f64; 4],
}
impl Track {
    fn new(kind: Carver, seed: i64, path: Tunnel) -> Self {
        let mut steps = Vec::new();
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let (forks, weights) = trace(kind, seed, path, |step, _| {
            let reach = 17. + 2. * step.radius;
            bounds[0] = bounds[0].min(step.point[0] - reach);
            bounds[1] = bounds[1].min(step.point[2] - reach);
            bounds[2] = bounds[2].max(step.point[0] + reach);
            bounds[3] = bounds[3].max(step.point[2] + reach);
            steps.push(*step);
            true
        });
        let branches = forks
            .into_iter()
            .flatten()
            .map(|(seed, path)| Self::new(kind, seed, path))
            .collect::<Vec<_>>();
        for child in &branches {
            bounds[0] = bounds[0].min(child.bounds[0]);
            bounds[1] = bounds[1].min(child.bounds[1]);
            bounds[2] = bounds[2].max(child.bounds[2]);
            bounds[3] = bounds[3].max(child.bounds[3]);
        }
        Self {
            steps,
            branches,
            bounds,
            weights: (kind == Carver::Ravine).then(|| Box::new(weights)),
        }
    }

    fn carve(&self, target: &mut Target<'_>) {
        let (x, z) = (f64::from(target.x + 8), f64::from(target.z + 8));
        if x < self.bounds[0] || z < self.bounds[1] || x > self.bounds[2] || z > self.bounds[3] {
            return;
        }
        let weights = self.weights.as_deref().unwrap_or(&[0.; 256]);
        for step in &self.steps {
            if !target.visit(step, weights) {
                return;
            }
        }
        for branch in &self.branches {
            branch.carve(target);
        }
    }
}

pub(in crate::world) struct CarvingRegion {
    left: i32,
    front: i32,
    depth: usize,
    sources: Vec<[Vec<Track>; 2]>,
}

impl CarvingRegion {
    pub(in crate::world) fn new(
        seed: i64,
        left: i32,
        front: i32,
        width: usize,
        depth: usize,
    ) -> Self {
        let (left, front, depth) = (left - 8, front - 8, depth + 16);
        let mut rng = JavaRandom::new(seed);
        let multipliers = (rng.long(), rng.long());
        let sources = (0..(width + 16) * depth)
            .into_par_iter()
            .map(|i| {
                let x = left + (i / depth) as i32;
                let z = front + (i % depth) as i32;
                [Carver::Caves, Carver::Ravine].map(|kind| {
                    let mut tracks = Vec::new();
                    kind.source(seed, multipliers, x, z, |seed, path| {
                        tracks.push(Track::new(kind, seed, path))
                    });
                    tracks
                })
            })
            .collect();
        Self {
            left,
            front,
            depth,
            sources,
        }
    }

    pub(in crate::world) fn carve(&self, cx: i32, cz: i32, states: &mut [u16], biomes: &[i32]) {
        for (phase, kind) in [Carver::Caves, Carver::Ravine].into_iter().enumerate() {
            let mut target = Target {
                x: cx * 16,
                z: cz * 16,
                kind,
                states,
                biomes,
            };
            for x in cx - 8..=cx + 8 {
                let first = (x - self.left) as usize * self.depth + (cz - 8 - self.front) as usize;
                for source in &self.sources[first..first + 17] {
                    for track in &source[phase] {
                        track.carve(&mut target);
                    }
                }
            }
        }
    }
}
