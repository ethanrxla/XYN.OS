mod repl;

use std::{
    env,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

use xyn_cli::{Result, SocketClient, fresh_id, socket_path};
use xyn_protocol::Response;
use xyn_script::{Bindings, MAX_SOURCE_BYTES, lower};

const USAGE: &str =
    "Usage: xyn [--socket PATH] [--bindings FILE] [get | run FILE | -c SCRIPT | repl]";

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("xyn: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut socket = None;
    let mut bindings = None;
    let command = loop {
        match args.next() {
            Some(arg) if arg == "--socket" => {
                socket = Some(PathBuf::from(args.next().ok_or(USAGE)?))
            }
            Some(arg) if arg == "--bindings" => {
                bindings = Some(PathBuf::from(args.next().ok_or(USAGE)?))
            }
            arg => break arg,
        }
    };
    if matches!(
        command.as_deref().and_then(|arg| arg.to_str()),
        Some("-h" | "--help")
    ) && args.next().is_none()
    {
        println!("{USAGE}");
        return Ok(());
    }
    let argument = args.next();
    let mode = match (
        command.as_deref().and_then(|arg| arg.to_str()),
        argument,
        args.next(),
    ) {
        (None, None, None) if command.is_none() => Mode::Repl,
        (Some("repl"), None, None) => Mode::Repl,
        (Some("get"), None, None) => Mode::Get,
        (Some("run"), Some(file), None) => Mode::Run(PathBuf::from(file)),
        (Some("-c"), Some(source), None) => {
            Mode::Inline(source.into_string().map_err(|_| "script must be UTF-8")?)
        }
        _ => return Err(USAGE.into()),
    };
    let socket = socket_path(socket)?;
    let bindings = bindings
        .map(|path| -> Result<Bindings> {
            let input = read_text(&path, xyn_protocol::MAX_MESSAGE_BYTES)?;
            xyn_protocol::check_json_limits(input.as_bytes())?;
            serde_json::from_str(&input)
                .map_err(|error| format!("{}: {error}", path.display()).into())
        })
        .transpose()?
        .unwrap_or_default();
    let client = Client {
        transport: SocketClient::new(socket),
        bindings,
    };

    match mode {
        Mode::Repl => repl::run(&client),
        Mode::Get => print_response(&client.query("project.get")?),
        Mode::Run(path) => {
            let source = read_text(&path, MAX_SOURCE_BYTES)?;
            print_response(&client.script(&source, &path.display().to_string())?)
        }
        Mode::Inline(source) => print_response(&client.script(&source, "-c")?),
    }
}

enum Mode {
    Repl,
    Get,
    Run(PathBuf),
    Inline(String),
}

/// Read at most O(limit) bytes from an explicitly selected input file.
fn read_text(path: &Path, limit: usize) -> Result<String> {
    let mut text = String::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_string(&mut text))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if text.len() > limit {
        return Err(format!("{}: input exceeds {limit} bytes", path.display()).into());
    }
    Ok(text)
}

struct Client {
    transport: SocketClient,
    bindings: Bindings,
}

impl Client {
    fn query(&self, route: &str) -> Result<Response> {
        self.transport.query(route)
    }

    /// O(source + snapshot + planner edit costs). Send against a fresh revision once.
    fn script(&self, source: &str, label: &str) -> Result<Response> {
        let snapshot = self.query("project.get")?;
        let mut id_error = None;
        let planned = lower(source, &snapshot, &self.bindings, fresh_id()?, || {
            fresh_id().unwrap_or_else(|error| {
                id_error = Some(error);
                String::new()
            })
        });
        if let Some(error) = id_error {
            return Err(error.into());
        }
        let request = planned.map_err(|error| {
            let prefix = &source[..error.span.start];
            let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
            let column = prefix
                .rsplit('\n')
                .next()
                .unwrap_or_default()
                .chars()
                .count()
                + 1;
            format!("{label}:{line}:{column}: {error}")
        })?;
        self.transport.send(&request)
    }
}

fn print_response(response: &Response) -> Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, response)?;
    use io::Write;
    writeln!(stdout)?;
    Ok(())
}
