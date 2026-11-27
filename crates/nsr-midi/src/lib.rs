//! Neon Signal Records — MIDI I/O and Ableton Push 2/3 protocol adapter stubs.
//!
//! Clean-room device layer: trait + stub + midir backend. No proprietary firmware.

mod port;
mod push;
mod push_midir;

pub use port::{MidiError, MidiHub, MidiPortInfo};
pub use push::{
    PadColor, PadCoord, PushDevice, PushEvent, PushModel, PushStub, PUSH_GRID_SIZE,
};
pub use push_midir::PushMidir;
