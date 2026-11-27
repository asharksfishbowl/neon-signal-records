//! Neon Signal Records — MIDI I/O and Ableton Push 2/3 protocol adapter stubs.
//!
//! Clean-room device layer: trait + stub implementation. No proprietary firmware.

mod push;
mod port;

pub use port::{MidiError, MidiHub, MidiPortInfo};
pub use push::{
    PadColor, PadCoord, PushDevice, PushEvent, PushModel, PushStub, PUSH_GRID_SIZE,
};
