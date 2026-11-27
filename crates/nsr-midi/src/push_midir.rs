//! midir-backed Push adapter — listens for pad note messages on a MIDI input.
//!
//! Pad note map matches Live User Mode style (bottom-left = 36). RGB lighting uses
//! a simple note-velocity palette until clean-room SysEx docs are captured.

use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use parking_lot::Mutex;
use std::sync::Arc;

use crate::{
    PadColor, PadCoord, PushDevice, PushEvent, PushModel, PUSH_GRID_SIZE,
};

/// Real MIDI I/O for Push-class controllers (and any MIDI source sending pad notes).
pub struct PushMidir {
    model: PushModel,
    connected: bool,
    events: Arc<Mutex<Vec<PushEvent>>>,
    _input: Option<MidiInputConnection<()>>,
    output: Option<MidiOutputConnection>,
    port_name: Option<String>,
}

impl PushMidir {
    pub fn new(model: PushModel) -> Self {
        Self {
            model,
            connected: false,
            events: Arc::new(Mutex::new(Vec::new())),
            _input: None,
            output: None,
            port_name: None,
        }
    }

    pub fn port_name(&self) -> Option<&str> {
        self.port_name.as_deref()
    }

    fn find_push_ports() -> Result<(usize, String, Option<usize>), String> {
        let mut input =
            MidiInput::new("nsr-push-scan-in").map_err(|e| e.to_string())?;
        input.ignore(Ignore::None);
        let output = MidiOutput::new("nsr-push-scan-out").map_err(|e| e.to_string())?;

        let in_ports = input.ports();
        let out_ports = output.ports();

        let mut in_idx = None;
        let mut in_name = String::new();
        for (i, p) in in_ports.iter().enumerate() {
            if let Ok(name) = input.port_name(p) {
                let n = name.to_lowercase();
                if n.contains("push") || n.contains("ableton") {
                    in_idx = Some(i);
                    in_name = name;
                    break;
                }
            }
        }
        // Fallback: first input if no Push-named port (useful with virtual MIDI cables)
        if in_idx.is_none() {
            if let Some(p) = in_ports.first() {
                in_idx = Some(0);
                in_name = input.port_name(p).unwrap_or_else(|_| "MIDI In".into());
            }
        }

        let in_idx = in_idx.ok_or_else(|| "no MIDI input ports found".to_string())?;

        let mut out_idx = None;
        for (i, p) in out_ports.iter().enumerate() {
            if let Ok(name) = output.port_name(p) {
                let n = name.to_lowercase();
                if n.contains("push") || n.contains("ableton") || name == in_name {
                    out_idx = Some(i);
                    break;
                }
            }
        }

        Ok((in_idx, in_name, out_idx))
    }
}

impl PushDevice for PushMidir {
    fn model(&self) -> PushModel {
        self.model
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn connect(&mut self) -> Result<(), String> {
        if self.connected {
            return Ok(());
        }

        let (in_idx, in_name, out_idx) = Self::find_push_ports()?;
        let mut midi_in = MidiInput::new("neon-signal-push-in").map_err(|e| e.to_string())?;
        midi_in.ignore(Ignore::None);
        let ports = midi_in.ports();
        let port = ports
            .get(in_idx)
            .ok_or_else(|| "MIDI input port vanished".to_string())?;

        let queue = Arc::clone(&self.events);
        let conn = midi_in
            .connect(
                port,
                "nsr-push",
                move |_stamp, message, _| {
                    if message.len() < 3 {
                        return;
                    }
                    let status = message[0] & 0xF0;
                    let note = message[1];
                    let vel = message[2];
                    if let Some(coord) = PadCoord::from_note(note) {
                        let mut q = queue.lock();
                        if status == 0x90 && vel > 0 {
                            q.push(PushEvent::PadPressed {
                                coord,
                                velocity: vel,
                            });
                        } else if status == 0x80 || (status == 0x90 && vel == 0) {
                            q.push(PushEvent::PadReleased { coord });
                        }
                    }
                },
                (),
            )
            .map_err(|e| e.to_string())?;

        let mut out_conn = None;
        if let Some(oi) = out_idx {
            let midi_out = MidiOutput::new("neon-signal-push-out").map_err(|e| e.to_string())?;
            let outs = midi_out.ports();
            if let Some(op) = outs.get(oi) {
                out_conn = midi_out
                    .connect(op, "nsr-push-out")
                    .ok();
            }
        }

        self._input = Some(conn);
        self.output = out_conn;
        self.port_name = Some(in_name.clone());
        self.connected = true;
        self.events.lock().push(PushEvent::Connected);
        log::info!("nsr-midi: Push {:?} connected via MIDI ({in_name})", self.model);
        Ok(())
    }

    fn disconnect(&mut self) {
        self._input = None;
        self.output = None;
        self.connected = false;
        self.port_name = None;
        self.events.lock().push(PushEvent::Disconnected);
    }

    fn set_pad_color(&mut self, coord: PadCoord, color: PadColor) {
        // Velocity palette approximation (User Mode style) until SysEx RGB is documented.
        let velocity = if color.r == 0 && color.g == 0 && color.b == 0 {
            0
        } else {
            // Map purple-ish to a bright palette index
            50u8.saturating_add(color.r / 8)
        };
        if let Some(out) = self.output.as_mut() {
            let note = coord.to_note();
            let _ = out.send(&[0x90, note, velocity]);
        }
    }

    fn clear_pads(&mut self) {
        if let Some(out) = self.output.as_mut() {
            for row in 0..PUSH_GRID_SIZE {
                for col in 0..PUSH_GRID_SIZE {
                    let note = PadCoord::new(row as u8, col as u8).to_note();
                    let _ = out.send(&[0x90, note, 0]);
                }
            }
        }
    }

    fn poll(&mut self) -> Vec<PushEvent> {
        std::mem::take(&mut *self.events.lock())
    }
}
