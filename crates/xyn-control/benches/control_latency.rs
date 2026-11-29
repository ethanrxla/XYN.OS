use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use serde_json::json;
use xyn_control::rt::{AudioEnd, ControlEnd, channel};
use xyn_control::{EngineControl, Session};
use xyn_protocol::{Command, Error, Status, decode_request, tool_request};

const TRACKS: usize = 16;
const FRAMES: usize = 1024;
const LATENCY_SAMPLES: usize = 10_000;

struct MockEngine {
    control: ControlEnd<f32, f32>,
    audio: AudioEnd<f32, f32>,
    gain: f32,
}

impl EngineControl for MockEngine {
    fn apply(&mut self, command: &Command) -> Result<(), Error> {
        if matches!(command, Command::TrackCreate(_)) {
            return Ok(());
        }
        let Command::TrackSet(args) = command else {
            panic!("unexpected benchmark edit");
        };
        let gain = args.gain_db.expect("benchmark sends a gain edit");
        self.control.commands.push(gain).unwrap();

        // Drain inline to include queue/acknowledgment work without measuring
        // scheduler, device or audio block timing.
        let mut apply = |gain| {
            self.gain = gain;
            self.gain
        };
        assert!(self.audio.process_one(&mut apply));
        assert_eq!(self.control.acknowledgments.pop(), Ok(gain));
        Ok(())
    }
}

struct Fixture {
    session: Session<MockEngine>,
    revision: u64,
}

impl Fixture {
    fn new(frames: &[Vec<u8>]) -> Self {
        let (control, audio) = channel(1.try_into().unwrap());
        let mut fixture = Self {
            session: Session::new(MockEngine {
                control,
                audio,
                gain: 0.0,
            }),
            revision: 0,
        };
        for track in 0..TRACKS {
            let request = tool_request(
                format!("seed-{track}"),
                "track.create".into(),
                json!({"trackId": track_id(track), "name": format!("Track {track}")}),
                None,
            );
            fixture.acknowledge(&serde_json::to_vec(&request).unwrap());
        }

        // Fill the bounded history and receipts before any measurements.
        for frame in frames {
            fixture.acknowledge(frame);
        }
        fixture
    }

    fn acknowledge(&mut self, frame: &[u8]) {
        let request = decode_request(black_box(frame)).unwrap();
        let response = self.session.dispatch(request);
        self.revision += 1;
        assert_eq!(response.status, Status::Applied);
        // Cycling through more unique IDs than the receipt cache holds must
        // exercise the actual apply path on every iteration.
        assert_eq!(response.revision, self.revision);
        black_box(response);
    }
}

fn track_id(track: usize) -> String {
    format!("00000000-0000-4000-8000-{track:012}")
}

fn gain_frames() -> Vec<Vec<u8>> {
    (0..FRAMES)
        .map(|index| {
            let gain = if (index / TRACKS).is_multiple_of(2) {
                -6
            } else {
                -12
            };
            let request = tool_request(
                format!("gain-{index}"),
                "track.set".into(),
                json!({"trackId":track_id(index % TRACKS),"gainDb":gain}),
                None,
            );
            serde_json::to_vec(&request).unwrap()
        })
        .collect()
}

fn report_latency_percentiles(frames: &[Vec<u8>]) {
    let mut fixture = Fixture::new(frames);
    let mut latencies = Vec::with_capacity(LATENCY_SAMPLES);
    for frame in frames.iter().cycle().take(LATENCY_SAMPLES) {
        let start = Instant::now();
        fixture.acknowledge(frame);
        latencies.push(start.elapsed());
    }
    latencies.sort_unstable();
    let percentile = |percent: usize| -> f64 {
        let index = (latencies.len() * percent).div_ceil(100) - 1;
        latencies[index].as_secs_f64() * 1_000.0
    };
    eprintln!(
        "Mock only, {LATENCY_SAMPLES} individual requests: p50={:.6} ms p95={:.6} ms p99={:.6} ms",
        percentile(50),
        percentile(95),
        percentile(99)
    );
}

fn control_latency(c: &mut Criterion) {
    let frames = gain_frames();
    c.bench_function("control/mock_gain_parse_to_ack_16_tracks", |bencher| {
        let mut fixture = Fixture::new(&frames);
        let mut ready = frames.iter().cycle();
        bencher.iter_batched(
            || ready.next().unwrap().as_slice(),
            |frame| fixture.acknowledge(frame),
            BatchSize::SmallInput,
        );
    });
    if std::env::args().any(|arg| arg == "--bench") {
        report_latency_percentiles(&frames);
    }
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(2))
        .sample_size(30);
    targets = control_latency
}
criterion_main!(benches);
