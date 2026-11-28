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
    let mode = fs::read_to_string(&path).expect("fixture mode");
    match mode.trim() {
        "success" => println!("{MANIFEST}"),
        "hang" => {
            fs::write(path.with_extension("pid"), process::id().to_string()).expect("ready marker");
            loop { thread::sleep(Duration::from_secs(60)); }
        }
        "crash" => process::abort(),
        "bad-exit" => process::exit(17),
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
