use super::Population;
use criterion::{BatchSize, Criterion, Throughput};
use std::time::Duration;

// Exercise the private worker entry point without exposing mutable generation
// state in the server API. Run explicitly with the release test harness.
#[test]
#[ignore = "Criterion cold and cached population distributions"]
fn population_distributions() {
    let positions: Vec<_> = (-6..6).flat_map(|x| (-6..6).map(move |z| (x, z))).collect();
    let open = || Population::open(4862413858852300341, None).unwrap();
    let mut criterion = Criterion::default().without_plots();
    let mut group = criterion.benchmark_group("overworld_population");
    group
        .sample_size(10)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(5));
    group.throughput(Throughput::Elements(positions.len() as u64));
    group.bench_function("cold_144", |b| {
        b.iter_batched_ref(
            open,
            |world| world.columns(&positions).unwrap(),
            BatchSize::PerIteration,
        );
    });
    let mut cached = open();
    cached.columns(&positions).unwrap();
    group.bench_function("cached_144", |b| {
        b.iter(|| cached.columns(&positions).unwrap())
    });
    group.finish();
}
