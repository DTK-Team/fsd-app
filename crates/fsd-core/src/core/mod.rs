#![allow(clippy::module_inception)]

mod core;
mod protocol;
mod types;

pub use core::FSDCore;
pub use types::{ComponentInput, CoreEvent, PeerPresence, RoomRole, RoomInvite};