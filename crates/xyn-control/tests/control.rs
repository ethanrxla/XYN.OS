use std::cell::RefCell;
use std::fs;
use std::io::{self, BufReader, Cursor, Write};
use std::os::unix::{fs::PermissionsExt, net::UnixStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use serde_json::{Value, json};
use xyn_control::{EngineControl, Session, mcp, unix};
use xyn_protocol::{
    Command, Error, ErrorCode, MAX_MESSAGE_BYTES, PluginInstance, PluginParameter, ROUTES,
    Response, Status, tool_request,
};

const DRUMS: &str = "5f845e90-2f87-4832-89ca-373045cfee01";
const BASS: &str = "5f845e90-2f87-4832-89ca-373045cfee02";
const SNARE: &str = "5f845e90-2f87-4832-89ca-373045cfee03";
const BASS_FX: &str = "5f845e90-2f87-4832-89ca-373045cfee04";
const ROUTE_A: &str = "5f845e90-2f87-4832-89ca-373045cfee05";
const ROUTE_B: &str = "5f845e90-2f87-4832-89ca-373045cfee06";
const ROUTE_C: &str = "5f845e90-2f87-4832-89ca-373045cfee07";

#[derive(Debug, Default)]
struct MockEngine {
    applied: Rc<RefCell<Vec<Command>>>,
    reject_restore: bool,
}

impl EngineControl for MockEngine {
    fn apply(&mut self, command: &Command) -> Result<(), Error> {
        if matches!(command, Command::FxSetParam(args) if args.parameter_id == "engine-busy") {
            return Err(Error {
                code: ErrorCode::RtBusy,
                message: "queue full".into(),
            });
        }
        self.applied.borrow_mut().push(command.clone());
        Ok(())
    }

    fn restore_project(&mut self, commands: &[Command]) -> Result<(), Error> {
        if self.reject_restore {
            return Err(Error {
                code: ErrorCode::LoadFailed,
                message: "engine rejected checkpoint".into(),
            });
        }
        *self.applied.borrow_mut() = commands.to_vec();
        Ok(())
    }

    fn plugin_parameters(&mut self, _: &PluginInstance) -> Result<Vec<PluginParameter>, Error> {
        Ok(vec![PluginParameter {
            parameter_id: "dust".into(),
            name: "Dust".into(),
        }])
    }
}

fn invoke(session: &mut Session<MockEngine>, id: &str, route: &str, args: Value) -> Response {
    session.dispatch(tool_request(id.into(), route.into(), args, None))
}

fn applied(response: Response, revision: u64) {
    assert_eq!(response.status, Status::Applied, "{response:?}");
    assert_eq!(response.revision, revision);
}

fn failed(response: Response, code: ErrorCode, revision: u64) {
    assert_eq!(response.status, Status::Failed, "{response:?}");
    assert_eq!(response.revision, revision);
    assert_eq!(response.error.unwrap().code, code);
}

#[test]
fn creates_arms_and_routes_independent_plugin_instances() {
    let mock = MockEngine::default();
    let observed = mock.applied.clone();
    let mut session = Session::new(mock);
    applied(
        invoke(
            &mut session,
            "1",
            "track.create",
            json!({"trackId": DRUMS, "name": "Dusty snare"}),
        ),
        1,
    );
    applied(
        invoke(
            &mut session,
            "2",
            "track.create",
            json!({"trackId": BASS, "name": "Bass"}),
        ),
        2,
    );
    applied(
        invoke(
            &mut session,
            "3",
            "track.set",
            json!({"trackId": DRUMS, "arm": true, "gainDb": -6.0}),
        ),
        3,
    );
    applied(
        invoke(
            &mut session,
            "4",
            "fx.add",
            json!({"trackId": DRUMS, "instanceId": SNARE, "pluginId": "rxla:dust"}),
        ),
        4,
    );
    applied(
        invoke(
            &mut session,
            "5",
            "fx.add",
            json!({"trackId": BASS, "instanceId": BASS_FX, "pluginId": "rxla:dust"}),
        ),
        5,
    );
    failed(
        invoke(
            &mut session,
            "6",
            "fx.add",
            json!({"trackId": BASS, "instanceId": SNARE, "pluginId": "rxla:dust"}),
        ),
        ErrorCode::InvalidArgument,
        5,
    );
    applied(
        invoke(
            &mut session,
            "7",
            "fx.setParam",
            json!({"trackId": DRUMS, "instanceId": SNARE, "parameterId": "dust", "value": 0.75}),
        ),
        6,
    );
    failed(
        invoke(
            &mut session,
            "8",
            "fx.setParam",
            json!({"trackId": BASS, "instanceId": SNARE, "parameterId": "dust", "value": 0.5}),
        ),
        ErrorCode::NotFound,
        6,
    );
    failed(
        invoke(
            &mut session,
            "9",
            "fx.setParam",
            json!({"trackId": DRUMS, "instanceId": SNARE, "parameterId": "engine-busy", "value": 0.5}),
        ),
        ErrorCode::RtBusy,
        6,
    );
    applied(
        invoke(
            &mut session,
            "10",
            "route.connect",
            json!({
                "routeId": ROUTE_A,
                "source": {"kind": "device", "deviceId": "usb-interface", "channel": 0},
                "destination": {"kind": "plugin", "trackId": DRUMS, "instanceId": SNARE, "bus": 0, "channel": 0}
            }),
        ),
        7,
    );
    applied(
        invoke(
            &mut session,
            "11",
            "route.connect",
            json!({
                "routeId": ROUTE_B,
                "source": {"kind": "device", "deviceId": "usb-interface", "channel": 1},
                "destination": {"kind": "plugin", "trackId": DRUMS, "instanceId": SNARE, "bus": 1, "channel": 0}
            }),
        ),
        8,
    );
    applied(
        invoke(
            &mut session,
            "12",
            "route.connect",
            json!({
                "routeId": ROUTE_C,
                "source": {"kind": "track", "trackId": DRUMS, "channel": 0},
                "destination": {"kind": "sidechain", "trackId": BASS, "instanceId": BASS_FX, "bus": 0, "channel": 0}
            }),
        ),
        9,
    );
    failed(
        invoke(
            &mut session,
            "13",
            "route.connect",
            json!({
                "routeId": "5f845e90-2f87-4832-89ca-373045cfee08",
                "source": {"kind": "track", "trackId": BASS, "channel": 0},
                "destination": {"kind": "track", "trackId": DRUMS, "channel": 0}
            }),
        ),
        ErrorCode::InvalidArgument,
        9,
    );
    applied(
        invoke(
            &mut session,
            "14",
            "route.disconnect",
            json!({"routeId": ROUTE_A}),
        ),
        10,
    );
    let snapshot = invoke(&mut session, "15", "project.get", json!({}));
    assert_eq!(snapshot.status, Status::Applied);
    assert_eq!(snapshot.revision, 10);
    let snapshot = snapshot.result.unwrap();
    assert_eq!(snapshot["tracks"][DRUMS]["armed"], true);
    assert_eq!(snapshot["tracks"][DRUMS]["gainDb"], -6.0);
    assert_eq!(
        snapshot["tracks"][DRUMS]["effects"][SNARE]["parameters"],
        json!({"dust": 0.75})
    );
    assert_eq!(
        snapshot["tracks"][BASS]["effects"][BASS_FX]["parameters"],
        json!({})
    );
    assert_eq!(snapshot["routes"].as_object().unwrap().len(), 2);
    assert_eq!(
        snapshot["routes"][ROUTE_C]["destination"]["kind"],
        "sidechain"
    );
    let parameters = invoke(
        &mut session,
        "16",
        "fx.parameters",
        json!({"trackId": DRUMS, "instanceId": SNARE}),
    );
    assert_eq!(parameters.status, Status::Applied);
    assert_eq!(parameters.revision, 10);
    assert_eq!(
        parameters.result.unwrap(),
        json!([{"parameterId": "dust", "name": "Dust"}])
    );
    failed(
        invoke(
            &mut session,
            "17",
            "fx.parameters",
            json!({"trackId": BASS, "instanceId": SNARE}),
        ),
        ErrorCode::NotFound,
        10,
    );
    assert_eq!(observed.borrow().len(), 10);
}

#[test]
fn rejects_stale_revisions_and_replays_a_mutation_only_once() {
    let mut session = Session::new(MockEngine::default());
    let request = tool_request(
        "stable".into(),
        "track.create".into(),
        json!({"trackId": DRUMS, "name": "Drums"}),
        Some(0),
    );
    let first = session.dispatch(request.clone());
    assert_eq!(first.status, Status::Applied);
    assert_eq!(session.dispatch(request.clone()), first);
    let changed = xyn_protocol::Request {
        args: json!({"trackId": BASS, "name": "Bass"}),
        ..request
    };
    failed(
        session.dispatch(changed.clone()),
        ErrorCode::InvalidArgument,
        1,
    );
    failed(
        session.dispatch(xyn_protocol::Request {
            request_id: "different".into(),
            ..changed
        }),
        ErrorCode::RevisionConflict,
        1,
    );
    failed(
        invoke(
            &mut session,
            "bad",
            "track.set",
            json!({"trackId": DRUMS, "extra": true}),
        ),
        ErrorCode::InvalidArgument,
        1,
    );
    failed(
        invoke(&mut session, "unsupported", "track.clone", json!({})),
        ErrorCode::Unsupported,
        1,
    );
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        Self(std::env::temp_dir().join(format!(
            "xyn-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )))
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn unix_socket_is_private_and_rejects_oversized_header() {
    let directory = TestDirectory::new();
    fs::create_dir(&directory.0).unwrap();
    fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        unix::LocalListener::bind(&directory.0).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o700)).unwrap();
    let listener = unix::LocalListener::bind(&directory.0).unwrap();
    let path = listener.path().to_owned();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(unix::LocalListener::bind(&directory.0).is_err());
    let mut client = UnixStream::connect(&path).unwrap();
    client
        .write_all(&(MAX_MESSAGE_BYTES as u32 + 1).to_be_bytes())
        .unwrap();
    let result = unix::serve_client(
        listener.accept().unwrap(),
        &mut Session::new(MockEngine::default()),
    );
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    drop(listener);
    assert!(!path.exists());
}

#[test]
fn mcp_initializes_lists_and_calls_the_live_unix_service() {
    let directory = TestDirectory::new();
    let listener = unix::LocalListener::bind(&directory.0).unwrap();
    let socket = listener.path().to_owned();
    let server = thread::spawn(move || {
        let mut session = Session::new(MockEngine::default());
        for _ in 0..2 {
            unix::serve_client(listener.accept().unwrap(), &mut session).unwrap();
        }
    });
    let messages = [
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"xyn_track_create","arguments":{"trackId":DRUMS,"name":"Dusty snare","expectedRevision":0}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"xyn_project_get"}}),
    ];
    let data = messages
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    let mut output = Vec::new();
    mcp::serve(&socket, BufReader::new(Cursor::new(data)), &mut output).unwrap();
    server.join().unwrap();
    let output = String::from_utf8(output).unwrap();
    let replies = output
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(
        replies[1]["result"]["tools"].as_array().unwrap().len(),
        ROUTES.len()
    );
    assert_eq!(replies[2]["result"]["isError"], false);
    assert_eq!(replies[2]["result"]["structuredContent"]["revision"], 1);
    assert_eq!(
        replies[3]["result"]["structuredContent"]["result"]["tracks"][DRUMS]["name"],
        "Dusty snare"
    );
}

#[test]
fn edits_effect_chain_order_and_preserves_connected_instances() {
    let mock = MockEngine::default();
    let observed = mock.applied.clone();
    let mut session = Session::new(mock);
    let mut request = 0;
    let mut call = |route, args| {
        request += 1;
        invoke(&mut session, &request.to_string(), route, args)
    };
    applied(
        call("track.create", json!({"trackId": DRUMS, "name": "Drums"})),
        1,
    );
    applied(
        call(
            "fx.add",
            json!({"trackId": DRUMS, "instanceId": SNARE, "pluginId": "rxla:dust"}),
        ),
        2,
    );
    failed(
        call(
            "fx.add",
            json!({"trackId": DRUMS, "instanceId": BASS_FX, "pluginId": "rxla:eq", "slot": 2}),
        ),
        ErrorCode::InvalidArgument,
        2,
    );
    applied(
        call(
            "fx.add",
            json!({"trackId": DRUMS, "instanceId": BASS_FX, "pluginId": "rxla:eq", "slot": 0}),
        ),
        3,
    );
    let snapshot = call("project.get", json!({})).result.unwrap();
    assert_eq!(
        snapshot["tracks"][DRUMS]["effectChain"],
        json!([BASS_FX, SNARE])
    );

    failed(
        call(
            "fx.move",
            json!({"trackId": DRUMS, "instanceId": SNARE, "slot": 2}),
        ),
        ErrorCode::InvalidArgument,
        3,
    );
    applied(
        call(
            "fx.move",
            json!({"trackId": DRUMS, "instanceId": BASS_FX, "slot": 1}),
        ),
        4,
    );
    applied(
        call(
            "fx.bypass",
            json!({"trackId": DRUMS, "instanceId": SNARE, "bypass": true}),
        ),
        5,
    );
    let snapshot = call("project.get", json!({})).result.unwrap();
    assert_eq!(
        snapshot["tracks"][DRUMS]["effectChain"],
        json!([SNARE, BASS_FX])
    );
    assert_eq!(snapshot["tracks"][DRUMS]["effects"][SNARE]["bypass"], true);

    applied(
        call(
            "route.connect",
            json!({
                "routeId": ROUTE_A,
                "source": {"kind": "device", "deviceId": "usb-interface", "channel": 0},
                "destination": {"kind": "sidechain", "trackId": DRUMS, "instanceId": SNARE, "bus": 0, "channel": 0}
            }),
        ),
        6,
    );
    failed(
        call("fx.remove", json!({"trackId": DRUMS, "instanceId": SNARE})),
        ErrorCode::InvalidArgument,
        6,
    );
    applied(call("route.disconnect", json!({"routeId": ROUTE_A})), 7);
    applied(
        call("fx.remove", json!({"trackId": DRUMS, "instanceId": SNARE})),
        8,
    );
    let snapshot = call("project.get", json!({})).result.unwrap();
    assert_eq!(snapshot["tracks"][DRUMS]["effectChain"], json!([BASS_FX]));
    assert!(snapshot["tracks"][DRUMS]["effects"].get(SNARE).is_none());
    assert_eq!(observed.borrow().len(), 8);
}

#[test]
fn replays_committed_edits_and_resets_expired_or_restarted_cursors() {
    let mut session = Session::new(MockEngine::default());
    let snapshot = invoke(&mut session, "snapshot", "project.get", json!({}));
    let cursor = json!({"sessionId": snapshot.result.unwrap()["sessionId"], "afterRevision": 0});
    let create = tool_request(
        "create".into(),
        "track.create".into(),
        json!({"trackId": DRUMS, "name": "Drums"}),
        Some(0),
    );
    applied(session.dispatch(create.clone()), 1);
    applied(session.dispatch(create), 1);
    failed(
        invoke(&mut session, "bad", "track.set", json!({"trackId": DRUMS})),
        ErrorCode::InvalidArgument,
        1,
    );
    let replay = invoke(&mut session, "catch-up", "events.since", cursor.clone());
    assert_eq!(replay.revision, 1);
    let replay = replay.result.unwrap();
    assert_eq!(replay["resetRequired"], false);
    assert_eq!(
        replay["events"],
        json!([{"revision": 1, "requestId": "create", "command": "track.create", "args": {"trackId": DRUMS, "name": "Drums"}}])
    );

    for index in 0..64 {
        applied(
            invoke(
                &mut session,
                &format!("arm-{index}"),
                "track.set",
                json!({"trackId": DRUMS, "arm": index % 2 == 0}),
            ),
            index + 2,
        );
    }
    let expired = invoke(&mut session, "expired", "events.since", cursor.clone())
        .result
        .unwrap();
    assert_eq!(expired["resetRequired"], true);
    assert_eq!(expired["events"], json!([]));
    let retained = invoke(
        &mut session,
        "retained",
        "events.since",
        json!({"sessionId": cursor["sessionId"], "afterRevision": 1}),
    )
    .result
    .unwrap();
    assert_eq!(retained["resetRequired"], false);
    assert_eq!(retained["events"].as_array().unwrap().len(), 64);
    assert_eq!(retained["events"][0]["revision"], 2);

    let mut restarted = Session::new(MockEngine::default());
    let reset = invoke(&mut restarted, "restart", "events.since", cursor)
        .result
        .unwrap();
    assert_eq!(reset["resetRequired"], true);
}

#[test]
fn track_removal_requires_disconnecting_routes_and_replays_the_removal() {
    let mut session = Session::new(MockEngine::default());
    applied(
        invoke(
            &mut session,
            "add",
            "track.create",
            json!({"trackId": DRUMS, "name": "Drums"}),
        ),
        1,
    );
    applied(
        invoke(
            &mut session,
            "route",
            "route.connect",
            json!({
                "routeId": ROUTE_A,
                "source": {"kind":"device", "deviceId":"usb-interface","channel":0},
                "destination": {"kind":"track", "trackId":DRUMS,"channel":0}
            }),
        ),
        2,
    );
    failed(
        invoke(
            &mut session,
            "remove-routed",
            "track.remove",
            json!({"trackId": DRUMS}),
        ),
        ErrorCode::InvalidArgument,
        2,
    );
    applied(
        invoke(
            &mut session,
            "disconnect",
            "route.disconnect",
            json!({"routeId": ROUTE_A}),
        ),
        3,
    );
    applied(
        invoke(
            &mut session,
            "remove",
            "track.remove",
            json!({"trackId": DRUMS}),
        ),
        4,
    );
    let snapshot = invoke(&mut session, "snapshot", "project.get", json!({}))
        .result
        .unwrap();
    assert_eq!(snapshot["tracks"], json!({}));
    let events = invoke(
        &mut session,
        "events",
        "events.since",
        json!({"sessionId": snapshot["sessionId"], "afterRevision": 3}),
    )
    .result
    .unwrap();
    assert_eq!(events["events"][0]["command"], "track.remove");
}

#[test]
fn checkpoints_roundtrip_and_failed_restore_preserves_the_active_project() {
    let directory = TestDirectory::new();
    fs::create_dir(&directory.0).unwrap();
    let path = directory.0.join("project.json");
    let mock = MockEngine::default();
    let applied_commands = mock.applied.clone();
    let mut session = Session::new(mock).with_project_file(path.clone()).unwrap();

    applied(
        invoke(
            &mut session,
            "create",
            "track.create",
            json!({"trackId": DRUMS, "name": "Drums"}),
        ),
        1,
    );
    applied(
        invoke(
            &mut session,
            "fx",
            "fx.add",
            json!({"trackId": DRUMS, "instanceId": SNARE, "pluginId": "rxla:dust"}),
        ),
        2,
    );
    applied(
        invoke(
            &mut session,
            "bypass",
            "fx.bypass",
            json!({"trackId": DRUMS, "instanceId": SNARE, "bypass": true}),
        ),
        3,
    );
    applied(
        invoke(
            &mut session,
            "connect",
            "route.connect",
            json!({
                "routeId": ROUTE_A,
                "source": {"kind": "device", "deviceId": "iface", "channel": 0},
                "destination": {"kind":"sidechain", "trackId":DRUMS, "instanceId":SNARE, "bus":0, "channel":0}
            }),
        ),
        4,
    );
    let before = invoke(&mut session, "before", "project.get", json!({}))
        .result
        .unwrap();
    failed(
        invoke(
            &mut session,
            "path",
            "project.save",
            json!({"path": "/tmp/other"}),
        ),
        ErrorCode::InvalidArgument,
        4,
    );
    applied(invoke(&mut session, "save", "project.save", json!({})), 4);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let saved = fs::read(&path).unwrap();
    applied(
        invoke(
            &mut session,
            "add-bass",
            "track.create",
            json!({"trackId": BASS, "name": "Bass"}),
        ),
        5,
    );
    applied(invoke(&mut session, "save", "project.save", json!({})), 4);
    assert_eq!(fs::read(&path).unwrap(), saved);
    applied(invoke(&mut session, "load", "project.open", json!({})), 6);
    let after = invoke(&mut session, "after", "project.get", json!({}))
        .result
        .unwrap();
    assert_eq!(after["tracks"], before["tracks"]);
    assert_eq!(after["routes"], before["routes"]);
    assert_ne!(after["sessionId"], before["sessionId"]);
    assert!(matches!(
        applied_commands.borrow().last().unwrap(),
        Command::RouteConnect(_)
    ));
    let replay = invoke(
        &mut session,
        "replay",
        "events.since",
        json!({"sessionId": before["sessionId"],"afterRevision":4}),
    )
    .result
    .unwrap();
    assert_eq!(replay["resetRequired"], true);

    let mock = MockEngine {
        reject_restore: true,
        ..MockEngine::default()
    };
    let mut rejecting = Session::new(mock).with_project_file(path.clone()).unwrap();
    applied(
        invoke(
            &mut rejecting,
            "bass",
            "track.create",
            json!({"trackId": BASS, "name": "Bass"}),
        ),
        1,
    );
    failed(
        invoke(&mut rejecting, "reject", "project.open", json!({})),
        ErrorCode::LoadFailed,
        1,
    );
    let still_active = invoke(&mut rejecting, "current", "project.get", json!({}))
        .result
        .unwrap();
    assert_eq!(still_active["tracks"][BASS]["name"], "Bass");
    assert!(still_active["tracks"].get(DRUMS).is_none());

    let mut invalid: Value = serde_json::from_slice(&saved).unwrap();
    invalid["project"]["tracks"][DRUMS]["effectChain"] = json!([]);
    fs::write(&path, invalid.to_string()).unwrap();
    failed(
        invoke(&mut session, "invalid", "project.open", json!({})),
        ErrorCode::InvalidArgument,
        6,
    );
    assert_eq!(
        invoke(&mut session, "unchanged", "project.get", json!({}))
            .result
            .unwrap(),
        after
    );
    fs::remove_file(path).unwrap();
}
