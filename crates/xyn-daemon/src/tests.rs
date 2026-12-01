use super::*;
use serde_json::{Value, json};
use std::{io::Write, os::unix::net::UnixStream, path::Path, time::Instant};
use xyn_control::unix::{call, subscribe};
use xyn_protocol::{Command, Error, EventKind, Response, Status, tool_request};

static NEXT: AtomicU64 = AtomicU64::new(0);
const TRACK: &str = "00000000-0000-4000-8000-000000000001";
const OTHER: &str = "00000000-0000-4000-8000-000000000002";

struct Server {
    root: PathBuf,
    socket: PathBuf,
    running: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<Result<(), DaemonError>>>,
}

impl Server {
    fn start(engine: impl EngineControl + Send + 'static, capabilities: Capabilities) -> Self {
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("xynd-test-{}-{serial}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut config = DaemonConfig::new(root.join("run"), root.join("projects")).unwrap();
        config.capabilities = capabilities;
        let socket = config.runtime_dir.join("control.sock");
        let running = Arc::new(AtomicBool::new(true));
        let live = running.clone();
        let worker =
            thread::spawn(move || run_until(engine, config, || live.load(Ordering::Acquire)));
        let server = Self {
            root,
            socket,
            running,
            worker: Some(worker),
        };
        let until = Instant::now() + Duration::from_secs(5);
        while !server.socket.exists() {
            assert!(Instant::now() < until, "daemon did not bind");
            thread::sleep(Duration::from_millis(5));
        }
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        let result = self.worker.take().unwrap().join();
        let _ = fs::remove_dir_all(&self.root);
        if !thread::panicking() {
            result.unwrap().unwrap();
        }
    }
}

fn request(socket: &Path, id: &str, route: &str, args: Value) -> Response {
    call(socket, &tool_request(id.into(), route.into(), args, None)).unwrap()
}

#[test]
fn concurrent_edits_and_independent_event_subscription() {
    let server = Server::start(NullEngine::default(), "read,edit".parse().unwrap());
    let socket = &server.socket;
    let (response, events) = subscribe(
        socket,
        &tool_request("events".into(), "events.subscribe".into(), json!({}), None),
    )
    .unwrap();
    assert_eq!(response.status, Status::Applied);
    let mut events = events.unwrap();
    thread::scope(|scope| {
        let a = scope.spawn(|| {
            request(
                socket,
                "a",
                "track.create",
                json!({"trackId":TRACK,"name":"Drums"}),
            )
        });
        let b = scope.spawn(|| {
            request(
                socket,
                "b",
                "track.create",
                json!({"trackId":OTHER,"name":"Bass"}),
            )
        });
        let mut revisions = [a.join().unwrap().revision, b.join().unwrap().revision];
        revisions.sort();
        assert_eq!(revisions, [1, 2]);
    });
    for revision in 1..=2 {
        let event = events.read_event().unwrap().unwrap();
        assert_eq!(event.kind, EventKind::Model);
        // Distinct acknowledgments arrive in control-thread order.
        assert_eq!(event.revision, revision);
    }
    let model = request(socket, "get", "project.get", json!({}))
        .result
        .unwrap();
    assert_eq!(model["tracks"][TRACK]["name"], "Drums");
    assert_eq!(model["tracks"][OTHER]["name"], "Bass");
    let forbidden = request(socket, "new", "project.new", json!({}));
    assert_eq!(forbidden.error.unwrap().code, ErrorCode::PermissionDenied);
}

#[test]
fn a_partial_frame_does_not_hold_the_session() {
    let server = Server::start(NullEngine::default(), Capabilities::full());
    let mut pending = UnixStream::connect(&server.socket).unwrap();
    pending.write_all(&[0, 0]).unwrap();
    let start = Instant::now();
    let response = request(&server.socket, "independent", "project.get", json!({}));
    assert_eq!(response.status, Status::Applied);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "full frame deadline elapsed"
    );
}

struct HeldEngine {
    entered: SyncSender<()>,
    release: mpsc::Receiver<()>,
}

impl EngineControl for HeldEngine {
    fn apply(&mut self, _: &Command) -> Result<(), Error> {
        self.entered.send(()).unwrap();
        self.release.recv_timeout(Duration::from_secs(3)).unwrap();
        Ok(())
    }
}

#[test]
fn a_saturated_queue_replies_busy_while_engine_is_blocked() {
    let (entered, waiting) = mpsc::sync_channel(1);
    let (release, blocked) = mpsc::sync_channel(1);
    let server = Server::start(
        HeldEngine {
            entered,
            release: blocked,
        },
        Capabilities::full(),
    );
    let socket = &server.socket;
    thread::scope(|scope| {
        let edit = scope.spawn(|| {
            request(
                socket,
                "first",
                "track.create",
                json!({"trackId":TRACK,"name":"Drums"}),
            )
        });
        waiting.recv_timeout(Duration::from_secs(2)).unwrap();
        let (replies, results) = mpsc::channel();
        for i in 0..QUEUE_CAPACITY + 8 {
            let replies = replies.clone();
            scope.spawn(move || {
                let response = request(socket, &format!("load-{i}"), "project.get", json!({}));
                replies.send(response).unwrap();
            });
        }
        drop(replies);
        let early = results.recv_timeout(Duration::from_secs(2));
        release.send(()).unwrap();
        let busy = early.unwrap();
        assert_eq!(busy.revision, 0);
        assert_eq!(busy.error.unwrap().code, ErrorCode::Busy);
        assert_eq!(edit.join().unwrap().revision, 1);
        let rest: Vec<_> = results.into_iter().collect();
        assert_eq!(rest.len(), QUEUE_CAPACITY + 7);
        assert!(rest.iter().any(|reply| reply.status == Status::Applied));
    });
}

struct HealthEngine {
    health: Arc<AtomicU64>,
    restored: SyncSender<Value>,
}

impl EngineControl for HealthEngine {
    fn status(&mut self) -> xyn_protocol::EngineStatus {
        use xyn_protocol::{EngineHealth, EngineStatus};
        let health = match self.health.load(Ordering::Acquire) {
            1 => EngineHealth::Degraded {
                reason: "device clock slipping".into(),
            },
            2 => EngineHealth::Failed {
                reason: "device lost".into(),
            },
            _ => EngineHealth::Running,
        };
        EngineStatus {
            health,
            sample_rate: Some(48_000),
            block_size: Some(256),
            device_name: Some("Fixture".into()),
        }
    }

    fn apply(&mut self, command: &Command) -> Result<(), Error> {
        if matches!(command, Command::TrackSet(_)) {
            self.health.store(2, Ordering::Release);
            return Err(Error {
                code: ErrorCode::IoError,
                message: "device I/O".into(),
                cycle_path: vec![],
            });
        }
        Ok(())
    }

    fn restart(&mut self) -> Result<(), Error> {
        // Keep the test's restore failure flag once set.
        if self.health.load(Ordering::Acquire) != 3 {
            self.health.store(0, Ordering::Release);
        }
        Ok(())
    }

    fn restore_open_project(&mut self, snapshot: &Value) -> Result<(), Error> {
        if self.health.load(Ordering::Acquire) == 3 {
            return Err(Error {
                code: ErrorCode::LoadFailed,
                message: "graph refused".into(),
                cycle_path: vec![],
            });
        }
        self.restored.try_send(snapshot.clone()).unwrap();
        Ok(())
    }
}

#[test]
fn engine_health_events_gate_edits_and_restart_restores_the_same_revision() {
    let health = Arc::new(AtomicU64::new(0));
    let (restored, snapshot) = mpsc::sync_channel(1);
    let server = Server::start(
        HealthEngine {
            health: health.clone(),
            restored,
        },
        Capabilities::full(),
    );
    let socket = &server.socket;
    let status = request(socket, "status", "engine.status", json!({}))
        .result
        .unwrap();
    assert_eq!(
        status,
        json!({"status":"running","sampleRate":48000,"blockSize":256,"deviceName":"Fixture"})
    );
    let (_, stream) = subscribe(
        socket,
        &tool_request(
            "watch".into(),
            "events.subscribe".into(),
            json!({"kinds":["engine"]}),
            None,
        ),
    )
    .unwrap();
    let mut stream = stream.unwrap();
    let created = request(
        socket,
        "add",
        "track.create",
        json!({"trackId":TRACK,"name":"Before error"}),
    );
    assert_eq!(created.status, Status::Applied);
    health.store(1, Ordering::Release);
    let degraded = stream.read_event().unwrap().unwrap();
    assert_eq!(degraded.kind, EventKind::Engine);
    assert_eq!(degraded.payload["status"], "degraded");

    let failed = request(
        socket,
        "fail",
        "track.set",
        json!({"trackId":TRACK,"gainDb":-7}),
    );
    assert_eq!(failed.error.unwrap().code, ErrorCode::EngineUnavailable);
    let event = stream.read_event().unwrap().unwrap();
    assert_eq!(event.revision, created.revision);
    assert_eq!(event.payload["reason"], "device lost");
    let blocked = request(
        socket,
        "blocked",
        "track.create",
        json!({"trackId":OTHER,"name":"Blocked"}),
    );
    assert_eq!(blocked.error.unwrap().code, ErrorCode::EngineUnavailable);
    assert_eq!(blocked.revision, created.revision);
    let read = request(socket, "get", "project.get", json!({}))
        .result
        .unwrap();
    assert_eq!(read["tracks"][TRACK]["name"], "Before error");
    assert!(read["tracks"].get(OTHER).is_none());
    assert_eq!(
        request(socket, "save", "project.save", json!({"path":"Song.json"})).status,
        Status::Applied
    );

    let reloaded = request(socket, "restart", "engine.restart", json!({}));
    assert_eq!(reloaded.status, Status::Applied);
    assert_eq!(reloaded.revision, created.revision);
    assert_eq!(
        snapshot.try_recv().unwrap()["tracks"][TRACK]["name"],
        "Before error"
    );
    assert_eq!(
        stream.read_event().unwrap().unwrap().payload["status"],
        "running"
    );

    health.store(3, Ordering::Release);
    let refused = request(socket, "bad-restart", "engine.restart", json!({}));
    assert_eq!(refused.error.unwrap().code, ErrorCode::LoadFailed);
    let event = stream.read_event().unwrap().unwrap();
    assert_eq!(event.payload["status"], "failed");
    assert!(
        event.payload["reason"]
            .as_str()
            .unwrap()
            .contains("graph refused")
    );
    thread::sleep(Duration::from_millis(150));
    let refused = request(socket, "still-blocked", "transport.play", json!({}));
    assert_eq!(refused.error.unwrap().code, ErrorCode::EngineUnavailable);
    assert_eq!(refused.revision, created.revision);
}
