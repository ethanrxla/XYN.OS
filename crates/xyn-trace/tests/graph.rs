use serde_json::{Value, json};
use xyn_trace::{
    Direction, DumpError, Graph, LinkError, LinkKey, MAX_DUMP_BYTES, Media, NodeKey, ObjectError,
    PortKey,
};

const INTERFACE: &[u8] = include_bytes!("fixtures/interface.json");
const BROWSER: &[u8] = include_bytes!("fixtures/browser.json");
const MIDI: &[u8] = include_bytes!("fixtures/midi.json");
const ENGINE: &[u8] = include_bytes!("fixtures/engine.json");

fn key(node: &str, direction: Direction, name: &str) -> PortKey {
    PortKey {
        node: NodeKey(node.into()),
        direction,
        name: name.into(),
    }
}

fn output(node: &str, name: &str) -> PortKey {
    key(node, Direction::Output, name)
}
fn input(node: &str, name: &str) -> PortKey {
    key(node, Direction::Input, name)
}
fn proposal(output: PortKey, input: PortKey) -> LinkKey {
    LinkKey { output, input }
}

fn combine(fixtures: &[&[u8]]) -> Vec<Value> {
    fixtures
        .iter()
        .flat_map(|bytes| serde_json::from_slice::<Vec<Value>>(bytes).unwrap())
        .collect()
}
fn parse(values: &[Value]) -> Graph {
    Graph::parse(&serde_json::to_vec(values).unwrap()).unwrap()
}

#[test]
fn golden_interface_and_browser() {
    let graph = Graph::parse(INTERFACE).unwrap();
    assert_eq!(
        (
            graph.nodes().len(),
            graph.ports().len(),
            graph.links().len()
        ),
        (2, 2, 0)
    );
    assert_eq!(
        graph.nodes()[&NodeKey("interface.source".into())]
            .media_class
            .as_deref(),
        Some("Audio/Source")
    );
    for port in [
        output("interface.source", "capture-left"),
        input("interface.sink", "playback-left"),
    ] {
        let port = &graph.ports()[&port];
        assert_eq!(
            (port.media, port.channel.as_deref(), port.sample_rate),
            (Media::Audio, Some("FL"), Some(48000))
        );
    }

    let graph = Graph::parse(BROWSER).unwrap();
    assert_eq!(
        (
            graph.nodes().len(),
            graph.ports().len(),
            graph.links().len()
        ),
        (1, 3, 0)
    );
    assert_eq!(
        graph.nodes()[&NodeKey("browser.stream".into())]
            .owner
            .as_deref(),
        Some("Browser fixture")
    );
    assert_eq!(
        graph.ports()[&output("browser.stream", "audio-out")].media,
        Media::Audio
    );
    assert_eq!(
        graph.ports()[&output("browser.stream", "opaque")].media,
        Media::Unknown
    );
}

#[test]
fn golden_midi_and_internal_engine_link() {
    let graph = Graph::parse(MIDI).unwrap();
    assert_eq!(
        (
            graph.nodes().len(),
            graph.ports().len(),
            graph.links().len()
        ),
        (1, 2, 0)
    );
    assert_eq!(
        graph.ports()[&output("fixture:midi", "notes")].media,
        Media::Midi
    );
    assert_eq!(
        graph.ports()[&input("fixture:midi", "controls")].media,
        Media::Control
    );

    let graph = Graph::parse(ENGINE).unwrap();
    assert_eq!(
        (
            graph.nodes().len(),
            graph.ports().len(),
            graph.links().len()
        ),
        (2, 4, 1)
    );
    assert_eq!(
        graph.links()[&proposal(
            output("engine", "send"),
            input("engine.plugin", "plugin-in")
        )]
            .state
            .as_deref(),
        Some("active")
    );
}

#[test]
fn renumbered_and_reordered_dumps_are_equal() {
    let mut dump = combine(&[INTERFACE, BROWSER, MIDI, ENGINE]);
    let original = parse(&dump);
    fn renumber(value: &mut Value) {
        let id = value
            .as_u64()
            .or_else(|| value.as_str()?.parse().ok())
            .unwrap();
        *value = json!(id + 1000);
    }
    for item in &mut dump {
        renumber(&mut item["id"]);
        for field in ["output-port-id", "input-port-id"] {
            if let Some(value) = item["info"].get_mut(field) {
                renumber(value);
            }
        }
        if let Some(value) = item["info"]["props"].get_mut("node.id") {
            renumber(value);
        }
    }
    dump.reverse();
    let next = parse(&dump);
    assert_eq!(next, original);
    assert_eq!(
        original.diff(&next),
        Graph::default().diff(&Graph::default())
    );
}

#[test]
fn diff_reports_add_remove_and_change() {
    let from = parse(&combine(&[INTERFACE, BROWSER, ENGINE]));
    let mut dump = combine(&[INTERFACE, MIDI, ENGINE]);
    dump[0]["info"]["props"]["audio.rate"] = json!(44100);
    dump.last_mut().unwrap()["info"]["state"] = json!("paused");
    let to = parse(&dump);
    let diff = from.diff(&to);
    assert_eq!(diff.nodes.added, [NodeKey("fixture:midi".into())]);
    assert_eq!(diff.nodes.removed, [NodeKey("browser.stream".into())]);
    assert_eq!(diff.nodes.changed, [NodeKey("interface.sink".into())]);
    assert_eq!(
        diff.ports.changed,
        [input("interface.sink", "playback-left")]
    );
    assert_eq!(
        diff.links.changed,
        [proposal(
            output("engine", "send"),
            input("engine.plugin", "plugin-in")
        )]
    );

    let without_engine = parse(&combine(&[INTERFACE, MIDI]));
    assert_eq!(to.diff(&without_engine).links.removed, diff.links.changed);
    assert_eq!(without_engine.diff(&to).links.added, diff.links.changed);
    assert_eq!(diff.ports.added.len(), 2);
    assert_eq!(diff.ports.removed.len(), 3);
}

#[test]
fn validates_routes_and_all_link_rejections() {
    let graph = parse(&combine(&[INTERFACE, BROWSER, MIDI, ENGINE]));
    let sink = input("interface.sink", "playback-left");
    let browser = output("browser.stream", "audio-out");
    assert_eq!(
        graph.validate_link(&proposal(browser.clone(), sink.clone())),
        Ok(())
    );
    for (link, expected) in [
        (
            proposal(browser.clone(), input("missing", "in")),
            LinkError::UnknownPort,
        ),
        (
            proposal(sink.clone(), browser.clone()),
            LinkError::WrongDirection,
        ),
        (
            proposal(output("browser.stream", "opaque"), sink.clone()),
            LinkError::UnknownMedia,
        ),
        (
            proposal(output("fixture:midi", "notes"), sink),
            LinkError::MediaMismatch,
        ),
        (
            proposal(
                output("engine", "send"),
                input("engine.plugin", "plugin-in"),
            ),
            LinkError::AlreadyLinked,
        ),
        (
            proposal(
                output("engine.plugin", "plugin-out"),
                input("engine", "return"),
            ),
            LinkError::FeedbackCycle,
        ),
        (
            proposal(browser, input("browser.stream", "monitor-in")),
            LinkError::FeedbackCycle,
        ),
    ] {
        assert_eq!(graph.validate_link(&link), Err(expected));
    }
}

#[test]
fn invalid_input_has_a_position_and_a_size_limit() {
    assert!(matches!(
        Graph::parse(b"[\n false, !]"),
        Err(DumpError::Json {
            line: 2,
            column: 9,
            ..
        })
    ));
    assert_eq!(
        Graph::parse(b"[null]"),
        Err(DumpError::Object {
            index: 0,
            field: "type",
            reason: ObjectError::Invalid
        })
    );
    assert_eq!(
        Graph::parse(&vec![b' '; MAX_DUMP_BYTES + 1]),
        Err(DumpError::TooLarge {
            limit: MAX_DUMP_BYTES
        })
    );

    let mut dump = combine(&[INTERFACE]);
    dump[2]["info"]["props"]["node.id"] = json!(9000);
    assert_eq!(
        Graph::parse(&serde_json::to_vec(&dump).unwrap()),
        Err(DumpError::Object {
            index: 2,
            field: "node.id",
            reason: ObjectError::MissingReference
        })
    );
    dump[0]["info"]["props"]["node.name"] = json!("a".repeat(513));
    assert_eq!(
        Graph::parse(&serde_json::to_vec(&dump).unwrap()),
        Err(DumpError::Object {
            index: 0,
            field: "node.name",
            reason: ObjectError::Invalid
        })
    );
}
