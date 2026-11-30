//! D06 toolkit spike, the part both prototypes share: what the mixer shows and does, with no toolkit in it.
//!
//! [`desk`] holds a control session with an engine that accepts every command and plays nothing, and the mixer's
//! state as the session reports it ([`mixer`]). [`paint`] turns that state into a list of plain shapes, from the
//! mockup's measures, the design's tokens and its rendered sprites, and says what a pointer is on. The prototypes
//! draw that list and send their changes through the mixer.

pub mod desk;
pub mod mixer;
pub mod paint;
