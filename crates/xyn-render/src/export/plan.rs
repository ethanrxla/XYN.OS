use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::BufReader,
    path::{Component, Path, PathBuf},
};

use rustix::fs::{Mode, OFlags, open, openat};
use serde::Deserialize;
use xyn_media::{AssetHash, decode_verified_file};
use xyn_render::{
    Clip, Delay, Fade, FadeCurve, Gain, PanLaw, Point, Polarity, RenderPlan, Send, Source, Tap,
    Track,
};

use crate::Result;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Document {
    schema_version: u32,
    sample_rate: u32,
    length_frames: usize,
    block_size: Option<usize>,
    centre_pan_db: Option<f32>,
    #[serde(default)]
    sources: BTreeMap<String, Asset>,
    #[serde(default)]
    tracks: Vec<Channel>,
    master: Option<Channel>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    path: PathBuf,
    sha256: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Channel {
    id: Option<String>,
    #[serde(default)]
    kind: Kind,
    #[serde(default)]
    clips: Vec<Region>,
    output: Option<String>,
    #[serde(default)]
    sends: Vec<Route>,
    gain: Option<f32>,
    pan: Option<f32>,
    #[serde(default)]
    gain_automation: Vec<Keyframe>,
    #[serde(default)]
    pan_automation: Vec<Keyframe>,
    #[serde(default)]
    mute: bool,
    #[serde(default)]
    solo: bool,
    #[serde(default)]
    inserts: Vec<Insert>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    #[default]
    Audio,
    Bus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Region {
    source: String,
    #[serde(default)]
    source_offset: usize,
    timeline_start: usize,
    length: usize,
    gain: Option<f32>,
    fade_in: Option<Envelope>,
    fade_out: Option<Envelope>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    frames: usize,
    curve: Curve,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Curve {
    Linear,
    EqualPower,
    Exponential,
}

impl From<Envelope> for Fade {
    fn from(value: Envelope) -> Self {
        Self {
            frames: value.frames,
            curve: match value.curve {
                Curve::Linear => FadeCurve::Linear,
                Curve::EqualPower => FadeCurve::EqualPower,
                Curve::Exponential => FadeCurve::Exponential,
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Route {
    target: String,
    tap: Tapping,
    gain: Option<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Tapping {
    PreFader,
    PostFader,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Keyframe {
    frame: usize,
    value: f32,
}

impl From<Keyframe> for Point {
    fn from(value: Keyframe) -> Self {
        Self {
            frame: value.frame,
            value: value.value,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
enum Insert {
    Gain { gain: f32 },
    Polarity,
    Delay { samples: usize },
}

impl Channel {
    fn into_track(self, master: bool) -> Result<Track> {
        let id = match self.id {
            Some(id) => id,
            None if master => "master".into(),
            None => return Err("track requires an id".into()),
        };
        Ok(Track {
            id,
            clips: self
                .clips
                .into_iter()
                .map(|clip| Clip {
                    source: clip.source,
                    source_offset: clip.source_offset,
                    timeline_start: clip.timeline_start,
                    length: clip.length,
                    gain: clip.gain.unwrap_or(1.0),
                    fade_in: clip.fade_in.map(Into::into),
                    fade_out: clip.fade_out.map(Into::into),
                })
                .collect(),
            output: self.output,
            sends: self
                .sends
                .into_iter()
                .map(|send| Send {
                    target: send.target,
                    tap: match send.tap {
                        Tapping::PreFader => Tap::PreFader,
                        Tapping::PostFader => Tap::PostFader,
                    },
                    gain: send.gain.unwrap_or(1.0),
                })
                .collect(),
            gain: self.gain.unwrap_or(1.0),
            pan: self
                .pan
                .or_else(|| (!master && matches!(self.kind, Kind::Audio)).then_some(0.0)),
            gain_automation: self.gain_automation.into_iter().map(Into::into).collect(),
            pan_automation: self.pan_automation.into_iter().map(Into::into).collect(),
            mute: self.mute,
            solo: self.solo,
            inserts: self
                .inserts
                .into_iter()
                .map(|insert| -> Box<dyn xyn_render::Processor> {
                    match insert {
                        Insert::Gain { gain } => Box::new(Gain(gain)),
                        Insert::Polarity => Box::new(Polarity),
                        Insert::Delay { samples } => Box::new(Delay::new(samples)),
                    }
                })
                .collect(),
        })
    }
}

pub(super) fn directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub(super) fn load(path: &Path) -> Result<(RenderPlan, Vec<PathBuf>)> {
    let mut inputs = vec![path.canonicalize()?];
    let document: Document = serde_json::from_reader(BufReader::new(File::open(path)?))?;
    if document.schema_version != 1 {
        return Err(format!(
            "unsupported render plan schema version {}",
            document.schema_version
        )
        .into());
    }
    let base = directory(path).canonicalize()?;
    let root = open(
        &base,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )?;
    let mut plan = RenderPlan::new(
        document.sample_rate,
        document.length_frames,
        document.block_size.unwrap_or(1024),
    );
    if let Some(centre_db) = document.centre_pan_db {
        plan.pan_law = PanLaw { centre_db };
    }
    for (id, asset) in document.sources {
        let (source, resolved) = load_source(asset, &base, &root, document.sample_rate)
            .map_err(|error| format!("source {id}: {error}"))?;
        inputs.push(resolved);
        plan.sources.insert(id, source);
    }
    plan.tracks = document
        .tracks
        .into_iter()
        .map(|track| track.into_track(false))
        .collect::<Result<_>>()?;
    if let Some(master) = document.master {
        plan.master = master.into_track(true)?;
    }
    Ok((plan, inputs))
}

fn load_source(
    asset: Asset,
    base: &Path,
    root: &rustix::fd::OwnedFd,
    rate: u32,
) -> Result<(Source, PathBuf)> {
    let non_relative = asset
        .path
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir));
    if non_relative || asset.path.as_os_str().is_empty() {
        return Err(format!(
            "source path must be relative and contain no '..': {}",
            asset.path.display()
        )
        .into());
    }
    let resolved = fs::canonicalize(base.join(&asset.path))?;
    let relative = resolved.strip_prefix(base).map_err(|_| {
        format!(
            "source path leaves the plan directory: {}",
            asset.path.display()
        )
    })?;
    // Resolve in-root symlinks above, then open beneath the held directory
    // descriptor without following any symlinks installed after resolution.
    let mut dir = root.try_clone()?;
    let mut segments = relative.iter().peekable();
    let file = loop {
        let component = segments.next().ok_or("source must be a regular file")?;
        let common = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
        if segments.peek().is_none() {
            break File::from(openat(
                &dir,
                component,
                common | OFlags::NONBLOCK,
                Mode::empty(),
            )?);
        }
        dir = openat(&dir, component, common | OFlags::DIRECTORY, Mode::empty())?;
    };
    if !file.metadata()?.is_file() {
        return Err("source must be a regular file".into());
    }

    let hash = parse_hash(&asset.sha256)?;
    let mut samples = Vec::new();
    let info = decode_verified_file(file, hash, |spec, block| {
        if spec.sample_rate != rate || !matches!(spec.channels, 1 | 2) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "source must be mono or stereo at the render plan sample rate",
            ));
        }
        samples
            .try_reserve(block.len())
            .map_err(std::io::Error::other)?;
        samples.extend_from_slice(block);
        Ok(())
    })?;
    Ok((
        Source {
            channels: info.spec.channels,
            samples: samples.into(),
        },
        resolved,
    ))
}

fn parse_hash(input: &str) -> Result<AssetHash> {
    if input.len() != 64
        || !input
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("sha256 must contain 64 lowercase hexadecimal digits".into());
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&input[i * 2..i * 2 + 2], 16)?;
    }
    Ok(AssetHash(bytes))
}
