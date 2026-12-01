use std::{
    env, fs,
    io::{BufRead, BufReader},
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

const STREAM: &[u8] = include_bytes!("fixtures/monitor-synthetic.json-stream");

#[test]
fn trace_helper_once_and_follow_emit_graphs_in_batch_order() {
    let temp = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let monitor = temp.path().join("pw-dump");
    let input = temp.path().join("stream");
    fs::write(&input, STREAM).unwrap();
    fs::write(
        &monitor,
        format!(
            "#!/bin/sh\n[ \"$1\" = --monitor ] || exit 4\nexec cat '{}'\n",
            input.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&monitor, fs::Permissions::from_mode(0o700)).unwrap();
    let path = env::join_paths(
        std::iter::once(temp.path().into()).chain(env::split_paths(&env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let tool = env!("CARGO_BIN_EXE_xyn-trace");
    let command = |arg| {
        let mut command = Command::new(tool);
        command.arg(arg).env("PATH", &path);
        command
    };
    let help = command("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout).unwrap().contains("--follow"));
    assert_eq!(command("--wrong").output().unwrap().status.code(), Some(2));

    let once = command("--once").output().unwrap();
    assert!(once.status.success(), "{once:?}");
    let first: Value = serde_json::from_slice(&once.stdout).unwrap();
    assert_eq!(first["source"], "live");
    assert_eq!(first["stale"], false);
    assert_eq!(first["graph"]["links"].as_array().unwrap().len(), 1);

    let mut child = command("--follow").stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let snapshots: Vec<Value> = (0..4)
        .map(|_| serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap())
        .collect();
    assert_eq!(snapshots[0], first);
    assert!(snapshots.iter().all(|row| row["stale"] == false));
    let counts: Vec<_> = snapshots
        .iter()
        .map(|row| row["graph"]["links"].as_array().unwrap().len())
        .collect();
    assert_eq!(counts, [1, 1, 0, 1]);
    drop(lines);
    let deadline = Instant::now() + Duration::from_secs(3);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("follow did not exit on a closed output pipe");
        }
        thread::sleep(Duration::from_millis(5));
    };
    assert!(status.success());
}
