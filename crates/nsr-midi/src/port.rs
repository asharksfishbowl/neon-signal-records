use midir::{Ignore, MidiInput, MidiOutput};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MidiError {
    #[error("MIDI init failed: {0}")]
    Init(String),
    #[error("no MIDI ports available")]
    NoPorts,
    #[error("connection failed: {0}")]
    Connect(String),
}

#[derive(Debug, Clone)]
pub struct MidiPortInfo {
    pub name: String,
    pub index: usize,
    pub is_input: bool,
}

/// Thin midir wrapper for listing / connecting ports.
pub struct MidiHub {
    pub inputs: Vec<MidiPortInfo>,
    pub outputs: Vec<MidiPortInfo>,
}

impl MidiHub {
    pub fn scan() -> Result<Self, MidiError> {
        let mut input = MidiInput::new("neon-signal-records in")
            .map_err(|e| MidiError::Init(e.to_string()))?;
        input.ignore(Ignore::None);
        let output = MidiOutput::new("neon-signal-records out")
            .map_err(|e| MidiError::Init(e.to_string()))?;

        let inputs: Vec<MidiPortInfo> = input
            .ports()
            .iter()
            .enumerate()
            .filter_map(|(index, p)| {
                input.port_name(p).ok().map(|name| MidiPortInfo {
                    name,
                    index,
                    is_input: true,
                })
            })
            .collect();

        let outputs: Vec<MidiPortInfo> = output
            .ports()
            .iter()
            .enumerate()
            .filter_map(|(index, p)| {
                output.port_name(p).ok().map(|name| MidiPortInfo {
                    name,
                    index,
                    is_input: false,
                })
            })
            .collect();

        Ok(Self { inputs, outputs })
    }

    /// Best-effort scan; empty lists on failure.
    pub fn scan_or_empty() -> Self {
        Self::scan().unwrap_or_else(|e| {
            log::warn!("nsr-midi: {e}");
            Self {
                inputs: Vec::new(),
                outputs: Vec::new(),
            }
        })
    }

    pub fn find_push_candidate(&self) -> Option<&MidiPortInfo> {
        self.inputs
            .iter()
            .chain(self.outputs.iter())
            .find(|p| {
                let n = p.name.to_lowercase();
                n.contains("push") || n.contains("ableton")
            })
    }
}
