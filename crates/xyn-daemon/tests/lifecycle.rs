use std::{
    env, fs, io,
    os::unix::net::{UnixDatagram, UnixStream},
    path::{Path, PathBuf},
    process::{Child, Command as Process, ExitStatus, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use rustix::process::{Pid, Signal, kill_process};
use serde_json::{Value, json};
use xyn_control::{
    EngineControl,
    unix::{LocalListener, call, subscribe},
};
use xyn_daemon::{DaemonConfig, run};
use xyn_protocol::{Command, Error, EventKind, Response, Status, tool_request};

const TRACK: &str = "00000000-0000-4000-8000-000000000001";
const EXTRA: &str = "00000000-0000-4000-8000-000000000002";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = env::temp_dir().join(format!(
            "xynd-life-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("xyn/control.sock")
    }

    fn projects(&self) -> PathBuf {
        self.0.join("projects")
    }

    fn binary(&self) -> Process {
        let mut command = Process::new(env!("CARGO_BIN_EXE_xynd"));
        command
            .env("XDG_RUNTIME_DIR", &self.0)
            .arg("--projects")
            .arg(self.projects())
            .env_remove("NOTIFY_SOCKET")
            .env_remove("WATCHDOG_USEC")
            .env_remove("WATCHDOG_PID");
        command
    }

    fn start(&self, mut process: Process) -> DaemonChild {
        let mut service = DaemonChild(process.spawn().unwrap());
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            match UnixStream::connect(self.socket()) {
                Ok(_) => return service,
                Err(err)
                    if matches!(
                        err.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) => {}
                Err(err) => panic!("could not connect to daemon: {err}"),
            }
            assert!(
                service.0.try_wait().unwrap().is_none(),
                "daemon stopped before bind"
            );
            assert!(Instant::now() < until, "daemon did not bind");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn start_paused_engine(&self) -> DaemonChild {
        let mut process = Process::new(env::current_exe().unwrap());
        process
            .args(["--ignored", "--exact", "paused_daemon_process"])
            .env("XYND_TEST_ROOT", &self.0)
            .env_remove("NOTIFY_SOCKET")
            .stdout(Stdio::null());
        self.start(process)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct DaemonChild(Child);

impl DaemonChild {
    fn stop(&mut self, signal: Signal) -> ExitStatus {
        self.signal(signal);
        self.wait_for_exit()
    }

    fn signal(&self, signal: Signal) {
        kill_process(Pid::from_raw(self.0.id() as i32).unwrap(), signal).unwrap();
    }

    fn wait_for_exit(&mut self) -> ExitStatus {
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            if let Some(result) = self.0.try_wait().unwrap() {
                return result;
            }
            assert!(Instant::now() < until, "daemon did not stop");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

fn wait_until(description: &str, ready: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(2);
    while !ready() {
        assert!(
            Instant::now() < until,
            "timed out waiting for {description}"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

impl Drop for DaemonChild {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn request(path: &Path, id: &str, route: &str, args: Value) -> Response {
    let reply = call(path, &tool_request(id.into(), route.into(), args, None)).unwrap();
    assert_eq!(reply.status, Status::Applied, "{reply:?}");
    reply
}

#[test]
fn term_saves_at_same_revision_and_notifies_before_closing_streams() {
    let fixture = Fixture::new();
    let notify_path = fixture.0.join("notify");
    let notify = UnixDatagram::bind(&notify_path).unwrap();
    notify
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut command = fixture.binary();
    command
        .env("NOTIFY_SOCKET", notify_path)
        .env("WATCHDOG_USEC", "200000");
    let mut child = fixture.start(command);
    let mut frame = [0; 128];
    let mut notice = || {
        let len = notify.recv(&mut frame).unwrap();
        String::from_utf8(frame[..len].to_owned()).unwrap()
    };
    assert_eq!(notice(), "READY=1");
    assert_eq!(notice(), "WATCHDOG=1");

    let socket = fixture.socket();
    request(&socket, "save", "project.save", json!({"path":"Song.json"}));
    request(
        &socket,
        "create",
        "track.create",
        json!({"trackId":TRACK,"name":"Before stop"}),
    );
    let revision = request(&socket, "play", "transport.play", json!({})).revision;
    let (ack, reader) = subscribe(
        &socket,
        &tool_request(
            "events".into(),
            "events.subscribe".into(),
            json!({"kinds":["model"]}),
            None,
        ),
    )
    .unwrap();
    assert_eq!(ack.revision, revision);
    let mut reader = reader.unwrap();
    assert!(child.stop(Signal::TERM).success());
    let shutdown = reader.read_event().unwrap().unwrap();
    assert_eq!(shutdown.kind, EventKind::Shutdown);
    assert_eq!(shutdown.revision, revision);
    assert!(reader.read_event().unwrap().is_none());
    loop {
        let event = notice();
        if event == "STOPPING=1" {
            break;
        }
        assert_eq!(event, "WATCHDOG=1");
    }
    assert!(!socket.exists());
    let checkpoint: Value =
        serde_json::from_slice(&fs::read(fixture.projects().join("Song.json")).unwrap()).unwrap();
    assert_eq!(checkpoint["revision"], revision);
    assert_eq!(
        checkpoint["project"]["tracks"][TRACK]["name"],
        "Before stop"
    );
    assert_eq!(
        fs::metadata(fixture.projects().join(".xyn-journals/Song.json"))
            .unwrap()
            .len(),
        0
    );
    let mut restarted = fixture.start(fixture.binary());
    let reopened = request(&socket, "get", "project.get", json!({}));
    assert_eq!(reopened.revision, revision);
    assert_eq!(
        reopened.result.unwrap()["tracks"][TRACK]["name"],
        "Before stop"
    );
    assert!(restarted.stop(Signal::INT).success());
}

#[test]
fn second_daemon_cannot_take_the_journal_writer_lock() {
    let fixture = Fixture::new();
    let mut child = fixture.start(fixture.binary());
    let alternate_runtime = fixture.0.join("other-runtime");
    fs::create_dir(&alternate_runtime).unwrap();
    let other = fixture
        .binary()
        .env("XDG_RUNTIME_DIR", &alternate_runtime)
        .output()
        .unwrap();
    assert_eq!(other.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&other.stderr).contains("already running: journal writer lock")
    );
    assert!(!alternate_runtime.join("xyn/control.sock").exists());
    assert_eq!(
        request(&fixture.socket(), "still-running", "project.get", json!({})).revision,
        0
    );
    assert!(child.stop(Signal::TERM).success());
}

#[test]
fn startup_preserves_a_live_listener_and_refuses_to_replace_a_regular_file() {
    let fixture = Fixture::new();
    let endpoint = LocalListener::bind(&fixture.0.join("xyn")).unwrap();
    let output = fixture.binary().output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("already running"));
    assert!(fixture.socket().exists());
    // The successful connection remains queued on the existing listener.
    endpoint.set_nonblocking(true).unwrap();
    endpoint.accept().unwrap();
    drop(endpoint);

    fs::write(fixture.socket(), b"keep this file").unwrap();
    let output = fixture.binary().output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("refusing to replace"));
    assert_eq!(fs::read(fixture.socket()).unwrap(), b"keep this file");
}

struct PauseTransaction(PathBuf);

impl EngineControl for PauseTransaction {
    fn apply(&mut self, _: &Command) -> Result<(), Error> {
        Ok(())
    }

    fn apply_transaction(&mut self, _: &[Command]) -> Result<(), (Option<usize>, Error)> {
        // Let the parent signal while the request is in flight and decide
        // whether this process ever acknowledges the transaction.
        fs::write(self.0.join("entered"), b"entered").unwrap();
        while !self.0.join("release").exists() {
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }
}

#[test]
#[ignore = "subprocess entry point for lifecycle fixtures"]
fn paused_daemon_process() {
    let Some(root) = env::var_os("XYND_TEST_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    run(
        PauseTransaction(root.clone()),
        DaemonConfig::new(root.join("xyn"), root.join("projects")).unwrap(),
    )
    .unwrap();
}

#[test]
fn sigkill_during_transaction_recovers_previous_ack_and_stale_socket() {
    let fixture = Fixture::new();
    let mut crashed = fixture.start_paused_engine();
    let socket = fixture.socket();
    request(&socket, "save", "project.save", json!({"path":"Song.json"}));
    let last = request(
        &socket,
        "ack",
        "track.create",
        json!({"trackId":TRACK,"name":"Committed"}),
    );
    let crash_socket = socket.clone();
    let caller = thread::spawn(move || {
        let mut edit = tool_request(
            "crash".into(),
            "project.transaction".into(),
            json!({"commands":[
                {"command":"track.set","args":{"trackId":TRACK,"gainDb":-9}},
                {"command":"track.create","args":{"trackId":EXTRA,"name":"Uncommitted"}}
            ]}),
            Some(last.revision),
        );
        edit.transaction_id = Some("crash-tx".into());
        call(&crash_socket, &edit)
    });
    wait_until("engine to enter the transaction", || {
        fixture.0.join("entered").exists()
    });
    crashed.0.kill().unwrap();
    assert!(!crashed.0.wait().unwrap().success());
    assert!(caller.join().unwrap().is_err());
    assert!(socket.exists(), "SIGKILL should leave a socket inode");

    let mut restarted = fixture.start(fixture.binary());
    let recovered = request(&socket, "get", "project.get", json!({}));
    assert_eq!(recovered.revision, last.revision);
    let tracks = &recovered.result.unwrap()["tracks"];
    assert_eq!(tracks[TRACK]["name"], "Committed");
    assert_eq!(tracks[TRACK]["gainDb"], 0.0);
    assert!(tracks.get(EXTRA).is_none());
    assert!(restarted.stop(Signal::TERM).success());
}

#[test]
fn term_stops_accepting_and_finishes_the_edit_in_flight() {
    let fixture = Fixture::new();
    let mut child = fixture.start_paused_engine();
    let socket = fixture.socket();
    request(&socket, "save", "project.save", json!({"path":"Song.json"}));
    let caller = thread::spawn(move || {
        let mut edit = tool_request(
            "editing".into(),
            "project.transaction".into(),
            json!({"commands":[
                {"command":"track.create","args":{"trackId":TRACK,"name":"In flight"}}
            ]}),
            None,
        );
        edit.transaction_id = Some("stop-tx".into());
        let response = call(&socket, &edit).unwrap();
        assert_eq!(response.status, Status::Applied, "{response:?}");
        response
    });
    wait_until("engine to enter the transaction", || {
        fixture.0.join("entered").exists()
    });
    child.signal(Signal::TERM);
    wait_until("listener to close", || !fixture.socket().exists());
    fs::write(fixture.0.join("release"), b"").unwrap();
    let applied = caller.join().unwrap();
    assert!(child.wait_for_exit().success());
    let mut restarted = fixture.start(fixture.binary());
    let reopened = request(&fixture.socket(), "get", "project.get", json!({}));
    assert_eq!(reopened.revision, applied.revision);
    assert_eq!(
        reopened.result.unwrap()["tracks"][TRACK]["name"],
        "In flight"
    );
    assert!(restarted.stop(Signal::TERM).success());
}
