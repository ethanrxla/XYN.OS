use serde_json::json;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use xyn_trace::{
    Direction, Graph, LinkKey, NodeKey, PortKey,
    device::{DevicePolicy, Transport},
    live::Monitor,
    patch::{Edit, LinkOptions},
    patch_apply::{Applier, Error},
};

fn fixture() -> Vec<u8> {
    let mut objects = Vec::new();
    for (id, name) in [(1, "a"), (2, "b"), (3, "c")] {
        objects.push(
            json!({"id":id,"type":"PipeWire:Interface:Node","info":{"props":{"node.name":name}}}),
        );
        let direction = if id == 1 { "output" } else { "input" };
        objects.push(json!({"id":id+100,"type":"PipeWire:Interface:Port","info":{"direction":direction,
            "props":{"node.id":id,"port.name":"port","media.type":"Audio","audio.channels":1,"audio.position":["MONO"]}}}));
    }
    serde_json::to_vec(&objects).unwrap()
}

fn route(input: &str) -> LinkKey {
    let port = |node, direction| PortKey {
        node: NodeKey::named(node),
        direction,
        name: "port".into(),
    };
    LinkKey {
        output: port("a", Direction::Output),
        input: port(input, Direction::Input),
    }
}

fn executable(path: &Path, script: String) {
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

struct Fake(PathBuf, Monitor, Applier);

impl Fake {
    fn new(name: &str, fail: bool) -> Self {
        let dir = std::env::temp_dir().join(format!("xyn-patch-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let stream = dir.join("stream");
        let log = dir.join("log");
        fs::write(&stream, [fixture(), b"\n".to_vec()].concat()).unwrap();
        fs::write(&log, b"").unwrap();
        let dump = dir.join("pw-dump");
        executable(
            &dump,
            format!(
                "#!/bin/sh\nexec tail -n +1 -f -s 0.01 '{}'\n",
                stream.display()
            ),
        );
        let link = dir.join("pw-link");
        let change = |id, port| json!([{"id":id,"type":"PipeWire:Interface:Link","info":{"output-port-id":101,"input-port-id":port,"state":"active"}}]);
        let success = |id, port| {
            format!(
                "printf '%s\\n' '{}' >> '{}'",
                change(id, port),
                stream.display()
            )
        };
        executable(
            &link,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase \"$*\" in\n'--linger 101 102') {} ;;\n'--linger 101 103') {} ;;\n'--disconnect 201') printf '%s\\n' '[{{\"id\":201,\"info\":null}}]' >> '{}' ;;\n*) exit 22 ;;\nesac\n",
                log.display(),
                success(201, 102),
                if fail {
                    "exit 7".into()
                } else {
                    success(202, 103)
                },
                stream.display()
            ),
        );
        let mut monitor = Monitor::with_program(dump);
        let start = Instant::now();
        while monitor.is_stale() {
            monitor.poll().unwrap();
            assert!(start.elapsed() < Duration::from_secs(4));
            thread::sleep(Duration::from_millis(5));
        }
        Self(
            dir,
            monitor,
            Applier::with_program(link, Duration::from_millis(450)),
        )
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn dry_run_and_ordered_apply_use_only_named_links() {
    let mut fake = Fake::new("success", false);
    let base = fake.1.snapshot().unwrap().graph.clone();
    let edits = ["b", "c"].map(|target| Edit::Add {
        link: route(target),
        options: LinkOptions::default(),
    });
    let plan = base.plan_patch(&edits).unwrap();
    let preview = fake.2.dry_run(&plan, &fake.1, Transport::Idle).unwrap();
    assert_eq!(preview.expected.links().len(), 2);
    assert_eq!(preview.commands[0].args, ["--linger", "101", "102"]);
    assert_eq!(fs::read(fake.0.join("log")).unwrap(), b"");
    let report = fake.2.apply(
        &plan,
        &mut fake.1,
        Transport::Idle,
        &mut DevicePolicy::default(),
    );
    assert_eq!(report.failure, None);
    assert_eq!(report.snapshot.unwrap().graph.links().len(), 2);
    assert_eq!(
        fs::read_to_string(fake.0.join("log")).unwrap(),
        "--linger 101 102\n--linger 101 103\n"
    );
}

#[test]
fn mid_plan_failure_rolls_back_only_the_observed_addition() {
    let mut fake = Fake::new("failure", true);
    let base = fake.1.snapshot().unwrap().graph.clone();
    let edits = ["b", "c"].map(|target| Edit::Add {
        link: route(target),
        options: LinkOptions::default(),
    });
    let plan = base.plan_patch(&edits).unwrap();
    let report = fake.2.apply(
        &plan,
        &mut fake.1,
        Transport::Idle,
        &mut DevicePolicy::default(),
    );
    assert_eq!(report.failure, Some(Error::CommandFailed(Some(7))));
    assert!(report.rollback_failures.is_empty());
    assert_eq!(report.snapshot.unwrap().graph, base);
    assert_eq!(
        fs::read_to_string(fake.0.join("log")).unwrap(),
        "--linger 101 102\n--linger 101 103\n--disconnect 201\n"
    );
}

#[test]
fn refuses_a_plan_validated_against_another_graph_and_recording_edits() {
    let mut fake = Fake::new("stale", false);
    let graph = Graph::default();
    let unrelated = graph.plan_patch(&[]).unwrap();
    let report = fake.2.apply(
        &unrelated,
        &mut fake.1,
        Transport::Idle,
        &mut DevicePolicy::default(),
    );
    assert_eq!(report.failure, Some(Error::SnapshotChanged));
    let base = fake.1.snapshot().unwrap().graph.clone();
    let plan = base
        .plan_patch(&[Edit::Add {
            link: route("b"),
            options: LinkOptions::default(),
        }])
        .unwrap();
    let report = fake.2.apply(
        &plan,
        &mut fake.1,
        Transport::Recording,
        &mut DevicePolicy::default(),
    );
    assert_eq!(report.failure, Some(Error::Recording));
    assert_eq!(fs::read(fake.0.join("log")).unwrap(), b"");
}
