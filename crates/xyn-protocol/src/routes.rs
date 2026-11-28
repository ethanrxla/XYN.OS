use crate::{Error, ErrorCode, Request};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

macro_rules! routes {
    ($($variant:ident($args:ty) => $name:literal),+ $(,)?) => {
        /// The currently implemented version 1 routes.
        #[derive(Debug, Clone, PartialEq)]
        pub enum Command {
            $($variant($args)),+
        }

        /// Native route names in registration order.
        pub const ROUTES: &[&str] = &[$($name),+];

        impl Command {
            /// Decode strict route arguments after validating the wire envelope.
            pub fn decode(request: &Request) -> Result<Self, Error> {
                let args = if request.args.is_null() {
                    json!({})
                } else {
                    request.args.clone()
                };
                match request.command.as_str() {
                    $($name => serde_json::from_value(args).map(Self::$variant)),+,
                    _ => return Err(Error {
                        code: ErrorCode::Unsupported,
                        message: "unknown command".into(),
                    }),
                }
                .map_err(|error| Error {
                    code: ErrorCode::InvalidArgument,
                    message: error.to_string(),
                })
            }
        }
    };
}

routes! {
    ProjectGet(Empty) => "project.get",
    ProjectSave(Empty) => "project.save",
    ProjectOpen(Empty) => "project.open",
    EventsSince(EventsSince) => "events.since",
    TrackCreate(TrackCreate) => "track.create",
    TrackSet(TrackSet) => "track.set",
    TrackRemove(TrackRemove) => "track.remove",
    FxAdd(FxAdd) => "fx.add",
    FxMove(FxMove) => "fx.move",
    FxBypass(FxBypass) => "fx.bypass",
    FxRemove(PluginInstance) => "fx.remove",
    FxSetParam(FxSetParam) => "fx.setParam",
    FxParameters(PluginInstance) => "fx.parameters",
    RouteConnect(RouteConnect) => "route.connect",
    RouteDisconnect(RouteDisconnect) => "route.disconnect",
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

/// Resume from the revision and session returned by a previous snapshot or replay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EventsSince {
    pub session_id: String,
    pub after_revision: u64,
}

/// An applied mutation. The revision is also the event sequence within a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEvent {
    pub revision: u64,
    pub request_id: String,
    pub command: String,
    pub args: Value,
}

/// A replay can request a fresh snapshot when the session changed or history expired.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventReplay {
    pub session_id: String,
    pub reset_required: bool,
    pub events: Vec<ProjectEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrackCreate {
    pub track_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrackRemove {
    pub track_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrackSet {
    pub track_id: String,
    pub arm: Option<bool>,
    pub gain_db: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FxAdd {
    pub track_id: String,
    pub instance_id: String,
    pub plugin_id: String,
    /// Zero-based insertion slot. Omit to append.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FxMove {
    pub track_id: String,
    pub instance_id: String,
    /// Zero-based position in the final chain.
    pub slot: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FxBypass {
    pub track_id: String,
    pub instance_id: String,
    pub bypass: bool,
}

/// Select one independent instance on its owning track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginInstance {
    pub track_id: String,
    pub instance_id: String,
}

/// A parameter advertised by an engine or plugin adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginParameter {
    pub parameter_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FxSetParam {
    pub track_id: String,
    pub instance_id: String,
    pub parameter_id: String,
    /// Normalized parameter value in the inclusive range 0–1.
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum OutputPort {
    Device { device_id: String, channel: u16 },
    Track { track_id: String, channel: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InputPort {
    Track {
        track_id: String,
        channel: u16,
    },
    Plugin {
        track_id: String,
        instance_id: String,
        bus: u16,
        channel: u16,
    },
    Sidechain {
        track_id: String,
        instance_id: String,
        bus: u16,
        channel: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteConnect {
    pub route_id: String,
    pub source: OutputPort,
    pub destination: InputPort,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RouteDisconnect {
    pub route_id: String,
}

/// Make a native request from an already parsed local tool invocation.
pub fn tool_request(
    request_id: String,
    command: String,
    args: Value,
    expected_revision: Option<u64>,
) -> Request {
    Request {
        api_version: crate::API_VERSION,
        request_id,
        expected_revision,
        command,
        args,
        transaction_id: None,
    }
}
