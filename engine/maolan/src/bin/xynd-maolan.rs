//! `xynd-maolan`: the XynOS control service with the Maolan engine.
//!
//! It serves the real session (project model, history, events, storage) on the local socket
//! `xyn`, `xyn-tui` and `xyn-control-mcp` use, and the session drives a Maolan engine that plays
//! through the chosen ALSA device (PipeWire's by default).
//!
//! Stand-in until Codex 2's `xyn-daemon` library lands (wiring plan, prompt 31): this serves one
//! client at a time, as the silent preview does, and has no journal recovery, readiness
//! notification or engine health route yet. Then this file becomes a call to
//! `xyn_daemon::run(MaolanEngine::start(..), config)`.

use std::{
    env, fs, io,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
};

use xyn_control::{
    Session,
    storage::RootedProjectStore,
    unix::{LocalListener, serve_client},
};
use xyn_engine_maolan::{Backend, DeviceConfig, MaolanEngine};

const USAGE: &str = "usage: xynd-maolan [--projects ABSOLUTE-DIR] [--engine-dir ABSOLUTE-DIR] \
                     [--device ALSA-PCM] [--input-device ALSA-PCM] [--rate HZ] \
                     [--period FRAMES] [--periods N]\n\
                     --input-device defaults to `null` (silence): recording is not wired yet, \
                     so no capture device is opened";

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn absolute(path: PathBuf, what: &str) -> io::Result<PathBuf> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(invalid(format!("{what} must be an absolute path")))
    }
}

/// Bind the runtime socket. A socket file left by a service that died is replaced; one that
/// still accepts connections belongs to a running service.
fn bind(runtime: &Path) -> io::Result<LocalListener> {
    match LocalListener::bind(runtime) {
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            let socket = runtime.join("control.sock");
            if UnixStream::connect(&socket).is_ok() {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!(
                        "a control service is already running at {}",
                        socket.display()
                    ),
                ));
            }
            fs::remove_file(&socket)?;
            LocalListener::bind(runtime)
        }
        result => result,
    }
}

struct Options {
    projects: Option<PathBuf>,
    engine_dir: Option<PathBuf>,
    device: DeviceConfig,
}

fn parse() -> io::Result<Option<Options>> {
    let mut options = Options {
        projects: None,
        engine_dir: None,
        device: DeviceConfig::default(),
    };
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let flag = arg.to_str().ok_or_else(|| invalid(USAGE))?.to_owned();
        if matches!(flag.as_str(), "--help" | "-h") {
            println!("{USAGE}");
            return Ok(None);
        }
        let value = args.next().ok_or_else(|| invalid(USAGE))?;
        let text = || value.to_str().ok_or_else(|| invalid(USAGE));
        let number = |what: &str| {
            text()?
                .parse::<usize>()
                .map_err(|_| invalid(format!("{what} must be a whole number")))
        };
        match flag.as_str() {
            "--projects" => options.projects = Some(absolute(value.clone().into(), "--projects")?),
            "--engine-dir" => {
                options.engine_dir = Some(absolute(value.clone().into(), "--engine-dir")?);
            }
            "--device" => options.device.device = text()?.to_owned(),
            "--input-device" => options.device.input_device = Some(text()?.to_owned()),
            "--rate" => {
                options.device.sample_rate_hz = u32::try_from(number("--rate")?)
                    .map_err(|_| invalid("--rate is out of range"))?;
            }
            "--period" => options.device.period_frames = number("--period")?,
            "--periods" => options.device.nperiods = number("--periods")?,
            _ => return Err(invalid(USAGE)),
        }
    }
    Ok(Some(options))
}

fn home() -> io::Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| invalid("set HOME or pass --projects and --engine-dir"))
        .and_then(|home| absolute(home, "HOME"))
}

fn main() -> io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "warn,xyn_engine_maolan=info".into()),
        )
        .with_writer(io::stderr)
        .init();
    let Some(options) = parse()? else {
        return Ok(());
    };
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| invalid("set XDG_RUNTIME_DIR"))
        .and_then(|dir| absolute(dir, "XDG_RUNTIME_DIR"))?
        .join("xyn");
    let projects = match options.projects {
        Some(dir) => dir,
        None => home()?.join("XynOS/Projects"),
    };
    // Maolan's own session files (recordings, peak caches): engine state, not project data.
    let engine_dir = match options.engine_dir {
        Some(dir) => dir,
        None => match env::var_os("XDG_STATE_HOME") {
            Some(state) => absolute(state.into(), "XDG_STATE_HOME")?,
            None => home()?.join(".local/state"),
        }
        .join("xyn/maolan"),
    };
    fs::create_dir_all(&projects)?;
    let engine = MaolanEngine::start(options.device.clone(), &engine_dir, &projects)
        .map_err(|err| io::Error::other(format!("audio engine: {err}")))?;
    let info = engine.backend().device();
    let mut session = Session::new(engine).with_project_store(RootedProjectStore::new(&projects)?);
    let listener = bind(&runtime)?;
    eprintln!(
        "xynd-maolan: {} on {} ({} Hz, {} frames); socket {}, projects {}",
        xyn_engine_maolan::MAOLAN_VERSION,
        options.device.device,
        info.sample_rate_hz,
        info.period_frames,
        listener.path().display(),
        projects.display()
    );
    loop {
        match listener.accept() {
            Ok(stream) => {
                if let Err(error) = serve_client(stream, &mut session) {
                    eprintln!("xynd-maolan: client: {error}");
                }
            }
            Err(error) => eprintln!("xynd-maolan: accept: {error}"),
        }
    }
}
