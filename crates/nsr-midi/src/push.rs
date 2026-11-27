use serde::{Deserialize, Serialize};

/// Push pad grid is 8×8.
pub const PUSH_GRID_SIZE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PushModel {
    Push2,
    Push3,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadCoord {
    pub row: u8,
    pub col: u8,
}

impl PadCoord {
    pub fn new(row: u8, col: u8) -> Self {
        Self {
            row: row.min(7),
            col: col.min(7),
        }
    }

    /// Live-style note number mapping stub (bottom-left = 36).
    pub fn to_note(&self) -> u8 {
        36 + self.row * 8 + self.col
    }

    pub fn from_note(note: u8) -> Option<Self> {
        if (36..100).contains(&note) {
            let n = note - 36;
            Some(Self {
                row: n / 8,
                col: n % 8,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PadColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl PadColor {
    pub const NEON_PURPLE: Self = Self {
        r: 0xb9,
        g: 0x67,
        b: 0xff,
    };
    pub const OFF: Self = Self { r: 0, g: 0, b: 0 };
}

#[derive(Debug, Clone)]
pub enum PushEvent {
    PadPressed { coord: PadCoord, velocity: u8 },
    PadReleased { coord: PadCoord },
    EncoderTurned { index: u8, delta: i8 },
    Button { id: u8, pressed: bool },
    Connected,
    Disconnected,
}

/// Device layer for Push 2/3 — implement with real MIDI SysEx later.
pub trait PushDevice: Send {
    fn model(&self) -> PushModel;
    fn is_connected(&self) -> bool;
    fn connect(&mut self) -> Result<(), String>;
    fn disconnect(&mut self);
    fn set_pad_color(&mut self, coord: PadCoord, color: PadColor);
    fn clear_pads(&mut self);
    fn poll(&mut self) -> Vec<PushEvent>;
    /// Map session clip cell → pad (stub identity mapping for first 8×8).
    fn pad_for_clip(&self, track: usize, scene: usize) -> Option<PadCoord> {
        if track < PUSH_GRID_SIZE && scene < PUSH_GRID_SIZE {
            Some(PadCoord::new(scene as u8, track as u8))
        } else {
            None
        }
    }
}

/// Offline stub used until a real Push is connected.
#[derive(Debug)]
pub struct PushStub {
    model: PushModel,
    connected: bool,
    pad_colors: [[PadColor; PUSH_GRID_SIZE]; PUSH_GRID_SIZE],
    pending: Vec<PushEvent>,
}

impl Default for PushStub {
    fn default() -> Self {
        Self::new(PushModel::Push2)
    }
}

impl PushStub {
    pub fn new(model: PushModel) -> Self {
        Self {
            model,
            connected: false,
            pad_colors: [[PadColor::OFF; PUSH_GRID_SIZE]; PUSH_GRID_SIZE],
            pending: Vec::new(),
        }
    }

    /// Simulate a pad press (for UI / teach mode demos).
    pub fn simulate_pad(&mut self, coord: PadCoord, velocity: u8) {
        if self.connected {
            self.pending.push(PushEvent::PadPressed { coord, velocity });
        }
    }
}

impl PushDevice for PushStub {
    fn model(&self) -> PushModel {
        self.model
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn connect(&mut self) -> Result<(), String> {
        // Stub: pretend success without real hardware.
        self.connected = true;
        self.pending.push(PushEvent::Connected);
        log::info!("nsr-midi: Push {:?} stub connected", self.model);
        Ok(())
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.clear_pads();
        self.pending.push(PushEvent::Disconnected);
    }

    fn set_pad_color(&mut self, coord: PadCoord, color: PadColor) {
        let r = coord.row as usize;
        let c = coord.col as usize;
        if r < PUSH_GRID_SIZE && c < PUSH_GRID_SIZE {
            self.pad_colors[r][c] = color;
        }
    }

    fn clear_pads(&mut self) {
        self.pad_colors = [[PadColor::OFF; PUSH_GRID_SIZE]; PUSH_GRID_SIZE];
    }

    fn poll(&mut self) -> Vec<PushEvent> {
        std::mem::take(&mut self.pending)
    }
}
