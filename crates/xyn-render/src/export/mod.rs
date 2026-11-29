mod plan;

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use xyn_media::{Error as MediaError, WavOptions, WavStream, export_wav, resample_pcm};
use xyn_meter::{Config, Meter, MeterReader, Reading};

use crate::{Options, Result};

const CHANNELS: usize = 2;
const REPORT_SCHEMA_VERSION: u32 = 1;
const REJECTED_REPORT_KIND: &str = "xyn-render.rejected";
const MAX_REJECTED_REPORT_BYTES: u64 = 4096;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<&'static str>,
    sample_rate: u32,
    length_frames: u64,
    sample_peak: f64,
    true_peak: f64,
    integrated_lufs: Option<f64>,
    max_short_term_lufs: Option<f64>,
    clipped_samples: u64,
    clipped: bool,
}

#[derive(PartialEq, Eq)]
enum RejectedSidecar {
    Missing,
    Owned,
    Conflict,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RejectionMarker {
    schema_version: u32,
    kind: String,
    clipped: bool,
}

/// Classify an existing sidecar under the publication lock. Reads at most
/// O(min(file bytes, MAX_REJECTED_REPORT_BYTES + 1)) bytes.
fn rejected_sidecar(path: &Path) -> RejectedSidecar {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return RejectedSidecar::Missing,
        Ok(metadata) if metadata.is_file() && metadata.len() <= MAX_REJECTED_REPORT_BYTES => {}
        _ => return RejectedSidecar::Conflict,
    }
    // NOFOLLOW prevents checking the contents of a symlink while replacing or
    // unlinking the symlink itself. NONBLOCK avoids waiting on an exchanged FIFO.
    let Ok(fd) = rustix::fs::open(
        path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK,
        rustix::fs::Mode::empty(),
    ) else {
        return RejectedSidecar::Conflict;
    };
    let file = File::from(fd);
    let mut bytes = Vec::new();
    if file.metadata().is_ok_and(|metadata| metadata.is_file())
        && file
            .take(MAX_REJECTED_REPORT_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_ok()
        && bytes.len() as u64 <= MAX_REJECTED_REPORT_BYTES
        && serde_json::from_slice::<RejectionMarker>(&bytes).is_ok_and(|marker| {
            marker.kind == REJECTED_REPORT_KIND
                && marker.schema_version == REPORT_SCHEMA_VERSION
                && marker.clipped
        })
    {
        RejectedSidecar::Owned
    } else {
        RejectedSidecar::Conflict
    }
}

fn rejected_path_conflict(path: &Path) -> Box<dyn std::error::Error> {
    format!("rejected report path conflict: {}", path.display()).into()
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
            schema_version: REPORT_SCHEMA_VERSION,
            kind: None,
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
    run_with_staging_limit(options, 8192 * CHANNELS * size_of::<f32>())
}

fn run_with_staging_limit(options: Options, stage_bytes: usize) -> Result<()> {
    let (plan, inputs) = plan::load(&options.plan)?;
    let mut renderer = plan.prepare()?;
    let rate = options.rate.unwrap_or(renderer.sample_rate());
    let parent = plan::directory(&options.output);
    let mut measured = Measurements::new(rate)?;
    let mut report_path = options.output.as_os_str().to_owned();
    report_path.push(".json");
    let report_path = PathBuf::from(report_path);
    let mut rejected_path = options.output.as_os_str().to_owned();
    rejected_path.push(".rejected.json");
    let rejected_path = PathBuf::from(rejected_path);
    let root = parent.canonicalize()?;
    for destination in [&options.output, &report_path, &rejected_path] {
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
        let source_rate = renderer.sample_rate();
        let chunk_samples = stage_bytes / size_of::<f32>() / CHANNELS * CHANNELS;
        if chunk_samples == 0 {
            return Err("PCM staging limit is shorter than a frame".into());
        }
        export_wav(&staged_wav, wav_options, |writer| {
            resample_pcm(
                CHANNELS,
                source_rate,
                rate,
                |submit| {
                    loop {
                        let block = renderer.next_block();
                        if block.is_empty() {
                            return Ok(());
                        }
                        for chunk in block.as_flattened().chunks(chunk_samples) {
                            submit(chunk)?;
                        }
                    }
                },
                |block| {
                    measured.measure(block)?;
                    writer.write(block).map_err(io::Error::other)
                },
            )?;
            Ok(())
        })?
    } else {
        export_wav(&staged_wav, wav_options, |writer| {
            write_render(&mut renderer, writer, |samples| measured.measure(samples))
        })?
    };
    let mut report = measured.finish(rate, output.frames);
    let rejected = report.clipped && !options.allow_clip;
    report.kind = rejected.then_some(REJECTED_REPORT_KIND);
    let mut staged_report = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut staged_report, &report)?;
    staged_report.write_all(b"\n")?;
    staged_report.as_file().sync_all()?;
    // Serialize publication by xyn-render processes targeting this directory.
    // Staging and measurement finish before taking the directory lock.
    let directory = File::open(parent)?;
    rustix::fs::flock(&directory, rustix::fs::FlockOperation::LockExclusive)?;
    let sidecar = rejected_sidecar(&rejected_path);
    if rejected {
        match sidecar {
            RejectedSidecar::Owned => {
                staged_report.persist(&rejected_path)?;
            }
            RejectedSidecar::Missing => {
                if let Err(error) = staged_report.persist_noclobber(&rejected_path) {
                    if error.error.kind() == io::ErrorKind::AlreadyExists {
                        return Err(rejected_path_conflict(&rejected_path));
                    }
                    return Err(error.into());
                }
            }
            RejectedSidecar::Conflict => return Err(rejected_path_conflict(&rejected_path)),
        }
        directory.sync_all()?;
        return Err(format!(
            "render clipped ({} full-scale samples, true peak {:.6}); see {}",
            report.clipped_samples,
            report.true_peak,
            rejected_path.display()
        )
        .into());
    }
    staged_report.persist(&report_path)?;
    staged_wav.persist(&options.output)?;
    if sidecar == RejectedSidecar::Owned {
        match fs::remove_file(&rejected_path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    directory.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_conversion_needs_only_a_bounded_source_chunk() {
        let directory = tempfile::tempdir().unwrap();
        let plan = directory.path().join("silence.json");
        let output = directory.path().join("output.wav");
        std::fs::write(
            &plan,
            br#"{"schemaVersion":1,"sampleRate":96000,"lengthFrames":4801}"#,
        )
        .unwrap();
        run_with_staging_limit(
            Options {
                plan,
                output: output.clone(),
                encoding: xyn_media::WavEncoding::Int24,
                rate: Some(44_100),
                allow_clip: false,
            },
            512,
        )
        .unwrap();
        assert_eq!(
            xyn_media::decode_file(output, |_, _| Ok(()))
                .unwrap()
                .frames,
            2205
        );
    }
}
