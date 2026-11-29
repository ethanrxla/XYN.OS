mod plan;

use std::{
    fs::File,
    io::{self, Write},
    path::PathBuf,
};

use serde::Serialize;
use tempfile::NamedTempFile;
use xyn_media::{
    Error as MediaError, WavEncoding, WavOptions, WavStream, export_wav, resample_file,
};
use xyn_meter::{Config, Meter, MeterReader, Reading};

use crate::{Options, Result};

const CHANNELS: usize = 2;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: u32,
    sample_rate: u32,
    length_frames: u64,
    sample_peak: f64,
    true_peak: f64,
    integrated_lufs: Option<f64>,
    max_short_term_lufs: Option<f64>,
    clipped_samples: u64,
    clipped: bool,
}

struct Measurements {
    meter: Meter,
    reader: MeterReader,
    interval: usize,
    until_update: usize,
    max_short_term: f64,
}

impl Measurements {
    fn new(rate: u32) -> Result<Self> {
        let interval = rate as usize / 10;
        let (meter, reader) = Meter::new(Config {
            sample_rate: rate,
            channels: CHANNELS,
            max_block_frames: interval,
            rms_window_frames: interval,
            peak_hold_frames: u32::MAX,
            peak_release_db_per_second: 20.0,
        }).map_err(|error| format!("output rate {rate} is unsupported for metered export (use 44100, 48000, or 96000 Hz): {error}"))?;
        Ok(Self {
            meter,
            reader,
            interval,
            until_update: interval,
            max_short_term: f64::NEG_INFINITY,
        })
    }

    // Feed all 100 ms display updates even if an upstream block straddles
    // multiple intervals. The meter's final query also covers a short tail.
    fn measure(&mut self, mut samples: &[f32]) -> io::Result<()> {
        while !samples.is_empty() {
            let count = samples.len().min(self.until_update * CHANNELS);
            let (block, rest) = samples.split_at(count);
            samples = rest;
            self.meter.process(block).map_err(io::Error::other)?;
            self.until_update -= count / CHANNELS;
            if self.until_update == 0 {
                let reading = self
                    .reader
                    .try_read()
                    .expect("meter and reader run on this thread");
                self.max_short_term = self.max_short_term.max(reading.short_term_lufs);
                self.until_update = self.interval;
            }
        }
        Ok(())
    }

    fn finish(self, sample_rate: u32, length_frames: u64) -> Report {
        let Reading {
            channels,
            integrated_lufs,
            short_term_lufs,
            ..
        } = self.meter.finish();
        let sample_peak = channels
            .iter()
            .map(|channel| channel.sample_peak)
            .fold(0.0, f64::max);
        let true_peak = channels
            .iter()
            .map(|channel| channel.true_peak)
            .fold(0.0, f64::max);
        let clipped_samples = channels.iter().map(|channel| channel.clip_count).sum();
        let max_short_term = self.max_short_term.max(short_term_lufs);
        Report {
            schema_version: 1,
            sample_rate,
            length_frames,
            sample_peak,
            true_peak,
            integrated_lufs: integrated_lufs.is_finite().then_some(integrated_lufs),
            max_short_term_lufs: max_short_term.is_finite().then_some(max_short_term),
            clipped_samples,
            clipped: clipped_samples > 0 || true_peak > 1.0,
        }
    }
}

fn write_render(
    renderer: &mut xyn_render::Renderer,
    writer: &mut WavStream<'_>,
    mut measure: impl FnMut(&[f32]) -> io::Result<()>,
) -> std::result::Result<(), MediaError> {
    loop {
        let block = renderer.next_block();
        if block.is_empty() {
            return Ok(());
        }
        let pcm = block.as_flattened();
        measure(pcm)?;
        writer.write(pcm)?;
    }
}

pub(super) fn run(options: Options) -> Result<()> {
    let (plan, inputs) = plan::load(&options.plan)?;
    let mut renderer = plan.prepare()?;
    let rate = options.rate.unwrap_or(renderer.sample_rate());
    let parent = plan::directory(&options.output);
    let mut measured = Measurements::new(rate)?;
    let mut report_path = options.output.as_os_str().to_owned();
    report_path.push(".json");
    let report_path = PathBuf::from(report_path);
    let root = parent.canonicalize()?;
    for destination in [&options.output, &report_path] {
        let name = destination.file_name().ok_or("output must name a file")?;
        let canonical = root.join(name);
        if inputs.contains(&canonical)
            || canonical
                .canonicalize()
                .is_ok_and(|resolved| inputs.contains(&resolved))
        {
            return Err(format!(
                "output path collides with a render input: {}",
                destination.display()
            )
            .into());
        }
    }
    let staged_wav = NamedTempFile::new_in(parent)?.into_temp_path();
    let wav_options = WavOptions::new(rate, CHANNELS, options.encoding);

    let output = if rate != renderer.sample_rate() && renderer.length_frames() != 0 {
        // Float PCM preserves unquantized programme and headroom for resampling.
        let intermediate = NamedTempFile::new_in(parent)?.into_temp_path();
        export_wav(
            &intermediate,
            WavOptions::new(renderer.sample_rate(), CHANNELS, WavEncoding::Float32),
            |writer| write_render(&mut renderer, writer, |_| Ok(())),
        )?;
        export_wav(&staged_wav, wav_options, |writer| {
            resample_file(&intermediate, rate, |_, block| {
                measured.measure(block)?;
                writer.write(block).map_err(io::Error::other)
            })?;
            Ok(())
        })?
    } else {
        export_wav(&staged_wav, wav_options, |writer| {
            write_render(&mut renderer, writer, |samples| measured.measure(samples))
        })?
    };
    let report = measured.finish(rate, output.frames);
    let mut staged_report = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut staged_report, &report)?;
    staged_report.write_all(b"\n")?;
    staged_report.as_file().sync_all()?;
    // Serialize publication by xyn-render processes targeting this directory.
    // Staging and measurement finish before taking the directory lock.
    let directory = File::open(parent)?;
    rustix::fs::flock(&directory, rustix::fs::FlockOperation::LockExclusive)?;
    staged_report.persist(&report_path)?;
    if report.clipped && !options.allow_clip {
        directory.sync_all()?;
        return Err(format!(
            "render clipped ({} full-scale samples, true peak {:.6}); see {}",
            report.clipped_samples,
            report.true_peak,
            report_path.display()
        )
        .into());
    }
    staged_wav.persist(&options.output)?;
    directory.sync_all()?;
    Ok(())
}
