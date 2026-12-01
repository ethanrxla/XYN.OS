//! Per-user daemon. Only the control thread owns the session and engine.
mod null;
pub use null::NullEngine;

use std::{
    env, fmt, fs, io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::{self, Scope},
    time::Duration,
};

use xyn_control::{
    EngineControl, Session,
    storage::RootedProjectStore,
    unix::{ClientDispatch, ClientReply, LocalListener, serve_client_via},
};
use xyn_protocol::{Capabilities, ErrorCode, Request};

const QUEUE_CAPACITY: usize = 16;
const CLIENT_LIMIT: usize = 64;
const POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Host configuration. All directories are absolute.
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub runtime_dir: PathBuf,
    pub projects_root: PathBuf,
    pub journal_dir: PathBuf,
    pub capabilities: Capabilities,
}

impl DaemonConfig {
    pub fn from_environment() -> Result<Self, DaemonError> {
        let runtime_dir = env::var_os("XDG_RUNTIME_DIR")
            .map(|dir| PathBuf::from(dir).join("xyn"))
            .ok_or_else(|| DaemonError::Config("set XDG_RUNTIME_DIR".into()))?;
        let projects_root = env::var_os("HOME")
            .map(|dir| PathBuf::from(dir).join("XynOS/Projects"))
            .ok_or_else(|| DaemonError::Config("set HOME or pass --projects".into()))?;
        Self::new(runtime_dir, projects_root)
    }

    /// Choose the default journal directory under the project root.
    pub fn new(runtime_dir: PathBuf, projects_root: PathBuf) -> Result<Self, DaemonError> {
        let config = Self {
            runtime_dir,
            journal_dir: projects_root.join(".xyn-daemon"),
            projects_root,
            capabilities: Capabilities::full(),
        };
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), DaemonError> {
        for (name, path) in [
            ("runtime", &self.runtime_dir),
            ("projects", &self.projects_root),
            ("journal", &self.journal_dir),
        ] {
            if !path.is_absolute() {
                return Err(DaemonError::Config(format!(
                    "{name} directory must be absolute"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum DaemonError {
    Config(String),
    Io(io::Error),
}

impl fmt::Display for DaemonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(message) => f.write_str(message),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DaemonError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Config(_) => None,
        }
    }
}

impl From<io::Error> for DaemonError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

struct Dispatch {
    request: Request,
    capabilities: Capabilities,
    reply: SyncSender<ClientReply>,
}

struct Reader {
    queue: SyncSender<Dispatch>,
    revision: Arc<AtomicU64>,
}

impl ClientDispatch for Reader {
    fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    /// O(1) queue admission and reply routing, plus the bounded request ID copy.
    fn dispatch_request(&mut self, request: Request, capabilities: &Capabilities) -> ClientReply {
        let request_id = if request.request_id.len() <= 128 {
            request.request_id.clone()
        } else {
            String::new()
        };
        let (reply, response) = mpsc::sync_channel(1);
        let message = Dispatch {
            request,
            capabilities: capabilities.clone(),
            reply,
        };
        let reason = match self.queue.try_send(message) {
            Ok(()) => match response.recv() {
                Ok(reply) => return reply,
                Err(_) => "daemon is shutting down",
            },
            Err(TrySendError::Full(_)) => "control queue is full",
            Err(TrySendError::Disconnected(_)) => "daemon is shutting down",
        };
        ClientReply::failed(request_id, self.revision(), ErrorCode::Busy, reason)
    }
}

/// Run the daemon on the calling control thread with a host-supplied engine.
pub fn run<E: EngineControl + Send + 'static>(
    engine: E,
    config: DaemonConfig,
) -> Result<(), DaemonError> {
    let keep_running = || true;
    run_until(engine, config, keep_running)
}

fn run_until<E: EngineControl>(
    engine: E,
    config: DaemonConfig,
    keep_running: impl Fn() -> bool,
) -> Result<(), DaemonError> {
    config.validate()?;
    fs::create_dir_all(&config.projects_root)?;
    let mut session =
        Session::new(engine).with_project_store(RootedProjectStore::new(&config.projects_root)?);
    let listener = LocalListener::bind(&config.runtime_dir)?;
    listener.set_nonblocking(true)?;
    let (queue, pending) = mpsc::sync_channel::<Dispatch>(QUEUE_CAPACITY);
    let revision = Arc::new(AtomicU64::new(session.revision()));

    let accepting = Arc::new(AtomicBool::new(true));
    thread::scope(|scope| -> Result<(), DaemonError> {
        let live = accepting.clone();
        let reader_revision = revision.clone();
        let acceptor = thread::Builder::new()
            .name("xynd-accept".into())
            .spawn_scoped(scope, move || {
                accept_clients(
                    scope,
                    listener,
                    config.capabilities,
                    queue,
                    reader_revision,
                    &live,
                )
            })?;
        while keep_running() && !acceptor.is_finished() {
            if let Ok(Dispatch {
                request,
                capabilities,
                reply,
            }) = pending.recv_timeout(POLL_INTERVAL)
            {
                if !keep_running() {
                    break;
                }
                let response = session.dispatch_request(request, &capabilities);
                revision.store(session.revision(), Ordering::Release);
                let _ = reply.send(response);
            }
        }
        accepting.store(false, Ordering::Release);
        let stopped = acceptor.join();
        drop(pending);
        drop(session);
        // Scoped readers leave on EOF, the frame deadline or publisher shutdown.
        stopped.map_err(|_| io::Error::other("daemon acceptor panicked"))??;
        Ok(())
    })
}

fn accept_clients<'scope>(
    scope: &'scope Scope<'scope, '_>,
    listener: LocalListener,
    capabilities: Capabilities,
    queue: SyncSender<Dispatch>,
    revision: Arc<AtomicU64>,
    accepting: &AtomicBool,
) -> io::Result<()> {
    let mut clients: Vec<thread::ScopedJoinHandle<'_, ()>> = Vec::new();
    while accepting.load(Ordering::Acquire) {
        clients.retain(|client| !client.is_finished());
        for _ in 0..CLIENT_LIMIT {
            if !accepting.load(Ordering::Acquire) || clients.len() == CLIENT_LIMIT {
                break;
            }
            let stream = match listener.accept() {
                Ok(stream) => stream,
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => return Err(err),
            };
            let mut reader = Reader {
                queue: queue.clone(),
                revision: Arc::clone(&revision),
            };
            let capabilities = capabilities.clone();
            clients.push(
                thread::Builder::new()
                    .name("xynd-client".into())
                    .spawn_scoped(scope, move || {
                        let _ = stream
                            .set_nonblocking(false)
                            .and_then(|()| serve_client_via(stream, capabilities, &mut reader));
                    })?,
            );
        }
        thread::sleep(POLL_INTERVAL);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
