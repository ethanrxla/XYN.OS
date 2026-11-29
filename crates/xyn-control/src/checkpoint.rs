mod strict_json;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use xyn_protocol::{Error, ErrorCode, MAX_MESSAGE_BYTES};

use crate::project::{Project, error};

const SCHEMA_VERSION: u32 = 3;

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
    let doc = strict_json::read(bytes).map_err(load_error)?;
    if !doc.is_object() {
        return Err(error(
            ErrorCode::LoadFailed,
            "checkpoint must be a JSON object",
        ));
    }
    let mut checkpoint: Checkpoint = serde_json::from_value(doc).map_err(load_error)?;
    if !checkpoint.project.is_object() {
        return Err(error(
            ErrorCode::LoadFailed,
            "project must be a JSON object",
        ));
    }
    if !matches!(checkpoint.schema_version, 1..=SCHEMA_VERSION) {
        return Err(error(
            ErrorCode::Unsupported,
            format!(
                "unsupported project schema version {}",
                checkpoint.schema_version
            ),
        ));
    }
    if checkpoint.schema_version < SCHEMA_VERSION {
        migrate_mixer(&mut checkpoint.project, checkpoint.schema_version)?;
    }
    let project: Project = serde_json::from_value(checkpoint.project).map_err(load_error)?;
    project
        .validate_checkpoint()
        .map_err(|err| error(ErrorCode::LoadFailed, err.message))
}

/// O(previous checkpoint size). Preserve all legacy track IDs and links.
fn migrate_mixer(project: &mut Value, version: u32) -> Result<(), Error> {
    let invalid = |message| error(ErrorCode::LoadFailed, message);
    let object = project
        .as_object_mut()
        .ok_or_else(|| invalid("project must be a JSON object"))?;
    if version == 1 {
        if object.contains_key("patterns") || object.contains_key("clips") {
            return Err(invalid("version 1 projects cannot contain timeline fields"));
        }
        object.insert("patterns".into(), serde_json::json!({}));
        object.insert("clips".into(), serde_json::json!({}));
    }
    if object
        .insert("sends".into(), serde_json::json!({}))
        .is_some()
    {
        return Err(invalid("legacy project cannot contain sends"));
    }
    let tracks = object
        .get_mut("tracks")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| invalid("project tracks must be a JSON object"))?;
    for track in tracks.values_mut() {
        let fields = track
            .as_object_mut()
            .ok_or_else(|| invalid("track must be a JSON object"))?;
        if fields.insert("kind".into(), "audio".into()).is_some() {
            return Err(invalid("legacy track cannot contain a mixer kind"));
        }
    }
    let id = (0..=tracks.len())
        .map(|i| format!("00000000-0000-0000-0000-{i:012x}"))
        .find(|id| !tracks.contains_key(id))
        .expect("a free ID exists");
    tracks.insert(
        id,
        serde_json::json!({
            "kind":"master","name":"Master","armed":false,"gainDb":0,"effects":{},"effectChain":[]
        }),
    );
    Ok(())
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
