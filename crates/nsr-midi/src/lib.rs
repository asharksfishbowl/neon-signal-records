//! Neon Signal Records — native MIDI I/O (midir) and Ableton Push 2/3 adapters.
//!
//! Generic controllers + clean-room Push layer. No Web MIDI; no proprietary firmware.

mod controller;
mod port;
mod push;
mod push_midir;

pub use controller::{ControllerEvent, MidiController};
pub use port::{MidiError, MidiHub, MidiPortInfo};
pub use push::{
    PadColor, PadCoord, PushDevice, PushEvent, PushModel, PushStub, PUSH_GRID_SIZE,
};
pub use push_midir::PushMidir;
