use std::io;
use std::path::Path;

use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};

use crate::{AudioInfo, AudioSpec, Error, decode_file};

const BLOCK: usize = 1024;
type Sink<'a> = dyn FnMut(AudioSpec, &[f32]) -> io::Result<()> + 'a;

struct Conversion {
    filter: SincFixedIn<f32>,
    input: Vec<Vec<f32>>,
    output: Vec<Vec<f32>>,
    packed: Vec<f32>,
    fill: usize,
    delay: usize,
    written: u64,
}

impl Conversion {
    fn new(channels: usize, ratio: f64) -> io::Result<Self> {
        if !(0.0625..=16.0).contains(&ratio) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "resampling ratio outside 1/16–16",
            ));
        }
        let filter = SincFixedIn::new(
            ratio,
            1.0,
            SincInterpolationParameters {
                sinc_len: 128,
                f_cutoff: 0.95,
                interpolation: SincInterpolationType::Linear,
                oversampling_factor: 128,
                window: WindowFunction::BlackmanHarris2,
            },
            BLOCK,
            channels,
        )
        .map_err(io::Error::other)?;
        Ok(Self {
            delay: filter.output_delay(),
            output: filter.output_buffer_allocate(true),
            packed: Vec::with_capacity(filter.output_frames_max() * channels),
            filter,
            input: vec![vec![0.0; BLOCK]; channels],
            fill: 0,
            written: 0,
        })
    }

    fn flush(&mut self, spec: AudioSpec, limit: u64, sink: &mut Sink<'_>) -> io::Result<()> {
        let (_, produced) = self
            .filter
            .process_into_buffer(&self.input, &mut self.output, None)
            .map_err(io::Error::other)?;
        let start = self.delay.min(produced);
        self.delay -= start;
        let end = start + (produced - start).min(limit.saturating_sub(self.written) as usize);
        self.packed.clear();
        for frame in start..end {
            self.packed
                .extend(self.output.iter().map(|channel| channel[frame]));
        }
        if !self.packed.is_empty() {
            sink(spec, &self.packed)?;
        }
        self.written += (end - start) as u64;
        self.fill = 0;
        Ok(())
    }
}

fn scaled(frames: u64, source_rate: u32, rate: u32) -> u64 {
    let denominator = u128::from(source_rate);
    ((u128::from(frames) * u128::from(rate) + denominator / 2) / denominator)
        .try_into()
        .unwrap_or(u64::MAX)
}

/// Stream a band-limited resampling conversion with fixed working buffers.
/// Work is O(input + output samples) with a fixed 128-tap filter. The
/// output length is rounded to the nearest frame (ties up) and filter
/// latency is removed. The input path is opened read-only.
pub fn resample_file(
    path: impl AsRef<Path>,
    sample_rate: u32,
    mut sink: impl FnMut(AudioSpec, &[f32]) -> io::Result<()>,
) -> Result<AudioInfo, Error> {
    if sample_rate == 0 {
        return Err(Error::Unsupported("invalid output sample rate"));
    }
    let mut conversion = None::<Conversion>;
    let mut consumed = 0;
    let info = decode_file(path, |source, block| {
        if sample_rate == source.sample_rate {
            return sink(source, block);
        }
        let spec = AudioSpec {
            sample_rate,
            bit_depth: None,
            ..source
        };
        if conversion.is_none() {
            conversion = Some(Conversion::new(
                source.channels,
                f64::from(sample_rate) / f64::from(source.sample_rate),
            )?);
        }
        let converter = conversion.as_mut().expect("initialized on the first block");
        for frame in block.chunks_exact(source.channels) {
            for (source, target) in frame.iter().zip(&mut converter.input) {
                target[converter.fill] = *source;
            }
            converter.fill += 1;
            consumed += 1;
            if converter.fill == BLOCK {
                converter.flush(
                    spec,
                    scaled(consumed, source.sample_rate, sample_rate),
                    &mut sink,
                )?;
            }
        }
        Ok(())
    })?;
    let Some(mut converter) = conversion else {
        return Ok(info);
    };
    let frames = scaled(info.frames, info.spec.sample_rate, sample_rate);
    let spec = AudioSpec {
        sample_rate,
        bit_depth: None,
        ..info.spec
    };
    while converter.written < frames {
        for channel in &mut converter.input {
            channel[converter.fill..].fill(0.0);
        }
        converter.flush(spec, frames, &mut sink)?;
    }
    Ok(AudioInfo { spec, frames })
}
