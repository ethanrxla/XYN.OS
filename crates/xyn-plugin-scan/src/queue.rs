//! Nonblocking submissions and poll-driven scheduling. The caller supplies monotonic
//! milliseconds; the existing supervisor does all child-process work off thread.

use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    Failure, Manifest, StartError, Status, Supervisor,
    discovery::ContentHash,
    state::{Entry, Invalid, SavedStatus, Snapshot},
};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_jobs: usize,
    pub max_attempts: u32,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    /// Total child starts allowed in a batch. Per-child runtime is bounded by the supervisor.
    pub batch_attempt_budget: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum QueueStatus {
    Waiting { attempts: u32, ready_at: u64 },
    Running { attempts: u32 },
    Succeeded(Arc<Manifest>),
    Quarantined { attempts: u32, reason: Failure },
    Cancelled,
    StartFailed(StartError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submit {
    Accepted,
    AlreadyKnown,
    Quarantined,
    Busy,
    Full,
    InvalidPath,
}

#[derive(Debug, Clone)]
struct Job {
    hash: ContentHash,
    status: QueueStatus,
}

#[derive(Debug)]
pub struct ScanQueue {
    supervisor: Supervisor,
    limits: Limits,
    jobs: BTreeMap<PathBuf, Job>,
    waiting: VecDeque<PathBuf>,
    running: Option<PathBuf>,
    starts: u32,
    now: u64,
}

impl ScanQueue {
    pub fn new(supervisor: Supervisor, limits: Limits) -> Self {
        Self {
            supervisor,
            limits,
            jobs: BTreeMap::new(),
            waiting: VecDeque::new(),
            running: None,
            starts: 0,
            now: 0,
        }
    }

    /// O(log jobs) and memory-only. A different hash discards the old attempt state.
    pub fn submit(&mut self, path: PathBuf, hash: ContentHash) -> Submit {
        if !crate::valid_path(&path) {
            return Submit::InvalidPath;
        }
        if self.running.as_ref() == Some(&path) {
            return Submit::Busy;
        }
        if let Some(job) = self.jobs.get(&path) {
            if job.hash == hash {
                return if matches!(job.status, QueueStatus::Quarantined { .. }) {
                    Submit::Quarantined
                } else {
                    Submit::AlreadyKnown
                };
            }
        } else if self.jobs.len() >= self.limits.max_jobs {
            return Submit::Full;
        }
        let replace_waiting = self
            .jobs
            .get(&path)
            .is_some_and(|job| matches!(job.status, QueueStatus::Waiting { .. }));
        self.jobs.insert(
            path.clone(),
            Job {
                hash,
                status: QueueStatus::Waiting {
                    attempts: 0,
                    ready_at: self.now,
                },
            },
        );
        if !replace_waiting {
            self.waiting.push_back(path);
        }
        Submit::Accepted
    }

    /// O(log jobs). No child I/O on the caller.
    pub fn status(&self, path: &Path) -> Option<&QueueStatus> {
        self.jobs.get(path).map(|job| &job.status)
    }

    /// O(log jobs). Most recent actual scan completion. Restored cached entries have no live report.
    pub fn scan_result(&self, path: &Path) -> Option<crate::Completion> {
        self.supervisor.result(path)
    }

    /// O(path length). Current child identity for an active job.
    pub fn child_pid(&self, path: &Path) -> Option<u32> {
        self.supervisor.child_pid(path)
    }

    pub fn budget_exhausted(&self) -> bool {
        self.starts >= self.limits.batch_attempt_budget
    }

    /// Reset only the batch budget. Quarantine and ready times are retained.
    pub fn begin_batch(&mut self) {
        self.starts = 0;
    }

    /// O(waiting jobs × log jobs). Harvest one result and dispatch at most one start.
    pub fn poll(&mut self, now_ms: u64) {
        self.now = self.now.max(now_ms);
        if let Some(path) = self.running.as_ref() {
            if !matches!(
                self.supervisor.status(path),
                Some(Status::Running | Status::Cancelling) | None
            ) {
                let path = self.running.take().unwrap();
                self.complete(path);
            } else {
                return;
            }
        }
        if self.budget_exhausted() || self.limits.max_attempts == 0 {
            return;
        }
        for _ in 0..self.waiting.len() {
            let path = self.waiting.pop_front().expect("bounded iteration");
            let job = self.jobs.get_mut(&path).expect("queued job");
            let QueueStatus::Waiting { attempts, ready_at } = job.status else {
                unreachable!("queued status");
            };
            if ready_at > self.now {
                self.waiting.push_back(path);
                continue;
            }
            self.starts += 1;
            match self.supervisor.retry(&path) {
                Ok(()) => {
                    job.status = QueueStatus::Running {
                        attempts: attempts + 1,
                    };
                    self.running = Some(path);
                }
                Err(error) => job.status = QueueStatus::StartFailed(error),
            }
            break;
        }
    }

    /// Snapshot persisted job state in O(jobs + manifest bytes). Store remaining
    /// delay so a different process can restore against its own monotonic clock.
    pub fn snapshot(&self) -> Snapshot {
        let entries = self
            .jobs
            .iter()
            .filter_map(|(path, job)| {
                let state = match &job.status {
                    QueueStatus::Waiting { attempts, ready_at } => SavedStatus::Waiting {
                        attempts: *attempts,
                        remaining_ms: ready_at.saturating_sub(self.now),
                    },
                    QueueStatus::Running { attempts } => SavedStatus::Waiting {
                        attempts: *attempts,
                        remaining_ms: 0,
                    },
                    QueueStatus::Succeeded(manifest) => {
                        SavedStatus::KnownGood((**manifest).clone())
                    }
                    QueueStatus::Quarantined { attempts, reason } => SavedStatus::Quarantined {
                        attempts: *attempts,
                        reason: reason.clone(),
                    },
                    QueueStatus::Cancelled | QueueStatus::StartFailed(_) => return None,
                };
                Some(Entry {
                    path: path.clone(),
                    hash: job.hash,
                    state,
                })
            })
            .collect();
        Snapshot { entries }
    }

    /// Restore an empty queue in O(jobs log jobs + manifest bytes).
    pub fn restore(&mut self, snapshot: Snapshot, now_ms: u64) -> Result<(), Invalid> {
        if !self.jobs.is_empty() || snapshot.entries.len() > self.limits.max_jobs {
            return Err(Invalid::InvalidEntry);
        }
        snapshot.validate()?;
        self.now = now_ms;
        for Entry { path, hash, state } in snapshot.entries {
            let status = match state {
                SavedStatus::Waiting {
                    attempts,
                    remaining_ms,
                } if attempts < self.limits.max_attempts => {
                    self.waiting.push_back(path.clone());
                    QueueStatus::Waiting {
                        attempts,
                        ready_at: now_ms.saturating_add(remaining_ms),
                    }
                }
                SavedStatus::Waiting { attempts, .. } => QueueStatus::Quarantined {
                    attempts,
                    reason: Failure::ProcessIo(std::io::ErrorKind::Interrupted),
                },
                SavedStatus::KnownGood(manifest) => QueueStatus::Succeeded(Arc::new(manifest)),
                SavedStatus::Quarantined { attempts, reason } => {
                    QueueStatus::Quarantined { attempts, reason }
                }
            };
            self.jobs.insert(path, Job { hash, status });
        }
        Ok(())
    }

    fn complete(&mut self, path: PathBuf) {
        let job = self.jobs.get_mut(&path).expect("running job");
        let QueueStatus::Running { attempts } = job.status else {
            unreachable!("running status");
        };
        job.status = match self.supervisor.status(&path).expect("known scan") {
            Status::Succeeded(manifest) => QueueStatus::Succeeded(manifest),
            Status::Cancelled => QueueStatus::Cancelled,
            Status::LaunchFailed { errno } => QueueStatus::StartFailed(StartError::Exec { errno }),
            Status::Quarantined(reason) => {
                if attempts < self.limits.max_attempts
                    && matches!(reason, Failure::Crash { .. } | Failure::Timeout)
                {
                    let wait = self
                        .limits
                        .initial_backoff_ms
                        .saturating_mul(1_u64.checked_shl(attempts - 1).unwrap_or(u64::MAX))
                        .min(self.limits.max_backoff_ms);
                    self.waiting.push_back(path);
                    QueueStatus::Waiting {
                        attempts,
                        ready_at: self.now.saturating_add(wait),
                    }
                } else {
                    QueueStatus::Quarantined { attempts, reason }
                }
            }
            Status::Running | Status::Cancelling => unreachable!("completed scan"),
        };
    }
}
