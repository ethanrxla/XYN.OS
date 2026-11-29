mod repl;

use std::{
    env,
    error::Error,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

use serde_json::json;
use xyn_protocol::{Request, Response, Status, tool_request};
use xyn_script::{Bindings, MAX_SOURCE_BYTES, lower};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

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
    let socket = socket
        .or_else(|| {
            env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("xyn/control.sock"))
        })
        .filter(|path| path.is_absolute())
        .ok_or("set XDG_RUNTIME_DIR or pass an absolute --socket path")?;
    let bindings = bindings
        .map(|path| -> Result<Bindings> {
            let input = read_text(&path, xyn_protocol::MAX_MESSAGE_BYTES)?;
            xyn_protocol::check_json_limits(input.as_bytes())?;
            serde_json::from_str(&input)
                .map_err(|error| format!("{}: {error}", path.display()).into())
        })
        .transpose()?
        .unwrap_or_default();
    let client = Client { socket, bindings };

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
    socket: PathBuf,
    bindings: Bindings,
}

impl Client {
    fn query(&self, route: &str) -> Result<Response> {
        let mut response = self.send(&tool_request(fresh_id()?, route.into(), json!({}), None))?;
        if route != "project.get"
            || response
                .result
                .as_ref()
                .and_then(|value| value.get("projectChunks"))
                .is_none()
        {
            return Ok(response);
        }
        let mut encoded = String::new();
        let mut page = response.result.take().ok_or("missing project page")?;
        loop {
            let strings = page["projectChunks"]
                .as_array()
                .ok_or("invalid project page")?;
            for chunk in strings {
                encoded.push_str(chunk.as_str().ok_or("invalid project page chunk")?);
            }
            // The server's migrated model may exceed a single frame, but remains
            // bounded by the checkpoint and model limits.
            if encoded.len() > 4 * xyn_control::storage::MAX_CHECKPOINT_BYTES {
                return Err("paged project exceeds client size limit".into());
            }
            if page["nextCursor"].is_null() {
                response.result = Some(serde_json::from_str(&encoded)?);
                return Ok(response);
            }
            let cursor = page["nextCursor"]
                .as_u64()
                .ok_or("invalid project page cursor")?;
            if cursor != encoded.len() as u64 || strings.is_empty() {
                return Err("invalid project page cursor".into());
            }
            page = self
                .send(&tool_request(
                    fresh_id()?,
                    route.into(),
                    json!({"cursor":cursor}),
                    Some(response.revision),
                ))?
                .result
                .ok_or("missing project page")?;
        }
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
        self.send(&request)
    }

    /// O(request bytes + response bytes) using the native framing implementation.
    fn send(&self, request: &Request) -> Result<Response> {
        let response = xyn_control::unix::call(&self.socket, request)
            .map_err(|error| format!("{}: {error}", self.socket.display()))?;
        if response.request_id != request.request_id {
            return Err("control service returned a different request ID".into());
        }
        match response.status {
            Status::Applied => Ok(response),
            Status::Accepted => Err(format!(
                "request {} was accepted and is awaiting application",
                request.request_id
            )
            .into()),
            Status::Failed => {
                let error = response
                    .error
                    .ok_or("control service omitted error details")?;
                Err(format!(
                    "{} at revision {}: {}",
                    serde_json::to_value(error.code)?
                        .as_str()
                        .unwrap_or("control error"),
                    response.revision,
                    error.message
                )
                .into())
            }
        }
    }
}

fn print_response(response: &Response) -> Result<()> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, response)?;
    use io::Write;
    writeln!(stdout)?;
    Ok(())
}

/// Generate a UUID v4 with O(1) work on the client side.
fn fresh_id() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p] = bytes;
    Ok(format!(
        "{a:02x}{b:02x}{c:02x}{d:02x}-{e:02x}{f:02x}-{g:02x}{h:02x}-{i:02x}{j:02x}-{k:02x}{l:02x}{m:02x}{n:02x}{o:02x}{p:02x}"
    ))
}
