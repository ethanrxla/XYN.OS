//! Signal checks for generated tones. All single-pass O(n) over the samples, no FFT dependency.

use serde::Serialize;
use std::path::Path;

/// Channel 0 of a WAV file as f32 in [-1, 1], plus its rate.
pub fn read_channel0(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels.max(1));
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .step_by(channels)
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?,
        hound::SampleFormat::Int => {
            let scale = (1i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .step_by(channels)
                .map(|s| s.map(|v| v as f32 / scale))
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?
        }
    };
    Ok((samples, spec.sample_rate))
}

/// Amplitude of one frequency component (Goertzel). For a pure sine of amplitude A over a whole
/// number of cycles this returns A.
pub fn tone_amplitude(samples: &[f32], rate: u32, freq: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let w = 2.0 * std::f64::consts::PI * freq / f64::from(rate);
    let coeff = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &x in samples {
        let s0 = f64::from(x) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    2.0 * power.max(0.0).sqrt() / samples.len() as f64
}

/// Summary of a captured or rendered tone.
#[derive(Debug, Clone, Serialize)]
pub struct ToneReport {
    pub frames: usize,
    pub rate: u32,
    pub peak: f32,
    pub rms: f64,
    /// Goertzel amplitude at the expected frequency, over the active region.
    pub tone_amplitude: f64,
    /// Fraction of RMS energy at the expected frequency (1.0 = pure tone).
    pub tone_purity: f64,
    /// First sample whose magnitude exceeds 10 % of peak.
    pub onset: Option<usize>,
    /// Last such sample.
    pub offset: Option<usize>,
    /// Silent runs (>= 1 ms below -100 dBFS) between onset and offset: dropouts.
    pub dropouts: Vec<(usize, usize)>,
    /// Silent frames after `offset` up to the end of the file.
    pub trailing_silence: usize,
}

pub fn analyse_tone(samples: &[f32], rate: u32, freq: f64) -> ToneReport {
    let peak = samples.iter().fold(0f32, |m, &x| m.max(x.abs()));
    let gate = peak * 0.1;
    let onset = samples.iter().position(|x| x.abs() > gate && peak > 0.0);
    let offset = samples.iter().rposition(|x| x.abs() > gate && peak > 0.0);
    let (active, dropouts) = match (onset, offset) {
        (Some(a), Some(b)) => (&samples[a..=b], silent_runs(&samples[a..=b], rate, a)),
        _ => (&samples[0..0], Vec::new()),
    };
    let rms = if active.is_empty() {
        0.0
    } else {
        (active
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum::<f64>()
            / active.len() as f64)
            .sqrt()
    };
    let amp = tone_amplitude(active, rate, freq);
    ToneReport {
        frames: samples.len(),
        rate,
        peak,
        rms,
        tone_amplitude: amp,
        // A sine of amplitude A has RMS A/sqrt(2).
        tone_purity: if rms > 0.0 {
            (amp / std::f64::consts::SQRT_2) / rms
        } else {
            0.0
        },
        onset,
        offset,
        dropouts,
        trailing_silence: offset.map_or(samples.len(), |b| samples.len() - b - 1),
    }
}

fn silent_runs(samples: &[f32], rate: u32, base: usize) -> Vec<(usize, usize)> {
    const SILENT: f32 = 1e-5; // -100 dBFS
    let min_run = (rate / 1000).max(1) as usize;
    let mut runs = Vec::new();
    let mut start = None;
    for (i, &x) in samples.iter().enumerate() {
        match (x.abs() < SILENT, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s >= min_run {
                    runs.push((base + s, i - s));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start
        && samples.len() - s >= min_run
    {
        runs.push((base + s, samples.len() - s));
    }
    runs
}

/// Largest absolute sample difference after aligning `b` to `a` at `lag`, over `a`'s length.
pub fn max_abs_diff(a: &[f32], b: &[f32], lag: usize) -> f32 {
    a.iter()
        .zip(b.iter().skip(lag))
        .fold(0f32, |m, (x, y)| m.max((x - y).abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f64, amp: f32, n: usize, rate: u32) -> Vec<f32> {
        (0..n)
            .map(|i| {
                amp * (2.0 * std::f64::consts::PI * freq * i as f64 / f64::from(rate)).sin() as f32
            })
            .collect()
    }

    #[test]
    fn goertzel_recovers_amplitude() {
        let s = sine(1000.0, 0.125, 48_000, 48_000);
        let a = tone_amplitude(&s, 48_000, 1000.0);
        assert!((a - 0.125).abs() < 1e-4, "{a}");
        assert!(tone_amplitude(&s, 48_000, 3000.0) < 1e-4);
    }

    #[test]
    fn finds_dropout_and_trailing_silence() {
        let mut s = sine(1000.0, 0.5, 4_800, 48_000);
        s[1000..1200].fill(0.0);
        s.extend(std::iter::repeat_n(0.0, 480));
        let r = analyse_tone(&s, 48_000, 1000.0);
        assert_eq!(r.dropouts.len(), 1);
        assert!(r.dropouts[0].0 >= 1000 && r.dropouts[0].1 >= 48);
        assert!(r.trailing_silence >= 480);
        assert!(r.tone_purity > 0.9, "{}", r.tone_purity);
    }

    #[test]
    fn silence_is_reported_as_no_onset() {
        let r = analyse_tone(&[0.0; 1000], 48_000, 1000.0);
        assert!(r.onset.is_none() && r.rms == 0.0);
    }
}
