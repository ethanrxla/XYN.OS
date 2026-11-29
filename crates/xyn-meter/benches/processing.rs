use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use xyn_meter::{Config, Meter};

fn benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("cloud-only/meter-stereo-48000");
    for frames in [64, 256, 1024] {
        let samples: Vec<_> = (0..frames)
            .flat_map(|frame| [0.125 * (frame as f32 * std::f32::consts::TAU / 64.0).sin(); 2])
            .collect();
        let (mut meter, _) = Meter::new(Config {
            sample_rate: 48_000,
            channels: 2,
            max_block_frames: frames,
            rms_window_frames: 4800,
            peak_hold_frames: 4800,
            peak_release_db_per_second: 20.0,
        })
        .unwrap();
        group.bench_with_input(BenchmarkId::from_parameter(frames), &frames, |b, _| {
            b.iter(|| meter.process(black_box(&samples)).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, benchmark);
criterion_main!(benches);
