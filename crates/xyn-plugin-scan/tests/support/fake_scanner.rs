use std::{env, fs, io::{self, Write}, path::PathBuf, process, thread, time::Duration};

const MANIFEST: &str = r#"{"vendor":"Fixture Audio","name":"Gain fixture","format":"VST3","uid":"fixture.gain","version":"1.2","parameters":[{"id":"gain","name":"Gain","min":0,"max":1,"default":0.5}]}"#;

fn flood(mut stream: impl Write) {
    loop {
        stream.write_all(&[b'x'; 8192]).expect("write synthetic overflow");
        stream.flush().expect("flush synthetic overflow");
    }
}

fn main() {
    let path = PathBuf::from(env::args_os().nth(1).expect("fixture path"));
    if path == std::path::Path::new("--sandbox-fixture-noop") {
        return;
    }
    let mode = fs::read_to_string(&path).expect("fixture mode");
    match mode.lines().next().expect("fixture mode").trim() {
        "success" => println!("{MANIFEST}"),
        "hang" => {

            loop { thread::sleep(Duration::from_secs(60)); }
        }
        "sandbox-filesystem" => {
            let external = PathBuf::from(mode.lines().nth(1).expect("external fixture"));
            let written = path.with_extension("outside-write");
            let readable = fs::read(&external).is_ok();
            let writable = fs::write(written, b"outside probe").is_ok();
            assert!(fs::write("inside", b"test").is_ok());
            report_probes(&[("outside_read",readable),("outside_write",writable)]);
        }
        "sandbox-env-network" => {
            let leaked = env::vars_os().any(|(key,_)| key != "LANG" && key != "LC_ALL" && key != "TMPDIR");
            let udp = std::net::UdpSocket::bind(("127.0.0.1",0)).is_ok();
            let unix = std::os::unix::net::UnixDatagram::pair().is_ok();
            report_probes(&[("environment_leak",leaked),("udp_socket",udp),("unix_socket",unix)]);
        }
        "sandbox-memory" => {
            let mut bytes=Vec::<u8>::new();
            let acquired = bytes.try_reserve_exact(512 * 1024 * 1024).is_ok();
            report_probes(&[("oversized_reserve",acquired)]);
        }
        "sandbox-process" => {
            // One bounded spawn probe. If it unexpectedly succeeds it immediately exits.
            let result = process::Command::new(env::current_exe().unwrap()).arg("--sandbox-fixture-noop").status();
            report_probes(&[("child_started",result.is_ok()),("process_limit",result.err().is_some_and(|e|e.kind() == io::ErrorKind::WouldBlock))]);
        }
        "crash" => process::abort(),
        "bad-exit" => process::exit(17),
        "exit-126" => process::exit(126),
        "exit-127" => process::exit(127),
        "garbage" => println!("scanner did not return a manifest"),
        "flood-stdout" => flood(io::stdout().lock()),
        "flood-stderr" => flood(io::stderr().lock()),
        "trailing-json" => println!("{MANIFEST} {{}}"),
        "unknown-field" => println!("{{\"unexpected\":true,{}", &MANIFEST[1..]),
        "bad-range" => println!("{}", MANIFEST.replace("\"default\":0.5", "\"default\":2")),
        "duplicate-parameter" => println!("{}", MANIFEST.replace("}]", "},{\"id\":\"gain\",\"name\":\"Other\",\"min\":0,\"max\":1,\"default\":0}]")),
        "array-parameter" => println!("{}", MANIFEST.replace("{\"id\":\"gain\",\"name\":\"Gain\",\"min\":0,\"max\":1,\"default\":0.5}", "[\"gain\",\"Gain\",0,1,0.5]")),
        _ => panic!("unknown fixture mode"),
    }
}

fn report_probes(values: &[(&str,bool)]) {
    let params=values.iter().map(|(id,value)| format!(
        r#"{{"id":"{id}","name":"{id}","min":0,"max":1,"default":{}}}"#, u32::from(*value)
    )).collect::<Vec<_>>().join(",");
    println!(r#"{{"vendor":"Fixture Audio","name":"Sandbox checks","format":"VST3","uid":"fixture.check","version":"1","parameters":[{params}]}}"#);
}
