use std::{
    ops::{Range, RangeInclusive},
    sync::Arc,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channels {
    Mono,
    Stereo,
}

impl Channels {
    pub(crate) fn count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerMode {
    OneShot,
    Gated,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    #[default]
    CubicHermite,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    pub attack: Duration,
    pub hold: Duration,
    pub decay: Duration,
    pub sustain: f32,
    pub release: Duration,
}

impl Default for Envelope {
    fn default() -> Self {
        Self {
            attack: Duration::ZERO,
            hold: Duration::ZERO,
            decay: Duration::ZERO,
            sustain: 1.0,
            release: Duration::from_millis(10),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SamplerZone {
    pub samples: Arc<[f32]>,
    pub channels: Channels,
    pub sample_rate: u32,
    pub root_key: u8,
    pub keys: RangeInclusive<u8>,
    pub velocities: RangeInclusive<u8>,
    /// Linear amplitude gain.
    pub gain: f32,
    /// Stereo balance from -1 (left) to 1 (right), with unity at center.
    pub pan: f32,
    pub coarse_semitones: i16,
    pub fine_cents: f32,
    /// Half-open absolute source-frame interval.
    pub trim: Range<usize>,
    pub reverse: bool,
    pub mode: TriggerMode,
    /// Half-open absolute source-frame interval. Loops require gated mode.
    pub loop_points: Option<Range<usize>>,
    /// Matching zones choke older notes on the same MIDI channel.
    pub choke_group: Option<u8>,
    pub envelope: Envelope,
}

impl SamplerZone {
    /// Build a one-shot zone over the full source with MIDI root key 60.
    /// O(1) time and space. Sample storage is shared without copying.
    pub fn new(samples: Arc<[f32]>, channels: Channels, sample_rate: u32) -> Self {
        let frames = samples.len() / channels.count();
        Self {
            samples,
            channels,
            sample_rate,
            root_key: 60,
            keys: 0..=127,
            velocities: 1..=127,
            gain: 1.0,
            pan: 0.0,
            coarse_semitones: 0,
            fine_cents: 0.0,
            trim: 0..frames,
            reverse: false,
            mode: TriggerMode::OneShot,
            loop_points: None,
            choke_group: None,
            envelope: Envelope::default(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct PreparedZone {
    pub(crate) zone: SamplerZone,
    pub(crate) frames: i64,
    pub(crate) loop_range: Option<Range<i64>>,
    pub(crate) envelope: EnvelopeFrames,
    pub(crate) steps: [f64; 128],
    pub(crate) gains: [f64; 2],
}

impl PreparedZone {
    pub(crate) fn new(zone: SamplerZone, output_rate: u32) -> Result<Self, &'static str> {
        let channels = zone.channels.count();
        if !zone.samples.len().is_multiple_of(channels) || zone.sample_rate == 0 {
            return Err("invalid source layout or sample rate");
        }
        if zone.trim.is_empty() || zone.trim.end > zone.samples.len() / channels {
            return Err("invalid trim range");
        }
        if zone.keys.is_empty()
            || *zone.keys.end() > 127
            || zone.root_key > 127
            || zone.velocities.is_empty()
            || *zone.velocities.end() > 127
        {
            return Err("invalid note or velocity range");
        }
        if !zone.gain.is_finite() || zone.gain < 0.0 || !(-1.0..=1.0).contains(&zone.pan) {
            return Err("invalid gain or pan");
        }
        if !(0.0..=1.0).contains(&zone.envelope.sustain) {
            return Err("invalid envelope sustain");
        }

        let frames = i64::try_from(zone.trim.len()).map_err(|_| "source exceeds phase range")?;
        // f64 can represent every frame index up to this bound, including
        // adjacent frames needed for interpolation.
        if frames > 1_i64 << 52 {
            return Err("source exceeds phase range");
        }
        let loop_range = zone
            .loop_points
            .as_ref()
            .map(|points| {
                if zone.mode != TriggerMode::Gated
                    || points.is_empty()
                    || points.start < zone.trim.start
                    || points.end > zone.trim.end
                {
                    return Err("loop must lie within a gated zone's trim");
                }
                Ok(if zone.reverse {
                    (zone.trim.end - points.end) as i64..(zone.trim.end - points.start) as i64
                } else {
                    (points.start - zone.trim.start) as i64..(points.end - zone.trim.start) as i64
                })
            })
            .transpose()?;

        let tuning = f64::from(zone.coarse_semitones) + f64::from(zone.fine_cents) / 100.0;
        let rate_ratio = f64::from(zone.sample_rate) / f64::from(output_rate);
        let mut steps = [0.0; 128];
        for key in zone.keys.clone() {
            let semitones = f64::from(key) - f64::from(zone.root_key) + tuning;
            let step = rate_ratio * (semitones / 12.0).exp2();
            if !step.is_finite() || step < frames as f64 * f64::EPSILON {
                return Err("tuning produces an unrepresentable pitch");
            }
            steps[usize::from(key)] = step;
        }
        let gain = f64::from(zone.gain);
        let pan = f64::from(zone.pan);
        let gains = [gain * (1.0 - pan.max(0.0)), gain * (1.0 + pan.min(0.0))];
        Ok(Self {
            frames,
            loop_range,
            envelope: EnvelopeFrames::new(zone.envelope, output_rate)?,
            steps,
            gains,
            zone,
        })
    }

    pub(crate) fn matches(&self, key: u8, velocity: u8) -> bool {
        self.zone.keys.contains(&key) && self.zone.velocities.contains(&velocity)
    }

    pub(crate) fn interpolate(
        &self,
        phase: f64,
        active_loop: Option<&Range<i64>>,
        wrapped: bool,
        interpolation: Interpolation,
    ) -> [f64; 2] {
        let index = phase as i64;
        let fraction = phase - index as f64;
        let center = self.frame(index, active_loop, wrapped);
        if fraction == 0.0 {
            return center;
        }
        let next = self.frame(index + 1, active_loop, wrapped);
        match interpolation {
            Interpolation::Linear => {
                std::array::from_fn(|ch| center[ch] + fraction * (next[ch] - center[ch]))
            }
            Interpolation::CubicHermite => {
                let before = self.frame(index - 1, active_loop, wrapped);
                let after = self.frame(index + 2, active_loop, wrapped);
                std::array::from_fn(|ch| {
                    let a = before[ch];
                    let b = center[ch];
                    let c = next[ch];
                    let d = after[ch];
                    let slope_b = (c - a) * 0.5;
                    let slope_c = (d - b) * 0.5;
                    let quadratic = 3.0 * (c - b) - 2.0 * slope_b - slope_c;
                    let cubic = 2.0 * (b - c) + slope_b + slope_c;
                    b + fraction * (slope_b + fraction * (quadratic + fraction * cubic))
                })
            }
        }
    }

    fn frame(&self, index: i64, active_loop: Option<&Range<i64>>, wrapped: bool) -> [f64; 2] {
        let index = if let Some(points) = active_loop
            && (index >= points.end || (wrapped && index < points.start))
        {
            points.start + (index - points.start).rem_euclid(points.end - points.start)
        } else {
            index.clamp(0, self.frames - 1)
        } as usize;
        let source = if self.zone.reverse {
            self.zone.trim.end - 1 - index
        } else {
            self.zone.trim.start + index
        };
        let sample = |offset| {
            let value: f32 = self.zone.samples[offset];
            if value.is_finite() {
                f64::from(value)
            } else {
                0.0
            }
        };
        match self.zone.channels {
            Channels::Mono => [sample(source); 2],
            Channels::Stereo => [sample(2 * source), sample(2 * source + 1)],
        }
    }
}

#[derive(Debug)]
pub(crate) struct EnvelopeFrames {
    attack: u64,
    hold: u64,
    decay: u64,
    sustain: f64,
    pub(crate) release: u64,
}

pub(crate) fn duration_frames(duration: Duration, sample_rate: u32) -> Option<u64> {
    let frames = duration.as_nanos() * u128::from(sample_rate);
    u64::try_from((frames + 500_000_000) / 1_000_000_000).ok()
}

impl EnvelopeFrames {
    fn new(envelope: Envelope, sample_rate: u32) -> Result<Self, &'static str> {
        let frames = |duration| {
            duration_frames(duration, sample_rate).ok_or("envelope duration exceeds frame range")
        };
        Ok(Self {
            attack: frames(envelope.attack)?,
            hold: frames(envelope.hold)?,
            decay: frames(envelope.decay)?,
            sustain: f64::from(envelope.sustain),
            release: frames(envelope.release)?,
        })
    }

    pub(crate) fn level(&self, age: u64) -> f64 {
        if age < self.attack {
            return age as f64 / self.attack as f64;
        }
        let age = age - self.attack;
        if age < self.hold {
            return 1.0;
        }
        let age = age - self.hold;
        if age < self.decay {
            return 1.0 - (1.0 - self.sustain) * age as f64 / self.decay as f64;
        }
        self.sustain
    }
}
