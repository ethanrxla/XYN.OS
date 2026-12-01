//! Read-only checks for the engine adapter, called off the audio thread.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    Format, ManifestPort,
    discovery::{self, DiscoveryReport, Limits},
    paths::SearchPaths,
    registry::Registry,
    state::{SavedStatus, Snapshot},
};

/// Registry metadata paired with search roots and quarantine from the scanner.
/// Profile aliases that resolve outside those roots need a discovery report
/// produced for these same search paths.
#[derive(Debug)]
pub struct LoadRegistry<'a> {
    registry: &'a Registry,
    paths: &'a SearchPaths,
    state: &'a Snapshot,
    discovered: Option<&'a DiscoveryReport>,
}

impl<'a> LoadRegistry<'a> {
    pub fn new(registry: &'a Registry, paths: &'a SearchPaths, state: &'a Snapshot) -> Self {
        Self {
            registry,
            paths,
            state,
            discovered: None,
        }
    }

    pub fn with_discovery(mut self, discovered: &'a DiscoveryReport) -> Self {
        self.discovered = Some(discovered);
        self
    }

    fn admits(&self, path: &Path) -> bool {
        self.paths.roots().iter().any(|root| path.starts_with(root))
            || self
                .discovered
                .is_some_and(|report| report.admits_store_clap(self.paths, path))
    }
}

/// Verified load arguments for a single CLAP class.
#[derive(Debug, PartialEq, Eq)]
pub struct LoadPlan {
    path: PathBuf,
    format: Format,
    class_id: String,
    ports: Vec<ManifestPort>,
}

impl LoadPlan {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn class_id(&self) -> &str {
        &self.class_id
    }

    pub fn ports(&self) -> &[ManifestPort] {
        &self.ports
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadRefusal {
    UnknownPlugin,
    AmbiguousPlugin,
    InvalidEntry,
    Quarantined,
    UnsupportedFormat(Format),
    OutsideSearchRoots,
    Unreadable,
    TooLarge,
    Changed,
}

/// Resolve and verify an installed class without executing it. For CLAP the
/// digest is the scanner's SHA-256 of the SHA-256 of the file bytes.
/// O(registry entries + roots + log(discovery entries) + quarantine entries
/// + manifest validation + path components + file bytes), within scanner limits.
pub fn load_plan(registry: &LoadRegistry<'_>, plugin_id: &str) -> Result<LoadPlan, LoadRefusal> {
    let mut matches = registry
        .registry
        .entries
        .iter()
        .filter(|item| item.manifest.uid == plugin_id);
    let entry = matches.next().ok_or(LoadRefusal::UnknownPlugin)?;
    if matches.next().is_some() {
        return Err(LoadRefusal::AmbiguousPlugin);
    }
    if !crate::valid_path(&entry.path) || !crate::valid_manifest(&entry.manifest) {
        return Err(LoadRefusal::InvalidEntry);
    }
    let quarantine = |path: &Path| {
        registry.state.entries.iter().any(|saved| {
            saved.path == path
                && saved.hash == entry.hash
                && matches!(saved.state, SavedStatus::Quarantined { .. })
        })
    };
    if quarantine(&entry.path) {
        return Err(LoadRefusal::Quarantined);
    }
    if entry.manifest.format != Format::Clap {
        return Err(LoadRefusal::UnsupportedFormat(entry.manifest.format));
    }
    let path = fs::canonicalize(&entry.path).map_err(|_| LoadRefusal::Unreadable)?;
    if !registry.admits(&path) {
        return Err(LoadRefusal::OutsideSearchRoots);
    }
    if path != entry.path && quarantine(&path) {
        return Err(LoadRefusal::Quarantined);
    }
    if path.extension().is_none_or(|extension| extension != "clap") {
        return Err(LoadRefusal::InvalidEntry);
    }
    let parent = path.parent().ok_or(LoadRefusal::InvalidEntry)?;
    let file = path.file_name().ok_or(LoadRefusal::InvalidEntry)?;
    let directory = discovery::open_directory(parent).map_err(|_| LoadRefusal::Unreadable)?;
    let hash = discovery::clap_hash(&directory, file, &path, Limits::default().max_file_bytes)
        .map_err(|error| match error {
            discovery::Error::TooLarge(_) => LoadRefusal::TooLarge,
            discovery::Error::Changed(_) => LoadRefusal::Changed,
            _ => LoadRefusal::Unreadable,
        })?;
    if hash != entry.hash {
        return Err(LoadRefusal::Changed);
    }
    Ok(LoadPlan {
        path,
        format: entry.manifest.format,
        class_id: entry.manifest.uid.clone(),
        ports: entry.manifest.ports.clone(),
    })
}

pub const MAX_PLUGIN_STATE_BYTES: usize = 16 * 1024 * 1024;
const STATE_MAGIC: &[u8; 8] = b"XYNSTATE";
const STATE_VERSION: u8 = 1;

#[derive(Debug, PartialEq, Eq)]
pub enum StateRefusal {
    TooLarge,
    Malformed,
    UnsupportedVersion(u8),
    WrongPlugin,
}

/// Validate XYNSTATE framing before passing the opaque payload to the host.
/// O(plugin ID bytes), no allocation and no inspection of the payload.
pub fn validate_state(plan: &LoadPlan, bytes: &[u8]) -> Result<(), StateRefusal> {
    if bytes.len() > MAX_PLUGIN_STATE_BYTES {
        return Err(StateRefusal::TooLarge);
    }
    let body = bytes
        .strip_prefix(STATE_MAGIC)
        .ok_or(StateRefusal::Malformed)?;
    let (&version, body) = body.split_first().ok_or(StateRefusal::Malformed)?;
    if version != STATE_VERSION {
        return Err(StateRefusal::UnsupportedVersion(version));
    }
    let (length, body) = body
        .split_first_chunk::<2>()
        .ok_or(StateRefusal::Malformed)?;
    let length = u16::from_le_bytes(*length) as usize;
    if !(1..=crate::MAX_MANIFEST_TEXT_BYTES).contains(&length) {
        return Err(StateRefusal::Malformed);
    }
    let id = body.get(..length).ok_or(StateRefusal::Malformed)?;
    let id = std::str::from_utf8(id).map_err(|_| StateRefusal::Malformed)?;
    if id != plan.class_id() {
        return Err(StateRefusal::WrongPlugin);
    }
    Ok(())
}
