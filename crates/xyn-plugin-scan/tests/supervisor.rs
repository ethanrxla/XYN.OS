use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use xyn_plugin_scan::{Failure, Format, Limits, Output, StartError, Status, Supervisor};

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let parent = fs::canonicalize(std::env::temp_dir()).unwrap();
        let path = parent.join(format!(
            "xyn-scan-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn fixture(&self, mode: &str) -> PathBuf {
        let path = self.0.join(format!("{mode} fixture.txt"));
        fs::write(&path, mode).unwrap();
        path
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn scanner() -> &'static Path {
    // Build an executable from this crate exclusively for the integration test suite.
    static SOURCE: &str = include_str!("support/fake_scanner.rs");
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        // The executable lives next to the harness in Cargo's build output.
        let mut output = std::env::current_exe().unwrap();
        output.set_extension("fake-scanner");
        let directory = Directory::new();
        let source = directory.0.join("fake_scanner.rs");
        fs::write(&source, SOURCE).unwrap();
        let status = Command::new("rustc")
            .args(["--edition=2024", "--crate-name=xyn_fake_scanner"])
            .arg(source)
            .arg("-o")
            .arg(&output)
            .status()
            .unwrap();
        assert!(status.success());
        output
    })
}

fn supervisor(timeout: Duration) -> Supervisor {
    Supervisor::new(
        scanner().to_owned(),
        Limits {
            timeout,
            output_bytes: 4096,
        },
    )
    .unwrap()
}

fn eventually<T>(mut poll: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = poll() {
            return value;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out waiting for test observation"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn done(supervisor: &Supervisor, path: &Path) -> Status {
    eventually(|| match supervisor.status(path) {
        Some(Status::Running | Status::Cancelling) | None => None,
        status => status,
    })
}

#[test]
fn successful_manifest_is_typed_and_complete() {
    let dir = Directory::new();
    let path = dir.fixture("success");
    let supervisor = supervisor(Duration::from_secs(5));
    supervisor.scan(&path).unwrap();
    let Status::Succeeded(manifest) = done(&supervisor, &path) else {
        panic!("expected a manifest");
    };
    assert_eq!(
        (
            manifest.vendor.as_str(),
            manifest.name.as_str(),
            manifest.format
        ),
        ("Fixture Audio", "Gain fixture", Format::Vst3)
    );
    assert_eq!(
        (manifest.uid.as_str(), manifest.version.as_str()),
        ("fixture.gain", "1.2")
    );
    assert_eq!(manifest.parameters.len(), 1);
    assert_eq!(
        (
            manifest.parameters[0].id.as_str(),
            manifest.parameters[0].default
        ),
        ("gain", 0.5)
    );
    assert_eq!(supervisor.quarantine_reason(&path), None);
}

#[test]
fn quarantine_records_crash_bad_exit_malformed_output_and_each_stream_limit() {
    let dir = Directory::new();
    let supervisor = supervisor(Duration::from_secs(5));
    for (mode, why) in [
        ("crash", Failure::Crash { signal: 6 }),
        ("bad-exit", Failure::BadExit { code: 17 }),
        ("garbage", Failure::BadManifest),
        ("trailing-json", Failure::BadManifest),
        ("unknown-field", Failure::BadManifest),
        ("bad-range", Failure::BadManifest),
        ("duplicate-parameter", Failure::BadManifest),
        ("array-parameter", Failure::BadManifest),
        (
            "flood-stdout",
            Failure::OutputOverflow {
                stream: Output::Stdout,
                limit: 4096,
            },
        ),
        (
            "flood-stderr",
            Failure::OutputOverflow {
                stream: Output::Stderr,
                limit: 4096,
            },
        ),
    ] {
        let path = dir.fixture(mode);
        supervisor.scan(&path).unwrap();
        assert_eq!(
            done(&supervisor, &path),
            Status::Quarantined(why.clone()),
            "{mode}"
        );
        assert_eq!(
            supervisor.quarantine_reason(&path),
            Some(why.clone()),
            "{mode}"
        );
        assert_eq!(
            supervisor.scan(&path),
            Err(StartError::Quarantined(why)),
            "{mode}"
        );
    }
}

#[test]
fn explicit_retry_can_clear_quarantine_after_success() {
    let dir = Directory::new();
    let path = dir.fixture("garbage");
    let supervisor = supervisor(Duration::from_secs(5));
    supervisor.scan(&path).unwrap();
    assert_eq!(
        done(&supervisor, &path),
        Status::Quarantined(Failure::BadManifest)
    );
    fs::write(&path, "success").unwrap();
    assert_eq!(
        supervisor.scan(&path),
        Err(StartError::Quarantined(Failure::BadManifest))
    );
    supervisor.retry(&path).unwrap();
    assert!(matches!(done(&supervisor, &path), Status::Succeeded(_)));
    assert_eq!(supervisor.quarantine_reason(&path), None);
}

fn child_pid(fixture: &Path) -> u32 {
    eventually(|| {
        fs::read_to_string(fixture.with_extension("pid"))
            .ok()?
            .parse()
            .ok()
    })
}

fn assert_reaped(pid: u32) {
    assert!(!Path::new("/proc").join(pid.to_string()).exists());
}

#[test]
fn hanging_child_times_out_while_status_and_busy_checks_remain_available() {
    let dir = Directory::new();
    let path = dir.fixture("hang");
    let other = dir.fixture("success");
    let supervisor = supervisor(Duration::from_secs(1));
    supervisor.scan(&path).unwrap();
    let pid = child_pid(&path);
    assert_eq!(supervisor.status(&path), Some(Status::Running));
    assert_eq!(supervisor.status(&other), None);
    assert_eq!(supervisor.scan(&other), Err(StartError::Busy));
    assert_eq!(
        done(&supervisor, &path),
        Status::Quarantined(Failure::Timeout)
    );
    assert_reaped(pid);
    assert_eq!(
        supervisor.scan(&path),
        Err(StartError::Quarantined(Failure::Timeout))
    );
}

#[test]
fn cancellation_reaps_a_running_child_and_preserves_prior_quarantine() {
    let dir = Directory::new();
    let path = dir.fixture("garbage");
    let supervisor = supervisor(Duration::from_secs(5));
    supervisor.scan(&path).unwrap();
    assert_eq!(
        done(&supervisor, &path),
        Status::Quarantined(Failure::BadManifest)
    );
    fs::write(&path, "hang").unwrap();
    supervisor.retry(&path).unwrap();
    let pid = child_pid(&path);
    assert!(supervisor.cancel(&path));
    assert!(matches!(
        supervisor.status(&path),
        Some(Status::Cancelling | Status::Cancelled)
    ));
    assert_eq!(done(&supervisor, &path), Status::Cancelled);
    assert_reaped(pid);
    assert!(!supervisor.cancel(&path));
    assert_eq!(
        supervisor.scan(&path),
        Err(StartError::Quarantined(Failure::BadManifest))
    );
}

#[test]
fn a_fresh_cancel_is_not_quarantine_and_start_failure_is() {
    let dir = Directory::new();
    let path = dir.fixture("hang");
    let supervisor = supervisor(Duration::from_secs(5));
    supervisor.scan(&path).unwrap();
    assert!(supervisor.cancel(&path));
    assert_eq!(done(&supervisor, &path), Status::Cancelled);
    assert_eq!(supervisor.quarantine_reason(&path), None);

    let missing = Supervisor::new(dir.0.join("missing"), Limits::default()).unwrap();
    assert_eq!(
        missing.scan(Path::new("relative")),
        Err(StartError::PluginPath)
    );
    missing.scan(&path).unwrap();
    assert_eq!(
        done(&missing, &path),
        Status::Quarantined(Failure::StartChild(std::io::ErrorKind::NotFound))
    );
}
