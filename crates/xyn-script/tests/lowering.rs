use serde_json::{Value, json};
use xyn_control::{EngineControl, Session};
use xyn_protocol::{
    Command, Error, ErrorCode, PluginManifest, Request, Response, Status, TransportCommand,
    TransportState, tool_request,
};
use xyn_script::{Bindings, PluginBinding, lower};

const COMPRESSOR: &str = include_str!("../../xyn-control/tests/manifests/orbit-compressor.json");
const EQ: &str = include_str!("../../xyn-control/tests/manifests/prism-eq.json");
const COMPRESSOR_ID: &str = "fixture:orbit-compressor";
const EQ_ID: &str = "fixture:prism-eq";

#[derive(Debug, Default)]
struct MockEngine {
    transport: TransportState,
}

impl EngineControl for MockEngine {
    fn apply(&mut self, _: &Command) -> Result<(), Error> {
        Ok(())
    }
    fn apply_transaction(&mut self, _: &[Command]) -> Result<(), (Option<usize>, Error)> {
        Ok(())
    }
    fn restore_project(&mut self, _: &Value) -> Result<(), Error> {
        Ok(())
    }
    fn transport(&mut self, action: TransportCommand) -> Result<TransportState, Error> {
        let TransportCommand::SetTempo(bpm) = action else {
            panic!("unexpected transport action");
        };
        self.transport.bpm = bpm;
        Ok(self.transport)
    }
}

fn uuid(number: usize) -> String {
    format!("00000000-0000-4000-8000-{number:012}")
}

fn snapshot(session: &mut Session<MockEngine>) -> Response {
    session.dispatch(tool_request(
        "snapshot".into(),
        "project.get".into(),
        json!({}),
        None,
    ))
}

fn direct(
    session: &mut Session<MockEngine>,
    request: &str,
    command: &str,
    args: Value,
) -> Response {
    session.dispatch(tool_request(request.into(), command.into(), args, None))
}

fn transaction(edits: Vec<Value>, revision: u64) -> Request {
    let mut request = tool_request(
        "direct-batch".into(),
        "project.transaction".into(),
        json!({"commands":edits}),
        Some(revision),
    );
    request.transaction_id = Some("direct-batch".into());
    request
}

fn setup() -> (Session<MockEngine>, Bindings) {
    let mut session = Session::new(MockEngine::default());
    let mut bindings = Bindings {
        default_compressor: Some("comp".into()),
        ..Bindings::default()
    };
    for (slot, number, name) in [(2, 1, "Kick"), (8, 2, "Drum bus")] {
        let reply = direct(
            &mut session,
            &format!("track-{number}"),
            "track.create",
            json!({"trackId":uuid(number),"name":name}),
        );
        assert_eq!(reply.status, Status::Applied);
        bindings.channels.insert(slot, uuid(number));
    }
    for (alias, fixture) in [("comp", COMPRESSOR), ("egg", EQ)] {
        let manifest: PluginManifest = serde_json::from_str(fixture).unwrap();
        session
            .register_plugin_manifest(manifest.clone(), "1.0.0")
            .unwrap();
        bindings.plugins.insert(
            alias.into(),
            PluginBinding {
                plugin_id: manifest.plugin_id.clone(),
                manifest: Some(manifest),
            },
        );
    }
    (session, bindings)
}

fn script(source: &str, snapshot: &Response, bindings: &Bindings, request: &str) -> Request {
    let mut serial = 100..;
    lower(source, snapshot, bindings, request.into(), || {
        uuid(serial.next().unwrap())
    })
    .unwrap()
}

#[test]
fn script_and_direct_control_edits_build_the_same_kick_channel_in_one_undo_record() {
    let (mut session, bindings) = setup();
    let before = snapshot(&mut session);
    let (mut api, _) = setup();
    let text = r#"
ch2 vol -6
ch2 add egg
channel2.fx[1].replace(egg)
channel2.insert(egg)
channel2.fx.remove(2)
channel2.compress(threshold=-24db, ratio=5:1, mix=100%)
channel2.route(mixer[8])
channel3 = channel2.except(comp)
channel4 = channel3
"#;
    let request = script(text, &before, &bindings, "script");
    assert_eq!(request.command, "project.transaction");
    assert_eq!(request.expected_revision, Some(2));
    let applied = session.dispatch(request);
    assert_eq!(applied.status, Status::Applied, "{applied:?}");
    assert_eq!(applied.revision, 3);

    let (kick, bus) = (uuid(1), uuid(2));
    let item = |command, args| json!({"command":command,"args":args});
    let fx_add = |id, plugin| {
        item(
            "fx.add",
            json!({"trackId":kick,"instanceId":uuid(id),"pluginId":plugin}),
        )
    };
    let fx_remove = |id| item("fx.remove", json!({"trackId":kick,"instanceId":uuid(id)}));
    let param = |parameter, value| {
        item(
            "fx.setParam",
            json!({
                "trackId":kick,"instanceId":uuid(103),"parameterId":parameter,"value":value
            }),
        )
    };
    let route = |id, from| {
        item(
            "route.connect",
            json!({
                "routeId":uuid(id),"source":{"kind":"track","trackId":from,"channel":0},
                "destination":{"kind":"track","trackId":bus,"channel":0}
            }),
        )
    };
    let reference = api.dispatch(transaction(vec![
        item("track.set", json!({"trackId":kick,"gainDb":-6})),
        fx_add(100, EQ_ID), fx_remove(100), fx_add(101, EQ_ID), fx_add(102, EQ_ID), fx_remove(102),
        fx_add(103, COMPRESSOR_ID), param("threshold", 0.5), param("ratio", 0.5), param("mix", 1.0),
        route(104, &kick),
        item("track.clone", json!({"sourceTrackId":kick,"newTrackId":uuid(105),
            "instanceIds":{(uuid(101)):uuid(106)},"routeIds":{(uuid(104)):uuid(107)},"exceptInstanceIds":[uuid(103)]})),
        item("track.clone", json!({"sourceTrackId":uuid(105),"newTrackId":uuid(108),
            "instanceIds":{(uuid(106)):uuid(109)},"routeIds":{(uuid(107)):uuid(110)}})),
    ], 2));
    assert_eq!(reference.status, Status::Applied, "{reference:?}");
    let result = snapshot(&mut session).result.unwrap();
    assert_eq!(snapshot(&mut api).result.unwrap(), result);
    assert_eq!(result["undoDepth"], 3);
    assert_eq!(
        direct(&mut session, "undo", "project.undo", json!({})).status,
        Status::Applied
    );
    let undone = snapshot(&mut session).result.unwrap();
    assert_eq!(undone["tracks"], before.result.unwrap()["tracks"]);
    assert_eq!(undone["routes"], json!({}));
}

#[test]
fn scripts_reject_mixed_transport_and_keep_failed_transactions_atomic() {
    let (mut session, bindings) = setup();
    let before = snapshot(&mut session);
    let mixed = lower(
        "ch2 vol -6\nbpm 140",
        &before,
        &bindings,
        "mixed".into(),
        || uuid(100),
    )
    .unwrap_err();
    assert!(mixed.message.contains("submitted alone"));
    assert_eq!(mixed.span.start, 11);
    for source in ["bpm 140", "bpm = 140"] {
        let request = script(source, &before, &bindings, "tempo");
        assert_eq!(request.command, "transport.setTempo");
        assert_eq!(request.args["bpm"], 140.0);
        assert!(request.transaction_id.is_none());
    }
    let invalid = script(
        "ch2 add egg\nchannel2.compress(threshold=5Hz)",
        &before,
        &bindings,
        "invalid",
    );
    let result = session.dispatch(invalid);
    assert_eq!(result.error.unwrap().code, ErrorCode::InvalidArgument);
    assert_eq!(result.revision, before.revision);
    assert_eq!(snapshot(&mut session).result, before.result);
    let tempo = session.dispatch(script("bpm 140", &before, &bindings, "tempo"));
    assert_eq!(tempo.status, Status::Applied);
    assert_eq!(tempo.result.unwrap()["bpm"], 140.0);
    assert_eq!(snapshot(&mut session).result.unwrap()["undoDepth"], 2);
}

#[test]
fn aliases_and_calls_match_and_limits_reject_unavailable_operations() {
    let (mut session, bindings) = setup();
    let before = snapshot(&mut session);
    assert_eq!(
        script("ch2 add egg", &before, &bindings, "edit"),
        script("channel2.fx.add(egg)", &before, &bindings, "edit")
    );
    assert_eq!(
        script("ch2 add egg", &before, &bindings, "edit"),
        script("channel2.insert(egg)", &before, &bindings, "edit")
    );
    for source in [
        "sample(\"/tmp/kick.wav\")",
        "ch2 add \"/tmp/plugin\"",
        "channel2 = channel8",
    ] {
        assert!(lower(source, &before, &bindings, "bad".into(), || uuid(100)).is_err());
    }
    let over_limit = "ch2 vol -6\n".repeat(33);
    assert!(
        lower(&over_limit, &before, &bindings, "limit".into(), || uuid(
            100
        ))
        .unwrap_err()
        .message
        .contains("statement limit")
    );
    let over_commands = "channel2.compress(threshold=-24db, ratio=5:1, mix=100%)\n".repeat(11);
    assert!(
        lower(&over_commands, &before, &bindings, "limit".into(), || uuid(
            100
        ))
        .unwrap_err()
        .message
        .contains("command limit")
    );
    let stale = script("ch2 vol -6", &before, &bindings, "stale");
    let reply = direct(
        &mut session,
        "intervening-edit",
        "track.set",
        json!({"trackId":uuid(1),"arm":true}),
    );
    assert_eq!(reply.status, Status::Applied);
    assert_eq!(
        session.dispatch(stale).error.unwrap().code,
        ErrorCode::RevisionConflict
    );
}

#[test]
fn aliases_resolve_ascii_case_insensitively_before_track_names() {
    let (mut session, bindings) = setup();
    let before = snapshot(&mut session);
    let request = script(
        "let KICK = channel8\nkick.compress(threshold=-24db)",
        &before,
        &bindings,
        "alias",
    );
    assert_eq!(session.dispatch(request).status, Status::Applied);
    let after = snapshot(&mut session).result.unwrap();
    assert_eq!(after["tracks"][uuid(1)]["effects"], json!({}));
    assert_eq!(
        after["tracks"][uuid(2)]["effects"]
            .as_object()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn aliases_reject_names_that_differ_only_by_ascii_case() {
    let (mut session, bindings) = setup();
    let duplicate = lower(
        "let KICK = channel8\nlet kick = channel2\nkick.compress(threshold=-24db)",
        &snapshot(&mut session),
        &bindings,
        "duplicate".into(),
        || uuid(100),
    )
    .unwrap_err();
    assert!(duplicate.message.contains("track alias is already bound"));
}

#[test]
fn quoted_track_references_prefer_ids_and_require_exact_unique_labels() {
    let (mut session, bindings) = setup();
    direct(
        &mut session,
        "lowercase",
        "track.create",
        json!({"trackId":uuid(3),"name":"kick"}),
    );
    let before = snapshot(&mut session);
    for (slot, name, id) in [
        (2, "Drum bus".into(), uuid(2)),
        (2, uuid(2), uuid(2)),
        (8, "Kick".into(), uuid(1)),
        (8, "kick".into(), uuid(3)),
    ] {
        let request = script(
            &format!(r#"channel{slot}.route("{name}")"#),
            &before,
            &bindings,
            "lookup",
        );
        assert_eq!(
            request.args["commands"][0]["args"]["destination"]["trackId"],
            id
        );
    }
    direct(
        &mut session,
        "remove",
        "track.remove",
        json!({"trackId":uuid(1)}),
    );
    let unknown = lower(
        r#"channel8.route("Kick")"#,
        &snapshot(&mut session),
        &bindings,
        "missing".into(),
        || uuid(100),
    )
    .unwrap_err();
    assert!(unknown.message.contains("unknown track"));
    direct(
        &mut session,
        "duplicate",
        "track.create",
        json!({"trackId":uuid(4),"name":"kick"}),
    );
    let duplicate = lower(
        r#"channel8.route("kick")"#,
        &snapshot(&mut session),
        &bindings,
        "dup".into(),
        || uuid(100),
    )
    .unwrap_err();
    assert!(duplicate.message.contains("ambiguous track"));
}
