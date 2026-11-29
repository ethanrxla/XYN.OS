# Plugin scanner library contract

`xyn-plugin-scan` is a Linux control-plane library. Discovery does disk I/O.
The queue is polled by its caller and the supervisor handles child I/O on
its own worker. These operations belong off the audio callback.

## Supervisor

- `Supervisor::new(scanner, Limits)` accepts a caller-configured absolute
  executable path. `Limits::default()` gives ten seconds and
  `MAX_OUTPUT_BYTES` of 1 MiB per output stream. `ConfigError` identifies an
  invalid path, timeout or limit. The launcher is responsible for filesystem
  and network sandboxing.
- `scan` and `retry` schedule one child with one absolute plugin path.
  `StartError` reports a bad plugin path, Busy, Quarantined or worker launch
  failure. `retry` is the explicit override for a quarantined path.
  `status`, `quarantine_reason` and `cancel` expose state without performing
  child I/O. Lookups are O(log paths). Cancelling an active scan wins against
  a pending result and leaves existing quarantine intact. Timeout and
  cancellation kill the running process group and reap the direct child.
- `Status` is Running, Cancelling, Succeeded, Cancelled or Quarantined.
  `Failure` names timeout, crash signal, exit code, `Output` overflow (Stdout
  or Stderr), bad manifest, spawn error or process I/O. The child prints
  exactly one JSON `Manifest` with vendor, name, `Format` (VST3, CLAP, LV2),
  UID, version and `Parameter` entries. Parameter IDs are unique and
  finite values must satisfy min <= default <= max. Parsing and collection
  are O(output bytes), subject to byte limits.

## Discovery and queue

- `discovery::discover(roots, Limits)` walks caller roots without following
  symlink entries. It returns `Candidate` records for `.clap` files and
  `Contents/x86_64-linux/*.so` modules in VST3 bundles. A candidate stores the
  module path, optional bundle path, format, `ContentHash` and optional
  moduleinfo. The SHA-256 identity includes binary contents and any metadata
  file contents. Directory walking and hashing cost O(visited entries +
  bytes read + candidates log candidates). The caller supplies depth, entry,
  file-byte and manifest-byte bounds. `discovery::Error` reports depth,
  total entries, size, malformed moduleinfo or path-specific I/O.
  `decode_moduleinfo` requires a JSON object and returns
  `ModuleInfoError::TooLarge` or Invalid. It rejects over-limit data before
  parsing in O(1), otherwise costs O(input bytes).
- `queue::ScanQueue::new` pairs the supervisor with queue `Limits`. Limits
  cover resident jobs, attempts per hash, base and capped backoff, and a
  batch child-start budget. `submit` takes a path and content hash, returns
  `Submit` (Accepted, AlreadyKnown, Quarantined, Busy, Full or InvalidPath),
  and performs no disk I/O. A changed hash replaces the attempt state once
  the old scan is idle. `status` yields `QueueStatus` including Waiting,
  Running, Succeeded, Quarantined, Cancelled or StartFailed. Submission and
  status are O(log jobs). `poll` consumes an injected monotonic millisecond
  clock, harvests a result and starts at most one job in O(waiting jobs × log
  jobs). Crash and timeout retries use capped exponential backoff. Other
  scan failures quarantine immediately. `budget_exhausted` and `begin_batch`
  inspect and reset the start budget without resetting backoff or attempts.

## Persistence

`ScanQueue::snapshot` captures known-good manifests, quarantined failures and
waiting attempt counts with remaining wait time. `restore` loads a snapshot
into an empty queue against the supplied current tick. Pending waits resume
relative to that tick. An interrupted start retains its attempt count.
Queued entries are keyed by path and current content hash. Bare `Supervisor`
state remains in memory. Snapshot and restore cost O(manifest bytes + jobs)
and O(manifest bytes + jobs log jobs), respectively.

`state::Snapshot` contains `Entry` records with Unix path bytes, content hash
and `SavedStatus` (Waiting, KnownGood or Quarantined). `FILE_NAME` is
`scanner-state.json`, version 1. `MAX_STATE_BYTES` is 1 MiB.
`Snapshot::decode` validates version and record contents. `load` returns a
`Loaded` snapshot with an optional `Warning`. Corrupt and future-version
files are renamed alongside the active file with a `.corrupt` suffix and
load as empty. `save` syncs a private same-directory temp file, renames it
and syncs the directory. `Invalid` identifies over-limit, malformed,
unsupported-version or invalid-entry data. `state::Error` separates those
errors from I/O. Encoding and decoding cost O(bytes + entries log entries).
Rare platform-specific I/O kinds serialize as Other.

Tests use a fake scanner and empty or tiny fixture bundles. Real VST3, CLAP
and LV2 loading, sandbox deployment, trust of bundle updates between
discovery and scan, and the Control API for scanner status remain open.
