use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

use rustix::fs::{CWD, FlockOperation, Mode, OFlags, RenameFlags, flock, open, renameat_with};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tempfile::NamedTempFile;

use super::{REPORT_SCHEMA_VERSION, Report};
use crate::Result;

pub(super) const REJECTED_REPORT_KIND: &str = "xyn-render.rejected";
const OUTPUT_KIND: &str = "xyn-render.output";
const MAX_REPORT_BYTES: u64 = 4096;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ownership {
    schema_version: u32,
    kind: String,
    wav_sha256: String,
}

impl Ownership {
    pub(super) fn for_wav(path: &Path) -> Result<Self> {
        Ok(Self {
            schema_version: REPORT_SCHEMA_VERSION,
            kind: OUTPUT_KIND.into(),
            wav_sha256: xyn_media::hash_file(path)?.to_string(),
        })
    }
}

#[derive(Deserialize)]
struct OutputMarker {
    ownership: Ownership,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RejectionMarker {
    schema_version: u32,
    kind: String,
    clipped: bool,
}

fn marker<T: DeserializeOwned>(path: &Path) -> Option<T> {
    // Avoid opening symlinks, blocking devices or implausibly large reports.
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_REPORT_BYTES {
        return None;
    }
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .ok()?;
    let file = File::from(fd);
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_REPORT_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

pub(super) fn append(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

pub(super) fn check_inputs(parent: &Path, paths: &[&Path], inputs: &[PathBuf]) -> Result<()> {
    let root = parent.canonicalize()?;
    let identity = |path: &Path| fs::metadata(path).ok().map(|meta| (meta.dev(), meta.ino()));
    let input_ids: BTreeSet<_> = inputs.iter().filter_map(|input| identity(input)).collect();
    for destination in paths {
        let name = destination
            .file_name()
            .ok_or("output must name a file or directory")?;
        let canonical = root.join(name);
        let resolved = canonical.canonicalize().ok();
        if inputs.iter().any(|input| {
            input.starts_with(&canonical)
                || resolved
                    .as_ref()
                    .is_some_and(|target| input.starts_with(target))
        }) || identity(&canonical).is_some_and(|id| input_ids.contains(&id))
        {
            return Err(format!(
                "output path collides with a render input: {}",
                destination.display()
            )
            .into());
        }
    }
    Ok(())
}

pub(super) fn lock(parent: &Path) -> io::Result<File> {
    let directory = File::open(parent)?;
    flock(&directory, FlockOperation::LockExclusive)?;
    Ok(directory)
}

pub(super) fn write_report(parent: &Path, report: &Report) -> Result<NamedTempFile> {
    let mut staged = NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut staged, report)?;
    staged.write_all(b"\n")?;
    staged.as_file().sync_all()?;
    Ok(staged)
}

fn present(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn conflict(path: &Path) -> Box<dyn std::error::Error> {
    format!("render output path conflict: {}", path.display()).into()
}

pub(super) fn pair_exists(wav: &Path, report: &Path) -> Result<bool> {
    match (present(wav)?, present(report)?) {
        (false, false) => Ok(false),
        (true, true) => {
            let marked = marker::<OutputMarker>(report)
                .ok_or_else(|| conflict(report))?
                .ownership;
            if marked.schema_version != REPORT_SCHEMA_VERSION
                || marked.kind != OUTPUT_KIND
                || !fs::symlink_metadata(wav)?.is_file()
                || xyn_media::hash_file(wav)?.to_string() != marked.wav_sha256
            {
                return Err(conflict(wav));
            }
            Ok(true)
        }
        (true, false) => Err(conflict(wav)),
        (false, true) => Err(conflict(report)),
    }
}

pub(super) fn bundle_exists(path: &Path, inputs: &[PathBuf]) -> Result<bool> {
    if !present(path)? {
        return Ok(false);
    }
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(conflict(path));
    }
    let entries: BTreeSet<_> = fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<_>>()?;
    if !entries.contains(std::ffi::OsStr::new("mix.wav")) {
        return Err(conflict(path));
    }
    for entry in &entries {
        let name = entry.to_str().ok_or_else(|| conflict(&path.join(entry)))?;
        if name.ends_with(".wav") {
            let wav = path.join(name);
            let report = append(&wav, ".json");
            check_inputs(path, &[&wav, &report], inputs)?;
            pair_exists(&wav, &report)?;
        } else {
            let paired = name
                .strip_suffix(".json")
                .filter(|wav| wav.ends_with(".wav"));
            if !paired.is_some_and(|name| entries.contains(std::ffi::OsStr::new(name))) {
                return Err(conflict(&path.join(entry)));
            }
        }
    }
    Ok(true)
}

fn replace(staged: &Path, destination: &Path, existed: bool) -> io::Result<()> {
    let flags = if existed {
        RenameFlags::EXCHANGE
    } else {
        RenameFlags::NOREPLACE
    };
    renameat_with(CWD, staged, CWD, destination, flags)?;
    Ok(())
}

pub(super) fn publish_bundle(
    staged: &Path,
    destination: &Path,
    directory: &File,
    existed: bool,
) -> Result<()> {
    let staged_parent = File::open(super::plan::directory(staged))?;
    File::open(staged)?.sync_all()?;
    replace(staged, destination, existed)?;
    staged_parent.sync_all()?;
    directory.sync_all()?;
    Ok(())
}

pub(super) fn publish_pair(
    staged_wav: &Path,
    wav: &Path,
    staged_report: &Path,
    report: &Path,
    existed: bool,
) -> Result<()> {
    replace(staged_report, report, existed)?;
    if let Err(error) = replace(staged_wav, wav, existed) {
        if let Err(rollback) = replace(report, staged_report, existed) {
            return Err(io::Error::other(format!(
                "WAV publication failed ({error}) and report rollback failed ({rollback})"
            ))
            .into());
        }
        return Err(error.into());
    }
    Ok(())
}

fn owned_rejection(path: &Path) -> bool {
    marker::<RejectionMarker>(path).is_some_and(|marker| {
        marker.kind == REJECTED_REPORT_KIND
            && marker.schema_version == REPORT_SCHEMA_VERSION
            && marker.clipped
    })
}

pub(super) fn publish_rejection(staged: &Path, rejected: &Path) -> Result<()> {
    let existed = present(rejected)?;
    if existed && !owned_rejection(rejected) {
        return Err(conflict(rejected));
    }
    replace(staged, rejected, existed)?;
    Ok(())
}

pub(super) fn clear_rejection(rejected: &Path) -> io::Result<()> {
    if owned_rejection(rejected) {
        match fs::remove_file(rejected) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
