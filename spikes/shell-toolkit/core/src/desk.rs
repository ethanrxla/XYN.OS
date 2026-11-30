//! A control session with a fake engine, and the mixer as that session reports it.

use serde_json::{Value, json};
use xyn_control::{EngineControl, Session};
use xyn_protocol::{API_VERSION, Command, Error, Request, Response, Status};

/// An engine that accepts every command and plays nothing. The session in front of it still validates
/// each request and keeps the project, which is all the shell sees of an engine.
#[derive(Debug, Default)]
pub struct QuietEngine;

impl EngineControl for QuietEngine {
    fn apply(&mut self, _command: &Command) -> Result<(), Error> {
        Ok(())
    }

    fn restore_project(&mut self, _snapshot: &Value) -> Result<(), Error> {
        Ok(())
    }
}

/// The session and a counter for request ids.
pub struct Desk {
    session: Session<QuietEngine>,
    sent: u64,
}

impl std::fmt::Debug for Desk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Desk")
            .field("sent", &self.sent)
            .finish_non_exhaustive()
    }
}

impl Default for Desk {
    fn default() -> Self {
        Self::new()
    }
}

impl Desk {
    pub fn new() -> Self {
        Self {
            session: Session::new(QuietEngine),
            sent: 0,
        }
    }

    /// Sends one command and returns the session's answer.
    pub fn send(&mut self, command: &str, args: Value) -> Response {
        self.sent += 1;
        self.session.dispatch(Request {
            api_version: API_VERSION,
            request_id: format!("shell-{}", self.sent),
            expected_revision: None,
            command: command.to_owned(),
            args,
            transaction_id: None,
        })
    }

    /// The project as the session holds it now.
    pub fn snapshot(&mut self) -> Result<Value, Error> {
        let answer = self.send("project.get", json!({}));
        match (answer.status, answer.result, answer.error) {
            (Status::Applied, Some(result), _) => Ok(result),
            (_, _, Some(error)) => Err(error),
            _ => unreachable!(
                "an answer that is neither applied with a result nor failed with an error"
            ),
        }
    }
}
