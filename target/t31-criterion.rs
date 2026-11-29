#[path="../src/lanes.rs"]
mod lanes;
use criterion::{criterion_group, criterion_main, Criterion};
fn run(c: &mut Criterion) {
    let (a,b) = lanes::bounded(96);
    let (x,y) = lanes::bounded(192);
    c.bench_function("T3.1/48 actions and replies", |ben| ben.iter(|| {
        for i in 0..48 { a.try_send(i).unwrap(); }
        for _ in 0..48 { x.try_send(b.try_recv().unwrap()).unwrap(); }
        for _ in 0..48 { std::hint::black_box(y.try_recv().unwrap()); }
        std::hint::black_box((x.remaining(),a.is_closed()));
    }));
}
criterion_group!(benches, run);
criterion_main!(benches);
