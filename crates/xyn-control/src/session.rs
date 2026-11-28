use std::collections::VecDeque;

use serde_json::Value;
use xyn_protocol::{
    API_VERSION, Command, Error, ErrorCode, MAX_MESSAGE_BYTES, PluginInstance, PluginParameter,
    Request, Response, Status,
};

use crate::project::{Project, error};

const RECEIPTS: usize = 128;
const MAX_RECEIPT_BYTES: usize = 8192;

/// Engine adapter called exclusively on the control thread.
pub trait EngineControl {
    /// Validate engine-specific capabilities (including plugin parameters and bus/channel counts)
    /// and apply the prepared command atomically. Return success only after actual application.
    /// An error guarantees that the command had no effect and cannot apply later. Use the
    /// bounded SPSC handoff in `crate::rt` for work that needs the audio callback.
    fn apply(&mut self, command: &Command) -> Result<(), Error>;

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
    revision: u64,
    receipts: VecDeque<(Request, Response)>,
}

impl<E: EngineControl> Session<E> {
    pub fn new(engine: E) -> Self {
        Self {
            engine,
            project: Project::default(),
            revision: 0,
            receipts: VecDeque::new(),
        }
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
        let is_query = matches!(command, Command::ProjectGet(_) | Command::FxParameters(_));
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
            return serde_json::to_value(&self.project)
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

        let next = self
            .revision
            .checked_add(1)
            .ok_or_else(|| error(ErrorCode::ResourceLimit, "project revision exhausted"))?;
        let mut staged = self.project.clone();
        staged.apply(command)?;
        // Keep an accepted project small enough to retrieve as a single native response.
        if serde_json::to_vec(&staged).map_or(true, |bytes| bytes.len() > MAX_MESSAGE_BYTES - 4096)
        {
            return Err(error(
                ErrorCode::ResourceLimit,
                "project snapshot exceeds response limit",
            ));
        }
        self.engine.apply(command)?;
        self.project = staged;
        self.revision = next;
        Ok(None)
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
