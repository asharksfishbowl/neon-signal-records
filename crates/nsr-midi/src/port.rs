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

    /// Re-scan ports in place (for UI refresh when plugging controllers in).
    pub fn refresh(&mut self) {
        *self = Self::scan_or_empty();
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

    /// Prefer a named match, else a playable controller port (not MCU/HUI/THRU).
    pub fn default_input_index(&self, hint: Option<&str>) -> Option<usize> {
        if let Some(hint) = hint {
            let h = hint.to_lowercase();
            if let Some(p) = self
                .inputs
                .iter()
                .find(|p| p.name.to_lowercase().contains(&h))
            {
                return Some(p.index);
            }
        }
        self.best_playable_input().map(|p| p.index)
    }

    /// Pick the port most likely to carry keyboard/pad notes.
    ///
    /// Arturia MiniLab 3 exposes several ports (`MIDI`, `MCU/HUI`, `DIN THRU`, `ALV`).
    /// Keys/pads live on the plain `MIDI` port — MCU/HUI is DAW control only.
    pub fn best_playable_input(&self) -> Option<&MidiPortInfo> {
        let scored = |name: &str| -> i32 {
            let n = name.to_lowercase();
            if n.contains("mcu") || n.contains("hui") {
                return -100;
            }
            if n.contains("thru") || n.contains("din") {
                return -50;
            }
            if n.contains("alv") || n.contains("daw") {
                return -40;
            }
            let mut score = 0;
            if n.contains("midi") && !n.contains("thru") {
                score += 40;
            }
            if n.contains("minilab") || n.contains("arturia") || n.contains("keystep") {
                score += 20;
            }
            if n.contains("keyboard") || n.contains("keys") {
                score += 15;
            }
            score
        };

        self.inputs.iter().max_by_key(|p| scored(&p.name))
    }

    pub fn input_name(&self, index: usize) -> Option<&str> {
        self.inputs
            .iter()
            .find(|p| p.index == index)
            .map(|p| p.name.as_str())
    }
}
