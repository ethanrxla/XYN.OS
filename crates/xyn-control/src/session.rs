use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use xyn_protocol::{
    API_VERSION, Command, Error, ErrorCode, EventReplay, EventsSince, MAX_MESSAGE_BYTES,
    PluginInstance, PluginParameter, ProjectEvent, Request, Response, Status,
};

use crate::project::{Project, error};
use crate::storage;

const RECEIPTS: usize = 128;
const MAX_RECEIPT_BYTES: usize = 8192;
// Each mutation is at most MAX_RECEIPT_BYTES, leaving room for the response envelope.
const EVENT_HISTORY: usize = 64;

fn session_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{}-{started}-{sequence}", std::process::id())
}

/// Engine adapter called exclusively on the control thread.
pub trait EngineControl {
    /// Validate engine-specific capabilities (including plugin parameters and bus/channel counts)
    /// and apply the prepared command atomically. Return success only after actual application.
    /// An error guarantees that the command had no effect and cannot apply later. Use the
    /// bounded SPSC handoff in `crate::rt` for work that needs the audio callback.
    fn apply(&mut self, command: &Command) -> Result<(), Error>;

    /// Replace the active project atomically with a validated checkpoint. Commands
    /// describe its contents from an empty project. An error leaves the active engine
    /// state unchanged and guarantees the restore cannot apply later.
    fn restore_project(&mut self, _commands: &[Command]) -> Result<(), Error> {
        Err(error(
            ErrorCode::Unsupported,
            "engine project restore unavailable",
        ))
    }

    /// Discover the IDs that `fx.setParam` accepts for this instance, off the audio thread.
    fn plugin_parameters(
        &mut self,
        _instance: &PluginInstance,
    ) -> Result<Vec<PluginParameter>, Error> {
        Err(error(
            ErrorCode::Unsupported,
            "plugin parameter discovery unavailable",
        ))
    }
}

/// The single writer for one active project and its versioned Control API.
#[derive(Debug)]
pub struct Session<E> {
    engine: E,
    project: Project,
    project_file: Option<PathBuf>,
    revision: u64,
    session_id: String,
    events: VecDeque<ProjectEvent>,
    receipts: VecDeque<(Request, Response)>,
}

impl<E: EngineControl> Session<E> {
    pub fn new(engine: E) -> Self {
        Self {
            engine,
            project: Project::default(),
            project_file: None,
            revision: 0,
            session_id: session_id(),
            events: VecDeque::with_capacity(EVENT_HISTORY),
            receipts: VecDeque::new(),
        }
    }

    /// Enable checkpoint storage at a host-selected absolute file path. The caller
    /// supplies an existing trusted parent directory. Clients cannot choose paths.
    pub fn with_project_file(mut self, path: PathBuf) -> std::io::Result<Self> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "expected an absolute checkpoint file path",
            ));
        }
        self.project_file = Some(path);
        Ok(self)
    }

    pub fn dispatch(&mut self, request: Request) -> Response {
        if request.api_version != API_VERSION {
            return self.failed(
                request.request_id,
                error(ErrorCode::Unsupported, "unsupported API version"),
            );
        }
        if request.request_id.trim().is_empty() || request.request_id.len() > 128 {
            return self.failed(
                String::new(),
                error(ErrorCode::InvalidArgument, "invalid request ID"),
            );
        }
        if let Some((previous, receipt)) = self
            .receipts
            .iter()
            .find(|(previous, _)| previous.request_id == request.request_id)
        {
            if previous == &request {
                return receipt.clone();
            }
            return self.failed(
                request.request_id,
                error(
                    ErrorCode::InvalidArgument,
                    "request ID already used for another command",
                ),
            );
        }
        let command = match Command::decode(&request) {
            Ok(command) => command,
            Err(err) => return self.failed(request.request_id, err),
        };
        let is_query = matches!(
            command,
            Command::ProjectGet(_) | Command::EventsSince(_) | Command::FxParameters(_)
        );
        if !is_query
            && serde_json::to_vec(&request).map_or(true, |bytes| bytes.len() > MAX_RECEIPT_BYTES)
        {
            return self.failed(
                request.request_id,
                error(
                    ErrorCode::ResourceLimit,
                    "command exceeds mutation size limit",
                ),
            );
        }
        let response = match self.execute(&request, &command) {
            Ok(result) => Response {
                request_id: request.request_id.clone(),
                revision: self.revision,
                status: Status::Applied,
                result,
                error: None,
            },
            Err(err) => self.failed(request.request_id.clone(), err),
        };
        if !is_query {
            if self.receipts.len() == RECEIPTS {
                self.receipts.pop_front();
            }
            self.receipts.push_back((request, response.clone()));
        }
        response
    }

    fn execute(&mut self, request: &Request, command: &Command) -> Result<Option<Value>, Error> {
        if request.transaction_id.is_some() {
            return Err(error(
                ErrorCode::Unsupported,
                "transactions are not implemented",
            ));
        }
        if request
            .expected_revision
            .is_some_and(|revision| revision != self.revision)
        {
            return Err(error(
                ErrorCode::RevisionConflict,
                "refresh the project snapshot",
            ));
        }
        if matches!(command, Command::ProjectGet(_)) {
            let mut snapshot = serde_json::to_value(&self.project)
                .map_err(|err| error(ErrorCode::IoError, err.to_string()))?;
            snapshot["sessionId"] = Value::String(self.session_id.clone());
            return Ok(Some(snapshot));
        }
        if let Command::EventsSince(cursor) = command {
            return serde_json::to_value(self.replay(cursor))
                .map(Some)
                .map_err(|err| error(ErrorCode::IoError, err.to_string()));
        }

        if let Command::FxParameters(instance) = command {
            self.project.require_instance(instance)?;
            let parameters = self.engine.plugin_parameters(instance)?;
            let payload = serde_json::to_value(parameters)
                .map_err(|err| error(ErrorCode::IoError, err.to_string()))?;
            if serde_json::to_vec(&payload)
                .map_or(true, |bytes| bytes.len() > MAX_MESSAGE_BYTES - 4096)
            {
                return Err(error(
                    ErrorCode::ResourceLimit,
                    "parameter list exceeds response limit",
                ));
            }
            return Ok(Some(payload));
        }

        if matches!(command, Command::ProjectSave(_)) {
            storage::save(self.project_file()?, &self.project, &session_id())
                .map_err(|err| error(ErrorCode::IoError, err.to_string()))?;
            return Ok(None);
        }
        let next = self
            .revision
            .checked_add(1)
            .ok_or_else(|| error(ErrorCode::ResourceLimit, "project revision exhausted"))?;
        if matches!(command, Command::ProjectOpen(_)) {
            let (project, commands) = storage::load(self.project_file()?)
                .map_err(|err| error(ErrorCode::LoadFailed, err.to_string()))?
                .restore()?;
            self.require_readable_snapshot(&project)?;
            self.engine.restore_project(&commands)?;
            self.project = project;
            self.revision = next;
            self.session_id = session_id();
            self.events.clear();
            return Ok(None);
        }
        let mut staged = self.project.clone();
        staged.apply(command)?;
        self.require_readable_snapshot(&staged)?;
        self.engine.apply(command)?;
        self.project = staged;
        self.revision = next;
        if self.events.len() == EVENT_HISTORY {
            self.events.pop_front();
        }
        self.events.push_back(ProjectEvent {
            revision: next,
            request_id: request.request_id.clone(),
            command: request.command.clone(),
            args: request.args.clone(),
        });
        Ok(None)
    }

    fn project_file(&self) -> Result<&Path, Error> {
        self.project_file.as_deref().ok_or_else(|| {
            error(
                ErrorCode::Unsupported,
                "project checkpoint path is not configured",
            )
        })
    }

    fn require_readable_snapshot(&self, project: &Project) -> Result<(), Error> {
        // Keep an accepted project small enough to retrieve as a single native response.
        if serde_json::to_vec(project).map_or(true, |bytes| bytes.len() > MAX_MESSAGE_BYTES - 4096)
        {
            return Err(error(
                ErrorCode::ResourceLimit,
                "project snapshot exceeds response limit",
            ));
        }
        Ok(())
    }

    /// O(history) time and at most EVENT_HISTORY retained mutations. A new session
    /// invalidates the previous cursor even if its revision happens to match.
    fn replay(&self, cursor: &EventsSince) -> EventReplay {
        let oldest_cursor = self.revision - self.events.len() as u64;
        let reset_required = cursor.session_id != self.session_id
            || !(oldest_cursor..=self.revision).contains(&cursor.after_revision);
        let events = if reset_required {
            Vec::new()
        } else {
            self.events
                .iter()
                .filter(|event| event.revision > cursor.after_revision)
                .cloned()
                .collect()
        };
        EventReplay {
            session_id: self.session_id.clone(),
            reset_required,
            events,
        }
    }

    pub(crate) fn failed(&self, request_id: String, error: Error) -> Response {
        Response {
            request_id,
            status: Status::Failed,
            revision: self.revision,
            result: None,
            error: Some(error),
        }
    }
}
