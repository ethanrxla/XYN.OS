use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use xyn_protocol::{Error, ErrorCode, MAX_MESSAGE_BYTES};

use crate::project::{Project, ProjectV1, error};

const SCHEMA_VERSION: u32 = 2;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckpointRef<'a> {
    schema_version: u32,
    project: &'a Project,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Checkpoint<'a> {
    schema_version: u32,
    #[serde(borrow)]
    project: &'a RawValue,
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

/// O(file bytes + sum of each map’s insertion costs) decoding plus model validation.
pub(crate) fn decode(bytes: &[u8]) -> Result<Project, Error> {
    check_size(bytes)?;
    let checkpoint: Checkpoint<'_> = serde_json::from_slice(bytes).map_err(load_error)?;
    if !checkpoint.project.get().starts_with('{') {
        return Err(error(
            ErrorCode::LoadFailed,
            "project must be a JSON object",
        ));
    }
    let project = match checkpoint.schema_version {
        1 => Project::from(
            serde_json::from_str::<ProjectV1>(checkpoint.project.get()).map_err(load_error)?,
        ),
        SCHEMA_VERSION => serde_json::from_str(checkpoint.project.get()).map_err(load_error)?,
        version => {
            return Err(error(
                ErrorCode::Unsupported,
                format!("unsupported project schema version {version}"),
            ));
        }
    };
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
