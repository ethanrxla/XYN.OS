//! MCP stdio mapping into the same versioned Unix Control API.

mod input;
mod output;

use std::io::{self, BufRead, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, ScopedJoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use xyn_protocol::{
    Capabilities, ErrorCode, MAX_MESSAGE_BYTES, MAX_PATTERN_NOTES, MAX_PATTERN_STEPS,
    MAX_TEMPO_BPM, MAX_TRANSACTION_COMMANDS, MIN_TEMPO_BPM, ROUTES, Response, required_capability,
    tool_request,
};

use crate::{events::SUBSCRIBER_LIMIT_MESSAGE, project::MAX_LABEL_CHARS, unix};

const MAX_RPC_ID_BYTES: usize = 128;

const PROTOCOL_VERSION: &str = "2025-06-18";

#[derive(Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    New,
    Initializing,
    Ready,
}

struct NotificationPump<'scope> {
    cancel: UnixStream,
    stopping: Arc<AtomicBool>,
    worker: Option<ScopedJoinHandle<'scope, ()>>,
}

impl Drop for NotificationPump<'_> {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        let _ = self.cancel.shutdown(Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Run the stdio bridge with bounded stdout writes and cancellable input.
pub fn serve_stdio(socket: &Path, capabilities: &Capabilities) -> io::Result<()> {
    let (wake_input, output_closed) = UnixStream::pair()?;
    let input = io::BufReader::new(input::StdioInput::new(io::stdin().lock(), output_closed));
    let output = output::TimedOutput::new(io::stdout())?;
    serve_bridge(
        Bridge {
            socket,
            capabilities,
        },
        input,
        output::Responses::new(output, Some(wake_input)),
    )
}

/// Run a local MCP bridge. Each line takes O(bytes) input processing and at
/// most MAX_MESSAGE_BYTES + 1 bytes of framing storage. Oversized lines are
/// discarded through their delimiter to recover for the next message.
/// An in-process output sink must return or fail in bounded time. A caller
/// supplying a blocking input reader controls when its pending read returns.
pub fn serve(socket: &Path, input: impl BufRead, output: impl Write + Send) -> io::Result<()> {
    serve_scoped(socket, &Capabilities::agent(), input, output)
}

struct Bridge<'a> {
    socket: &'a Path,
    capabilities: &'a Capabilities,
}

/// Run a bridge with an explicitly chosen capability set.
pub fn serve_scoped(
    socket: &Path,
    capabilities: &Capabilities,
    input: impl BufRead,
    output: impl Write + Send,
) -> io::Result<()> {
    serve_bridge(
        Bridge {
            socket,
            capabilities,
        },
        input,
        output::Responses::new(output, None),
    )
}

fn serve_bridge(
    bridge: Bridge<'_>,
    mut input: impl BufRead,
    output: output::Responses<impl Write + Send>,
) -> io::Result<()> {
    thread::scope(|scope| {
        let mut pump = None;
        let mut phase = Phase::default();
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let mut sequence = 0u64;
        let mut line = Vec::new();
        loop {
            line.clear();
            let read = (&mut input)
                .take(MAX_MESSAGE_BYTES as u64 + 1)
                .read_until(b'\n', &mut line)?;
            if read == 0 {
                return Ok(());
            }
            let newline = line.last() == Some(&b'\n');
            if newline {
                line.pop();
            }
            if line.len() > MAX_MESSAGE_BYTES {
                output.write(&rpc_error(
                    Value::Null,
                    -32001,
                    "MCP message exceeds size limit",
                ))?;
                if !newline {
                    input.skip_until(b'\n')?;
                }
                continue;
            }

            if let Err(limit) = xyn_protocol::check_json_limits(&line) {
                output.write(&rpc_error(Value::Null, -32001, &limit.to_string()))?;
                continue;
            }
            let mut subscription = None;
            let response = match serde_json::from_slice::<Value>(&line) {
                Ok(request) => {
                    sequence = sequence
                        .checked_add(1)
                        .ok_or_else(|| io::Error::other("MCP request sequence exhausted"))?;
                    let request_id = format!("mcp-{}-{epoch}-{sequence}", std::process::id());
                    output.require_open()?;
                    dispatch(
                        &bridge,
                        &mut phase,
                        &request,
                        request_id,
                        &mut pump,
                        &mut subscription,
                    )
                }
                Err(_) => Some(rpc_error(Value::Null, -32700, "Parse error")),
            };
            if let Some(response) = response {
                output.write(&response)?;
            }
            if let Some(mut stream) = subscription {
                let cancel = stream.cancellation()?;
                let output = &output;
                let stopping = Arc::new(AtomicBool::new(false));
                let cancelled = Arc::clone(&stopping);
                // Transfer one event at a time. Backpressure goes to the native
                // subscriber queue, never to a growing bridge buffer.
                let worker = scope.spawn(move || {
                    while !cancelled.load(Ordering::Acquire) {
                        let params = match stream.read_event() {
                            Ok(Some(event)) => json!({"level":"info", "logger":"xyn.events", "data":event}),
                            Ok(None) => break,
                            Err(err) if !cancelled.load(Ordering::Acquire) => {
                                let _ = output.write(&json!({
                                    "jsonrpc":"2.0", "method":"notifications/message",
                                    "params":{"level":"error","logger":"xyn.events",
                                              "data":{"code":"EVENT_STREAM_ERROR","message":err.to_string()}}
                                }));
                                break;
                            }
                            Err(_) => break,
                        };
                        if output.write(&json!({
                            "jsonrpc":"2.0", "method":"notifications/message", "params":params
                        })).is_err() {
                            break;
                        }
                    }
                });
                pump = Some(NotificationPump {
                    cancel,
                    stopping,
                    worker: Some(worker),
                });
            }
        }
    })
}

fn dispatch(
    bridge: &Bridge<'_>,
    phase: &mut Phase,
    request: &Value,
    request_id: String,
    pump: &mut Option<NotificationPump<'_>>,
    subscription: &mut Option<unix::EventStream>,
) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request["method"].as_str();
    if request["jsonrpc"] != "2.0"
        || method.is_none()
        || id.as_ref().is_some_and(|value| match value.as_str() {
            Some(id) => id.len() > MAX_RPC_ID_BYTES,
            None => !value.is_i64() && !value.is_u64(),
        })
    {
        return Some(rpc_error(Value::Null, -32600, "Invalid Request"));
    }
    let method = method.expect("validated method");
    let params = &request["params"];
    if method == "notifications/initialized" && id.is_none() && *phase == Phase::Initializing {
        *phase = Phase::Ready;
    }
    let id = id?;
    let result = match method {
        "initialize" if *phase == Phase::New => {
            if params["protocolVersion"].as_str().is_none()
                || !params["clientInfo"].is_object()
                || !params["capabilities"].is_object()
            {
                return Some(rpc_error(id, -32602, "Invalid initialize parameters"));
            }
            *phase = Phase::Initializing;
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {}, "logging": {}},
                "serverInfo": {"name": "xyn-control", "version": env!("CARGO_PKG_VERSION")}
            })
        }
        "ping" => json!({}),
        _ if *phase != Phase::Ready => return Some(rpc_error(id, -32002, "Server not ready")),
        "tools/list" => json!({"tools": tools(bridge.capabilities)}),
        "tools/call" => match call_tool(bridge, params, request_id, pump, subscription) {
            Some(result) => result,
            None => return Some(rpc_error(id, -32602, "Invalid tool name or arguments")),
        },
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn call_tool(
    bridge: &Bridge<'_>,
    params: &Value,
    generated_id: String,
    pump: &mut Option<NotificationPump<'_>>,
    subscription: &mut Option<unix::EventStream>,
) -> Option<Value> {
    let name = params["name"].as_str()?;
    let route = ROUTES
        .iter()
        .find(|route| **route != "session.restrict" && tool_name(route) == name)?;
    let mut args = match params.get("arguments") {
        None => json!({}).as_object()?.clone(),
        Some(value) => value.as_object()?.clone(),
    };
    let request_id = match args.remove("requestId") {
        Some(value) => value.as_str()?.to_owned(),
        None => generated_id,
    };
    let revision = match args.remove("expectedRevision") {
        Some(value) => Some(value.as_u64()?),
        None => None,
    };
    let transaction_id = match args.remove("transactionId") {
        Some(value) => Some(value.as_str()?.to_owned()),
        None => None,
    };
    let mut request = tool_request(
        request_id,
        (*route).to_owned(),
        Value::Object(args),
        revision,
    );
    request.transaction_id = transaction_id;
    let reply = if *route == "events.subscribe" {
        replace_subscription(
            || unix::subscribe_restricted(bridge.socket, bridge.capabilities, &request),
            pump,
        )
        .map(|(response, stream)| {
            *subscription = stream;
            response
        })
    } else {
        unix::call_restricted(bridge.socket, bridge.capabilities, &request)
    };
    let (structured, failed) = match reply {
        Ok(response) => {
            let failed = response.status == xyn_protocol::Status::Failed;
            (serde_json::to_value(response).ok()?, failed)
        }
        Err(err) => (
            json!({"error": {"code": "IO_ERROR", "message": err.to_string()}}),
            true,
        ),
    };
    Some(json!({
        "content": [{"type": "text", "text": structured.to_string()}],
        "structuredContent": structured,
        "isError": failed
    }))
}

fn subscriber_limit(response: &Response) -> bool {
    response.error.as_ref().is_some_and(|err| {
        err.code == ErrorCode::ResourceLimit && err.message == SUBSCRIBER_LIMIT_MESSAGE
    })
}

/// Keep the active feed through validation. Only capacity forces an early close.
fn replace_subscription(
    subscribe: impl Fn() -> io::Result<(Response, Option<unix::EventStream>)>,
    pump: &mut Option<NotificationPump<'_>>,
) -> io::Result<(Response, Option<unix::EventStream>)> {
    let (response, stream) = subscribe()?;
    if stream.is_some() {
        drop(pump.take());
        return Ok((response, stream));
    }
    if pump.is_none() || !subscriber_limit(&response) {
        return Ok((response, stream));
    }

    drop(pump.take());
    // A disconnected native worker checks for shutdown every 100 ms.
    let until = Instant::now() + Duration::from_millis(300);
    const CLOSED: &str = "previous subscription closed to release its slot";
    loop {
        let (mut response, stream) =
            subscribe().map_err(|err| io::Error::new(err.kind(), format!("{CLOSED}: {err}")))?;
        if subscriber_limit(&response) && Instant::now() < until {
            thread::sleep(Duration::from_millis(25));
            continue;
        }
        if let Some(err) = &mut response.error {
            err.message = format!("{CLOSED}: {}", err.message);
        }
        return Ok((response, stream));
    }
}

fn tool_name(route: &str) -> String {
    format!("xyn_{}", route.replace('.', "_"))
}

fn tools(capabilities: &Capabilities) -> Vec<Value> {
    ROUTES
        .iter()
        .filter(|route| {
            **route != "session.restrict"
                && required_capability(route)
                    .is_some_and(|capability| capabilities.allows(capability))
        })
        .map(|route| tool(route))
        .collect()
}

fn tool(route: &str) -> Value {
    let id = json!({"type": "string", "format": "uuid"});
    let label = json!({"type": "string", "minLength": 1, "maxLength": MAX_LABEL_CHARS});
    let slot = json!({"type": "integer", "minimum": 0, "maximum": 65535});
    let (description, properties, required) = match route {
        "events.subscribe" => (
            "Subscribe to acknowledged session changes",
            json!({
                "fromSequence":{"type":"integer","minimum":0},
                "kinds":{"type":"array","uniqueItems":true,"maxItems":4,
                         "items":{"enum":["model","transport","history","project"]}}
            }),
            json!([]),
        ),
        "project.get" => (
            "Read the active project or a continuation page",
            json!({"cursor":{"type":"integer","minimum":0}}),
            json!([]),
        ),
        "mixer.latency" => (
            "Read current mixer latency and compensation",
            json!({}),
            json!([]),
        ),
        "project.transaction" | "project.preview" => (
            if route == "project.preview" {
                "Preview and diff a group of reversible edits"
            } else {
                "Apply a group of reversible commands atomically"
            },
            json!({"transactionId": label, "commands": {"type": "array", "minItems": 1, "maxItems": MAX_TRANSACTION_COMMANDS,
                "items": {"type": "object", "properties": {"command": label, "args": {"type": "object"}},
                          "required": ["command"], "additionalProperties": false}}}),
            json!(["transactionId", "commands"]),
        ),
        "project.save" | "project.saveAs" => (
            "Save to a relative path inside the configured project root",
            json!({"path": {"type": "string", "minLength": 1}}),
            json!(["path"]),
        ),
        "pattern.create" => (
            "Create an empty sixteenth-note pattern",
            json!({"patternId": id, "name": label, "lengthSteps": {"type": "integer", "minimum": 1, "maximum": MAX_PATTERN_STEPS}}),
            json!(["patternId", "name"]),
        ),
        "pattern.setSteps" => (
            "Replace the pattern's step velocities",
            json!({"patternId": id, "steps": {"type": "array", "minItems": 1, "maxItems": MAX_PATTERN_STEPS,
                "items": {"type": "integer", "minimum": 0, "maximum": 127}}}),
            json!(["patternId", "steps"]),
        ),
        "note.add" => (
            "Insert caller-identified piano-roll notes",
            json!({"patternId":id,"notes":{"type":"array","minItems":1,"maxItems":512,
                "items":{"type":"object","required":["noteId","startTick","lengthTicks","pitch","velocity"],
                    "properties":{"noteId":id,"startTick":{"type":"integer","minimum":0},
                    "lengthTicks":{"type":"integer","minimum":1},"pitch":{"type":"integer","minimum":0,"maximum":127},
                    "velocity":{"type":"integer","minimum":1,"maximum":127}},"additionalProperties":false}}}),
            json!(["patternId", "notes"]),
        ),
        "note.remove" | "note.move" | "note.resize" | "note.setVelocity" | "note.quantize"
        | "note.transpose" | "note.duplicate" => {
            let (description, fields, extra) = match route {
                "note.remove" => ("Remove selected notes", json!({}), vec![]),
                "note.move" => (
                    "Shift selected notes in time and pitch",
                    json!({
                        "tickDelta":{"type":"integer"},"pitchDelta":{"type":"integer"}
                    }),
                    vec!["tickDelta", "pitchDelta"],
                ),
                "note.resize" => (
                    "Resize selected notes",
                    json!({"lengthTicks":{"type":"integer","minimum":1},
                    "anchor":{"enum":["start","end"]}}),
                    vec!["lengthTicks"],
                ),
                "note.setVelocity" => (
                    "Set velocity on selected notes",
                    json!({"velocity":{"type":"integer","minimum":1,"maximum":127}}),
                    vec!["velocity"],
                ),
                "note.quantize" => (
                    "Quantize selected note boundaries",
                    json!({"gridTicks":{"type":"integer","minimum":1},
                    "strength":{"type":"integer","minimum":0,"maximum":100},"mode":{"enum":["start","startAndEnd"]}}),
                    vec!["gridTicks", "strength"],
                ),
                "note.transpose" => (
                    "Transpose selected notes in semitones",
                    json!({"semitones":{"type":"integer"}}),
                    vec!["semitones"],
                ),
                _ => (
                    "Duplicate selected notes with fresh IDs",
                    json!({"tickDelta":{"type":"integer"},
                    "newNoteIds":{"type":"array","minItems":1,"maxItems":512,"items":id}}),
                    vec!["tickDelta", "newNoteIds"],
                ),
            };
            let mut properties = json!({"patternId":id,"noteIds":{"type":"array","minItems":1,"maxItems":512,"items":id}});
            properties
                .as_object_mut()
                .expect("properties")
                .extend(fields.as_object().expect("fields").clone());
            let mut required = vec!["patternId", "noteIds"];
            required.extend(extra);
            (description, properties, json!(required))
        }
        "pattern.notesInRange" => (
            "Read a page of piano-roll notes by their starting tick and pitch",
            json!({"patternId":id,"startTick":{"type":"integer","minimum":0},"endTick":{"type":"integer","minimum":1},
                "minPitch":{"type":"integer","minimum":0,"maximum":127},"maxPitch":{"type":"integer","minimum":0,"maximum":127},
                "cursor":{"type":"integer","minimum":0}}),
            json!(["patternId", "startTick", "endTick"]),
        ),
        "pattern.duplicate" => (
            "Duplicate a pattern clip as a linked instance or independent copy",
            json!({"clipId":id,"newClipId":id,"newPatternId":id,"trackId":id,
                "startTick":{"type":"integer","minimum":0},"mode":{"enum":["linked","independent"]}}),
            json!(["clipId", "newClipId", "startTick", "mode"]),
        ),
        "pattern.setNotes" => (
            "Replace the pattern's notes in integer ticks",
            json!({"patternId": id, "notes": {"type": "array", "maxItems": MAX_PATTERN_NOTES, "items": {
                "type": "object", "additionalProperties": false,
                "required": ["startTick", "lengthTicks", "pitch", "velocity"],
                "properties": {"startTick": {"type": "integer", "minimum": 0, "maximum": u32::MAX},
                    "lengthTicks": {"type": "integer", "minimum": 1, "maximum": u32::MAX},
                    "pitch": {"type": "integer", "minimum": 0, "maximum": 127},
                    "velocity": {"type": "integer", "minimum": 1, "maximum": 127}}
            }}}),
            json!(["patternId", "notes"]),
        ),
        "scene.create" | "scene.rename" => (
            "Name a session scene",
            json!({"sceneId":id,"name":label}),
            json!(["sceneId", "name"]),
        ),
        "scene.remove" => (
            "Remove a scene and its slots",
            json!({"sceneId":id}),
            json!(["sceneId"]),
        ),
        "scene.reorder" => (
            "Move a scene to a zero-based row index",
            json!({"sceneId":id,"index":{"type":"integer","minimum":0}}),
            json!(["sceneId", "index"]),
        ),
        "slot.set" => (
            "Assign a pattern, audio clip, stop or no-change cell",
            json!({"sceneId":id,"trackId":id,"content":{"type":"object","required":["kind"],"properties":{
                "kind":{"enum":["pattern","audioClip","stop","noChange"]},"patternId":id,"clipId":id
            },"additionalProperties":false}}),
            json!(["sceneId", "trackId", "content"]),
        ),
        "slot.clear" => (
            "Clear a scene cell",
            json!({"sceneId":id,"trackId":id}),
            json!(["sceneId", "trackId"]),
        ),
        "session.launchSlot" | "session.launchScene" | "session.stopTrack" | "session.stopAll" => {
            let mut props = json!({"quantum":{"enum":["none","beat","bar"]},"atTick":{"type":"integer","minimum":0}});
            let mut required = vec!["quantum"];
            if matches!(route, "session.launchSlot" | "session.launchScene") {
                props["sceneId"] = id.clone();
                required.push("sceneId");
            }
            if matches!(route, "session.launchSlot" | "session.stopTrack") {
                props["trackId"] = id;
                required.push("trackId");
            }
            (
                "Schedule a quantized session change",
                props,
                json!(required),
            )
        }
        "session.backToArrangement" => (
            "Return one or all tracks to arrangement",
            json!({"trackId":id,"atTick":{"type":"integer","minimum":0}}),
            json!([]),
        ),
        "session.get" => (
            "Read acknowledged session overrides at a tick",
            json!({"atTick":{"type":"integer","minimum":0}}),
            json!([]),
        ),
        "session.capture" => (
            "Capture acknowledged session playback into arrangement clips",
            json!({"sinceTick":{"type":"integer","minimum":0},"untilTick":{"type":"integer","minimum":1},
                "clipIds":{"type":"array","minItems":1,"maxItems":32,"items":id}}),
            json!(["sinceTick", "clipIds"]),
        ),
        "asset.register" => (
            "Verify and register a project-relative audio asset",
            json!({"sha256":{"type":"string","pattern":"^[a-f0-9]{64}$"}, "path":{"type":"string"},
                "sampleRate":{"type":"integer","minimum":8000,"maximum":384000},"frames":{"type":"integer","minimum":1}}),
            json!(["sha256", "path", "sampleRate", "frames"]),
        ),
        "audioClip.place" => (
            "Place an audio asset slice on a track",
            json!({"clipId":id,"trackId":id,"assetSha256":{"type":"string","pattern":"^[a-f0-9]{64}$"},
                "startSample":{"type":"integer","minimum":0},"offsetSamples":{"type":"integer","minimum":0},
                "lengthSamples":{"type":"integer","minimum":1},
                "fades":{"type":"object","additionalProperties":false,"required":["startSample","endSample"],
                    "properties":{"startSample":{"type":"integer","minimum":0},
                        "endSample":{"type":"integer","minimum":1},
                        "fadeIn":{"anyOf":[fade_schema(),{"type":"null"}]},
                        "fadeOut":{"anyOf":[fade_schema(),{"type":"null"}]}}}
            }),
            json!([
                "clipId",
                "trackId",
                "assetSha256",
                "startSample",
                "offsetSamples",
                "lengthSamples"
            ]),
        ),
        "audioClip.trim" => (
            "Set an audio clip's source bounds and optional new start",
            json!({"clipId":id,"offsetSamples":{"type":"integer","minimum":0},
                "lengthSamples":{"type":"integer","minimum":1},"startSample":{"type":"integer","minimum":0}}),
            json!(["clipId", "offsetSamples", "lengthSamples"]),
        ),
        "audioClip.split" => (
            "Split a clip at an interior source-frame offset",
            json!({"clipId":id,"leftClipId":id,"rightClipId":id,"atSample":{"type":"integer","minimum":1}}),
            json!(["clipId", "leftClipId", "rightClipId", "atSample"]),
        ),
        "audioClip.fade" => (
            "Replace the audio clip's edge fades",
            json!({"clipId":id,"fadeIn":fade_schema(),"fadeOut":fade_schema()}),
            json!(["clipId"]),
        ),
        "automation.setPoints" | "automation.clear" => {
            let target = json!({"oneOf":[
                {"type":"object","additionalProperties":false,"required":["kind","trackId"],
                    "properties":{"kind":{"const":"trackGain"},"trackId":id}},
                {"type":"object","additionalProperties":false,"required":["kind","trackId","instanceId","parameterId"],
                    "properties":{"kind":{"const":"pluginParameter"},"trackId":id,"instanceId":id,"parameterId":label}}
            ]});
            if route == "automation.clear" {
                (
                    "Remove an automation lane",
                    json!({"target":target}),
                    json!(["target"]),
                )
            } else {
                (
                    "Replace an automation lane",
                    json!({"target":target,"curve":{"enum":["step","linear"]},"points":{
                        "type":"array","minItems":1,"maxItems":256,"items":{
                            "type":"object","additionalProperties":false,"required":["tick","value"],
                            "properties":{"tick":{"type":"integer","minimum":0,"maximum":u32::MAX},
                                "value":{"anyOf":[{"type":"number","minimum":0,"maximum":1},label]}}
                        }
                    }}),
                    json!(["target", "curve", "points"]),
                )
            }
        }
        "tempoMap.set" => (
            "Replace the project tempo and meter map",
            json!({"points":{"type":"array","minItems":1,"maxItems":128,"items":{"type":"object",
                "additionalProperties":false,"required":["tick","microsPerQuarter","numerator","denominator"],
                "properties":{"tick":{"type":"integer","minimum":0,"maximum":u32::MAX},
                    "microsPerQuarter":{"type":"integer","minimum":150000,"maximum":3000000},
                    "numerator":{"type":"integer","minimum":1,"maximum":32},
                    "denominator":{"enum":[1,2,4,8,16,32]}}}}}),
            json!(["points"]),
        ),
        "clip.place" => (
            "Place a pattern clip at a tick or zero-based 4/4 bar",
            json!({"clipId": id, "patternId": id, "trackId": id,
                "startTick": {"type": "integer", "minimum": 0, "maximum": u32::MAX},
                "offsetTicks":{"type":"integer","minimum":0},"lengthTicks":{"type":"integer","minimum":1},
                "bar": {"type": "integer", "minimum": 0, "maximum": u32::MAX / (4 * xyn_protocol::TICKS_PER_BEAT)}}),
            json!(["clipId", "patternId", "trackId"]),
        ),
        "transport.play" => ("Start playback", json!({}), json!([])),
        "transport.stop" => ("Stop playback or recording", json!({}), json!([])),
        "transport.record" => ("Start recording on armed tracks", json!({}), json!([])),
        "transport.seek" => (
            "Seek to an integer project tick",
            json!({"tick":{"type":"integer","minimum":0,"maximum":u32::MAX}}),
            json!(["tick"]),
        ),
        "transport.setTempo" => (
            "Set transport tempo in BPM",
            json!({"bpm":{"type":"number","minimum":MIN_TEMPO_BPM,"maximum":MAX_TEMPO_BPM}}),
            json!(["bpm"]),
        ),
        "project.open" => (
            "Open and recover a project from the configured root",
            json!({"path": {"type": "string", "minLength": 1}, "readOnly":{"type":"boolean"},
                "takeOverStaleLock":{"type":"boolean"}}),
            json!(["path"]),
        ),
        "project.new" => ("Start an empty unsaved project", json!({}), json!([])),
        "project.snapshot.create" | "project.snapshot.restore" => (
            "Create a named bundle snapshot or restore it as an unsaved copy",
            json!({"name":label}),
            json!(["name"]),
        ),
        "project.snapshot.list" => ("List named bundle snapshots", json!({}), json!([])),
        "project.audit" => (
            "Audit registered sources without modifying the project",
            json!({"cursor":{"type":"integer","minimum":0}}),
            json!([]),
        ),
        "project.undo" => ("Undo the last reversible edit", json!({}), json!([])),
        "project.redo" => ("Redo the last undone edit", json!({}), json!([])),
        "track.remove" => (
            "Remove a track after disconnecting its routes",
            json!({"trackId": id}),
            json!(["trackId"]),
        ),
        "track.clone" => (
            "Copy a track, optionally excluding effects, with independent instance and route IDs",
            json!({"sourceTrackId": id, "newTrackId": id, "name": label,
                "instanceIds": {"type": "object", "additionalProperties": id},
                "routeIds": {"type": "object", "additionalProperties": id},
                "exceptInstanceIds": {"type": "array", "items": id}}),
            json!(["sourceTrackId", "newTrackId"]),
        ),
        "bus.create" => (
            "Create a mixer bus",
            json!({"trackId": id, "name": label}),
            json!(["trackId", "name"]),
        ),
        "send.add" => (
            "Send a track to a bus before or after its fader",
            json!({"sendId": id, "sourceTrackId": id, "targetBusId": id,
                "tap": {"enum":["preFader","postFader"]}, "gainDb": {"type":"number"}}),
            json!(["sendId", "sourceTrackId", "targetBusId", "tap", "gainDb"]),
        ),
        "send.set" => (
            "Update a send's bus, tap or gain",
            json!({"sendId": id, "targetBusId": id, "tap": {"enum":["preFader","postFader"]},
                "gainDb": {"type":"number"}}),
            json!(["sendId"]),
        ),
        "send.remove" => (
            "Remove a mixer send",
            json!({"sendId": id}),
            json!(["sendId"]),
        ),
        "track.create" => (
            "Create an audio or instrument track",
            json!({"trackId": id, "name": label, "kind": {"enum":["audio","instrument"]}}),
            json!(["trackId", "name"]),
        ),
        "track.set" => (
            "Set recording arm, mute or track gain",
            json!({"trackId": id, "arm": {"type": "boolean"}, "muted": {"type":"boolean"}, "gainDb": {"type": "number", "minimum": -144, "maximum": 24}, "gestureId": label}),
            json!(["trackId"]),
        ),
        "fx.add" => (
            "Create a track-owned plugin instance",
            json!({"trackId": id, "instanceId": id, "pluginId": label, "slot": slot}),
            json!(["trackId", "instanceId", "pluginId"]),
        ),
        "fx.move" => (
            "Move an effect to a zero-based slot in its track's chain",
            json!({"trackId": id, "instanceId": id, "slot": slot}),
            json!(["trackId", "instanceId", "slot"]),
        ),
        "fx.bypass" => (
            "Set whether one effect is bypassed",
            json!({"trackId": id, "instanceId": id, "bypass": {"type": "boolean"}}),
            json!(["trackId", "instanceId", "bypass"]),
        ),
        "fx.remove" => (
            "Remove an effect after disconnecting its input routes",
            json!({"trackId": id, "instanceId": id}),
            json!(["trackId", "instanceId"]),
        ),
        "fx.parameters" => (
            "Discover parameter IDs for one instance",
            json!({"trackId": id, "instanceId": id}),
            json!(["trackId", "instanceId"]),
        ),
        "fx.setParamValue" => (
            "Set a manifested parameter from its display value and unit",
            json!({"trackId":id,"instanceId":id,"parameterId":label,"value":label,"gestureId":label}),
            json!(["trackId", "instanceId", "parameterId", "value"]),
        ),
        "fx.setParam" => (
            "Set a normalized parameter on one plugin instance",
            json!({"trackId": id, "instanceId": id, "parameterId": label, "value": {"type": "number", "minimum": 0, "maximum": 1}, "gestureId": label}),
            json!(["trackId", "instanceId", "parameterId", "value"]),
        ),
        "route.connect" => (
            "Patch a device or track output into a track, plugin input or sidechain",
            json!({"routeId": id, "source": port_schema(true), "destination": port_schema(false)}),
            json!(["routeId", "source", "destination"]),
        ),
        "route.disconnect" => (
            "Remove a patch by its ID",
            json!({"routeId": id}),
            json!(["routeId"]),
        ),
        _ => unreachable!("missing MCP tool definition for {route}"),
    };
    let mut properties = properties.as_object().expect("properties object").clone();
    properties.insert(
        "requestId".into(),
        json!({"type": "string", "minLength": 1, "maxLength": 128}),
    );
    properties.insert(
        "expectedRevision".into(),
        json!({"type": "integer", "minimum": 0}),
    );
    let mut schema = json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false});
    if route == "clip.place" {
        schema["oneOf"] = json!([{"required": ["startTick"]}, {"required": ["bar"]}]);
    }
    if route == "track.set" {
        schema["anyOf"] =
            json!([{"required": ["arm"]}, {"required": ["muted"]}, {"required": ["gainDb"]}]);
        schema["if"] = json!({"required": ["gestureId"]});
        schema["then"] = json!({"required": ["gainDb"], "not": {"anyOf":[{"required": ["arm"]},{"required": ["muted"]}]}});
    }
    if route == "pattern.notesInRange" {
        schema["dependentRequired"] = json!({"cursor":["expectedRevision"]});
    }
    if route == "pattern.duplicate" {
        schema["if"] = json!({"properties":{"mode":{"const":"independent"}}});
        schema["then"] = json!({"required":["newPatternId"]});
        schema["else"] = json!({"not":{"required":["newPatternId"]}});
    }
    json!({"name": tool_name(route), "description": description, "inputSchema": schema})
}

fn fade_schema() -> Value {
    json!({"type":"object","additionalProperties":false,
        "required":["lengthSamples","curve"],"properties":{
            "lengthSamples":{"type":"integer","minimum":1},"curve":{"enum":["linear","equalPower"]}
    }})
}

fn port_schema(source: bool) -> Value {
    let index = json!({"type": "integer", "minimum": 0, "maximum": 65535});
    let id = json!({"type": "string", "format": "uuid"});
    let port = |kind: &str, extra: Value, required: &[&str]| {
        let mut properties = extra.as_object().expect("properties object").clone();
        properties.insert("kind".into(), json!({"const": kind}));
        properties.insert("channel".into(), index.clone());
        let mut fields = vec!["kind", "channel"];
        fields.extend_from_slice(required);
        json!({"type": "object", "properties": properties, "required": fields, "additionalProperties": false})
    };
    let track = port("track", json!({"trackId": id}), &["trackId"]);
    if source {
        return json!({"oneOf": [track, port("device", json!({"deviceId": {"type": "string", "minLength": 1, "maxLength": MAX_LABEL_CHARS}}), &["deviceId"])]});
    }
    let plugin = |kind| {
        port(
            kind,
            json!({"trackId": id, "instanceId": id, "bus": index}),
            &["trackId", "instanceId", "bus"],
        )
    };
    json!({"oneOf": [track, plugin("plugin"), plugin("sidechain")]})
}

#[cfg(test)]
mod notification_tests {
    use super::*;
    use crate::{EngineControl, Session, unix::LocalListener};
    use std::{io::BufReader, time::Duration};
    use xyn_protocol::{Command, Error, Status};

    struct Engine;
    impl EngineControl for Engine {
        fn apply(&mut self, _: &Command) -> Result<(), Error> {
            Ok(())
        }
    }

    #[test]
    fn tool_listing_and_execution_enforce_each_bridge_scope() {
        use xyn_protocol::{TransportCommand, TransportState};
        struct ScopedEngine;
        impl EngineControl for ScopedEngine {
            fn apply(&mut self, _: &Command) -> Result<(), Error> {
                Ok(())
            }
            fn restore_project(&mut self, _: &Value) -> Result<(), Error> {
                Ok(())
            }
            fn transport(&mut self, _: TransportCommand) -> Result<TransportState, Error> {
                Ok(TransportState::default())
            }
        }
        let dir = std::env::temp_dir().join(format!("xyn-mcp-scopes-{}", std::process::id()));
        let listener = LocalListener::bind(&dir).unwrap();
        let path = listener.path().to_owned();
        let server = thread::spawn(move || {
            let mut session = Session::new(ScopedEngine);
            for _ in 0..21 {
                unix::serve_client(listener.accept().unwrap(), &mut session).unwrap();
            }
        });
        for name in ["read", "edit", "transport", "project", "default"] {
            let mut input = Vec::new();
            for message in [
                json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{}}}),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
            ] {
                writeln!(input, "{message}").unwrap();
            }
            let mut routes = vec![
                ("read", "xyn_project_get", json!({})),
                (
                    "edit",
                    "xyn_track_create",
                    json!({
                        "trackId": if name == "default" { "5f845e90-2f87-4832-89ca-373045cfee02" }
                                   else { "5f845e90-2f87-4832-89ca-373045cfee01" },
                        "name":"Kick"
                    }),
                ),
                ("transport", "xyn_transport_play", json!({})),
                ("project", "xyn_project_new", json!({})),
            ];
            if name == "default" {
                routes.push(("transport", "xyn_transport_record", json!({})));
            }
            for (index, (_, tool, args)) in routes.iter().enumerate() {
                writeln!(
                    input,
                    "{}",
                    json!({"jsonrpc":"2.0","id":index+2,
                    "method":"tools/call","params":{"name":tool,"arguments":args}})
                )
                .unwrap();
            }
            let mut output = Vec::new();
            if name == "default" {
                serve(&path, input.as_slice(), &mut output).unwrap();
            } else {
                serve_scoped(&path, &name.parse().unwrap(), input.as_slice(), &mut output).unwrap();
            }
            let replies: Vec<Value> = String::from_utf8(output)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            let listed = replies[1]["result"]["tools"].as_array().unwrap();
            assert_eq!(
                listed
                    .iter()
                    .any(|tool| tool["name"] == "xyn_project_preview"),
                matches!(name, "read" | "default")
            );
            assert!(
                listed
                    .iter()
                    .all(|tool| tool["name"] != "xyn_session_restrict")
            );
            for (index, (capability, name_on_wire, _)) in routes.iter().enumerate() {
                let allowed = *capability == name
                    || (name == "default" && matches!(*capability, "read" | "edit"));
                assert_eq!(
                    listed.iter().any(|tool| tool["name"] == *name_on_wire),
                    allowed
                );
                let result = &replies[index + 2]["result"];
                assert_eq!(result["isError"], !allowed, "{result:?}");
                if !allowed {
                    assert_eq!(
                        result["structuredContent"]["error"]["code"],
                        "PERMISSION_DENIED"
                    );
                    assert_eq!(
                        result["structuredContent"]["error"]["message"],
                        format!("missing capability: {capability}")
                    );
                }
            }
        }
        server.join().unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    fn read(input: &mut impl BufRead) -> Value {
        let mut line = String::new();
        input.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn note_tool_schemas_include_conditional_arguments() {
        let range = &tool("pattern.notesInRange")["inputSchema"];
        assert_eq!(
            range["dependentRequired"]["cursor"],
            json!(["expectedRevision"])
        );
        let duplicate = &tool("pattern.duplicate")["inputSchema"];
        assert_eq!(
            duplicate["if"]["properties"]["mode"]["const"],
            "independent"
        );
        assert_eq!(duplicate["then"]["required"], json!(["newPatternId"]));
        assert_eq!(
            duplicate["else"]["not"]["required"],
            json!(["newPatternId"])
        );
    }

    #[test]
    fn reports_a_native_event_read_failure() {
        let dir = std::env::temp_dir().join(format!("xyn-mcp-read-error-{}", std::process::id()));
        let listener = LocalListener::bind(&dir).unwrap();
        let path = listener.path().to_owned();
        let (mut client, bridge) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut replies = BufReader::new(client.try_clone().unwrap());
        thread::scope(|scope| {
            scope.spawn(|| {
                serve(&path, BufReader::new(bridge.try_clone().unwrap()), bridge).unwrap()
            });
            scope.spawn(|| {
                let mut stream = listener.accept().unwrap();
                for (id, result) in [
                    ("session-scope", json!({"capabilities":["read","edit"]})),
                    ("sub", json!({"sequence":0})),
                ] {
                    let mut header = [0; 4];
                    stream.read_exact(&mut header).unwrap();
                    let mut body = vec![0; u32::from_be_bytes(header) as usize];
                    stream.read_exact(&mut body).unwrap();
                    let response =
                        json!({"requestId":id,"status":"applied","revision":0,"result":result})
                            .to_string();
                    stream
                        .write_all(&(response.len() as u32).to_be_bytes())
                        .unwrap();
                    stream.write_all(response.as_bytes()).unwrap();
                }
                stream.write_all(&1u32.to_be_bytes()).unwrap();
                stream.write_all(b"x").unwrap();
            });
            start_subscription(&mut client, &mut replies);
            let mut line = String::new();
            let result = replies.read_line(&mut line);
            client.shutdown(Shutdown::Both).unwrap();
            result.unwrap();
            let notice: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(notice["method"], "notifications/message");
            assert_eq!(notice["params"]["level"], "error");
            assert_eq!(notice["params"]["data"]["code"], "EVENT_STREAM_ERROR");
        });
        drop(listener);
        std::fs::remove_dir(dir).unwrap();
    }

    fn start_subscription(client: &mut UnixStream, replies: &mut impl BufRead) {
        for message in [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{}}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"xyn_events_subscribe"}}),
        ] {
            writeln!(client, "{message}").unwrap();
        }
        assert_eq!(read(replies)["id"], 1);
        let reply = read(replies);
        assert_eq!(reply["id"], 2);
        assert_eq!(reply["result"]["isError"], false, "{reply}");
    }

    #[test]
    fn replaces_its_subscription_at_the_native_limit() {
        let dir = std::env::temp_dir().join(format!("xyn-mcp-replace-{}", std::process::id()));
        let listener = LocalListener::bind(&dir).unwrap();
        let path = listener.path().to_owned();
        let (mut client, bridge) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut replies = BufReader::new(client.try_clone().unwrap());
        thread::scope(|scope| {
            let (done, stopped) = std::sync::mpsc::channel();
            scope.spawn(|| {
                serve(&path, BufReader::new(bridge.try_clone().unwrap()), bridge).unwrap()
            });
            scope.spawn(move || {
                let mut session = Session::new(Engine);
                while let Ok(stream) = listener.accept() {
                    if stopped.try_recv().is_ok() {
                        break;
                    }
                    unix::serve_client(stream, &mut session).unwrap();
                }
            });
            let _readers: Vec<_> = (0..15)
                .map(|n| {
                    let (reply, reader) = unix::subscribe(
                        &path,
                        &tool_request(
                            format!("limit-{n}"),
                            "events.subscribe".into(),
                            json!({}),
                            None,
                        ),
                    )
                    .unwrap();
                    assert_eq!(reply.status, Status::Applied);
                    reader.unwrap()
                })
                .collect();
            start_subscription(&mut client, &mut replies);
            writeln!(client, "{}", json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"xyn_events_subscribe","arguments":{"kinds":["history"]}}})).unwrap();
            let reply = read(&mut replies);
            client.shutdown(Shutdown::Both).unwrap();
            done.send(()).unwrap();
            drop(UnixStream::connect(&path).unwrap());
            assert_eq!(reply["id"], 3);
            assert_eq!(reply["result"]["isError"], false, "{reply}");
        });
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn rejected_replacement_preserves_the_original_filtered_native_events() {
        let dir = std::env::temp_dir().join(format!("xyn-mcp-events-{}", std::process::id()));
        let listener = LocalListener::bind(&dir).unwrap();
        let path = listener.path().to_owned();
        let (mut client, bridge) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut replies = BufReader::new(client.try_clone().unwrap());
        thread::scope(|scope| {
            let bridge_path = path.clone();
            scope.spawn(move || {
                let input = BufReader::new(bridge.try_clone().unwrap());
                serve(&bridge_path, input, bridge).unwrap();
            });
            scope.spawn(move || {
                let mut session = Session::new(Engine);
                for _ in 0..4 {
                    unix::serve_client(listener.accept().unwrap(), &mut session).unwrap();
                }
                // Keep the workers alive until the test has read both event streams.
                let _ = listener.accept();
            });
            let (reply, mut native) = unix::subscribe(
                &path,
                &tool_request(
                    "native".into(),
                    "events.subscribe".into(),
                    json!({"kinds":["model"]}),
                    None,
                ),
            )
            .unwrap();
            assert_eq!(reply.status, Status::Applied);
            for message in [
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL_VERSION,"capabilities":{},"clientInfo":{}}}),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"xyn_events_subscribe","arguments":{"kinds":["model"]}}}),
            ] {
                writeln!(client, "{message}").unwrap();
            }
            assert_eq!(read(&mut replies)["id"], 1);
            let reply = read(&mut replies);
            assert_eq!(reply["id"], 2);
            assert_eq!(
                reply["result"]["structuredContent"]["result"]["sequence"],
                0
            );
            writeln!(
                client,
                "{}",
                json!({
                    "jsonrpc":"2.0","id":3,"method":"tools/call","params":{
                        "name":"xyn_events_subscribe","arguments":{"kinds":["history","history"]}}
                })
            )
            .unwrap();
            let rejection = read(&mut replies);
            unix::call(
                &path,
                &tool_request(
                    "new".into(),
                    "track.create".into(),
                    json!({"trackId":"5f845e90-2f87-4832-89ca-373045cfee01","name":"Kick"}),
                    None,
                ),
            )
            .unwrap();
            let mut line = String::new();
            let received = replies.read_line(&mut line);
            let event = native.as_mut().unwrap().read_event().unwrap().unwrap();
            client.shutdown(Shutdown::Both).unwrap();
            drop(UnixStream::connect(&path).unwrap());
            assert_eq!(rejection["id"], 3);
            assert_eq!(rejection["result"]["isError"], true);
            assert_eq!(
                rejection["result"]["structuredContent"]["error"]["code"],
                "INVALID_ARGUMENT"
            );
            received.unwrap();
            let notification: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(notification["method"], "notifications/message");
            assert_eq!(notification["params"]["logger"], "xyn.events");
            assert_eq!(notification["params"]["level"], "info");
            assert_eq!(notification["params"]["data"], json!(event));
        });
        std::fs::remove_dir(dir).unwrap();
    }
}
