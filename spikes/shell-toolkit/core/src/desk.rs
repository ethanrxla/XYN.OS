//! A control session with a fake engine, and the mixer as that session reports it.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use xyn_control::storage::{ProjectFileAccess, ProjectStore};
use xyn_control::{EngineControl, Session};
use xyn_protocol::{API_VERSION, Command, Error, ErrorCode, Request, Response, Status};

/// The project file the desk keeps, by the name the session knows it.
const FILE: &str = "demo.xyn";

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

/// The session's project file, held in memory: its checkpoint and its journal. The session saves and opens
/// through it, and nothing is written to a disk.
#[derive(Debug, Default, Clone)]
struct Memory(Arc<Mutex<(Vec<u8>, Vec<u8>)>>);

impl Memory {
    fn with<T>(&self, f: impl FnOnce(&mut Vec<u8>, &mut Vec<u8>) -> T) -> T {
        let mut file = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (checkpoint, journal) = &mut *file;
        f(checkpoint, journal)
    }
}

impl ProjectStore for Memory {
    fn read(&mut self, _path: &str) -> io::Result<Vec<u8>> {
        self.read_checkpoint()
    }

    fn write_atomic(&mut self, _path: &str, bytes: &[u8]) -> io::Result<()> {
        self.replace_checkpoint(bytes)
    }

    fn attach(
        &mut self,
        _path: &str,
        _read_only: bool,
        _take_over: bool,
    ) -> io::Result<Box<dyn ProjectFileAccess>> {
        Ok(Box::new(self.clone()))
    }
}

impl ProjectFileAccess for Memory {
    fn read_checkpoint(&self) -> io::Result<Vec<u8>> {
        self.with(|checkpoint, _| match checkpoint.is_empty() {
            true => Err(io::Error::from(io::ErrorKind::NotFound)),
            false => Ok(checkpoint.clone()),
        })
    }

    fn read_journal(&self) -> io::Result<Vec<u8>> {
        self.with(|_, journal| Ok(journal.clone()))
    }

    fn replace_checkpoint(&self, bytes: &[u8]) -> io::Result<()> {
        self.with(|checkpoint, _| *checkpoint = bytes.to_vec());
        Ok(())
    }

    fn append_journal(&self, expected_len: usize, bytes: &[u8]) -> io::Result<()> {
        self.with(|_, journal| match journal.len() == expected_len {
            true => {
                journal.extend_from_slice(bytes);
                Ok(())
            }
            false => Err(io::Error::other(
                "the journal is not the length the session expects",
            )),
        })
    }

    fn truncate_journal(&self, len: usize) -> io::Result<()> {
        self.with(|_, journal| journal.truncate(len));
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
            session: Session::new(QuietEngine).with_project_store(Memory::default()),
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

    /// Saves the project and opens it again, so that the session's undo history starts here: what was done
    /// before cannot be taken back.
    pub fn begin_here(&mut self) -> Result<(), Error> {
        self.keep()?;
        self.applied("project.open", json!({"path": FILE}))
    }

    /// Saves the project, which empties the session's journal. The session journals every edit once a file is
    /// open, and refuses edits once the journal is full, so the mixer saves after each change.
    pub fn keep(&mut self) -> Result<(), Error> {
        self.applied("project.save", json!({"path": FILE}))
    }

    fn applied(&mut self, command: &str, args: Value) -> Result<(), Error> {
        let answer = self.send(command, args);
        match (answer.status, answer.error) {
            (Status::Applied, _) => Ok(()),
            (_, Some(error)) => Err(error),
            (status, None) => Err(Error {
                code: ErrorCode::IoError,
                message: format!("the session answered {status:?} to {command} with no reason"),
                cycle_path: Vec::new(),
            }),
        }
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
