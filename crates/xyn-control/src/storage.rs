use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xyn_protocol::MAX_MESSAGE_BYTES;

use crate::project::Project;

const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckpointRef<'a> {
    schema_version: u32,
    project: &'a Project,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Checkpoint {
    schema_version: u32,
    project: Project,
}

/// Atomically replace a host-configured checkpoint from a same-directory temporary file.
pub(crate) fn save(path: &Path, project: &Project, nonce: &str) -> io::Result<()> {
    require_regular_file(path, true)?;
    let checkpoint = CheckpointRef {
        schema_version: SCHEMA_VERSION,
        project,
    };
    let bytes = serde_json::to_vec(&checkpoint).map_err(io::Error::other)?;
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "checkpoint exceeds size limit",
        ));
    }
    let temp = path.with_file_name(format!(".xyn-checkpoint-{nonce}.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let temp = TemporaryFile(temp);
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp.0, path)
}

pub(crate) fn load(path: &Path) -> io::Result<Project> {
    require_regular_file(path, false)?;
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_MESSAGE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "checkpoint exceeds size limit",
        ));
    }
    let checkpoint: Checkpoint = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    if checkpoint.schema_version != SCHEMA_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported checkpoint schema",
        ));
    }
    Ok(checkpoint.project)
}

fn require_regular_file(path: &Path, missing_ok: bool) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "checkpoint path must be a regular file",
        )),
        Err(err) if missing_ok && err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

struct TemporaryFile(PathBuf);

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
