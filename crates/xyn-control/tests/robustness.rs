use std::collections::HashSet;
use std::io::{BufReader, Cursor, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;

use proptest::prelude::*;
use serde_json::{Value, json};
use xyn_control::{EngineControl, Session, mcp, unix};
use xyn_protocol::{
    Command, Error, ErrorCode, MAX_MESSAGE_BYTES, Request, Response, Status, tool_request,
};

fn id(value: usize) -> String {
    format!("00000000-0000-4000-8000-{value:012}")
}

#[derive(Default)]
struct MockEngine {
    edits: std::rc::Rc<std::cell::Cell<usize>>,
}

impl EngineControl for MockEngine {
    fn apply(&mut self, _: &Command) -> Result<(), Error> {
        self.edits.set(self.edits.get() + 1);
        Ok(())
    }

    fn apply_transaction(&mut self, commands: &[Command]) -> Result<(), (Option<usize>, Error)> {
        if let Some(index) = commands.iter().position(
            |command| matches!(command, Command::TrackSet(args) if args.gain_db == Some(-42.0)),
        ) {
            return Err((
                Some(index),
                Error {
                    code: ErrorCode::RtBusy,
                    message: "mock refused edit".into(),
                    cycle_path: Vec::new(),
                },
            ));
        }
        self.edits.set(self.edits.get() + commands.len());
        Ok(())
    }

    fn restore_project(&mut self, _: &Value) -> Result<(), Error> {
        Ok(())
    }
}

fn request(id: impl Into<String>, command: &str, args: Value) -> Request {
    tool_request(id.into(), command.into(), args, None)
}

fn snapshot(session: &mut Session<MockEngine>) -> (u64, Value) {
    let response = session.dispatch(request("snapshot", "project.get", json!({})));
    (response.revision, response.result.unwrap())
}

fn reaches(routes: &Value, from: &str, target: &str) -> bool {
    let mut seen = HashSet::new();
    let mut pending = vec![from];
    while let Some(track) = pending.pop() {
        if track == target {
            return true;
        }
        if seen.insert(track) {
            for route in routes.as_object().unwrap().values() {
                if route["source"]["trackId"] == track {
                    pending.push(route["destination"]["trackId"].as_str().unwrap());
                }
            }
        }
    }
    false
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, failure_persistence: None, ..ProptestConfig::default() })]
    #[test]
    fn edits_are_atomic_acyclic_monotonic_and_reversible(
        operations in prop::collection::vec((0u8..5, 1usize..4, 1usize..4), 0..=13),
    ) {
        let engine = MockEngine::default();
        let edits = engine.edits.clone();
        let mut session = Session::new(engine);
        let (_, initial) = snapshot(&mut session);
        for track in 1..=3 {
            let response = session.dispatch(request(format!("seed-{track}"), "track.create",
                json!({"trackId":id(track),"name":format!("Track {track}")})));
            prop_assert_eq!(response.status, Status::Applied);
        }
        for (index, (kind, from, to)) in operations.into_iter().enumerate() {
            let (revision, before) = snapshot(&mut session);
            let engine_edits = edits.get();
            let request_id = format!("edit-{index}");
            let route_id = id(10 + index);
            let from = id(from);
            let to = id(to);
            let connection = json!({
                "routeId":route_id, "source":{"kind":"track","trackId":from,"channel":0},
                "destination":{"kind":"track","trackId":to,"channel":0}
            });
            let cycle = reaches(&before["routes"], &to, &from);
            let mut edit = match kind {
                0 => request(request_id, "track.set", json!({"trackId":from,"gainDb":-6})),
                1 => request(request_id, "route.connect", connection),
                2 => {
                    let existing = before["routes"].as_object().unwrap().keys().next()
                        .map_or(route_id.as_str(), String::as_str);
                    request(request_id, "route.disconnect", json!({"routeId":existing}))
                }
                3 => request(request_id, "project.transaction", json!({"commands":[
                    {"command":"track.set","args":{"trackId":from,"arm":true}},
                    {"command":"route.connect","args":connection}
                ]})),
                _ => request(request_id, "project.transaction", json!({"commands":[
                    {"command":"track.set","args":{"trackId":from,"arm":true}},
                    {"command":"track.set","args":{"trackId":to,"gainDb":-42}}
                ]})),
            };
            if edit.command == "project.transaction" {
                edit.transaction_id = Some(format!("tx-{index}"));
            }
            let reply = session.dispatch(edit);
            let (next_revision, after) = snapshot(&mut session);
            if matches!(kind, 1 | 3) && cycle || kind == 4 {
                prop_assert_eq!(reply.status, Status::Failed);
            }
            if reply.status == Status::Applied {
                prop_assert_eq!(next_revision, revision + 1);
                prop_assert_eq!(edits.get(), engine_edits + if kind == 3 { 2 } else { 1 });
                for route in after["routes"].as_object().unwrap().values() {
                    let output = route["source"]["trackId"].as_str().unwrap();
                    let input = route["destination"]["trackId"].as_str().unwrap();
                    prop_assert!(!reaches(&after["routes"], input, output));
                }
            } else {
                prop_assert_eq!(next_revision, revision);
                prop_assert_eq!(after, before);
                prop_assert_eq!(edits.get(), engine_edits);
            }
            prop_assert_eq!(reply.revision, next_revision);
        }
        let (revision, latest) = snapshot(&mut session);
        let depth = latest["undoDepth"].as_u64().unwrap();
        prop_assert_eq!(depth, revision);
        for offset in 0..depth {
            let reply = session.dispatch(request(format!("undo-{offset}"), "project.undo", json!({})));
            prop_assert_eq!(reply.status, Status::Applied);
            prop_assert_eq!(reply.revision, revision + offset + 1);
        }
        let (_, undone) = snapshot(&mut session);
        prop_assert_eq!(undone["undoDepth"].as_u64(), Some(0));
        for key in ["tracks", "routes", "patterns", "clips", "transport"] {
            prop_assert_eq!(&undone[key], &initial[key]);
        }
    }
}

fn native(session: &mut Session<MockEngine>, frame: &[u8]) -> (Response, usize) {
    let (mut client, server) = UnixStream::pair().unwrap();
    // Test clients send oversized headers without buffering oversized bodies.
    client.write_all(frame).unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    unix::serve_client(server, session).unwrap();
    let mut header = [0u8; 4];
    client.read_exact(&mut header).unwrap();
    let size = u32::from_be_bytes(header) as usize;
    assert!(size <= MAX_MESSAGE_BYTES);
    let mut body = vec![0; size];
    client.read_exact(&mut body).unwrap();
    (serde_json::from_slice(&body).unwrap(), size)
}

fn frame(payload: &[u8]) -> Vec<u8> {
    let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(payload);
    frame
}

#[test]
fn native_rejects_malformed_frames_with_bounded_errors_and_recovers() {
    let mut session = Session::new(MockEngine::default());
    let deep = format!(
        r#"{{"apiVersion":1,"requestId":"deep","command":"project.get","args":{}0{}}}"#,
        "[".repeat(160),
        "]".repeat(160)
    );
    let wrong_type = request(
        "wrong-type",
        "transport.seek",
        json!({"tick":"音".repeat(2048)}),
    );
    let unknown = request("unknown", "project.missing", json!({}));
    let valid = frame(&serde_json::to_vec(&request("ok", "project.get", json!({}))).unwrap());
    let cases = [
        (
            ((MAX_MESSAGE_BYTES as u32) + 1).to_be_bytes().to_vec(),
            ErrorCode::ResourceLimit,
        ),
        (vec![0, 0], ErrorCode::InvalidArgument),
        (vec![0, 0, 0, 9, b'{'], ErrorCode::InvalidArgument),
        (frame(b"{"), ErrorCode::InvalidArgument),
        (
            frame(&serde_json::to_vec(&wrong_type).unwrap()),
            ErrorCode::InvalidArgument,
        ),
        (
            frame(&serde_json::to_vec(&unknown).unwrap()),
            ErrorCode::Unsupported,
        ),
        (frame(deep.as_bytes()), ErrorCode::InvalidArgument),
    ];
    for (malformed, code) in cases {
        let (reply, size) = native(&mut session, &malformed);
        assert!(size < 1024, "error size: {size}");
        assert_eq!(reply.status, Status::Failed);
        let error = reply.error.unwrap();
        assert_eq!(error.code, code);
        if malformed == frame(deep.as_bytes()) {
            assert!(error.message.contains("recursion limit"), "{error:?}");
        }
        assert_eq!(reply.revision, 0);
        let (reply, _) = native(&mut session, &valid);
        assert_eq!(reply.status, Status::Applied);
        assert_eq!(reply.revision, 0);
    }
}

#[test]
fn mcp_rejects_malformed_lines_with_bounded_errors_and_recovers() {
    let mut input = String::from(concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":",
        "{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{}}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
    ));
    let deep = format!("{}0{}", "[".repeat(160), "]".repeat(160));
    let long_id = json!({"jsonrpc":"2.0","id":"a".repeat(MAX_MESSAGE_BYTES / 2),"method":"ping"});
    let malformed = [
        ("a".repeat(MAX_MESSAGE_BYTES + 1), -32001),
        ("a".repeat(MAX_MESSAGE_BYTES + 4000), -32001),
        (r#"{"jsonrpc":"2.0","id":2"#.into(), -32700),
        ("@".into(), -32700),
        (json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"xyn_project_get","arguments":7}}).to_string(), -32602),
        (json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"unknown"}}).to_string(), -32602),
        (deep, -32700),
        (long_id.to_string(), -32600),
    ];
    for (line, _) in &malformed {
        input.push_str(line);
        input.push_str("\n{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/list\"}\n");
    }
    // An incomplete last line at EOF must produce a parse error too.
    input.push('{');
    let mut output = Vec::new();
    mcp::serve(
        Path::new("unused.sock"),
        BufReader::new(Cursor::new(input)),
        &mut output,
    )
    .unwrap();
    let output = std::str::from_utf8(&output).unwrap();
    let mut lines = output.lines();
    assert!(lines.next().unwrap().contains("protocolVersion"));
    for (_, code) in malformed {
        let error = lines.next().unwrap();
        assert!(error.len() < 1024, "error size: {}", error.len());
        assert_eq!(
            serde_json::from_str::<Value>(error).unwrap()["error"]["code"],
            code
        );
        let ok: Value = serde_json::from_str(lines.next().unwrap()).unwrap();
        assert_eq!(ok["id"], 7);
        assert!(
            ok["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|tool| tool["name"] == "xyn_project_get")
        );
    }
    assert_eq!(
        serde_json::from_str::<Value>(lines.next().unwrap()).unwrap()["error"]["code"],
        -32700
    );
    assert!(lines.next().is_none());
}
