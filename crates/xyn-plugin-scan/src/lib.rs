//! Asynchronous supervisor for a caller-configured scanner executable on Linux.
//!
//! One scan at a time per supervisor bounds concurrent resource use. The child receives
//! one absolute plugin path as an argument. The caller provides a trusted launcher and
//! any filesystem or network isolation required by deployment.
//!
//! A worker thread polls both pipes without blocking. Timeout and cancellation kill the
//! child process group while the child is running, then reap the direct child. Pipe limits
//! apply independently to stdout and stderr. Quarantine is in-memory and keyed by path.

pub mod discovery;
pub mod queue;
pub mod state;

use std::{
    collections::{BTreeMap, HashSet},
    io::{self, Read},
    os::{
        fd::AsFd,
        unix::process::{CommandExt, ExitStatusExt},
    },
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    process::{Pid, Signal, kill_process_group},
};
use serde::{Deserialize, Serialize};

pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const POLL_INTERVAL: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub timeout: Duration,
    pub output_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            output_bytes: MAX_OUTPUT_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    #[serde(rename = "VST3")]
    Vst3,
    #[serde(rename = "LV2")]
    Lv2,
    #[serde(rename = "CLAP")]
    Clap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub vendor: String,
    pub name: String,
    pub format: Format,
    pub uid: String,
    pub version: String,
    pub parameters: Vec<Parameter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Output {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    Timeout,
    Crash { signal: i32 },
    BadExit { code: i32 },
    OutputOverflow { stream: Output, limit: usize },
    BadManifest,
    StartChild(#[serde(with = "state::error_kind")] io::ErrorKind),
    ProcessIo(#[serde(with = "state::error_kind")] io::ErrorKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Running,
    Cancelling,
    Succeeded(Arc<Manifest>),
    Cancelled,
    Quarantined(Failure),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    ScannerPath,
    Timeout,
    OutputLimit,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum StartError {
    PluginPath,
    Busy,
    Quarantined(Failure),
    WorkerStart(io::ErrorKind),
}

#[derive(Debug)]
struct Active {
    path: PathBuf,
    cancelled: Arc<AtomicBool>,
}

#[derive(Debug, Default)]
struct State {
    active: Option<Active>,
    outcomes: BTreeMap<PathBuf, Status>,
    quarantine: BTreeMap<PathBuf, Failure>,
}

#[derive(Debug)]
pub struct Supervisor {
    scanner: PathBuf,
    limits: Limits,
    state: Arc<Mutex<State>>,
}

impl Supervisor {
    /// O(scanner path length). The scanner must be an absolute executable path.
    pub fn new(scanner: PathBuf, limits: Limits) -> Result<Self, ConfigError> {
        if !valid_path(&scanner) {
            return Err(ConfigError::ScannerPath);
        }
        if limits.timeout.is_zero() || Instant::now().checked_add(limits.timeout).is_none() {
            return Err(ConfigError::Timeout);
        }
        if !(1..=MAX_OUTPUT_BYTES).contains(&limits.output_bytes) {
            return Err(ConfigError::OutputLimit);
        }
        Ok(Self {
            scanner,
            limits,
            state: Arc::default(),
        })
    }

    /// O(log recorded paths) plus spawning a worker thread. No child I/O on the caller.
    pub fn scan(&self, plugin: &Path) -> Result<(), StartError> {
        self.start(plugin, false)
    }

    /// O(log recorded paths) plus spawning a worker. Explicitly permits a quarantined path.
    pub fn retry(&self, plugin: &Path) -> Result<(), StartError> {
        self.start(plugin, true)
    }

    fn start(&self, plugin: &Path, retry: bool) -> Result<(), StartError> {
        if !valid_path(plugin) {
            return Err(StartError::PluginPath);
        }
        let mut state = self.state.lock().unwrap();
        if let Some(failure) = state.quarantine.get(plugin)
            && !retry
        {
            return Err(StartError::Quarantined(failure.clone()));
        }
        if state.active.is_some() {
            return Err(StartError::Busy);
        }

        let path = plugin.to_owned();
        let cancelled = Arc::new(AtomicBool::new(false));
        let active = Active {
            path: path.clone(),
            cancelled: cancelled.clone(),
        };
        let shared = self.state.clone();
        let scanner = self.scanner.clone();
        let limits = self.limits;
        thread::Builder::new()
            .name("xyn-plugin-scanner".into())
            .spawn(move || {
                let outcome = run(&scanner, &path, limits, &cancelled);
                let mut state = shared.lock().unwrap();
                publish(&mut state, path, outcome, cancelled.load(Ordering::Acquire));
            })
            .map_err(|error| StartError::WorkerStart(error.kind()))?;
        state.active = Some(active);
        Ok(())
    }

    /// O(log recorded paths), with a short lock shared only with start and publication.
    pub fn status(&self, plugin: &Path) -> Option<Status> {
        let state = self.state.lock().unwrap();
        if let Some(active) = &state.active
            && active.path == plugin
        {
            return Some(if active.cancelled.load(Ordering::Acquire) {
                Status::Cancelling
            } else {
                Status::Running
            });
        }
        state.outcomes.get(plugin).cloned()
    }

    /// O(log quarantined paths). A cancelled retry preserves the prior quarantine.
    pub fn quarantine_reason(&self, plugin: &Path) -> Option<Failure> {
        self.state.lock().unwrap().quarantine.get(plugin).cloned()
    }

    /// O(path length). Requests cancellation. The worker publishes Cancelled after reaping.
    pub fn cancel(&self, plugin: &Path) -> bool {
        if let Some(active) = &self.state.lock().unwrap().active
            && active.path == plugin
        {
            active.cancelled.store(true, Ordering::Release);
            return true;
        }
        false
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if let Some(active) = &self.state.lock().unwrap().active {
            active.cancelled.store(true, Ordering::Release);
        }
    }
}

fn publish(
    state: &mut State,
    path: PathBuf,
    outcome: Result<Option<Manifest>, Failure>,
    cancelled: bool,
) {
    let status = if cancelled {
        Status::Cancelled
    } else {
        match outcome {
            Ok(Some(manifest)) => {
                state.quarantine.remove(&path);
                Status::Succeeded(Arc::new(manifest))
            }
            Ok(None) => Status::Cancelled,
            Err(failure) => {
                state.quarantine.insert(path.clone(), failure.clone());
                Status::Quarantined(failure)
            }
        }
    };
    state.outcomes.insert(path, status);
    state.active = None;
}

fn valid_path(path: &Path) -> bool {
    path.is_absolute()
        && path.file_name().is_some()
        && !path.components().any(|part| part == Component::ParentDir)
}

struct RunningChild(Child, bool);

impl Drop for RunningChild {
    fn drop(&mut self) {
        if !self.1 {
            if let Some(pid) = Pid::from_raw(self.0.id() as i32) {
                let _ = kill_process_group(pid, Signal::KILL);
            }
            let _ = self.0.kill();
            while self
                .0
                .wait()
                .is_err_and(|e| e.kind() == io::ErrorKind::Interrupted)
            {}
        }
    }
}

fn nonblocking(pipe: &impl AsFd) -> Result<(), Failure> {
    let apply = || fcntl_setfl(pipe, fcntl_getfl(pipe)? | OFlags::NONBLOCK);
    apply().map_err(|error| Failure::ProcessIo(io::Error::from(error).kind()))
}

/// O(stdout + stderr) child output work, bounded by the two configured limits.
/// The timeout starts before spawn, and the worker checks it at least every poll.
fn run(
    scanner: &Path,
    path: &Path,
    limits: Limits,
    cancelled: &AtomicBool,
) -> Result<Option<Manifest>, Failure> {
    if cancelled.load(Ordering::Acquire) {
        return Ok(None);
    }
    let deadline = Instant::now()
        .checked_add(limits.timeout)
        .ok_or(Failure::Timeout)?;
    let mut child = RunningChild(
        Command::new(scanner)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|e| Failure::StartChild(e.kind()))?,
        false,
    );
    let mut stdout = child.0.stdout.take().expect("stdout piped");
    let mut stderr = child.0.stderr.take().expect("stderr piped");
    nonblocking(&stdout)?;
    nonblocking(&stderr)?;
    let mut manifest_bytes = Vec::with_capacity(limits.output_bytes);
    let mut out = 0;
    let mut err = 0;
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Ok(None);
        }
        if Instant::now() >= deadline {
            return Err(Failure::Timeout);
        }

        let exited = child
            .0
            .try_wait()
            .map_err(|e| Failure::ProcessIo(e.kind()))?;
        child.1 = exited.is_some();
        read_available(
            &mut stdout,
            Output::Stdout,
            limits.output_bytes,
            &mut out,
            |bytes| manifest_bytes.extend_from_slice(bytes),
        )?;
        read_available(
            &mut stderr,
            Output::Stderr,
            limits.output_bytes,
            &mut err,
            |_| {},
        )?;
        if let Some(status) = exited {
            if let Some(signal) = status.signal() {
                return Err(Failure::Crash { signal });
            }
            if let Some(code) = status.code()
                && code != 0
            {
                return Err(Failure::BadExit { code });
            }
            return decode_manifest(&manifest_bytes).map(Some);
        }

        thread::sleep(POLL_INTERVAL.min(deadline.saturating_duration_since(Instant::now())));
    }
}

fn read_available(
    pipe: &mut impl Read,
    stream: Output,
    limit: usize,
    used: &mut usize,
    mut on_bytes: impl FnMut(&[u8]),
) -> Result<(), Failure> {
    let mut buffer = [0; 8192];
    loop {
        let max_read = buffer.len().min(limit - *used + 1);
        match pipe.read(&mut buffer[..max_read]) {
            Ok(0) => return Ok(()),
            Ok(count) if count > limit - *used => {
                return Err(Failure::OutputOverflow { stream, limit });
            }
            Ok(count) => {
                *used += count;
                on_bytes(&buffer[..count]);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Failure::ProcessIo(e.kind())),
        }
    }
}

fn decode_manifest(bytes: &[u8]) -> Result<Manifest, Failure> {
    let shape: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Failure::BadManifest)?;
    if !shape.is_object()
        || !shape["parameters"]
            .as_array()
            .is_some_and(|parameters| parameters.iter().all(serde_json::Value::is_object))
    {
        return Err(Failure::BadManifest);
    }
    let manifest: Manifest = serde_json::from_slice(bytes).map_err(|_| Failure::BadManifest)?;
    valid_manifest(&manifest)
        .then_some(manifest)
        .ok_or(Failure::BadManifest)
}

fn valid_manifest(manifest: &Manifest) -> bool {
    let valid_text =
        |s: &str| !s.trim().is_empty() && s.len() <= 4096 && !s.chars().any(char::is_control);
    let strings = [
        &manifest.vendor,
        &manifest.name,
        &manifest.uid,
        &manifest.version,
    ];
    let mut ids = HashSet::new();
    !(strings.into_iter().any(|s| !valid_text(s))
        || manifest.parameters.iter().any(|p| {
            !valid_text(&p.id)
                || !valid_text(&p.name)
                || !ids.insert(&p.id)
                || !p.min.is_finite()
                || !p.max.is_finite()
                || !p.default.is_finite()
                || p.min > p.default
                || p.default > p.max
        }))
}

#[cfg(test)]
mod publication_tests {
    use super::*;

    #[test]
    fn accepted_cancel_wins_over_timeout_during_publication() {
        let path = PathBuf::from("/fixture/hanging.clap");
        for prior in [None, Some(Failure::BadManifest)] {
            let supervisor =
                Supervisor::new(PathBuf::from("/fixture/scanner"), Limits::default()).unwrap();
            let cancelled = Arc::new(AtomicBool::new(false));
            {
                let mut state = supervisor.state.lock().unwrap();
                state.active = Some(Active {
                    path: path.clone(),
                    cancelled: cancelled.clone(),
                });
                if let Some(reason) = &prior {
                    state.quarantine.insert(path.clone(), reason.clone());
                }
            }
            // The child outcome is known, but the worker has yet to publish it.
            let result = Err(Failure::Timeout);
            assert!(supervisor.cancel(&path));
            {
                let mut state = supervisor.state.lock().unwrap();
                publish(
                    &mut state,
                    path.clone(),
                    result,
                    cancelled.load(Ordering::Acquire),
                );
            }
            assert_eq!(supervisor.status(&path), Some(Status::Cancelled));
            assert_eq!(supervisor.quarantine_reason(&path), prior);
        }
    }
}
