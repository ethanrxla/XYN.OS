//! Local control plane. Only the engine's preallocated queue endpoints belong on the audio thread.

pub mod mcp;
mod project;
pub mod rt;
mod session;
mod storage;
pub mod unix;

pub use session::{EngineControl, Session};
