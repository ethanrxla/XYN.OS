use serde::{Deserialize, Serialize};
use serde_json::Value;
use xyn_protocol::{Error, ErrorCode, MAX_MESSAGE_BYTES};

use crate::project::{Project, error};

const SCHEMA_VERSION: u32 = 2;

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
    project: Value,
}

/// O(model size) serialization. Store only project data, without session history.
pub(crate) fn encode(project: &Project) -> Result<Vec<u8>, Error> {
    let bytes = serde_json::to_vec(&CheckpointRef {
        schema_version: SCHEMA_VERSION,
        project,
    })
    .map_err(|err| error(ErrorCode::IoError, err.to_string()))?;
    check_size(&bytes)?;
    Ok(bytes)
}

/// O(file size) decoding plus model validation before an engine restore is attempted.
pub(crate) fn decode(bytes: &[u8]) -> Result<Project, Error> {
    check_size(bytes)?;
    let mut checkpoint: Checkpoint = serde_json::from_slice(bytes).map_err(load_error)?;
    if checkpoint.schema_version == 1 {
        let old_project = checkpoint
            .project
            .as_object_mut()
            .ok_or_else(|| error(ErrorCode::LoadFailed, "project must be a JSON object"))?;
        if old_project.contains_key("patterns") || old_project.contains_key("clips") {
            return Err(error(
                ErrorCode::LoadFailed,
                "version 1 projects cannot contain timeline fields",
            ));
        }
        old_project.insert("patterns".into(), serde_json::json!({}));
        old_project.insert("clips".into(), serde_json::json!({}));
    } else if checkpoint.schema_version != SCHEMA_VERSION {
        return Err(error(
            ErrorCode::Unsupported,
            format!(
                "unsupported project schema version {}",
                checkpoint.schema_version
            ),
        ));
    }
    let project: Project = serde_json::from_value(checkpoint.project).map_err(load_error)?;
    project
        .validate_checkpoint()
        .map_err(|err| error(ErrorCode::LoadFailed, err.message))
}

fn check_size(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(error(
            ErrorCode::ResourceLimit,
            "project file exceeds size limit",
        ));
    }
    Ok(())
}

fn load_error(err: serde_json::Error) -> Error {
    error(ErrorCode::LoadFailed, err.to_string())
}
