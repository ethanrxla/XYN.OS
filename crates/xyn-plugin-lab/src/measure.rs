//! Fixture-based Plugin Lab measurements. This module never loads a plugin.

use std::fmt::Write as _;

use crate::BuildHash;
use serde::Serialize;

const MAX_CORRELATION_WORK: usize = 16 * 1024 * 1024;
const RESCORE_CANDIDATES: usize = 4;
/// Require a one-percentage-point gap on the coverage-adjusted score scale.
const MIN_RESCORE_MARGIN: f64 = 0.01;

/// Two time points are the minimum for comparing the shape of a short fixture.
const MIN_CORRELATION_FRAMES: usize = 2;
/// Keep at least half the fixture's finite energy so a weak prefix cannot
/// stand in for the main signal.
const MIN_CORRELATION_ENERGY_FRACTION: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureKind {
    Impulse,
    Other,
    Random,
    Nonlinear,
}

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub fixture_hash: [u8; 32],
    pub build_hash: BuildHash,
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub channels: usize,
    pub kind: FixtureKind,
    pub seed: Option<u64>,
    pub reported_latency_frames: u32,
    pub latency_tolerance_frames: u32,
    /// Inclusive upper bound of the search, in frames.
    pub max_lag_frames: u32,
    pub input_end_frame: usize,
    pub tail_threshold: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Bypass<'a> {
    pub output: &'a [f32],
    /// Applied to the bypassed output before subtracting the input.
    pub gain_offset_db: f64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidGeometry,
    InvalidThreshold,
    NonDeterministicNull,
    InvalidBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status", content = "frames")]
pub enum LatencyOutcome {
    Measured(u32),
    NoMatch,
    InsufficientCaptureCoverage,
    WorkLimitExceeded,
    Inconclusive,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Latency {
    pub outcome: LatencyOutcome,
    pub measured_frames: Option<u32>,
    pub reported_frames: u32,
    pub tolerance_frames: u32,
    pub mismatch: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sanity {
    pub nan_samples: usize,
    pub infinite_samples: usize,
    pub first_nonfinite_sample: Option<usize>,
    pub dc_offset_per_channel: Vec<Option<f64>>,
    pub denormal_samples_after_input: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Tail {
    Settled { frames: usize, seconds: f64 },
    Truncated { observed_frames: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum NullDb {
    NegativeInfinity,
    DbFs(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Null {
    pub residual_rms: f64,
    pub residual_dbfs: NullDb,
    pub gain_offset_db: f64,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub fixture_hash: [u8; 32],
    pub build_hash: BuildHash,
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub channels: usize,
    pub seed: Option<u64>,
    pub latency: Latency,
    pub sanity: Sanity,
    pub tail: Tail,
    pub tail_threshold: f32,
    pub bypass: Option<Null>,
}

/// Sanity, impulse latency, tail and bypass are O(samples). Correlation takes
/// O(input samples + requested lags × common-window samples + up to four
/// candidates × additional overlap samples). Both passes share a 16 Mi
/// sample-comparison cap. The common window fits every requested lag, has at
/// least two frames and retains half the input's finite signal energy. The
/// four strongest positive matches are rescored over each available fixture
/// overlap with the cached common-window sums. The normalized score is
/// weighted by the fraction of input energy observed at that lag. Trailing
/// all-zero frames beyond the minimum length are omitted. Scratch space is
/// O(channels), with a fixed four candidates. Off-thread only.
pub fn measure(
    input: &[f32],
    output: &[f32],
    settings: Settings,
    bypass: Option<Bypass<'_>>,
) -> Result<Report, Error> {
    let channels = settings.channels;
    if channels == 0
        || channels > 64
        || input.is_empty()
        || output.is_empty()
        || !input.len().is_multiple_of(channels)
        || !output.len().is_multiple_of(channels)
        || settings.sample_rate_hz == 0
        || settings.block_frames == 0
        || settings.input_end_frame > input.len() / channels
    {
        return Err(Error::InvalidGeometry);
    }
    if !settings.tail_threshold.is_finite() || settings.tail_threshold <= 0.0 {
        return Err(Error::InvalidThreshold);
    }
    let max_lag = settings.max_lag_frames as usize;
    let outcome = if settings.kind == FixtureKind::Impulse {
        impulse_lag(input, output, channels, max_lag)
            .map_or(LatencyOutcome::NoMatch, LatencyOutcome::Measured)
    } else {
        correlation(input, output, channels, max_lag)
    };
    let measured = match outcome {
        LatencyOutcome::Measured(frames) => Some(frames),
        _ => None,
    };
    let sanity = sanity(output, channels, settings.input_end_frame * channels);
    let tail = tail(output, settings);
    let residual = bypass
        .map(|bypass| null(input, bypass, settings))
        .transpose()?;
    Ok(Report {
        fixture_hash: settings.fixture_hash,
        build_hash: settings.build_hash,
        sample_rate_hz: settings.sample_rate_hz,
        block_frames: settings.block_frames,
        channels,
        seed: settings.seed,
        latency: Latency {
            outcome,
            measured_frames: measured,
            reported_frames: settings.reported_latency_frames,
            tolerance_frames: settings.latency_tolerance_frames,
            mismatch: measured.map(|frames| {
                frames.abs_diff(settings.reported_latency_frames)
                    > settings.latency_tolerance_frames
            }),
        },
        sanity,
        tail,
        tail_threshold: settings.tail_threshold,
        bypass: residual,
    })
}

fn peak(samples: &[f32]) -> Option<usize> {
    samples
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite() && **v != 0.0)
        .max_by(|(i, a), (j, b)| a.abs().total_cmp(&b.abs()).then_with(|| j.cmp(i)))
        .map(|(index, _)| index)
}

fn impulse_lag(input: &[f32], output: &[f32], channels: usize, max_lag: usize) -> Option<u32> {
    let base = peak(input)? / channels;
    let end = (base.saturating_add(max_lag).saturating_add(1)).min(output.len() / channels);
    let search = output.get(base * channels..end * channels)?;
    u32::try_from(peak(search)? / channels).ok()
}

/// Remove only complete silent frames. Keep the minimum comparison length.
fn trim_trailing_zero_frames(samples: &[f32], channels: usize) -> &[f32] {
    let mut frames = samples.chunks_exact(channels);
    let min_frames = MIN_CORRELATION_FRAMES.min(frames.len());
    let end = frames
        .rposition(|frame| frame.iter().any(|&sample| sample != 0.0))
        .map_or(min_frames, |last| (last + 1).max(min_frames));
    &samples[..end * channels]
}

#[derive(Clone, Copy, Default)]
struct CorrelationSums {
    dot: f64,
    input_energy: f64,
    output_energy: f64,
}

impl CorrelationSums {
    fn extend(mut self, input: &[f32], output: &[f32]) -> Option<Self> {
        for (&a, &b) in input.iter().zip(output) {
            if !a.is_finite() {
                continue;
            }
            if !b.is_finite() {
                // A damaged capture must not turn this lag into a fragment match.
                return None;
            }
            let (a, b) = (f64::from(a), f64::from(b));
            self.dot += a * b;
            self.input_energy += a * a;
            self.output_energy += b * b;
        }
        Some(self)
    }

    fn score(self) -> f64 {
        let norm = (self.input_energy * self.output_energy).sqrt();
        if norm == 0.0 {
            0.0
        } else {
            self.dot.abs() / norm
        }
    }
}

#[derive(Clone, Copy)]
struct LagCandidate {
    lag: usize,
    sums: CorrelationSums,
    score: f64,
}

fn correlation(input: &[f32], output: &[f32], channels: usize, max_lag: usize) -> LatencyOutcome {
    let input = trim_trailing_zero_frames(input, channels);
    let common_frames = (output.len() / channels)
        .saturating_sub(max_lag)
        .min(input.len() / channels);
    if common_frames < MIN_CORRELATION_FRAMES {
        return LatencyOutcome::InsufficientCaptureCoverage;
    }

    // The longest prefix that fits at max_lag contains every reference frame
    // available across the range. Any shorter window can only lose energy.
    let reference = trim_trailing_zero_frames(&input[..common_frames * channels], channels);
    let energy = |samples: &[f32]| {
        samples
            .iter()
            .copied()
            .filter(|sample| sample.is_finite())
            .map(|sample| f64::from(sample).powi(2))
            .sum::<f64>()
    };
    let reference_energy = energy(reference);
    let input_energy = reference_energy + energy(&input[reference.len()..]);
    if input_energy == 0.0 {
        return LatencyOutcome::NoMatch;
    }
    if reference_energy < MIN_CORRELATION_ENERGY_FRACTION * input_energy {
        return LatencyOutcome::InsufficientCaptureCoverage;
    }
    let Some(mut work_left) = (max_lag + 1)
        .checked_mul(reference.len())
        .and_then(|work| MAX_CORRELATION_WORK.checked_sub(work))
    else {
        return LatencyOutcome::WorkLimitExceeded;
    };

    let mut candidates: [Option<LagCandidate>; RESCORE_CANDIDATES] = [None; RESCORE_CANDIDATES];
    for lag in 0..=max_lag {
        let shift = lag * channels;
        let Some(sums) =
            CorrelationSums::default().extend(reference, &output[shift..shift + reference.len()])
        else {
            continue;
        };
        let score = sums.score();
        if score > 0.0
            && let Some(rank) = candidates
                .iter()
                .position(|slot| slot.is_none_or(|candidate| score > candidate.score))
        {
            candidates.copy_within(rank..RESCORE_CANDIDATES - 1, rank + 1);
            candidates[rank] = Some(LagCandidate { lag, sums, score });
        }
    }

    for slot in &mut candidates {
        let Some(candidate) = slot else {
            continue;
        };
        let shift = candidate.lag * channels;
        let end = input.len().min(output.len() - shift);
        // Reuse the common sums. Charge only comparisons beyond that window.
        let Some(remaining) = work_left.checked_sub(end - reference.len()) else {
            return LatencyOutcome::WorkLimitExceeded;
        };
        work_left = remaining;
        let Some(sums) = candidate.sums.extend(
            &input[reference.len()..end],
            &output[shift + reference.len()..shift + end],
        ) else {
            *slot = None;
            continue;
        };
        candidate.score = sums.score() * (sums.input_energy / input_energy);
    }

    let score = |candidate: &Option<LagCandidate>| candidate.map_or(0.0, |c| c.score);
    candidates.sort_unstable_by(|a, b| score(b).total_cmp(&score(a)));
    let Some(best) = candidates[0].filter(|candidate| candidate.score > 0.0) else {
        return LatencyOutcome::NoMatch;
    };
    if candidates[1]
        .is_some_and(|rival| rival.score > 0.0 && best.score - rival.score <= MIN_RESCORE_MARGIN)
    {
        return LatencyOutcome::Inconclusive;
    }
    LatencyOutcome::Measured(best.lag as u32)
}

fn sanity(output: &[f32], channels: usize, input_end: usize) -> Sanity {
    let mut info = Sanity {
        nan_samples: 0,
        infinite_samples: 0,
        first_nonfinite_sample: None,
        dc_offset_per_channel: Vec::new(),
        denormal_samples_after_input: 0,
    };
    let mut channels_sum = vec![(0f64, 0usize); channels];
    for (index, &sample) in output.iter().enumerate() {
        if !sample.is_finite() {
            info.nan_samples += usize::from(sample.is_nan());
            info.infinite_samples += usize::from(sample.is_infinite());
            info.first_nonfinite_sample.get_or_insert(index);
        } else {
            let (sum, count) = &mut channels_sum[index % channels];
            *sum += f64::from(sample);
            *count += 1;
            info.denormal_samples_after_input +=
                usize::from(index >= input_end && sample.is_subnormal());
        }
    }
    info.dc_offset_per_channel = channels_sum
        .into_iter()
        .map(|(sum, count)| (count > 0).then(|| sum / count as f64))
        .collect();
    info
}

fn tail(output: &[f32], settings: Settings) -> Tail {
    let input_end_sample = settings.input_end_frame * settings.channels;
    let output = &output[input_end_sample.min(output.len())..];
    let observed_frames = output.len() / settings.channels;
    let frames = output
        .chunks_exact(settings.channels)
        .rposition(|frame| {
            frame
                .iter()
                .any(|sample| !sample.is_finite() || sample.abs() >= settings.tail_threshold)
        })
        .map_or(0, |last| last + 1);
    if frames == observed_frames {
        Tail::Truncated { observed_frames }
    } else {
        Tail::Settled {
            frames,
            seconds: frames as f64 / f64::from(settings.sample_rate_hz),
        }
    }
}

fn null(input: &[f32], bypass: Bypass<'_>, settings: Settings) -> Result<Null, Error> {
    if matches!(settings.kind, FixtureKind::Random | FixtureKind::Nonlinear)
        && settings.seed.is_none()
    {
        return Err(Error::NonDeterministicNull);
    }
    let gain = 10f64.powf(bypass.gain_offset_db / 20.0);
    if !gain.is_finite() || gain == 0.0 || input.len() != bypass.output.len() {
        return Err(Error::InvalidBypass);
    }
    let mut square_sum = 0.0;
    for (&a, &b) in input.iter().zip(bypass.output) {
        let residual = f64::from(b) * gain - f64::from(a);
        square_sum += residual * residual;
    }
    if !square_sum.is_finite() {
        return Err(Error::InvalidBypass);
    }
    let residual_rms = (square_sum / input.len() as f64).sqrt();
    let residual_dbfs = if residual_rms == 0.0 {
        NullDb::NegativeInfinity
    } else {
        NullDb::DbFs(20.0 * residual_rms.log10())
    };
    Ok(Null {
        residual_rms,
        residual_dbfs,
        gain_offset_db: bypass.gain_offset_db,
    })
}

impl Report {
    /// O(output bytes).
    pub fn json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// O(channels + output bytes). One measurement per row with explicit units.
    pub fn csv(&self) -> String {
        let mut text = String::from("figure,value,unit\n");
        let mut line = |field: &str, value: String, unit: &str| {
            writeln!(text, "{field},{value},{unit}").unwrap();
        };
        let hex = |bytes: &[u8; 32]| {
            bytes.iter().fold(String::new(), |mut text, byte| {
                write!(text, "{byte:02x}").unwrap();
                text
            })
        };
        let maybe = |value: Option<u32>| value.map_or(String::new(), |v| v.to_string());
        line("fixture_hash", hex(&self.fixture_hash), "sha256");
        line("build_hash", hex(&self.build_hash), "sha256");
        line("sample_rate", self.sample_rate_hz.to_string(), "Hz");
        line("block_size", self.block_frames.to_string(), "frames");
        line("channels", self.channels.to_string(), "channels");
        line(
            "seed",
            self.seed.map_or(String::new(), |n| n.to_string()),
            "integer",
        );
        line(
            "latency_measured",
            maybe(self.latency.measured_frames),
            "frames",
        );
        line(
            "latency_outcome",
            match self.latency.outcome {
                LatencyOutcome::Measured(_) => "measured",
                LatencyOutcome::NoMatch => "no_match",
                LatencyOutcome::WorkLimitExceeded => "work_limit_exceeded",
                LatencyOutcome::Inconclusive => "inconclusive",
                LatencyOutcome::InsufficientCaptureCoverage => "insufficient_capture_coverage",
            }
            .into(),
            "status",
        );
        line(
            "latency_reported",
            self.latency.reported_frames.to_string(),
            "frames",
        );
        line(
            "latency_tolerance",
            self.latency.tolerance_frames.to_string(),
            "frames",
        );
        line(
            "latency_mismatch",
            self.latency
                .mismatch
                .map_or(String::new(), |v| v.to_string()),
            "boolean",
        );
        line("nan", self.sanity.nan_samples.to_string(), "samples");
        line(
            "infinite",
            self.sanity.infinite_samples.to_string(),
            "samples",
        );
        line(
            "first_nonfinite",
            self.sanity
                .first_nonfinite_sample
                .map_or(String::new(), |v| v.to_string()),
            "sample index",
        );
        line(
            "denormal_after_input",
            self.sanity.denormal_samples_after_input.to_string(),
            "samples",
        );
        for (channel, value) in self.sanity.dc_offset_per_channel.iter().enumerate() {
            line(
                &format!("dc_channel_{channel}"),
                value.map_or(String::new(), |v| v.to_string()),
                "full scale",
            );
        }
        line(
            "tail_threshold",
            self.tail_threshold.to_string(),
            "full scale",
        );
        match self.tail {
            Tail::Settled { frames, seconds } => {
                line("tail", frames.to_string(), "frames");
                line("tail", seconds.to_string(), "seconds");
            }
            Tail::Truncated { observed_frames } => line(
                "tail_truncated",
                observed_frames.to_string(),
                "observed frames",
            ),
        }
        if let Some(null) = self.bypass {
            line("bypass_rms", null.residual_rms.to_string(), "full scale");
            line(
                "bypass_null",
                match null.residual_dbfs {
                    NullDb::NegativeInfinity => "-inf".into(),
                    NullDb::DbFs(db) => db.to_string(),
                },
                "dBFS",
            );
            line("bypass_gain", null.gain_offset_db.to_string(), "dB");
        }
        text
    }
}
