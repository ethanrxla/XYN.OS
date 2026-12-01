//! Local control plane. Only the engine's preallocated queue endpoints belong on the audio thread.

mod checkpoint;
mod events;
mod history;
mod journal;
pub mod libraries;
mod manifests;
pub mod mcp;
mod preview;
mod project;
pub mod rt;
mod session;
pub mod storage;
pub mod unix;

pub use libraries::PluginLocation;
pub use session::{EngineControl, MeterTrack, ProjectContext, Session};
pub use xyn_plugin_scan::Format as PluginFormat;
